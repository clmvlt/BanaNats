//! Les consommateurs d'un stream.

use chrono::{Local, SecondsFormat, TimeDelta, Utc};
use eframe::egui::{Align, Label, Layout, Ui};
use serde_json::{Value, json};

use super::create::{Creating, Creation, Editing, Edition, Step};
use crate::{
    backend::Request,
    config::{self, DATE_FORMAT, read_date},
    format,
    model::{list, number, text},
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

const COLUMNS: [Column; 8] = [
    Column::flex("name", "Nom", 120.0, 1.6),
    Column::fixed("state", "État", 84.0).drop(3),
    Column::fixed("mode", "Mode", 58.0).drop(5),
    Column::flex("filter", "Sujets filtrés", 110.0, 1.4).drop(4),
    Column::fixed("pending", "À livrer", 88.0).right(),
    Column::fixed("ack", "À confirmer", 94.0).right().drop(2),
    Column::fixed("redelivered", "Relivrés", 78.0).right().drop(1),
    Column::fixed("actions", "", 68.0).right().unsorted(),
];

pub struct Consumers {
    connection: String,
    stream: String,
    table: TableState<String>,
    search: String,
    creating: Option<Creation>,
    edition: Edition,
    removing: Option<Pending<String>>,
    pausing: Option<Pause>,
}

struct Pause {
    consumer: String,
    until: String,
}

fn filters(info: &Value) -> String {
    let config = &info["config"];
    match text(config, "filter_subject") {
        "" => list(&config["filter_subjects"]).join(", "),
        subject => subject.to_owned(),
    }
}

fn is_paused(info: &Value) -> bool {
    info["paused"] == true
}

impl Consumers {
    pub fn new(connection: &str, stream: &str) -> Self {
        Self {
            connection: connection.to_owned(),
            stream: stream.to_owned(),
            table: TableState::default(),
            search: String::new(),
            creating: None,
            edition: Edition::default(),
            removing: None,
            pausing: None,
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        let root = path(&self.connection, &["stream", &self.stream, "consumer"]);
        let query = cx.cache.get::<Vec<Value>>(&root);
        let consumers = match (&query.data, &query.error) {
            (Some(consumers), _) => consumers,
            (None, Some(error)) => {
                if widgets::failure(ui, "Consommateurs illisibles", error) {
                    cx.cache.refresh(&root);
                }
                return;
            }
            (None, None) => return widgets::loading(ui),
        };
        let opened = self.table.opened.clone();
        let current =
            opened.as_ref().and_then(|name| consumers.iter().find(|info| text(info, "name") == name));
        let Self { table: state, search, creating, edition, removing, pausing, .. } = self;
        let before = state.opened.clone();
        let mut start = false;
        let mut resume = None;
        let (mut close, mut clicked, mut created) = (false, None, None);
        split(
            ui,
            "détail du consommateur",
            creating.is_some() || current.is_some(),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    input::search(ui, search, "Rechercher", 170.0);
                    start = button(ui, Look::Primary, icon::PLUS, "Nouveau consommateur").clicked();
                    if icon_button(ui, icon::ARROW_CLOCKWISE, "Actualiser").clicked() {
                        cx.cache.refresh(&root);
                    }
                });
                let words = search.trim();
                let accepted = |row: usize| {
                    let info = &consumers[row];
                    words.is_empty()
                        || format::matches(words, &format!("{} {}", text(info, "name"), filters(info)))
                };
                if !(0..consumers.len()).any(accepted) {
                    let (title, hint) = if words.is_empty() {
                        (
                            "Aucun consommateur",
                            "Un consommateur retient où en est une application dans le stream.",
                        )
                    } else {
                        ("Aucun résultat", "Essayez un autre nom.")
                    };
                    return widgets::empty(ui, icon::USERS, title, hint);
                }
                let table = Table {
                    name: "consommateurs",
                    columns: &COLUMNS,
                    len: consumers.len(),
                    key: &|row| text(&consumers[row], "name").to_owned(),
                    sort_key: Some(&|row, column| {
                        let info = &consumers[row];
                        match column {
                            "state" => SortKey::count(is_paused(info).into()),
                            "mode" => SortKey::text(text(&info["config"], "deliver_subject")),
                            "filter" => SortKey::text(&filters(info)),
                            "pending" => SortKey::count(number(info, "num_pending")),
                            "ack" => SortKey::count(number(info, "num_ack_pending")),
                            "redelivered" => SortKey::count(number(info, "num_redelivered")),
                            _ => SortKey::text(text(info, "name")),
                        }
                    }),
                    filter: Some(&accepted),
                    stamp: (query.stamp, words.to_owned()),
                    checkable: false,
                };
                let output = table.show(ui, cx, state, |ui, row, column| {
                    let info = &consumers[row];
                    let name = text(info, "name");
                    match column {
                        "name" => table::text(ui, name),
                        "state" => state_badge(ui, info),
                        "mode" => faded(
                            ui,
                            if text(&info["config"], "deliver_subject").is_empty() { "pull" } else { "push" },
                        ),
                        "filter" => faded(ui, filters(info)),
                        "pending" => table::text(ui, format::integer(number(info, "num_pending"))),
                        "ack" => faded(ui, format::integer(number(info, "num_ack_pending"))),
                        "redelivered" => faded(ui, format::integer(number(info, "num_redelivered"))),
                        _ => {
                            if icon_button(ui, icon::TRASH, &format!("Supprimer {name}")).clicked() {
                                *removing = Some(confirm_removal(name));
                            }
                            if is_paused(info) {
                                if icon_button(ui, icon::PLAY, &format!("Reprendre {name}")).clicked() {
                                    resume = Some(name.to_owned());
                                }
                            } else if icon_button(ui, icon::PAUSE, &format!("Mettre {name} en pause"))
                                .clicked()
                            {
                                *pausing = Some(Pause::new(name));
                            }
                        }
                    }
                });
                if let Some(row) = output.clicked {
                    clicked = Some(text(&consumers[row], "name").to_owned());
                }
            },
            |ui| {
                if let Some(creation) = creating {
                    let what = Creating {
                        connection: &self.connection,
                        title: "Nouveau consommateur",
                        path: root.clone(),
                        name_key: "durable_name",
                        what: "Consommateur",
                    };
                    match creation.ui(ui, cx, what) {
                        Step::Editing => {}
                        Step::Closed => *creating = None,
                        Step::Created(name) => {
                            *creating = None;
                            created = Some(name);
                        }
                    }
                    return;
                }
                let (Some(info), Some(name)) = (current, &opened) else { return };
                widgets::header(
                    ui,
                    |ui| {
                        widgets::title(ui, name);
                        state_badge(ui, info);
                    },
                    |ui| close = icon_button(ui, icon::X, "Fermer").clicked(),
                );
                let position = |key: &str| format::integer(number(&info[key], "stream_seq"));
                widgets::fact(ui, "Livré jusqu'au", format!("n° {}", position("delivered")));
                widgets::fact(ui, "Confirmé jusqu'au", format!("n° {}", position("ack_floor")));
                ui.add_space(4.0);
                ui.separator();
                let editing = Editing {
                    connection: &self.connection,
                    spec: &config::CONSUMER,
                    path: path(&self.connection, &["stream", &self.stream, "consumer", name]),
                    name,
                    refresh: vec![root.clone()],
                };
                ui.push_id(name, |ui| edition.ui(ui, cx, editing, &info["config"]));
            },
        );
        if clicked.is_some() {
            self.creating = None;
        }
        if let Some(name) = clicked.or(created) {
            self.table.opened = Some(name);
        }
        if close {
            self.table.opened = None;
        }
        if self.table.opened != before {
            self.edition = Edition::default();
        }
        if start && self.creating.is_none() {
            self.creating = Some(Creation::new(&config::CONSUMER));
        }
        if let Some(name) = resume {
            self.pause_or_resume(cx, &name, None);
        }
        if let Some(name) = dialog::ask(ui.ctx(), &mut self.removing) {
            self.remove(cx, name);
        }
        self.pause_dialog(ui, cx);
    }

    fn remove(&mut self, cx: &Cx, name: String) {
        let act = Act {
            connection: self.connection.clone(),
            done: format!("Consommateur « {name} » supprimé"),
            failed: format!("Suppression de « {name} » impossible"),
            refresh: vec![path(&self.connection, &["stream"])],
        };
        let target = path(&self.connection, &["stream", &self.stream, "consumer", &name]);
        cx.request::<Value>(act, Request::delete(target));
        if self.table.opened.as_ref() == Some(&name) {
            self.table.opened = None;
        }
    }

    fn pause_or_resume(&self, cx: &Cx, name: &str, until: Option<chrono::DateTime<Local>>) {
        let target = path(&self.connection, &["stream", &self.stream, "consumer", name, "pause_resume"]);
        let (done, body) = match until {
            Some(until) => {
                let shown = until.format(DATE_FORMAT);
                let until = until.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Secs, true);
                (
                    format!("« {name} » en pause jusqu'au {shown}"),
                    json!({ "action": "pause", "pause_until": until }),
                )
            }
            None => (format!("« {name} » a repris"), json!({ "action": "resume" })),
        };
        let act = Act {
            connection: self.connection.clone(),
            done,
            failed: format!("Changement d'état de « {name} » impossible"),
            refresh: vec![path(&self.connection, &["stream", &self.stream, "consumer"])],
        };
        cx.request::<Value>(act, Request::post(target, &body));
    }

    fn pause_dialog(&mut self, ui: &mut Ui, cx: &Cx) {
        let Some(pause) = &mut self.pausing else { return };
        let (mut confirmed, mut cancelled) = (None, false);
        let title = format!("Mettre « {} » en pause", pause.consumer);
        let closed = dialog::window(ui.ctx(), "pause", &title, 420.0, |ui| {
            ui.add(
                Label::new("Plus aucun message ne sera livré jusqu'à la date indiquée. Rien n'est perdu.")
                    .wrap(),
            );
            ui.add_space(6.0);
            input::field(ui, "Reprise automatique le", "Par exemple 31/01/2026 08:30.", |ui| {
                input::add(ui, input::text(&mut pause.until, "31/01/2026 08:30"))
            });
            let until = read_date(&pause.until);
            let problem = match &until {
                None => "La date n'est pas complète.",
                Some(until) if *until <= Local::now() => "Cette date est déjà passée.",
                Some(_) => "",
            };
            if !problem.is_empty() {
                widgets::notice(ui, Palette::of(ui).danger, icon::WARNING_CIRCLE, problem);
            }
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button_if(ui, problem.is_empty(), Look::Primary, icon::PAUSE, "Mettre en pause").clicked()
                {
                    confirmed = until;
                }
                cancelled = button(ui, Look::Quiet, "", "Annuler").clicked();
            });
        });
        if let Some(until) = confirmed {
            let name = pause.consumer.clone();
            self.pause_or_resume(cx, &name, Some(until));
        }
        if closed || cancelled || confirmed.is_some() {
            self.pausing = None;
        }
    }
}

impl Pause {
    fn new(consumer: &str) -> Self {
        let until = (Local::now() + TimeDelta::hours(1)).format(DATE_FORMAT).to_string();
        Self { consumer: consumer.to_owned(), until }
    }
}

fn confirm_removal(name: &str) -> Pending<String> {
    let text = "Sa position dans le stream sera oubliée. Les messages du stream ne changent pas.";
    let confirm = Confirm::new(format!("Supprimer le consommateur « {name} » ?"), text, "Supprimer");
    Pending { target: name.to_owned(), confirm }
}

fn state_badge(ui: &mut Ui, info: &Value) {
    let palette = Palette::of(ui);
    if !is_paused(info) {
        widgets::badge(ui, "actif", palette.success);
        return;
    }
    let badge = widgets::badge(ui, "en pause", palette.warning);
    let until = text(&info["config"], "pause_until");
    if !until.is_empty() {
        badge.on_hover_text(format!("Jusqu'au {}", format::date(until)));
    }
}
