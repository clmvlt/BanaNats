//! Les streams d'une connexion.

use eframe::egui::Ui;
use serde_json::Value;

use super::{
    View,
    create::{Creating, Creation, Step},
    purge::PurgeDialog,
};
use crate::{
    backend::Request,
    config, format,
    model::{list, number, text},
    services::{Act, Cx, Services, Tab, TabKind, path},
    widgets::{
        self, Look, button,
        dialog::{self, Confirm, Pending},
        icon, icon_button, icon_button_if, input,
        split::split,
        table::{self, Column, SortKey, Table, TableState, faded},
    },
};

const COLUMNS: [Column; 7] = [
    Column::flex("name", "Nom", 130.0, 2.0),
    Column::flex("subjects", "Sujets", 130.0, 2.5).drop(3),
    Column::fixed("messages", "Messages", 100.0).right(),
    Column::fixed("bytes", "Taille", 84.0).right().drop(2),
    Column::fixed("consumers", "Consommateurs", 112.0).right().drop(4),
    Column::fixed("last", "Dernier message", 124.0).right().drop(5),
    Column::fixed("actions", "", 68.0).right().unsorted(),
];

pub struct Streams {
    connection: String,
    search: String,
    table: TableState<String>,
    creating: Option<Creation>,
    removing: Option<Pending<String>>,
    purging: Option<PurgeDialog>,
}

pub fn name_of(info: &Value) -> &str {
    text(&info["config"], "name")
}

fn is_internal(info: &Value) -> bool {
    let name = name_of(info);
    name.starts_with("KV_") || name.starts_with("OBJ_")
}

pub fn confirm_removal(name: &str) -> Pending<String> {
    let text = "Le stream, tous ses messages et tous ses consommateurs seront définitivement perdus.";
    let confirm = Confirm::new(format!("Supprimer le stream « {name} » ?"), text, "Supprimer").typing(name);
    Pending { target: name.to_owned(), confirm }
}

pub fn remove(cx: &Services, connection: &str, name: String) {
    let act = Act {
        connection: connection.to_owned(),
        done: format!("Stream « {name} » supprimé"),
        failed: format!("Suppression de « {name} » impossible"),
        refresh: vec![path(connection, &[])],
    };
    cx.request::<Value>(act, Request::delete(path(connection, &["stream", &name])));
    cx.close(Tab::new(TabKind::Stream, connection, name));
}

/// Pourquoi ce stream ne peut pas être purgé.
pub fn purge_refusal(info: &Value) -> &'static str {
    let config = &info["config"];
    if config["sealed"] == true {
        "Ce stream est scellé"
    } else if config["deny_purge"] == true {
        "La purge est interdite sur ce stream"
    } else {
        ""
    }
}

impl Streams {
    pub fn new(connection: String) -> Self {
        Self {
            connection,
            search: String::new(),
            table: TableState::default(),
            creating: None,
            removing: None,
            purging: None,
        }
    }
}

