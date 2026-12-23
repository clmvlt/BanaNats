//! Le contenu d'un message, dans le format choisi.

use std::sync::Arc;

use eframe::egui::{self, Ui};

use super::{Format, Rendered, cbor::CborView, proto::ProtoView, render};
use crate::{
    services::Services,
    theme::Palette,
    widgets::{self, code, icon, icon_button, input},
};

#[derive(Default)]
pub struct PayloadView {
    rendered: Option<(u64, Format, Rendered)>,
    hash: Option<(usize, usize, u64)>,
    cbor: CborView,
    proto: ProtoView,
}

impl PayloadView {
    /// L'empreinte du contenu, calculée une seule fois par message.
    fn hash(&mut self, bytes: &Arc<[u8]>) -> u64 {
        let place = (bytes.as_ptr() as usize, bytes.len());
        match self.hash {
            Some((ptr, len, hash)) if (ptr, len) == place => hash,
            _ => {
                let hash = egui::util::hash(bytes);
                self.hash = Some((place.0, place.1, hash));
                self.cbor.forget();
                self.proto.forget();
                hash
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &Services, subject: &str, bytes: &Arc<[u8]>) {
        let hash = self.hash(bytes);
        let mut format = cx.prefs.borrow().view_format;
        ui.horizontal(|ui| {
            if input::select(ui, "format de lecture", &mut format, &Format::ALL, 130.0) {
                cx.prefs.borrow_mut().view_format = format;
            }
            if icon_button(ui, icon::COPY, "Copier le contenu").clicked() {
                let text = match format {
                    Format::Cbor => self.cbor.text().map(str::to_owned),
                    Format::Protobuf => None,
                    _ => Some(render(bytes, format).text),
                };
                cx.copy(text.unwrap_or_else(|| render(bytes, Format::Hex).text));
            }
            widgets::small(ui, crate::format::bytes(bytes.len() as u64));
        });
        if bytes.is_empty() {
            return widgets::empty(ui, icon::FILE, "Contenu vide", "");
        }
        match format {
            Format::Cbor => self.cbor.ui(ui, cx, subject, bytes, hash),
            Format::Protobuf => self.proto.ui(ui, cx, subject, bytes, hash),
            _ => {
                if self.rendered.as_ref().is_none_or(|(known, shown, _)| (*known, *shown) != (hash, format)) {
                    self.rendered = Some((hash, format, render(bytes, format)));
                }
                let Some((_, _, rendered)) = &self.rendered else { return };
                if !rendered.notice.is_empty() {
                    widgets::notice(ui, Palette::of(ui).warning, icon::INFO, &rendered.notice);
                }
                code::viewer(ui, "contenu", &rendered.text, rendered.language);
            }
        }
    }
}
