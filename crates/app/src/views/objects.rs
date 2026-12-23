//! Les object stores d'une connexion et leurs fichiers.

use std::collections::BTreeMap;

use eframe::egui::{Align2, FontId, ScrollArea, Ui};
use serde_json::{Value, json};

use super::{
    View,
    create::{Creating, Creation, Editing, Edition, Step},
    is_gone,
    kv::lifetime,
};
use crate::{
    backend::{self, PickedFile, Reply, Request, Target, Task},
    config, format,
    model::{Headers, headers_text, number, read_headers, text},
    services::{Act, Cx, Services, Tab, TabKind, path},
    theme::Palette,
    widgets::{
        self, Look, button, button_if,
        dialog::{self, Confirm, Pending},
        icon, icon_button, input,
        split::split,
        table::{self, Column, SortKey, Table, TableState, faded},
    },
};

const STORES: [Column; 5] = [
    Column::flex("name", "Nom", 140.0, 1.4),
    Column::flex("description", "Description", 120.0, 2.0).drop(2),
    Column::fixed("ttl", "Durée de vie", 104.0).right().drop(1),
    Column::fixed("size", "Taille", 90.0).right(),
    Column::fixed("actions", "", 40.0).right().unsorted(),
];

pub struct Stores {
    connection: String,
    search: String,
    table: TableState<String>,
    creating: Option<Creation>,
    removing: Option<Pending<String>>,
}

fn confirm_store_removal(name: &str) -> Pending<String> {
    let text = "Le store et tous ses fichiers seront définitivement perdus.";
    let confirm = Confirm::new(format!("Supprimer le store « {name} » ?"), text, "Supprimer").typing(name);
    Pending { target: name.to_owned(), confirm }
}

fn remove_store(cx: &Services, connection: &str, name: String) {
    let act = Act {
        connection: connection.to_owned(),
        done: format!("Store « {name} » supprimé"),
        failed: format!("Suppression de « {name} » impossible"),
        refresh: vec![path(connection, &[])],
    };
    cx.request::<Value>(act, Request::delete(path(connection, &["obj", &name])));
    cx.close(Tab::new(TabKind::Store, connection, name));
}

impl Stores {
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

impl View for Stores {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        cx.live.status(&self.connection);
        let root = path(&self.connection, &["obj"]);
        let query = cx.cache.get::<Vec<Value>>(&root);
        let Self { connection, search, table: state, creating, removing } = self;
        let mut start = false;
        split(
            ui,
            "nouveau store",
            creating.is_some(),
            |ui| {
                widgets::page(ui, |ui| {
                    widgets::header(
                        ui,
                        |ui| drop(widgets::title(ui, "Object store")),
                        |ui| {
                            start = button(ui, Look::Primary, icon::PLUS, "Nouveau store").clicked();
                            if icon_button(ui, icon::ARROW_CLOCKWISE, "Actualiser").clicked() {
                                cx.cache.refresh(&root);
                            }
                        },
                    );
                    let stores = match (&query.data, &query.error) {
                        (Some(stores), _) => stores,
                        (None, Some(error)) => {
                            if widgets::failure(ui, "Stores illisibles", error) {
                                cx.cache.refresh(&root);
                            }
                            return;
                        }
                        (None, None) => return widgets::loading(ui),
                    };
                    input::search(ui, search, "Rechercher un store", 260.0);
                    let words = search.trim();
                    let accepted = |row: usize| {
                        let store = &stores[row];
                        let words_in = |key: &str| format::matches(words, text(store, key));
                        words.is_empty() || words_in("bucket") || words_in("description")
                    };
                    if !(0..stores.len()).any(accepted) {
                        let (title, hint) = if words.is_empty() {
                            ("Aucun store", "Un object store garde des fichiers de toute taille.")
                        } else {
                            ("Aucun résultat", "Essayez un autre nom.")
                        };
                        return widgets::empty(ui, icon::PACKAGE, title, hint);
                    }
                    let table = Table {
                        name: "stores",
                        columns: &STORES,
                        len: stores.len(),
                        key: &|row| text(&stores[row], "bucket").to_owned(),
                        sort_key: Some(&|row, column| {
                            let store = &stores[row];
                            match column {
                                "ttl" | "size" => SortKey::count(number(store, column)),
                                "description" => SortKey::text(text(store, "description")),
                                _ => SortKey::text(text(store, "bucket")),
                            }
                        }),
                        filter: Some(&accepted),
                        stamp: (query.stamp, words.to_owned()),
                        checkable: false,
                    };
                    let output = table.show(ui, cx, state, |ui, row, column| {
                        let store = &stores[row];
                        let name = text(store, "bucket");
                        match column {
                            "name" => table::text(ui, name),
                            "description" => faded(ui, text(store, "description")),
                            "ttl" => faded(ui, lifetime(number(store, "ttl"))),
                            "size" => table::text(ui, format::bytes(number(store, "size"))),
                            _ => {
                                if icon_button(ui, icon::TRASH, &format!("Supprimer {name}")).clicked() {
                                    *removing = Some(confirm_store_removal(name));
                                }
                            }
                        }
                    });
                    if let Some(row) = output.clicked {
                        cx.open(Tab::new(TabKind::Store, connection.as_str(), text(&stores[row], "bucket")));
                    }
                });
            },
            |ui| {
                let Some(creation) = creating else { return };
                let what = Creating {
                    connection,
                    title: "Nouveau store",
                    path: root.clone(),
                    name_key: "bucket",
                    what: "Store",
                };
                match creation.ui(ui, cx, what) {
                    Step::Editing => {}
                    Step::Closed => *creating = None,
                    Step::Created(name) => {
                        *creating = None;
                        cx.open(Tab::new(TabKind::Store, connection.as_str(), name));
                    }
                }
            },
        );
        if start && self.creating.is_none() {
            self.creating = Some(Creation::new(&config::STORE));
        }
        if let Some(name) = dialog::ask(ui.ctx(), &mut self.removing) {
            remove_store(cx, &self.connection, name);
        }
    }
}

