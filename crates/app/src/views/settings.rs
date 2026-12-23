//! Les préférences de l'interface.

use eframe::egui::Ui;

use super::View;
use crate::{
    format,
    payload::schemas,
    prefs::PAGE_SIZES,
    services::Cx,
    theme::{Mode, Palette},
    widgets::{self, Look, button, icon, input},
};

pub struct SettingsView;

impl View for SettingsView {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        widgets::scroll_page(ui, 620.0, |ui| {
            widgets::title(ui, "Réglages");
            ui.add_space(8.0);
            let (mut theme, mut page) = (cx.prefs.borrow().theme, cx.prefs.borrow().page_size);
            input::field(ui, "Thème", "", |ui| {
                if input::select(ui, "Thème", &mut theme, &Mode::ALL, 240.0) {
                    cx.prefs.borrow_mut().theme = theme;
                    theme.apply(ui.ctx());
                }
            });
            let sizes = PAGE_SIZES.map(|size| (size, size.to_string()));
            input::field(
                ui,
                "Messages lus à la fois",
                "La suite est chargée en faisant défiler la liste.",
                |ui| {
                    if input::select(ui, "Messages lus à la fois", &mut page, &sizes, 240.0) {
                        cx.prefs.borrow_mut().page_size = page;
                    }
                },
            );
            ui.separator();
            widgets::subtitle(ui, "Schémas");
            widgets::muted(
                ui,
                "Ils servent à lire les messages Protobuf et CBOR. Déposez-les dans les dossiers prévus.",
            );
            ui.add_space(4.0);
            let query = schemas::get(cx);
            if let Some(schemas) = &query.data {
                let files = |n: usize| format::count(n as u64, "fichier", "fichiers");
                let types = format::count(schemas.proto.messages().count() as u64, "type", "types");
                widgets::fact(ui, "Protobuf", format!("{}, {types}", files(schemas.proto.files().len())));
                let rules: usize = schemas.cddl.iter().map(|file| file.messages.len()).sum();
                let rules = format::count(rules as u64, "règle", "règles");
                widgets::fact(ui, "CDDL", format!("{}, {rules}", files(schemas.cddl.len())));
                let proto = schemas
                    .proto
                    .files()
                    .iter()
                    .filter_map(|file| Some((&file.id, "proto", file.error.as_ref()?)));
                let cddl = schemas
                    .cddl
                    .iter()
                    .filter_map(|file| Some((&file.id, "cddl", file.schema.as_ref().err()?)));
                for (id, extension, error) in proto.chain(cddl) {
                    let text = format!("{id}.{extension} — {error}");
                    widgets::notice(ui, Palette::of(ui).danger, icon::WARNING_CIRCLE, &text);
                }
            }
            if let Some(error) = &query.error {
                widgets::notice(ui, Palette::of(ui).danger, icon::WARNING_CIRCLE, &error.message);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if button(ui, Look::Normal, icon::ARROW_CLOCKWISE, "Recharger les schémas").clicked() {
                    schemas::reload(cx);
                }
                if query.loading {
                    ui.add(eframe::egui::Spinner::new().size(16.0));
                }
            });
        });
    }
}
