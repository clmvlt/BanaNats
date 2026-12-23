//! Les buckets clé-valeur d'une connexion.

use eframe::egui::Ui;
use serde_json::Value;

use super::{
    View,
    create::{Creating, Creation, Editing, Edition, Step},
    is_gone,
    keys::Keys,
};
use crate::{
    backend::Request,
    config, format,
    model::{number, text},
    services::{Act, Cx, Services, Tab, TabKind, path},
    widgets::{
        self, Look, button,
        dialog::{self, Confirm, Pending},
        icon, icon_button, input,
        split::split,
        table::{self, Column, SortKey, Table, TableState, faded},
    },
};

const COLUMNS: [Column; 6] = [
    Column::flex("name", "Nom", 140.0, 2.0),
    Column::fixed("values", "Valeurs", 90.0).right(),
    Column::fixed("history", "Versions par clé", 120.0).right().drop(3),
    Column::fixed("ttl", "Durée de vie", 104.0).right().drop(2),
    Column::fixed("size", "Taille", 84.0).right().drop(1),
    Column::fixed("actions", "", 40.0).right().unsorted(),
];

pub struct Buckets {
    connection: String,
    search: String,
    table: TableState<String>,
    creating: Option<Creation>,
    removing: Option<Pending<String>>,
}

fn confirm_removal(name: &str) -> Pending<String> {
    let text = "Le bucket, toutes ses clés et tout leur historique seront définitivement perdus.";
    let confirm = Confirm::new(format!("Supprimer le bucket « {name} » ?"), text, "Supprimer").typing(name);
    Pending { target: name.to_owned(), confirm }
}

fn remove(cx: &Services, connection: &str, name: String) {
    let act = Act {
        connection: connection.to_owned(),
        done: format!("Bucket « {name} » supprimé"),
        failed: format!("Suppression de « {name} » impossible"),
        refresh: vec![path(connection, &[])],
    };
    cx.request::<Value>(act, Request::delete(path(connection, &["kv", &name])));
    cx.close(Tab::new(TabKind::Bucket, connection, name));
}

pub fn lifetime(nanoseconds: u64) -> String {
    match i64::try_from(nanoseconds) {
        Ok(0) | Err(_) => "sans limite".into(),
        Ok(nanoseconds) => format::duration(nanoseconds),
    }
}

impl Buckets {
    pub fn new(connection: String) -> Self {
        Self {
            connection,
            search: String::new(),
            table: TableState::default(),
            creating: None,
            removing: None,
        }
    }
}

