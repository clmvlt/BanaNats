//! Fenêtres de dialogue.

use eframe::egui::{self, Align, Frame, Id, Label, Layout, Margin, Modal, RichText, Stroke, TextEdit, Ui};

use super::{Look, button, button_if, icon, icon_button};
use crate::theme::{Palette, strong_font};

/// Affiche une fenêtre. Vrai si l'utilisateur veut la fermer.
pub fn window(ctx: &egui::Context, id: &str, title: &str, width: f32, content: impl FnOnce(&mut Ui)) -> bool {
    let palette = Palette::of_ctx(ctx);
    let frame = Frame::new()
        .fill(palette.base)
        .stroke(Stroke::new(1.0, palette.line))
        .corner_radius(12)
        .inner_margin(Margin::same(18));
    let modal = Modal::new(Id::unique(("fenêtre", id))).frame(frame);
    let response = modal.show(ctx, |ui| {
        ui.set_width(width.min(ctx.content_rect().width() - 60.0));
        let mut close = false;
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = icon_button(ui, icon::X, "Fermer").clicked();
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(RichText::new(title).font(strong_font(16.0))).truncate());
                });
            });
        });
        ui.add_space(8.0);
        content(ui);
        close
    });
    response.inner || response.should_close()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
}

/// Une demande de confirmation, qui peut exiger de recopier un nom.
#[derive(Debug, Clone)]
pub struct Confirm {
    title: String,
    text: String,
    action: String,
    danger: bool,
    typed: Option<(String, String)>,
}

impl Confirm {
    pub fn new(title: impl Into<String>, text: impl Into<String>, action: impl Into<String>) -> Self {
        Self { title: title.into(), text: text.into(), action: action.into(), danger: true, typed: None }
    }

    pub fn harmless(mut self) -> Self {
        self.danger = false;
        self
    }

    /// Ne se confirme qu'en recopiant `name`.
    pub fn typing(mut self, name: impl Into<String>) -> Self {
        self.typed = Some((name.into(), String::new()));
        self
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<Answer> {
        let mut answer = None;
        let title = self.title.clone();
        let closed = window(ctx, "confirmation", &title, 440.0, |ui| {
            ui.add(Label::new(&self.text).wrap());
            let mut ready = true;
            let mut enter = false;
            if let Some((name, input)) = &mut self.typed {
                ui.add_space(6.0);
                let label = ui.label(format!("Pour confirmer, écrivez « {name} » :"));
                let edit = TextEdit::singleline(input).desired_width(f32::INFINITY).id_salt("nom à recopier");
                let response = ui.add(edit).labelled_by(label.id);
                if input.is_empty() && ui.memory(|memory| memory.focused().is_none()) {
                    response.request_focus();
                }
                enter = response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                ready = input.trim() == name;
            }
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let look = if self.danger { Look::Danger } else { Look::Primary };
                if button_if(ui, ready, look, "", &self.action).clicked() || (ready && enter) {
                    answer = Some(Answer::Yes);
                }
                if button(ui, Look::Quiet, "", "Annuler").clicked() {
                    answer = Some(Answer::No);
                }
            });
        });
        answer.or(closed.then_some(Answer::No))
    }
}

/// Une confirmation et ce qu'elle déclenche. Rend la cible une fois confirmée.
#[derive(Debug, Clone)]
pub struct Pending<T> {
    pub target: T,
    pub confirm: Confirm,
}

pub fn ask<T>(ctx: &egui::Context, pending: &mut Option<Pending<T>>) -> Option<T> {
    match pending.as_mut()?.confirm.show(ctx)? {
        Answer::Yes => pending.take().map(|pending| pending.target),
        Answer::No => {
            *pending = None;
            None
        }
    }
}
