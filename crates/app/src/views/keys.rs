//! Les clés d'un bucket, leurs valeurs et leur historique.

use std::sync::Arc;

use eframe::egui::{Label, RichText, ScrollArea, Ui};
use serde_json::{Value, json};

use crate::{
    backend::{Reply, Request, Task},
    format,
    model::{KeyEntry, number},
    payload::{PayloadEditor, PayloadView, encode_base64},
    services::{Act, Cx, path},
    theme::Palette,
    widgets::{
        self, Look, button, button_if,
        dialog::{self, Confirm, Pending},
        icon, icon_button, input,
        split::split,
        table::{self, Column, SortKey, Table, TableState, faded},
    },
};

const COLUMNS: [Column; 5] = [
    Column::flex("key", "Clé", 140.0, 1.0),
    Column::fixed("state", "État", 92.0).drop(1),
    Column::fixed("revision", "Révision", 80.0).right().drop(3),
    Column::fixed("time", "Modifiée", 124.0).right().drop(2),
    Column::fixed("actions", "", 40.0).right().unsorted(),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Removal {
    /// Laisse l'historique et une marque de suppression.
    Delete,
    /// Efface aussi l'historique.
    Purge,
}

pub struct Keys {
    connection: String,
    bucket: String,
    search: String,
    table: TableState<String>,
    /// La révision affichée, ou la plus récente.
    revision: Option<u64>,
    view: PayloadView,
    writing: Option<Writing>,
    removing: Option<Pending<(String, Removal)>>,
    cleaning: Option<Pending<()>>,
}

/// La saisie d'une valeur, pour une nouvelle clé ou une clé existante.
struct Writing {
    key: String,
    is_new: bool,
    editor: PayloadEditor,
    ttl: String,
    task: Option<Task<Reply<Value>>>,
}

fn key_problem(key: &str) -> Option<&'static str> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || "-/_=.".contains(c);
    if key.is_empty() {
        Some("Indiquez le nom de la clé.")
    } else if !key.chars().all(allowed) {
        Some("Une clé s'écrit avec des lettres sans accent, des chiffres et - / _ = .")
    } else if key.starts_with('.') || key.ends_with('.') {
        Some("Une clé ne commence ni ne finit par un point.")
    } else {
        None
    }
}

/// La durée de vie en nanosecondes ; vide veut dire « sans limite ».
fn read_ttl(text: &str) -> Result<i64, &'static str> {
    if text.trim().is_empty() {
        return Ok(0);
    }
    let seconds = text.trim().parse::<i64>().ok().filter(|seconds| *seconds > 0);
    seconds
        .and_then(|seconds| seconds.checked_mul(1_000_000_000))
        .ok_or("La durée de vie est un nombre de secondes.")
}

impl Keys {
    pub fn new(connection: &str, bucket: &str) -> Self {
        Self {
            connection: connection.to_owned(),
            bucket: bucket.to_owned(),
            search: String::new(),
            table: TableState::default(),
            revision: None,
            view: PayloadView::default(),
            writing: None,
            removing: None,
            cleaning: None,
        }
    }

