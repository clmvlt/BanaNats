//! L'accueil : toutes les connexions enregistrées.

use eframe::egui::{Image, Ui, vec2};
use serde::Deserialize;

use super::{View, connection::ConnectionForm};
use crate::{
    backend::{Reply, Request, Task},
    model::Connection,
    services::{Act, Cx, Services, Tab, TabKind, path},
    theme::Palette,
    widgets::{
        self, Look, button, button_if,
        dialog::{self, Confirm, Pending},
        icon, icon_button, input,
        split::split,
        table::{Column, SortKey, Table, TableState, faded, text},
    },
};

const COLUMNS: [Column; 3] = [
    Column::flex("name", "Nom", 140.0, 2.0),
    Column::flex("hosts", "Serveurs", 160.0, 3.0).drop(1),
    Column::fixed("actions", "", 76.0).right().unsorted(),
];

#[derive(Default)]
pub struct Connections {
    table: TableState<String>,
    creating: Option<Creation>,
    importing: Option<Import>,
    removing: Option<Pending<Connection>>,
}

struct Creation {
    form: ConnectionForm,
    task: Option<Task<Reply<Connection>>>,
}

#[derive(Default)]
struct Import {
    path: String,
    task: Option<Task<Reply<Report>>>,
    report: Option<Report>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Report {
    connections: Vec<Connection>,
    imports: Vec<Context>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Context {
    name: String,
    path: String,
    error: String,
}

pub fn remove_request(cx: &Services, connection: &Connection) {
    let act = Act {
        done: format!("Connexion « {} » supprimée", connection.name),
        failed: format!("Suppression de « {} » impossible", connection.name),
        refresh: vec!["/api/connection".into()],
        ..Act::default()
    };
    cx.request::<serde_json::Value>(act, Request::delete(path(&connection.id, &[])));
}

pub fn confirm_removal(connection: &Connection) -> Pending<Connection> {
    let text =
        "Seuls ses réglages sont oubliés par BanaNats. Le serveur NATS et ses données ne changent pas.";
    let title = format!("Supprimer la connexion « {} » ?", connection.name);
    Pending { target: connection.clone(), confirm: Confirm::new(title, text, "Supprimer") }
}

impl View for Connections {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        let query = cx.cache.get::<Vec<Connection>>("/api/connection");
        let open = self.creating.is_some();
        let Self { table, creating, importing, removing } = self;
        let mut start = false;
        split(
            ui,
            "nouvelle connexion",
            open,
            |ui| {
                widgets::page(ui, |ui| {
                    let connections = match (&query.data, &query.error) {
                        (Some(connections), _) => connections,
                        (None, Some(error)) => {
                            if widgets::failure(ui, "Connexions illisibles", error) {
                                cx.cache.refresh("/api/connection");
                            }
                            return;
                        }
                        (None, None) => return widgets::loading(ui),
                    };
                    if connections.is_empty() {
                        return welcome(ui, cx, &mut start, importing);
                    }
                    widgets::header(
                        ui,
                        |ui| drop(widgets::title(ui, "Connexions")),
                        |ui| {
                            start |= button(ui, Look::Primary, icon::PLUS, "Nouvelle connexion").clicked();
                            if button(ui, Look::Normal, icon::DOWNLOAD_SIMPLE, "Importer").clicked() {
                                *importing = Some(Import::default());
                            }
                        },
                    );
                    list(ui, cx, table, connections, query.stamp, removing);
                });
            },
            |ui| {
                if let Some(creation) = creating
                    && creation.ui(ui, cx)
                {
                    *creating = None;
                }
            },
        );
        if start && self.creating.is_none() {
            self.creating = Some(Creation { form: ConnectionForm::new(Connection::default()), task: None });
        }
        if let Some(connection) = dialog::ask(ui.ctx(), &mut self.removing) {
            remove_request(cx, &connection);
        }
        if self.importing.as_mut().is_some_and(|import| import.ui(ui, cx)) {
            self.importing = None;
        }
    }
}

fn welcome(ui: &mut Ui, cx: &Cx, start: &mut bool, importing: &mut Option<Import>) {
    let room = ui.available_height();
    ui.vertical_centered(|ui| {
        ui.add_space((room * 0.2).clamp(20.0, 160.0));
        ui.add(Image::new(&cx.logo).fit_to_exact_size(vec2(88.0, 88.0)));
        ui.add_space(8.0);
        widgets::title(ui, "Bienvenue dans BanaNats");
        widgets::muted(ui, "Ajoutez un serveur NATS pour parcourir ses streams, ses clés et ses fichiers.");
        ui.add_space(12.0);
        *start |= button(ui, Look::Primary, icon::PLUS, "Nouvelle connexion").clicked();
        if button(ui, Look::Quiet, icon::DOWNLOAD_SIMPLE, "Importer les contextes de la commande nats")
            .clicked()
        {
            *importing = Some(Import::default());
        }
    });
}

fn list(
    ui: &mut Ui,
    cx: &Cx,
    state: &mut TableState<String>,
    connections: &[Connection],
    stamp: u64,
    removing: &mut Option<Pending<Connection>>,
) {
    let table = Table {
        name: "connexions",
        columns: &COLUMNS,
        len: connections.len(),
        key: &|row| connections[row].id.clone(),
        sort_key: Some(&|row, column| match column {
            "hosts" => SortKey::text(&connections[row].hosts.join(" ")),
            _ => SortKey::text(&connections[row].name),
        }),
        filter: None,
        stamp: (stamp, String::new()),
        checkable: false,
    };
    let output = table.show(ui, cx, state, |ui, row, column| {
        let connection = &connections[row];
        match column {
            "name" => text(ui, &connection.name),
            "hosts" => faded(ui, connection.hosts.join(", ")),
            _ => {
                if icon_button(ui, icon::TRASH, &format!("Supprimer {}", connection.name)).clicked() {
                    *removing = Some(confirm_removal(connection));
                }
                if icon_button(ui, icon::GEAR_SIX, &format!("Réglages de {}", connection.name)).clicked() {
                    cx.open(Tab::new(TabKind::Connection, &connection.id, ""));
                }
            }
        }
    });
    if let Some(row) = output.clicked {
        let id = &connections[row].id;
        cx.prefs.borrow_mut().expanded.insert(id.clone());
        cx.open(Tab::new(TabKind::Streams, id, ""));
    }
}

impl Creation {
    /// Vrai quand le panneau doit se fermer.
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) -> bool {
        let mut close = false;
        widgets::header(
            ui,
            |ui| drop(widgets::title(ui, "Nouvelle connexion")),
            |ui| close = icon_button(ui, icon::X, "Fermer").clicked(),
        );
        if let Some(reply) = self.task.as_ref().and_then(Task::take) {
            self.task = None;
            if let Ok(connection) = reply {
                cx.prefs.borrow_mut().expanded.insert(connection.id.clone());
                cx.open(Tab::new(TabKind::Streams, connection.id, ""));
                return true;
            }
        }
        if self.form.ui(ui, "Ajouter", self.task.is_some()) {
            let connection = self.form.result();
            let act = Act {
                done: format!("Connexion « {} » ajoutée", connection.name),
                failed: "Ajout de la connexion impossible".into(),
                refresh: vec!["/api/connection".into()],
                ..Act::default()
            };
            self.task = Some(cx.request(act, Request::post("/api/connection", &connection)));
        }
        close
    }
}