const FILES: [Column; 4] = [
    Column::flex("name", "Nom", 160.0, 2.0),
    Column::fixed("size", "Taille", 90.0).right(),
    Column::fixed("time", "Modifié", 124.0).right().drop(1),
    Column::fixed("actions", "", 68.0).right().unsorted(),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Files,
    Config,
}

pub struct StoreView {
    connection: String,
    name: String,
    page: Page,
    config: Edition,
    search: String,
    table: TableState<String>,
    sheet: Option<Sheet>,
    removing_store: Option<Pending<String>>,
    removing: Option<Pending<String>>,
    replacing: Option<Pending<Vec<PickedFile>>>,
    picking: Option<Task<Vec<PickedFile>>>,
    uploads: Vec<Task<Reply<()>>>,
    targets: Vec<(String, Task<Option<Target>>)>,
}

/// La fiche d'un fichier en cours de modification.
struct Sheet {
    file: String,
    name: String,
    description: String,
    metadata: String,
    headers: String,
    task: Option<Task<Reply<Value>>>,
}

impl StoreView {
    pub fn new(connection: String, name: String) -> Self {
        Self {
            connection,
            name,
            page: Page::Files,
            config: Edition::default(),
            search: String::new(),
            table: TableState::default(),
            sheet: None,
            removing_store: None,
            removing: None,
            replacing: None,
            picking: None,
            uploads: Vec::new(),
            targets: Vec::new(),
        }
    }

    fn files_path(&self) -> String {
        path(&self.connection, &["obj", &self.name, "object"])
    }

    fn file_path(&self, file: &str) -> String {
        path(&self.connection, &["obj", &self.name, "object", file])
    }

    fn upload(&mut self, cx: &Cx, files: Vec<PickedFile>) {
        for file in files {
            let act = Act {
                connection: self.connection.clone(),
                done: format!("Fichier « {} » envoyé", file.name),
                failed: format!("Envoi de « {} » impossible", file.name),
                refresh: vec![path(&self.connection, &["obj"])],
            };
            let (connection, store, name) = (self.connection.clone(), self.name.clone(), file.name.clone());
            self.uploads.push(cx.act(act, cx.backend.clone().upload(connection, store, name, file)));
        }
    }