    fn root(&self) -> String {
        path(&self.connection, &["kv", &self.bucket, "key"])
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &Cx, bucket: &Value) {
        let root = self.root();
        let query = cx.cache.get::<Vec<KeyEntry>>(&root);
        let entries = match (&query.data, &query.error) {
            (Some(entries), _) => entries,
            (None, Some(error)) => {
                if widgets::failure(ui, "Clés illisibles", error) {
                    cx.cache.refresh(&root);
                }
                return;
            }
            (None, None) => return widgets::loading(ui),
        };
        let per_key_ttl = number(&bucket["config"], "limit_marker_ttl") > 0;
        let opened = self.table.opened.clone().filter(|key| entries.iter().any(|entry| entry.key == *key));
        let mut detail = Detail::Keep;
        let mut start = false;
        let Self { search, table: state, writing, removing, cleaning, .. } = self;
        let mut clicked = None;
        let list = |ui: &mut Ui| {
            let mut deleted = cx.prefs.borrow().show_deleted_keys;
            let marks = entries.iter().filter(|entry| entry.deleted).count();
            ui.horizontal_wrapped(|ui| {
                input::search(ui, search, "Rechercher une clé", 220.0);
                start = button(ui, Look::Primary, icon::PLUS, "Nouvelle clé").clicked();
                if icon_button(ui, icon::ARROW_CLOCKWISE, "Actualiser").clicked() {
                    cx.cache.refresh(&root);
                }
                if marks > 0 || deleted {
                    if input::switch(ui, &mut deleted, "Clés supprimées") {
                        cx.prefs.borrow_mut().show_deleted_keys = deleted;
                    }
                    if marks > 0 && icon_button(ui, icon::BROOM, "Nettoyer les clés supprimées").clicked() {
                        let text =
                            "Les marques de suppression et l'historique restant de ces clés seront effacés.";
                        let title = format!(
                            "Nettoyer {} ?",
                            format::count(marks as u64, "clé supprimée", "clés supprimées")
                        );
                        *cleaning =
                            Some(Pending { target: (), confirm: Confirm::new(title, text, "Nettoyer") });
                    }
                }
            });
            let words = search.trim();
            let accepted = |row: usize| {
                let entry = &entries[row];
                (deleted || !entry.deleted) && (words.is_empty() || format::matches(words, &entry.key))
            };
            if !(0..entries.len()).any(accepted) {
                let (title, hint) = if words.is_empty() {
                    ("Aucune clé", "Créez une première clé pour ranger une valeur dans ce bucket.")
                } else {
                    ("Aucun résultat", "Essayez un autre nom de clé.")
                };
                return widgets::empty(ui, icon::KEY, title, hint);
            }
            let table = Table {
                name: "clés",
                columns: &COLUMNS,
                len: entries.len(),
                key: &|row| entries[row].key.clone(),
                sort_key: Some(&|row, column| {
                    let entry = &entries[row];
                    match column {
                        "state" => SortKey::count(entry.deleted.into()),
                        "revision" => SortKey::count(entry.revision),
                        "time" => SortKey::text(&entry.time),
                        _ => SortKey::text(&entry.key),
                    }
                }),
                filter: Some(&accepted),
                stamp: (query.stamp, format!("{deleted} {words}")),
                checkable: false,
            };
            let output = table.show(ui, cx, state, |ui, row, column| {
                let entry = &entries[row];
                match column {
                    "key" if entry.deleted => faded(ui, &entry.key),
                    "key" => table::text(ui, &entry.key),
                    "state" if entry.deleted => {
                        widgets::badge(
                            ui,
                            if entry.purged { "purgée" } else { "supprimée" },
                            Palette::of(ui).danger,
                        );
                    }
                    "state" => {}
                    "revision" => faded(ui, entry.revision.to_string()),
                    "time" => faded(ui, format::ago(&entry.time)),
                    _ => {
                        if !entry.deleted
                            && icon_button(ui, icon::TRASH, &format!("Supprimer {}", entry.key)).clicked()
                        {
                            *removing = Some(confirm_removal(&entry.key, Removal::Delete));
                        }
                    }
                }
            });
            clicked = output.clicked.map(|row| entries[row].key.clone());
        };
        let (connection, bucket_name) = (&self.connection, &self.bucket);
        let (revision, view) = (&mut self.revision, &mut self.view);
        let open = writing.is_some() || opened.is_some();
        split(ui, "détail de la clé", open, list, |ui| {
            if let Some(writing) = writing {
                detail = writing.ui(ui, cx, connection, bucket_name, per_key_ttl);
            } else if let Some(key) = &opened {
                detail = show_key(ui, cx, connection, bucket_name, key, revision, view);
            }
        });
        if let Some(key) = clicked {
            detail = Detail::Open(key);
        }
        if start {
            detail = Detail::Write(None);
        }
        match detail {
            Detail::Keep => {}
            Detail::Close if self.writing.is_some() => self.writing = None,
            Detail::Close => self.table.opened = None,
            Detail::Open(key) => {
                self.writing = None;
                self.revision = None;
                self.table.opened = Some(key);
            }
            Detail::Write(entry) => {
                let format = cx.prefs.borrow().edit_format;
                let (key, editor) = match entry {
                    Some((key, bytes)) => (key, PayloadEditor::guess(cx, bytes)),
                    None => (String::new(), PayloadEditor::empty(format)),
                };
                self.writing =
                    Some(Writing { is_new: key.is_empty(), key, editor, ttl: String::new(), task: None });
            }
            Detail::Remove(key, removal) => self.removing = Some(confirm_removal(&key, removal)),
        }
        self.dialogs(ui, cx);
    }

