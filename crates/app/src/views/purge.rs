//! La purge d'un stream : tout effacer, ou seulement les derniers messages.

use eframe::egui::{Align, Label, Layout, RichText, Ui};
use serde_json::{Value, json};

use super::streams::name_of;
use crate::{
    backend::{Reply, Request, Task},
    format,
    model::number,
    services::{Act, Cx, path},
    theme::Palette,
    widgets::{Look, button, button_if, dialog, input},
};

pub struct PurgeDialog {
    connection: String,
    stream: String,
    total: u64,
    /// Pourquoi on ne peut pas effacer seulement une partie.
    partial_refusal: &'static str,
    last_only: bool,
    count: String,
    task: Option<Task<Reply<Value>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closed {
    Purged,
    Abandoned,
}

/// Ce qui sera demandé au moteur. Une saisie incomplète ne devient jamais une purge totale.
fn request(last_only: bool, count: &str) -> Option<Value> {
    if !last_only {
        return Some(json!({}));
    }
    let digits: String = count.chars().filter(|c| !c.is_whitespace()).collect();
    let count = digits.parse::<u64>().ok().filter(|count| *count > 0)?;
    digits.bytes().all(|byte| byte.is_ascii_digit()).then(|| json!({ "last": count }))
}

impl PurgeDialog {
    pub fn new(connection: &str, info: &Value) -> Self {
        let config = &info["config"];
        Self {
            connection: connection.to_owned(),
            stream: name_of(info).to_owned(),
            total: number(&info["state"], "messages"),
            partial_refusal: if config["sealed"] == true {
                "Ce stream est scellé."
            } else if config["deny_delete"] == true {
                "La suppression de messages est interdite sur ce stream."
            } else {
                ""
            },
            last_only: false,
            count: String::new(),
            task: None,
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &Cx) -> Option<Closed> {
        if let Some(reply) = self.task.as_ref().and_then(Task::take) {
            self.task = None;
            if reply.is_ok() {
                return Some(Closed::Purged);
            }
        }
        let mut cancelled = false;
        let title = format!("Purger « {} »", self.stream);
        let closed = dialog::window(ui.ctx(), "purge", &title, 440.0, |ui| {
            ui.radio_value(&mut self.last_only, false, "Tous les messages");
            let can_choose = self.partial_refusal.is_empty();
            ui.add_enabled(
                can_choose,
                eframe::egui::RadioButton::new(self.last_only, "Seulement les derniers"),
            )
            .on_disabled_hover_text(self.partial_refusal)
            .clicked()
            .then(|| self.last_only = true);
            if self.last_only {
                input::field(ui, "Nombre de messages à effacer, en partant du plus récent", "", |ui| {
                    if input::add(ui, input::text(&mut self.count, "100")).changed() {
                        self.count.retain(|c| c.is_ascii_digit());
                    }
                });
            }
            let body = request(self.last_only, &self.count);
            let total = format::count(self.total, "message", "messages");
            let effect = match &body {
                None => "Indiquez combien de messages effacer.".to_owned(),
                Some(body) => match body["last"].as_u64().filter(|count| *count < self.total) {
                    Some(count) => format!("{} sur {total} seront effacés.", format::integer(count)),
                    None => format!("Les {total} du stream seront effacés."),
                },
            };
            ui.add_space(4.0);
            ui.add(Label::new(RichText::new(effect).color(Palette::of(ui).muted)).wrap());
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ready = body.is_some() && self.task.is_none();
                if button_if(ui, ready, Look::Danger, "", "Purger").clicked()
                    && let Some(body) = &body
                {
                    let act = Act {
                        connection: self.connection.clone(),
                        done: format!("Stream « {} » purgé", self.stream),
                        failed: format!("Purge de « {} » impossible", self.stream),
                        refresh: vec![path(&self.connection, &[])],
                    };
                    let target = path(&self.connection, &["stream", &self.stream, "purge"]);
                    self.task = Some(cx.request(act, Request::post(target, body)));
                }
                cancelled = button(ui, Look::Quiet, "", "Annuler").clicked();
                if self.task.is_some() {
                    ui.add(eframe::egui::Spinner::new().size(16.0));
                }
            });
        });
        (closed || cancelled).then_some(Closed::Abandoned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_incomplete_count_is_never_a_full_purge() {
        for text in ["", "0", "abc", "-1", "1,5"] {
            assert_eq!(request(true, text), None, "{text:?}");
        }
        assert_eq!(request(true, " 12 "), Some(json!({ "last": 12 })));
        assert_eq!(request(false, "12"), Some(json!({})));
    }
}