    /// Envoie des fichiers, après accord s'ils en remplacent d'autres.
    fn offer(&mut self, cx: &Cx, files: Vec<PickedFile>, known: &[Value]) {
        let doubles: Vec<&str> = files
            .iter()
            .map(|file| file.name.as_str())
            .filter(|name| known.iter().any(|file| text(file, "name") == *name))
            .collect();
        if doubles.is_empty() {
            return self.upload(cx, files);
        }
        let title = match doubles.as_slice() {
            [name] => format!("Remplacer « {name} » ?"),
            names => format!("Remplacer {} fichiers ?", names.len()),
        };
        let text = format!("Déjà dans le store : {}. Leur contenu actuel sera perdu.", doubles.join(", "));
        self.replacing = Some(Pending { target: files, confirm: Confirm::new(title, text, "Remplacer") });
    }

    fn download(&mut self, cx: &Cx, name: String) {
        self.targets.push((name.clone(), cx.quietly(backend::pick_target(name))));
    }

    fn background(&mut self, cx: &Cx, known: &[Value]) {
        if let Some(files) = self.picking.as_ref().and_then(Task::take) {
            self.picking = None;
            if !files.is_empty() {
                self.offer(cx, files, known);
            }
        }
        self.uploads.retain(|upload| upload.take().is_none());
        let mut chosen = Vec::new();
        self.targets.retain(|(name, task)| match task.take() {
            Some(target) => {
                chosen.extend(target.map(|target| (name.clone(), target)));
                false
            }
            None => true,
        });
        for (name, target) in chosen {
            let act = Act {
                connection: self.connection.clone(),
                done: format!("Fichier « {name} » enregistré"),
                failed: format!("Téléchargement de « {name} » impossible"),
                refresh: Vec::new(),
            };
            let (connection, store) = (self.connection.clone(), self.name.clone());
            cx.act(act, cx.backend.clone().download(connection, store, name, target));
        }
    }

    fn drops(&mut self, ui: &mut Ui, cx: &Cx) {
        let area = ui.max_rect();
        let hovering = ui.input(|input| !input.raw.hovered_files.is_empty());
        // pendant un dépôt, le pointeur n'est pas toujours connu : sans lui, on accepte
        let here =
            |ui: &Ui| ui.input(|input| input.pointer.latest_pos()).is_none_or(|place| area.contains(place));
        if hovering && here(ui) {
            let palette = Palette::of(ui);
            let painter = ui.ctx().layer_painter(eframe::egui::LayerId::new(
                eframe::egui::Order::Foreground,
                ui.scope_id().with("dépôt"),
            ));
            painter.rect_filled(area, 8.0, palette.accent.gamma_multiply(0.28));
            let text = format!("Déposez pour envoyer dans « {} »", self.name);
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(18.0),
                palette.text,
            );
        }
        let dropped = ui.input(|input| input.raw.dropped_files.clone());
        if dropped.is_empty() || !here(ui) {
            return;
        }
        if self.picking.is_none() {
            self.picking = Some(cx.quietly(backend::read_dropped(dropped)));
        }
    }
}