impl View for Streams {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        cx.live.status(&self.connection);
        let root = path(&self.connection, &["stream"]);
        let query = cx.cache.get::<Vec<Value>>(&root);
        let Self { connection, search, table: state, creating, removing, purging } = self;
        let mut start = false;
        split(
            ui,
            "nouveau stream",
            creating.is_some(),
            |ui| {
                widgets::page(ui, |ui| {
                    widgets::header(
                        ui,
                        |ui| drop(widgets::title(ui, "Streams")),
                        |ui| {
                            start = button(ui, Look::Primary, icon::PLUS, "Nouveau stream").clicked();
                            if icon_button(ui, icon::ARROW_CLOCKWISE, "Actualiser").clicked() {
                                cx.cache.refresh(&root);
                            }
                        },
                    );
                    let streams = match (&query.data, &query.error) {
                        (Some(streams), _) => streams,
                        (None, Some(error)) => {
                            if widgets::failure(ui, "Streams illisibles", error) {
                                cx.cache.refresh(&root);
                            }
                            return;
                        }
                        (None, None) => return widgets::loading(ui),
                    };
                    let mut internal = cx.prefs.borrow().show_internal_streams;
                    ui.horizontal_wrapped(|ui| {
                        input::search(ui, search, "Rechercher un nom ou un sujet", 260.0);
                        if input::switch(ui, &mut internal, "Streams internes") {
                            cx.prefs.borrow_mut().show_internal_streams = internal;
                        }
                    });
                    let words = search.trim();
                    let accepted = |row: usize| {
                        let info = &streams[row];
                        (internal || !is_internal(info))
                            && (words.is_empty()
                                || format::matches(words, name_of(info))
                                || list(&info["config"]["subjects"])
                                    .iter()
                                    .any(|subject| format::matches(words, subject)))
                    };
                    if !(0..streams.len()).any(accepted) {
                        let (text, hint) = if words.is_empty() {
                            ("Aucun stream", "Un stream garde les messages envoyés sur ses sujets.")
                        } else {
                            ("Aucun résultat", "Essayez un autre nom ou un autre sujet.")
                        };
                        return widgets::empty(ui, icon::STACK, text, hint);
                    }
                    let table = Table {
                        name: "streams",
                        columns: &COLUMNS,
                        len: streams.len(),
                        key: &|row| name_of(&streams[row]).to_owned(),
                        sort_key: Some(&|row, column| {
                            let info = &streams[row];
                            let state = &info["state"];
                            match column {
                                "name" => SortKey::text(name_of(info)),
                                "subjects" => SortKey::text(&list(&info["config"]["subjects"]).join(" ")),
                                "messages" => SortKey::count(number(state, "messages")),
                                "bytes" => SortKey::count(number(state, "bytes")),
                                "consumers" => SortKey::count(number(state, "consumer_count")),
                                _ => SortKey::text(text(state, "last_ts")),
                            }
                        }),
                        filter: Some(&accepted),
                        stamp: (query.stamp, format!("{internal} {words}")),
                        checkable: false,
                    };
                    let output = table.show(ui, cx, state, |ui, row, column| {
                        let info = &streams[row];
                        let state = &info["state"];
                        match column {
                            "name" => table::text(ui, name_of(info)),
                            "subjects" => faded(ui, list(&info["config"]["subjects"]).join(", ")),
                            "messages" => table::text(ui, format::integer(number(state, "messages"))),
                            "bytes" => faded(ui, format::bytes(number(state, "bytes"))),
                            "consumers" => faded(ui, format::integer(number(state, "consumer_count"))),
                            "last" => faded(ui, format::ago(text(state, "last_ts"))),
                            _ => {
                                let name = name_of(info);
                                if icon_button(ui, icon::TRASH, &format!("Supprimer {name}")).clicked() {
                                    *removing = Some(confirm_removal(name));
                                }
                                let refusal = purge_refusal(info);
                                let label = if refusal.is_empty() {
                                    format!("Purger {name}")
                                } else {
                                    refusal.into()
                                };
                                if icon_button_if(ui, refusal.is_empty(), icon::BROOM, &label, None).clicked()
                                {
                                    *purging = Some(PurgeDialog::new(connection, info));
                                }
                            }
                        }
                    });
                    if let Some(row) = output.clicked {
                        cx.open(Tab::new(TabKind::Stream, connection.as_str(), name_of(&streams[row])));
                    }
                });
            },
            |ui| {
                let Some(creation) = creating else { return };
                let what = Creating {
                    connection,
                    title: "Nouveau stream",
                    path: root.clone(),
                    name_key: "name",
                    what: "Stream",
                };
                match creation.ui(ui, cx, what) {
                    Step::Editing => {}
                    Step::Closed => *creating = None,
                    Step::Created(name) => {
                        *creating = None;
                        cx.open(Tab::new(TabKind::Stream, connection.as_str(), name));
                    }
                }
            },
        );
        if start && self.creating.is_none() {
            self.creating = Some(Creation::new(&config::STREAM));
        }
        if let Some(name) = dialog::ask(ui.ctx(), &mut self.removing) {
            remove(cx, &self.connection, name);
        }
        if self.purging.as_mut().is_some_and(|purging| purging.ui(ui, cx).is_some()) {
            self.purging = None;
        }
    }
}