impl View for Buckets {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        cx.live.status(&self.connection);
        let root = path(&self.connection, &["kv"]);
        let query = cx.cache.get::<Vec<Value>>(&root);
        let Self { connection, search, table: state, creating, removing } = self;
        let mut start = false;
        split(
            ui,
            "nouveau bucket",
            creating.is_some(),
            |ui| {
                widgets::page(ui, |ui| {
                    widgets::header(
                        ui,
                        |ui| drop(widgets::title(ui, "Clé-valeur")),
                        |ui| {
                            start = button(ui, Look::Primary, icon::PLUS, "Nouveau bucket").clicked();
                            if icon_button(ui, icon::ARROW_CLOCKWISE, "Actualiser").clicked() {
                                cx.cache.refresh(&root);
                            }
                        },
                    );
                    let buckets = match (&query.data, &query.error) {
                        (Some(buckets), _) => buckets,
                        (None, Some(error)) => {
                            if widgets::failure(ui, "Buckets illisibles", error) {
                                cx.cache.refresh(&root);
                            }
                            return;
                        }
                        (None, None) => return widgets::loading(ui),
                    };
                    input::search(ui, search, "Rechercher un bucket", 260.0);
                    let words = search.trim();
                    let accepted = |row: usize| {
                        words.is_empty() || format::matches(words, text(&buckets[row], "bucket"))
                    };
                    if !(0..buckets.len()).any(accepted) {
                        let (title, hint) = if words.is_empty() {
                            (
                                "Aucun bucket",
                                "Un bucket garde des valeurs rangées par clé, avec leur historique.",
                            )
                        } else {
                            ("Aucun résultat", "Essayez un autre nom.")
                        };
                        return widgets::empty(ui, icon::KEY, title, hint);
                    }
                    let table = Table {
                        name: "buckets",
                        columns: &COLUMNS,
                        len: buckets.len(),
                        key: &|row| text(&buckets[row], "bucket").to_owned(),
                        sort_key: Some(&|row, column| {
                            let bucket = &buckets[row];
                            match column {
                                "name" => SortKey::text(text(bucket, "bucket")),
                                "size" => SortKey::count(number(bucket, "bytes")),
                                key => SortKey::count(number(bucket, key)),
                            }
                        }),
                        filter: Some(&accepted),
                        stamp: (query.stamp, words.to_owned()),
                        checkable: false,
                    };
                    let output = table.show(ui, cx, state, |ui, row, column| {
                        let bucket = &buckets[row];
                        let name = text(bucket, "bucket");
                        match column {
                            "name" => table::text(ui, name),
                            "values" => table::text(ui, format::integer(number(bucket, "values"))),
                            "history" => faded(ui, format::integer(number(bucket, "history"))),
                            "ttl" => faded(ui, lifetime(number(bucket, "ttl"))),
                            "size" => faded(ui, format::bytes(number(bucket, "bytes"))),
                            _ => {
                                if icon_button(ui, icon::TRASH, &format!("Supprimer {name}")).clicked() {
                                    *removing = Some(confirm_removal(name));
                                }
                            }
                        }
                    });
                    if let Some(row) = output.clicked {
                        cx.open(Tab::new(
                            TabKind::Bucket,
                            connection.as_str(),
                            text(&buckets[row], "bucket"),
                        ));
                    }
                });
            },
            |ui| {
                let Some(creation) = creating else { return };
                let what = Creating {
                    connection,
                    title: "Nouveau bucket",
                    path: root.clone(),
                    name_key: "bucket",
                    what: "Bucket",
                };
                match creation.ui(ui, cx, what) {
                    Step::Editing => {}
                    Step::Closed => *creating = None,
                    Step::Created(name) => {
                        *creating = None;
                        cx.open(Tab::new(TabKind::Bucket, connection.as_str(), name));
                    }
                }
            },
        );
        if start && self.creating.is_none() {
            self.creating = Some(Creation::new(&config::BUCKET));
        }
        if let Some(name) = dialog::ask(ui.ctx(), &mut self.removing) {
            remove(cx, &self.connection, name);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Keys,
    Config,
}

pub struct BucketView {
    connection: String,
    name: String,
    page: Page,
    keys: Keys,
    config: Edition,
    removing: Option<Pending<String>>,
}

impl BucketView {
    pub fn new(connection: String, name: String) -> Self {
        Self {
            page: Page::Keys,
            keys: Keys::new(&connection, &name),
            config: Edition::default(),
            removing: None,
            connection,
            name,
        }
    }
}

impl View for BucketView {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        cx.live.status(&self.connection);
        let place = path(&self.connection, &["kv", &self.name]);
        let query = cx.cache.get::<Value>(&place);
        if let Some(error) = &query.error {
            if is_gone(error) {
                return cx.close(Tab::new(TabKind::Bucket, &self.connection, &self.name));
            }
            if query.data.is_none() {
                if widgets::failure(ui, "Bucket illisible", error) {
                    cx.cache.refresh(&place);
                }
                return;
            }
        }
        let Some(bucket) = &query.data else { return widgets::loading(ui) };
        widgets::page(ui, |ui| {
            widgets::header(
                ui,
                |ui| {
                    widgets::title(ui, &self.name);
                    let values = format::count(number(bucket, "values"), "valeur", "valeurs");
                    widgets::muted(ui, format!("{values} · {}", format::bytes(number(bucket, "bytes"))));
                },
                |ui| {
                    if icon_button(ui, icon::TRASH, "Supprimer le bucket").clicked() {
                        self.removing = Some(confirm_removal(&self.name));
                    }
                },
            );
            let config = if self.config.is_dirty() { "Configuration •" } else { "Configuration" };
            widgets::tabs(ui, &mut self.page, &[(Page::Keys, "Clés"), (Page::Config, config)]);
            match self.page {
                Page::Keys => self.keys.ui(ui, cx, bucket),
                Page::Config => {
                    let editing = Editing {
                        connection: &self.connection,
                        spec: &config::BUCKET,
                        path: place.clone(),
                        name: &self.name,
                        refresh: vec![path(&self.connection, &["kv"])],
                    };
                    self.config.ui(ui, cx, editing, &bucket["config"]);
                }
            }
        });
        if let Some(name) = dialog::ask(ui.ctx(), &mut self.removing) {
            remove(cx, &self.connection, name);
        }
    }
}
