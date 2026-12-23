//! Ce qui a été fait depuis l'ouverture de l'application.

use eframe::egui::{RichText, Ui};

use super::View;
use crate::{
    format,
    model::Connection,
    services::Cx,
    theme::Palette,
    widgets::{
        self, Look, button, icon, icon_button,
        split::split,
        table::{Column, SortKey, Table, TableState, faded, text},
    },
};

const COLUMNS: [Column; 4] = [
    Column::fixed("time", "Heure", 82.0),
    Column::fixed("state", "", 30.0),
    Column::flex("text", "Action", 200.0, 3.0),
    Column::flex("connection", "Connexion", 110.0, 1.0).drop(1),
];

#[derive(Default)]
pub struct Journal {
    table: TableState<usize>,
}

impl View for Journal {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        let journal = cx.journal.borrow();
        let connections = cx.cache.get::<Vec<Connection>>("/api/connection");
        // une action note l'identifiant de sa connexion, ou son nom si elle a disparu
        let owner = |id: &str| {
            let known = connections.data.as_deref().and_then(|all| all.iter().find(|one| one.id == id));
            known.map_or_else(|| id.to_owned(), |connection| connection.name.clone())
        };
        let state = &mut self.table;
        let (mut clear, mut close, mut clicked) = (false, false, None);
        let opened = state.opened.and_then(|index| journal.get(index));
        split(
            ui,
            "détail du journal",
            opened.is_some(),
            |ui| {
                widgets::page(ui, |ui| {
                    widgets::header(
                        ui,
                        |ui| drop(widgets::title(ui, "Journal")),
                        |ui| {
                            clear =
                                !journal.is_empty() && button(ui, Look::Quiet, icon::BROOM, "Vider").clicked()
                        },
                    );
                    if journal.is_empty() {
                        let hint =
                            "Les envois, créations et suppressions apparaîtront ici jusqu'à la fermeture.";
                        return widgets::empty(ui, icon::NOTEBOOK, "Rien pour l'instant", hint);
                    }
                    let last = journal.len() - 1;
                    let table = Table {
                        name: "journal",
                        columns: &COLUMNS,
                        len: journal.len(),
                        // les plus récentes d'abord
                        key: &|row| last - row,
                        sort_key: Some(&|row, column| {
                            let entry = &journal[last - row];
                            match column {
                                "time" => SortKey::Number(entry.time.timestamp_millis() as f64),
                                "state" => SortKey::count(entry.error.is_empty().into()),
                                "connection" => SortKey::text(&owner(&entry.connection)),
                                _ => SortKey::text(&entry.text),
                            }
                        }),
                        filter: None,
                        stamp: (connections.stamp, String::new()),
                        checkable: false,
                    };
                    let output = table.show(ui, cx, state, |ui, row, column| {
                        let entry = &journal[last - row];
                        match column {
                            "time" => faded(ui, format::clock(entry.time)),
                            "state" => mark(ui, entry.error.is_empty()),
                            "connection" => faded(ui, owner(&entry.connection)),
                            _ => text(ui, &entry.text),
                        }
                    });
                    clicked = output.clicked.map(|row| last - row);
                });
            },
            |ui| {
                let Some(entry) = opened else { return };
                widgets::header(
                    ui,
                    |ui| drop(widgets::title(ui, "Détail")),
                    |ui| close = icon_button(ui, icon::X, "Fermer").clicked(),
                );
                widgets::fact(ui, "Action", &entry.text);
                widgets::fact(ui, "Heure", format::precise_date(&entry.time.to_rfc3339()));
                if !entry.connection.is_empty() {
                    widgets::fact(ui, "Connexion", owner(&entry.connection));
                }
                widgets::fact(ui, "Résultat", if entry.error.is_empty() { "réussi" } else { "échec" });
                if !entry.error.is_empty() {
                    widgets::notice(ui, Palette::of(ui).danger, icon::WARNING_CIRCLE, &entry.error);
                }
            },
        );
        drop(journal);
        if let Some(index) = clicked {
            self.table.opened = Some(index);
        }
        if close {
            self.table.opened = None;
        }
        if clear {
            cx.journal.borrow_mut().clear();
            self.table = TableState::default();
        }
    }
}

fn mark(ui: &mut Ui, good: bool) {
    let palette = Palette::of(ui);
    let (symbol, color) =
        if good { (icon::CHECK_CIRCLE, palette.success) } else { (icon::WARNING_CIRCLE, palette.danger) };
    ui.label(RichText::new(symbol).size(15.0).color(color));
}
