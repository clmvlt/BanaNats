//! Un stream : ses messages, ses consommateurs et sa configuration.

use eframe::egui::Ui;
use serde_json::Value;

use super::{
    View,
    consumers::Consumers,
    create::{Editing, Edition},
    is_gone,
    messages::Messages,
    purge::{Closed, PurgeDialog},
    streams::{self, purge_refusal},
};
use crate::{
    config, format,
    model::number,
    services::{Cx, Tab, TabKind, path},
    widgets::{
        self,
        dialog::{self, Pending},
        icon, icon_button, icon_button_if,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Messages,
    Consumers,
    Config,
}

pub struct StreamView {
    connection: String,
    name: String,
    page: Page,
    messages: Messages,
    consumers: Consumers,
    config: Edition,
    removing: Option<Pending<String>>,
    purging: Option<PurgeDialog>,
}

impl StreamView {
    pub fn new(connection: String, name: String) -> Self {
        Self {
            messages: Messages::new(&connection, &name),
            consumers: Consumers::new(&connection, &name),
            config: Edition::default(),
            page: Page::Messages,
            removing: None,
            purging: None,
            connection,
            name,
        }
    }
}

impl View for StreamView {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        cx.live.status(&self.connection);
        let place = path(&self.connection, &["stream", &self.name]);
        let query = cx.cache.get::<Value>(&place);
        if let Some(error) = &query.error {
            if is_gone(error) {
                return cx.close(Tab::new(TabKind::Stream, &self.connection, &self.name));
            }
            if query.data.is_none() {
                if widgets::failure(ui, "Stream illisible", error) {
                    cx.cache.refresh(&place);
                }
                return;
            }
        }
        let Some(info) = &query.data else { return widgets::loading(ui) };
        let state = &info["state"];
        widgets::page(ui, |ui| {
            widgets::header(
                ui,
                |ui| {
                    widgets::title(ui, &self.name);
                    let messages = format::count(number(state, "messages"), "message", "messages");
                    let consumers =
                        format::count(number(state, "consumer_count"), "consommateur", "consommateurs");
                    let size = format::bytes(number(state, "bytes"));
                    widgets::muted(ui, format!("{messages} · {size} · {consumers}"));
                },
                |ui| {
                    if icon_button(ui, icon::TRASH, "Supprimer le stream").clicked() {
                        self.removing = Some(streams::confirm_removal(&self.name));
                    }
                    let refusal = purge_refusal(info);
                    let label = if refusal.is_empty() { "Purger le stream" } else { refusal };
                    if icon_button_if(ui, refusal.is_empty(), icon::BROOM, label, None).clicked() {
                        self.purging = Some(PurgeDialog::new(&self.connection, info));
                    }
                },
            );
            let config = if self.config.is_dirty() { "Configuration •" } else { "Configuration" };
            let pages =
                [(Page::Messages, "Messages"), (Page::Consumers, "Consommateurs"), (Page::Config, config)];
            widgets::tabs(ui, &mut self.page, &pages);
            match self.page {
                Page::Messages => self.messages.ui(ui, cx, info),
                Page::Consumers => self.consumers.ui(ui, cx),
                Page::Config => {
                    let editing = Editing {
                        connection: &self.connection,
                        spec: &config::STREAM,
                        path: place.clone(),
                        name: &self.name,
                        refresh: vec![path(&self.connection, &["stream"])],
                    };
                    self.config.ui(ui, cx, editing, &info["config"]);
                }
            }
        });
        if let Some(name) = dialog::ask(ui.ctx(), &mut self.removing) {
            streams::remove(cx, &self.connection, name);
        }
        match self.purging.as_mut().and_then(|purging| purging.ui(ui, cx)) {
            Some(Closed::Purged) => {
                self.purging = None;
                self.messages.reload();
            }
            Some(Closed::Abandoned) => self.purging = None,
            None => {}
        }
    }
}