    fn dialogs(&mut self, ui: &mut Ui, cx: &Cx) {
        let refresh = vec![path(&self.connection, &["kv"])];
        if let Some((key, removal)) = dialog::ask(ui.ctx(), &mut self.removing) {
            let target = path(&self.connection, &["kv", &self.bucket, "key", &key]);
            let (done, request) = match removal {
                Removal::Delete => (format!("Clé « {key} » supprimée"), Request::delete(target)),
                Removal::Purge => {
                    (format!("Clé « {key} » purgée"), Request::post_empty(format!("{target}/purge")))
                }
            };
            let failed = format!("Suppression de « {key} » impossible");
            let act = Act { connection: self.connection.clone(), done, failed, refresh: refresh.clone() };
            cx.request::<Value>(act, request);
            self.revision = None;
        }
        if dialog::ask(ui.ctx(), &mut self.cleaning).is_some() {
            let act = Act {
                connection: self.connection.clone(),
                done: format!("Clés supprimées de « {} » nettoyées", self.bucket),
                failed: "Nettoyage impossible".into(),
                refresh,
            };
            let target = path(&self.connection, &["kv", &self.bucket, "purge_deleted"]);
            cx.request::<Value>(act, Request::post_empty(target));
        }
    }
}

fn confirm_removal(key: &str, removal: Removal) -> Pending<(String, Removal)> {
    let confirm = match removal {
        Removal::Delete => Confirm::new(
            format!("Supprimer la clé « {key} » ?"),
            "Ses anciennes versions restent lisibles dans l'historique tant qu'elle n'est pas purgée.",
            "Supprimer",
        ),
        Removal::Purge => Confirm::new(
            format!("Purger la clé « {key} » ?"),
            "La valeur et tout l'historique de cette clé seront définitivement perdus.",
            "Purger",
        ),
    };
    Pending { target: (key.to_owned(), removal), confirm }
}

/// Ce que demande le panneau de détail.
enum Detail {
    Keep,
    Close,
    Open(String),
    /// Écrire une nouvelle clé, ou une nouvelle valeur pour celle-ci.
    Write(Option<(String, Arc<[u8]>)>),
    Remove(String, Removal),
}

fn show_key(
    ui: &mut Ui,
    cx: &Cx,
    connection: &str,
    bucket: &str,
    key: &str,
    revision: &mut Option<u64>,
    view: &mut PayloadView,
) -> Detail {
    let place = path(connection, &["kv", bucket, "key", key]);
    let query = cx.cache.get::<KeyEntry>(&place);
    let mut asked = Detail::Keep;
    let entry = query.data.as_deref();
    widgets::header(
        ui,
        |ui| drop(widgets::title(ui, key)),
        |ui| {
            if icon_button(ui, icon::X, "Fermer").clicked() {
                asked = Detail::Close;
            }
            let Some(entry) = entry else { return };
            if icon_button(ui, icon::BROOM, "Purger la clé et son historique").clicked() {
                asked = Detail::Remove(key.to_owned(), Removal::Purge);
            }
            if !entry.deleted && icon_button(ui, icon::TRASH, "Supprimer la clé").clicked() {
                asked = Detail::Remove(key.to_owned(), Removal::Delete);
            }
            if icon_button(ui, icon::PENCIL_SIMPLE, "Modifier la valeur").clicked() {
                asked = Detail::Write(Some((key.to_owned(), entry.bytes.clone())));
            }
        },
    );
    let Some(entry) = entry else {
        match &query.error {
            Some(error) => {
                if widgets::failure(ui, "Clé illisible", error) {
                    cx.cache.refresh(&place);
                }
            }
            None => widgets::loading(ui),
        }
        return asked;
    };
    let shown = revision.and_then(|wanted| entry.history.iter().find(|version| version.revision == wanted));
    let shown = shown.unwrap_or(entry);
    if entry.history.len() > 1 {
        let mut versions: Vec<&KeyEntry> = entry.history.iter().collect();
        versions.sort_by_key(|version| std::cmp::Reverse(version.revision));
        let choices: Vec<(u64, String)> = versions
            .iter()
            .map(|version| {
                let state = if version.deleted { " (supprimée)" } else { "" };
                (
                    version.revision,
                    format!("n° {} — {}{state}", version.revision, format::date(&version.time)),
                )
            })
            .collect();
        let mut current = shown.revision;
        input::field(ui, "Version", "", |ui| {
            if input::select(ui, "Version", &mut current, &choices, f32::INFINITY) {
                *revision = Some(current).filter(|current| *current != entry.revision);
            }
        });
    } else {
        widgets::fact(ui, "Révision", shown.revision.to_string());
    }
    widgets::fact(ui, "Modifiée", format::precise_date(&shown.time));
    if shown.deleted {
        let text =
            if shown.purged { "Cette clé a été purgée." } else { "Cette clé a été supprimée." };
        widgets::notice(ui, Palette::of(ui).warning, icon::TRASH, text);
        return asked;
    }
    ui.add_space(4.0);
    view.ui(ui, cx, &format!("$KV.{bucket}.{key}"), &shown.bytes);
    asked
}