impl View for StoreView {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        cx.live.status(&self.connection);
        let place = path(&self.connection, &["obj", &self.name]);
        let query = cx.cache.get::<Value>(&place);
        if let Some(error) = &query.error {
            if is_gone(error) {
                return cx.close(Tab::new(TabKind::Store, &self.connection, &self.name));
            }
            if query.data.is_none() {
                if widgets::failure(ui, "Store illisible", error) {
                    cx.cache.refresh(&place);
                }
                return;
            }
        }
        let Some(store) = &query.data else { return widgets::loading(ui) };
        let sealed = store["sealed"] == true;
        widgets::page(ui, |ui| {
            widgets::header(
                ui,
                |ui| {
                    widgets::title(ui, &self.name);
                    widgets::muted(ui, format::bytes(number(store, "size")));
                    if sealed {
                        widgets::badge(ui, "scellé", Palette::of(ui).warning);
                    }
                },
                |ui| {
                    if icon_button(ui, icon::TRASH, "Supprimer le store").clicked() {
                        self.removing_store = Some(confirm_store_removal(&self.name));
                    }
                },
            );
            let config = if self.config.is_dirty() { "Configuration •" } else { "Configuration" };
            widgets::tabs(ui, &mut self.page, &[(Page::Files, "Fichiers"), (Page::Config, config)]);
            match self.page {
                Page::Files => self.files(ui, cx, sealed),
                Page::Config => {
                    let editing = Editing {
                        connection: &self.connection,
                        spec: &config::STORE,
                        path: place.clone(),
                        name: &self.name,
                        refresh: vec![path(&self.connection, &["obj"])],
                    };
                    self.config.ui(ui, cx, editing, &store["config"]);
                }
            }
        });
        if let Some(name) = dialog::ask(ui.ctx(), &mut self.removing_store) {
            remove_store(cx, &self.connection, name);
        }
        if let Some(files) = dialog::ask(ui.ctx(), &mut self.replacing) {
            self.upload(cx, files);
        }
        if let Some(file) = dialog::ask(ui.ctx(), &mut self.removing) {
            let act = Act {
                connection: self.connection.clone(),
                done: format!("Fichier « {file} » supprimé"),
                failed: format!("Suppression de « {file} » impossible"),
                refresh: vec![path(&self.connection, &["obj"])],
            };
            cx.request::<Value>(act, Request::delete(self.file_path(&file)));
        }
    }
}

impl StoreView {
    fn files(&mut self, ui: &mut Ui, cx: &Cx, sealed: bool) {
        let root = self.files_path();
        let query = cx.cache.get::<Vec<Value>>(&root);
        let files = match (&query.data, &query.error) {
            (Some(files), _) => files.clone(),
            (None, Some(error)) => {
                if widgets::failure(ui, "Fichiers illisibles", error) {
                    cx.cache.refresh(&root);
                }
                return;
            }
            (None, None) => return widgets::loading(ui),
        };
        self.background(cx, &files);
        if !sealed {
            self.drops(ui, cx);
        }
        let opened = self.table.opened.clone();
        let current = opened.as_ref().and_then(|name| files.iter().find(|file| text(file, "name") == name));
        let (mut pick, mut download, mut close) = (false, None, false);
        let Self { search, table: state, removing, sheet, uploads, .. } = self;
        let list = |ui: &mut Ui| {
            ui.horizontal_wrapped(|ui| {
                input::search(ui, search, "Rechercher un fichier", 230.0);
                pick = button_if(ui, !sealed, Look::Primary, icon::UPLOAD_SIMPLE, "Envoyer des fichiers")
                    .on_disabled_hover_text("Ce store est scellé")
                    .clicked();
                if icon_button(ui, icon::ARROW_CLOCKWISE, "Actualiser").clicked() {
                    cx.cache.refresh(&root);
                }
                if !uploads.is_empty() {
                    ui.add(eframe::egui::Spinner::new().size(16.0));
                    let count = format::count(uploads.len() as u64, "envoi en cours", "envois en cours");
                    widgets::muted(ui, count);
                }
            });
            let words = search.trim();
            let accepted = |row: usize| words.is_empty() || format::matches(words, text(&files[row], "name"));
            if !(0..files.len()).any(accepted) {
                let (title, hint) = if words.is_empty() {
                    ("Aucun fichier", "Déposez des fichiers ici pour les envoyer dans le store.")
                } else {
                    ("Aucun résultat", "Essayez un autre nom.")
                };
                return widgets::empty(ui, icon::FILE, title, hint);
            }
            let table = Table {
                name: "fichiers",
                columns: &FILES,
                len: files.len(),
                key: &|row| text(&files[row], "name").to_owned(),
                sort_key: Some(&|row, column| {
                    let file = &files[row];
                    match column {
                        "size" => SortKey::count(number(file, "size")),
                        "time" => SortKey::text(text(file, "mtime")),
                        _ => SortKey::text(text(file, "name")),
                    }
                }),
                filter: Some(&accepted),
                stamp: (query.stamp, words.to_owned()),
                checkable: false,
            };
            let output = table.show(ui, cx, state, |ui, row, column| {
                let file = &files[row];
                let name = text(file, "name");
                match column {
                    "name" => table::text(ui, name),
                    "size" => faded(ui, format::bytes(number(file, "size"))),
                    "time" => faded(ui, format::ago(text(file, "mtime"))),
                    _ => {
                        if !sealed && icon_button(ui, icon::TRASH, &format!("Supprimer {name}")).clicked() {
                            *removing = Some(confirm_removal(name));
                        }
                        if icon_button(ui, icon::DOWNLOAD_SIMPLE, &format!("Télécharger {name}")).clicked()
                        {
                            download = Some(name.to_owned());
                        }
                    }
                }
            });
            if let Some(row) = output.clicked {
                state.opened = Some(text(&files[row], "name").to_owned());
                *sheet = None;
            }
        };
        let (mut edit, mut save, mut remove, mut fetch) = (false, false, false, false);
        let mut leave = false;
        let mut form = None;
        // la fiche en cours de saisie vit hors de `self` pendant que la liste se dessine
        split(ui, "détail du fichier", current.is_some(), list, |ui| {
            let Some(file) = current else { return };
            let name = text(file, "name");
            widgets::header(
                ui,
                |ui| drop(widgets::title(ui, name)),
                |ui| {
                    close = icon_button(ui, icon::X, "Fermer").clicked();
                    if !sealed {
                        remove = icon_button(ui, icon::TRASH, "Supprimer le fichier").clicked();
                        edit = icon_button(ui, icon::PENCIL_SIMPLE, "Modifier la fiche").clicked();
                    }
                    fetch = icon_button(ui, icon::DOWNLOAD_SIMPLE, "Télécharger").clicked();
                },
            );
            form = Some(ui.available_rect_before_wrap());
        });
        let Some(file) = current else {
            return self.after(cx, pick, download);
        };
        let name = text(file, "name").to_owned();
        if let Some(area) = form {
            let mut ui = ui.new_child(eframe::egui::UiBuilder::new().max_rect(area).id_salt("fiche"));
            match &mut self.sheet {
                Some(sheet) if sheet.file == name => (save, leave) = sheet.ui(&mut ui),
                _ => describe(&mut ui, file),
            }
        }
        if close {
            self.table.opened = None;
        }
        if remove {
            self.removing = Some(confirm_removal(&name));
        }
        if fetch {
            download = Some(name.clone());
        }
        if edit {
            self.sheet = Some(Sheet::new(file));
        }
        if leave {
            self.sheet = None;
        }
        if save {
            self.save_sheet(cx);
        }
        if let Some(renamed) = self.sheet.as_mut().and_then(Sheet::finished) {
            self.sheet = None;
            self.table.opened = Some(renamed);
        }
        self.after(cx, pick, download);
    }