impl Import {
    /// Vrai quand la fenêtre doit se fermer.
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) -> bool {
        if let Some(reply) = self.task.as_ref().and_then(Task::take) {
            self.task = None;
            match reply {
                Ok(report) if report.imports.iter().all(|context| context.error.is_empty()) => return true,
                Ok(report) => self.report = Some(report),
                Err(_) => {}
            }
        }
        let mut done = false;
        let closed = dialog::window(ui.ctx(), "import", "Importer des contextes NATS", 500.0, |ui| {
            if let Some(report) = &self.report {
                let added = crate::format::count(report.connections.len() as u64, "connexion", "connexions");
                ui.label(format!("{added} en place. Ces contextes n'ont pas pu être lus :"));
                for context in report.imports.iter().filter(|context| !context.error.is_empty()) {
                    let name = if context.name.is_empty() { &context.path } else { &context.name };
                    let text = format!("{name} — {}", context.error);
                    widgets::notice(ui, Palette::of(ui).warning, icon::WARNING, &text);
                }
                ui.add_space(8.0);
                done = button(ui, Look::Primary, "", "Terminer").clicked();
                return;
            }
            let help = "Le plus souvent ~/.config/nats/context, ou le chemin d'un seul fichier .json.";
            input::field(ui, "Dossier des contextes", help, |ui| {
                input::add(ui, input::text(&mut self.path, "/home/moi/.config/nats/context"));
            });
            let ready = !self.path.trim().is_empty() && self.task.is_none();
            if button_if(ui, ready, Look::Primary, icon::DOWNLOAD_SIMPLE, "Importer").clicked() {
                let act = Act {
                    done: "Contextes importés".into(),
                    failed: "Import impossible".into(),
                    refresh: vec!["/api/connection".into()],
                    ..Act::default()
                };
                let body = serde_json::json!({ "path": self.path.trim() });
                self.task = Some(cx.request(act, Request::post("/api/connection/import/nats-cli", &body)));
            }
        });
        closed || done
    }
}
