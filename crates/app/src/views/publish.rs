//! L'envoi d'un message, avec ou sans attente de réponse.

use std::sync::Arc;

use eframe::egui::{Label, RichText, Ui};
use serde_json::{Value, json};

use super::View;
use crate::{
    backend::{Reply, Request, Task},
    format,
    model::{Headers, Message, headers_text, read_headers},
    payload::{PayloadEditor, PayloadView, encode_base64},
    services::{Act, Cx, Services, path},
    theme::Palette,
    widgets::{self, Look, button_if, icon, input},
};

const REPLY_TIMEOUT_MS: u64 = 5000;

/// La saisie d'un message : sujet, contenu et en-têtes.
pub struct MessageForm {
    connection: String,
    pub subject: String,
    editor: PayloadEditor,
    headers: String,
    headers_open: bool,
    sending: Option<Task<Reply<Value>>>,
    asking: Option<Task<Reply<Message>>>,
    reply: Option<Message>,
    reply_view: PayloadView,
}

impl MessageForm {
    pub fn new(cx: &Services, connection: &str, subject: String) -> Self {
        let format = cx.prefs.borrow().edit_format;
        Self::build(connection, subject, PayloadEditor::empty(format), String::new())
    }

    /// Reprend un message existant pour le modifier.
    pub fn from(
        cx: &Services,
        connection: &str,
        subject: String,
        bytes: Arc<[u8]>,
        headers: &Headers,
    ) -> Self {
        Self::build(connection, subject, PayloadEditor::guess(cx, bytes), headers_text(headers))
    }

    fn build(connection: &str, subject: String, editor: PayloadEditor, headers: String) -> Self {
        Self {
            connection: connection.to_owned(),
            subject,
            editor,
            headers_open: !headers.is_empty(),
            headers,
            sending: None,
            asking: None,
            reply: None,
            reply_view: PayloadView::default(),
        }
    }

    /// Vrai quand le message vient de partir.
    pub fn ui(&mut self, ui: &mut Ui, cx: &Cx, with_reply: bool) -> bool {
        let sent = self.sending.as_ref().and_then(Task::take).map(|reply| reply.is_ok());
        if sent.is_some() {
            self.sending = None;
        }
        if let Some(reply) = self.asking.as_ref().and_then(Task::take) {
            self.asking = None;
            self.reply = reply.ok();
            self.reply_view = PayloadView::default();
        }
        let subject = self.subject.trim().to_owned();
        input::field(ui, "Sujet", "", |ui| {
            input::add(ui, input::mono(input::text(&mut self.subject, "recolte.martinique.lot-42")))
        });
        input::field(ui, "Contenu", "", |ui| self.editor.ui(ui, cx, &subject, 10));
        input::switch(ui, &mut self.headers_open, "Ajouter des en-têtes");
        if self.headers_open {
            input::add(ui, input::mono(input::area(&mut self.headers, "Nom: valeur", 3)));
        }
        ui.add_space(6.0);
        let headers = if self.headers_open { read_headers(&self.headers) } else { Ok(Headers::new()) };
        let bytes = self.editor.bytes();
        let problem = subject_problem(&subject)
            .or_else(|| headers.as_ref().err().cloned())
            .or_else(|| bytes.as_ref().err().cloned())
            .unwrap_or_default();
        let busy = self.sending.is_some() || self.asking.is_some();
        let ready = problem.is_empty() && !busy;
        ui.horizontal(|ui| {
            let send = button_if(ui, ready, Look::Primary, icon::PAPER_PLANE_TILT, "Envoyer");
            let ask = with_reply.then(|| {
                button_if(ui, ready, Look::Normal, icon::CHAT_CIRCLE_TEXT, "Envoyer et attendre une réponse")
            });
            if busy {
                ui.add(eframe::egui::Spinner::new().size(16.0));
            }
            if let (Ok(headers), Ok(bytes)) = (&headers, &bytes) {
                let body = json!({
                    "subject": subject,
                    "payload": encode_base64(bytes),
                    "headers": headers,
                    "timeout_ms": REPLY_TIMEOUT_MS,
                });
                if send.clicked() {
                    self.sending = Some(publish(cx, &self.connection, &subject, &body));
                } else if ask.is_some_and(|ask| ask.clicked()) {
                    self.reply = None;
                    let act = Act {
                        connection: self.connection.clone(),
                        done: format!("Réponse reçue de {subject}"),
                        failed: format!("Pas de réponse de {subject}"),
                        refresh: Vec::new(),
                    };
                    let request = Request::post(path(&self.connection, &["request"]), &body);
                    self.asking = Some(cx.request(act, request));
                }
            }
        });
        if !problem.is_empty() && !subject.is_empty() {
            // un sujet proposé à compléter n'est pas encore une erreur
            let palette = Palette::of(ui);
            let color = if subject.ends_with('.') { palette.muted } else { palette.danger };
            ui.add(Label::new(RichText::new(problem).small().color(color)).wrap());
        }
        if let Some(reply) = &self.reply {
            ui.add_space(12.0);
            widgets::subtitle(ui, "Réponse");
            let headers = reply.headers.len() as u64;
            if headers > 0 {
                widgets::small(ui, format::count(headers, "en-tête", "en-têtes"));
                widgets::value(ui, headers_text(&reply.headers));
            }
            let height = 260.0;
            ui.allocate_ui(eframe::egui::vec2(ui.available_width(), height), |ui| {
                ui.set_height(height);
                self.reply_view.ui(ui, cx, &subject, &reply.bytes);
            });
        }
        sent == Some(true)
    }
}

fn subject_problem(subject: &str) -> Option<String> {
    if subject.is_empty() {
        return Some("Indiquez un sujet.".into());
    }
    if subject.contains(char::is_whitespace) {
        return Some("Un sujet ne contient pas d'espace.".into());
    }
    if subject.contains(['*', '>']) {
        return Some("On envoie sur un sujet précis : « * » et « > » servent seulement à écouter.".into());
    }
    if let Some(start) = subject.strip_suffix('.')
        && !start.split('.').any(str::is_empty)
    {
        return Some("Complétez le sujet après le dernier point.".into());
    }
    let hollow = subject.split('.').any(str::is_empty);
    hollow.then(|| "Le sujet a un segment vide : vérifiez les points.".into())
}

pub fn publish(cx: &Services, connection: &str, subject: &str, body: &Value) -> Task<Reply<Value>> {
    let act = Act {
        connection: connection.to_owned(),
        done: format!("Message envoyé sur {subject}"),
        failed: format!("Envoi sur {subject} impossible"),
        refresh: vec![path(connection, &["stream"]), path(connection, &["kv"])],
    };
    cx.request(act, Request::post(path(connection, &["messages", "publish"]), body))
}

pub struct PublishView {
    connection: String,
    form: Option<MessageForm>,
}

impl PublishView {
    pub fn new(connection: String) -> Self {
        Self { connection, form: None }
    }
}

impl View for PublishView {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        cx.live.status(&self.connection);
        let form = self.form.get_or_insert_with(|| MessageForm::new(cx, &self.connection, String::new()));
        widgets::scroll_page(ui, 820.0, |ui| {
            widgets::title(ui, "Envoyer un message");
            ui.add_space(6.0);
            form.ui(ui, cx, true);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_precise_subject_can_be_published_to() {
        assert!(subject_problem("a.b").is_none());
        for subject in ["", "a b", "a.*", "a.>", "a..b", ".a", "a."] {
            assert!(subject_problem(subject).is_some(), "{subject:?}");
        }
    }
}