    fn after(&mut self, cx: &Cx, pick: bool, download: Option<String>) {
        if pick && self.picking.is_none() {
            self.picking = Some(cx.quietly(backend::pick_files()));
        }
        if let Some(name) = download {
            self.download(cx, name);
        }
    }

    fn save_sheet(&mut self, cx: &Cx) {
        let target = self.sheet.as_ref().map(|sheet| self.file_path(&sheet.file));
        let (Some(sheet), Some(target)) = (&mut self.sheet, target) else { return };
        let Ok(body) = sheet.body() else { return };
        let act = Act {
            connection: self.connection.clone(),
            done: format!("Fiche de « {} » modifiée", sheet.file),
            failed: format!("Modification de « {} » impossible", sheet.file),
            refresh: vec![path(&self.connection, &["obj"])],
        };
        sheet.task = Some(cx.request(act, Request::post(target, &body)));
    }
}

fn confirm_removal(name: &str) -> Pending<String> {
    let confirm = Confirm::new(
        format!("Supprimer « {name} » ?"),
        "Le contenu du fichier sera définitivement perdu.",
        "Supprimer",
    );
    Pending { target: name.to_owned(), confirm }
}

fn describe(ui: &mut Ui, file: &Value) {
    ScrollArea::vertical().id_salt("fiche").auto_shrink(false).show(ui, |ui| {
        let description = text(file, "description");
        if !description.is_empty() {
            widgets::fact(ui, "Description", description);
        }
        let size = number(file, "size");
        widgets::fact(ui, "Taille", format!("{} ({} octets)", format::bytes(size), format::integer(size)));
        widgets::fact(ui, "Modifié", format::precise_date(text(file, "mtime")));
        widgets::fact(ui, "Blocs", format::integer(number(file, "chunks")));
        widgets::fact(ui, "Empreinte", text(file, "digest"));
        for (name, content) in
            [("Métadonnées", metadata_text(file)), ("En-têtes", headers_text(&headers_of(file)))]
        {
            if !content.is_empty() {
                widgets::fact(ui, name, content);
            }
        }
    });
}

