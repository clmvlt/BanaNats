//! Affichage d'un message Protobuf.

use eframe::egui::Ui;

use super::schemas::{self, Schemas};
use crate::{
    services::Services,
    theme::Palette,
    widgets::{self, Look, button, code, icon, icon_button, input},
};

/// Le dernier message lu et ce qu'on en a tiré.
#[derive(Default)]
pub struct ProtoView {
    manual: Option<String>,
    read: Option<Read>,
}

struct Read {
    stamp: (u64, u64),
    message: Option<String>,
    result: Result<bananats_codec::proto::Decoded, String>,
}

impl ProtoView {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &Services, subject: &str, bytes: &[u8], hash: u64) {
        let query = schemas::get(cx);
        let Some(schemas) = &query.data else {
            if let Some(error) = &query.error {
                if widgets::failure(ui, "Schémas illisibles", error) {
                    schemas::reload(cx);
                }
                return;
            }
            return widgets::loading(ui);
        };
        if schemas.proto.messages().next().is_none() {
            let hint = "Déposez vos fichiers .proto dans le dossier des schémas, puis rechargez-les.";
            widgets::empty(ui, icon::FILE_TEXT, "Aucun schéma Protobuf", hint);
            ui.vertical_centered(|ui| {
                if button(ui, Look::Normal, icon::ARROW_CLOCKWISE, "Recharger les schémas").clicked() {
                    schemas::reload(cx);
                }
            });
            return;
        }
        if self.read.as_ref().is_none_or(|read| read.stamp != (hash, query.stamp)) {
            self.read = Some(self.read(cx, schemas, subject, bytes, (hash, query.stamp)));
        }
        let Some(read) = &self.read else { return };
        let mut message = read.message.clone();
        let mut again = false;
        ui.horizontal(|ui| {
            widgets::muted(ui, "Type");
            let choices: Vec<_> =
                schemas.proto.messages().map(|name| (Some(name.to_owned()), name.to_owned())).collect();
            let width = (ui.available_width() - 150.0).clamp(120.0, 340.0);
            if input::select(ui, "Type Protobuf", &mut message, &choices, width)
                && let Some(chosen) = &message
            {
                cx.prefs.borrow_mut().proto_types.choose(subject, chosen);
                self.manual = Some(chosen.clone());
                again = true;
            }
            if button(ui, Look::Quiet, icon::MAGIC_WAND, "Détecter").clicked() {
                cx.prefs.borrow_mut().proto_types.forget(subject);
                self.manual = None;
                again = true;
            }
            if icon_button(ui, icon::ARROW_CLOCKWISE, "Recharger les schémas").clicked() {
                schemas::reload(cx);
            }
        });
        let palette = Palette::of(ui);
        match &read.result {
            Ok(decoded) => {
                if decoded.unknown > 0 {
                    let count = crate::format::count(decoded.unknown as u64, "champ", "champs");
                    let text = format!("{count} de ce message ne figurent pas dans le schéma.");
                    widgets::notice(ui, palette.warning, icon::WARNING, &text);
                }
                code::viewer(ui, "protobuf", &decoded.json, bananats_codec::highlight::Language::Json);
            }
            Err(error) => widgets::notice(ui, palette.danger, icon::WARNING_CIRCLE, error),
        }
        if again {
            self.read = None;
        }
    }

    fn read(&self, cx: &Services, schemas: &Schemas, subject: &str, bytes: &[u8], stamp: (u64, u64)) -> Read {
        let mut prefs = cx.prefs.borrow_mut();
        let library = &schemas.proto;
        if let Some(message) = &self.manual {
            return Read { stamp, message: Some(message.clone()), result: library.decode(message, bytes) };
        }
        if let Some(known) = prefs.proto_types.recall(subject).map(str::to_owned) {
            if let Ok(decoded) = library.decode(&known, bytes)
                && decoded.unknown == 0
            {
                prefs.proto_types.confirm(subject, &known);
                return Read { stamp, message: Some(known), result: Ok(decoded) };
            }
            prefs.proto_types.reject(subject, &known);
        }
        let Some(found) = library.detect(bytes) else {
            let error =
                "Aucun type connu ne correspond à ce contenu. Choisissez-en un si vous le connaissez.";
            return Read { stamp, message: None, result: Err(error.into()) };
        };
        prefs.proto_types.confirm(subject, &found);
        Read { stamp, result: library.decode(&found, bytes), message: Some(found) }
    }
}