impl Writing {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx, connection: &str, bucket: &str, per_key_ttl: bool) -> Detail {
        if let Some(reply) = self.task.as_ref().and_then(Task::take) {
            self.task = None;
            if reply.is_ok() {
                return Detail::Open(self.key.trim().to_owned());
            }
        }
        let mut close = false;
        widgets::header(
            ui,
            |ui| {
                let title = if self.is_new {
                    "Nouvelle clé".to_owned()
                } else {
                    format!("Modifier « {} »", self.key)
                };
                widgets::title(ui, title);
            },
            |ui| close = icon_button(ui, icon::X, "Fermer").clicked(),
        );
        ScrollArea::vertical().id_salt("écriture").auto_shrink(false).show(ui, |ui| {
            if self.is_new {
                input::field(ui, "Clé", "", |ui| {
                    input::add(ui, input::mono(input::text(&mut self.key, "parcelle.nord.temperature")))
                });
            }
            let key = self.key.trim().to_owned();
            input::field(ui, "Valeur", "", |ui| self.editor.ui(ui, cx, &format!("$KV.{bucket}.{key}"), 12));
            if per_key_ttl {
                input::field(
                    ui,
                    "Durée de vie, en secondes",
                    "Laissez vide pour garder la valeur sans limite.",
                    |ui| input::add(ui, input::text(&mut self.ttl, "3600").desired_width(140.0)),
                );
            }
            let (bytes, ttl) = (self.editor.bytes(), read_ttl(if per_key_ttl { &self.ttl } else { "" }));
            let problem = key_problem(&key)
                .map(str::to_owned)
                .or_else(|| ttl.err().map(str::to_owned))
                .or_else(|| bytes.as_ref().err().cloned());
            ui.horizontal(|ui| {
                let ready = problem.is_none() && self.task.is_none();
                if button_if(ui, ready, Look::Primary, icon::CHECK, "Enregistrer").clicked()
                    && let (Ok(bytes), Ok(ttl)) = (&bytes, ttl)
                {
                    let act = Act {
                        connection: connection.to_owned(),
                        done: format!("Clé « {key} » enregistrée"),
                        failed: format!("Écriture de « {key} » impossible"),
                        refresh: vec![path(connection, &["kv"])],
                    };
                    let body = json!({ "payload": encode_base64(bytes), "ttl": ttl });
                    let target = path(connection, &["kv", bucket, "key", &key]);
                    self.task = Some(cx.request(act, Request::post(target, &body)));
                }
                if self.task.is_some() {
                    ui.add(eframe::egui::Spinner::new().size(16.0));
                }
            });
            if let Some(problem) = problem.filter(|_| !key.is_empty()) {
                let color = Palette::of(ui).danger;
                ui.add(Label::new(RichText::new(problem).small().color(color)).wrap());
            }
        });
        if close { Detail::Close } else { Detail::Keep }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_follow_the_rules_of_nats() {
        assert!(key_problem("a/b_c=d.e-1").is_none());
        for key in ["", "é", "a b", ".a", "a.", "a*"] {
            assert!(key_problem(key).is_some(), "{key:?}");
        }
    }

    #[test]
    fn a_lifetime_is_a_number_of_seconds() {
        assert_eq!(read_ttl(" "), Ok(0));
        assert_eq!(read_ttl("2"), Ok(2_000_000_000));
        for text in ["0", "-1", "1h", "99999999999999"] {
            assert!(read_ttl(text).is_err(), "{text:?}");
        }
    }
}