fn headers_of(file: &Value) -> Headers {
    serde_json::from_value(file["headers"].clone()).unwrap_or_default()
}

fn metadata_text(file: &Value) -> String {
    let pairs = file["metadata"].as_object().into_iter().flatten();
    pairs
        .map(|(name, value)| format!("{name}: {}", value.as_str().unwrap_or_default()))
        .collect::<Vec<_>>()
        .join("\n")
}

impl Sheet {
    fn new(file: &Value) -> Self {
        Self {
            file: text(file, "name").to_owned(),
            name: text(file, "name").to_owned(),
            description: text(file, "description").to_owned(),
            metadata: metadata_text(file),
            headers: headers_text(&headers_of(file)),
            task: None,
        }
    }

    fn body(&self) -> Result<Value, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Le fichier doit avoir un nom.".into());
        }
        let metadata: BTreeMap<String, String> = read_headers(&self.metadata)
            .map_err(|error| format!("Métadonnées, {error}"))?
            .into_iter()
            .map(|(name, values)| (name, values.join(", ")))
            .collect();
        let headers = read_headers(&self.headers).map_err(|error| format!("En-têtes, {error}"))?;
        let mut body = json!({ "name": name, "description": self.description.trim() });
        if !metadata.is_empty() {
            body["metadata"] = json!(metadata);
        }
        if !headers.is_empty() {
            body["headers"] = json!(headers);
        }
        Ok(body)
    }

    /// Le nouveau nom du fichier, une fois la fiche enregistrée.
    fn finished(&mut self) -> Option<String> {
        let reply = self.task.as_ref()?.take()?;
        self.task = None;
        reply.ok().map(|_| self.name.trim().to_owned())
    }

    /// Enregistrer, abandonner.
    fn ui(&mut self, ui: &mut Ui) -> (bool, bool) {
        let mut answer = (false, false);
        ScrollArea::vertical().id_salt("saisie de la fiche").auto_shrink(false).show(ui, |ui| {
            input::field(ui, "Nom", "", |ui| input::add(ui, input::text(&mut self.name, "")));
            input::field(ui, "Description", "", |ui| input::add(ui, input::text(&mut self.description, "")));
            input::field(ui, "Métadonnées", "Une par ligne : « nom: valeur ».", |ui| {
                input::add(ui, input::mono(input::area(&mut self.metadata, "culture: banane", 3)))
            });
            input::field(ui, "En-têtes", "Un par ligne : « Nom: valeur ».", |ui| {
                input::add(ui, input::mono(input::area(&mut self.headers, "Content-Type: image/png", 3)))
            });
            let problem = self.body().err();
            if let Some(problem) = &problem {
                widgets::notice(ui, Palette::of(ui).danger, icon::WARNING_CIRCLE, problem);
            }
            ui.horizontal(|ui| {
                let ready = problem.is_none() && self.task.is_none();
                answer.0 = button_if(ui, ready, Look::Primary, icon::CHECK, "Enregistrer").clicked();
                answer.1 = button(ui, Look::Quiet, "", "Annuler").clicked();
            });
        });
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untouched_sheet_keeps_everything() {
        let file = json!({
            "name": "plan.pdf", "description": "d", "size": 3,
            "metadata": { "culture": "banane" }, "headers": { "A": ["1", "2"] },
        });
        let body = Sheet::new(&file).body().unwrap();
        assert_eq!(body["metadata"], file["metadata"]);
        assert_eq!(body["headers"], file["headers"]);
        assert_eq!(body["name"], "plan.pdf");
    }

    #[test]
    fn a_sheet_without_name_is_refused() {
        let mut sheet = Sheet::new(&json!({ "name": "a" }));
        sheet.name = " ".into();
        assert!(sheet.body().is_err());
    }
}
