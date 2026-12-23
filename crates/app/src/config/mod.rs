//! Le formulaire de configuration des streams, consommateurs, buckets et stores.

mod fields;

use std::collections::BTreeMap;

use bananats_codec::highlight::Language;
use chrono::{DateTime, Local, NaiveDateTime, TimeZone};
use eframe::egui::{self, Label, RichText, ScrollArea, Ui};
use serde_json::{Map, Value};

pub use fields::{BUCKET, CONSUMER, STORE, STREAM};

use crate::{
    theme::{Palette, strong_font},
    widgets::{self, Look, button, button_if, code, icon, icon_button, input},
};

pub struct Spec {
    pub sections: &'static [Section],
    pub defaults: fn() -> Value,
}

pub struct Section {
    pub title: &'static str,
    pub fields: &'static [Field],
}

pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
    /// Figé une fois l'élément créé.
    pub create_only: bool,
    pub show_if: Option<fn(&Value) -> bool>,
}

pub enum Kind {
    Text,
    /// Un nom, débarrassé des caractères que NATS refuse.
    Name {
        forbidden: fn(char) -> bool,
        hint: &'static str,
    },
    Subjects,
    /// Champ vide : la valeur donnée, qui signifie « sans limite ».
    Number {
        empty: Option<i64>,
    },
    Bytes {
        empty: Option<i64>,
    },
    Duration,
    Switch,
    Select(&'static [(&'static str, &'static str)]),
    Date,
    Pairs,
}

const BYTE_UNITS: [(i64, &str); 5] =
    [(1, "o"), (1 << 10, "Kio"), (1 << 20, "Mio"), (1 << 30, "Gio"), (1 << 40, "Tio")];
const TIME_UNITS: [(i64, &str); 5] = [
    (1_000_000, "ms"),
    (1_000_000_000, "s"),
    (60_000_000_000, "min"),
    (3_600_000_000_000, "h"),
    (86_400_000_000_000, "j"),
];
pub const DATE_FORMAT: &str = "%d/%m/%Y %H:%M";

/// Ce que l'utilisateur est en train d'écrire dans un champ, avant d'en faire une valeur.
#[derive(Default, Clone)]
struct Draft {
    text: String,
    unit: i64,
    error: String,
    /// Les paires clé = valeur en cours de saisie.
    pairs: Vec<(String, String)>,
}

pub struct ConfigForm {
    spec: &'static Spec,
    creating: bool,
    original: Value,
    value: Value,
    drafts: BTreeMap<&'static str, Draft>,
    /// Le texte JSON quand on préfère l'écrire soi-même.
    raw: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Save,
    Cancel,
}

impl ConfigForm {
    pub fn create(spec: &'static Spec) -> Self {
        let value = (spec.defaults)();
        Self { spec, creating: true, original: value.clone(), value, drafts: BTreeMap::new(), raw: None }
    }

    pub fn edit(spec: &'static Spec, value: Value) -> Self {
        Self { spec, creating: false, original: value.clone(), value, drafts: BTreeMap::new(), raw: None }
    }

    pub fn is_dirty(&self) -> bool {
        match &self.raw {
            Some(raw) => serde_json::from_str::<Value>(raw).map_or(true, |value| value != self.original),
            None => self.value != self.original || self.drafts.values().any(|draft| !draft.error.is_empty()),
        }
    }

    /// Reprend une configuration relue auprès du serveur, sans écraser une saisie en cours.
    pub fn follow(&mut self, value: &Value) {
        if *value != self.original && !self.is_dirty() {
            *self = Self {
                raw: self.raw.as_ref().map(|_| pretty(value)),
                ..Self::edit(self.spec, value.clone())
            };
        }
    }

    /// Après un enregistrement réussi, la saisie devient la référence.
    pub fn saved(&mut self) {
        if let Ok(value) = self.result() {
            self.original = value.clone();
            self.value = value;
        }
    }

    pub fn result(&self) -> Result<Value, String> {
        if let Some(raw) = &self.raw {
            let value: Value =
                serde_json::from_str(raw).map_err(|error| format!("JSON illisible : {error}"))?;
            return if value.is_object() { Ok(value) } else { Err("un objet JSON est attendu".into()) };
        }
        for field in self.spec.sections.iter().flat_map(|section| section.fields) {
            if self.is_shown(field)
                && let Some(draft) = self.drafts.get(field.key).filter(|draft| !draft.error.is_empty())
            {
                return Err(format!("{} : {}", field.label, draft.error));
            }
        }
        Ok(self.value.clone())
    }

    fn is_shown(&self, field: &Field) -> bool {
        field.show_if.is_none_or(|show_if| show_if(&self.value))
    }

    /// Affiche le formulaire. `action` est le nom du bouton d'enregistrement.
    pub fn ui(&mut self, ui: &mut Ui, action: &str, busy: bool, cancel: bool) -> Option<Outcome> {
        let mut outcome = None;
        let footer = 46.0;
        let room = (ui.available_height() - footer).max(80.0);
        ScrollArea::vertical().id_salt("configuration").auto_shrink(false).max_height(room).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(680.0));
            if let Some(raw) = &mut self.raw {
                widgets::small(ui, "Les noms sont ceux de l'API de NATS ; les durées sont en nanosecondes.");
                code::editor(ui, "configuration json", raw, Language::Json, 18);
            } else {
                self.sections(ui);
            }
            ui.add_space(8.0);
        });
        ui.separator();
        let result = self.result();
        ui.horizontal(|ui| {
            let ready = !busy && result.is_ok() && (self.creating || self.is_dirty());
            let save = button_if(ui, ready, Look::Primary, icon::CHECK, action);
            let save = match &result {
                Err(error) => save.on_disabled_hover_text(error),
                Ok(_) => save.on_disabled_hover_text(if busy {
                    "Enregistrement en cours"
                } else {
                    "Rien n'a changé"
                }),
            };
            if save.clicked() {
                outcome = Some(Outcome::Save);
            }
            if cancel && button(ui, Look::Quiet, "", "Annuler").clicked() {
                outcome = Some(Outcome::Cancel);
            }
            if !self.creating
                && self.is_dirty()
                && button(ui, Look::Quiet, icon::ARROW_COUNTER_CLOCKWISE, "Rétablir").clicked()
            {
                *self = Self {
                    raw: self.raw.as_ref().map(|_| pretty(&self.original)),
                    ..Self::edit(self.spec, self.original.clone())
                };
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let name = if self.raw.is_some() { "Formulaire" } else { "JSON" };
                if button(ui, Look::Quiet, icon::CODE, name).clicked() {
                    self.toggle_raw();
                }
                if let (Err(error), true) = (&result, self.is_dirty()) {
                    let color = Palette::of(ui).danger;
                    ui.add(Label::new(RichText::new(error).small().color(color)).truncate());
                }
            });
        });
        outcome
    }

    fn toggle_raw(&mut self) {
        match &self.raw {
            // un JSON illisible reste à l'écran plutôt que d'être perdu
            Some(_) => {
                if let Ok(value) = self.result() {
                    self.value = value;
                    self.drafts.clear();
                    self.raw = None;
                }
            }
            None => self.raw = Some(pretty(&self.value)),
        }
    }

    fn sections(&mut self, ui: &mut Ui) {
        for section in self.spec.sections {
            if !section.fields.iter().any(|field| self.is_shown(field)) {
                continue;
            }
            ui.add_space(6.0);
            ui.label(RichText::new(section.title).font(strong_font(14.0)));
            ui.add_space(4.0);
            let columns = if ui.available_width() > 520.0 { 2 } else { 1 };
            let shown: Vec<&'static Field> =
                section.fields.iter().filter(|field| self.is_shown(field)).collect();
            let mut waiting: Vec<&'static Field> = Vec::new();
            for field in shown {
                let wide = matches!(field.kind, Kind::Subjects | Kind::Pairs);
                if !wide {
                    waiting.push(field);
                }
                if wide || waiting.len() == columns {
                    self.line(ui, columns, &std::mem::take(&mut waiting));
                }
                if wide {
                    self.field(ui, field, 0.0);
                }
            }
            self.line(ui, columns, &waiting);
        }
    }

    fn line(&mut self, ui: &mut Ui, columns: usize, fields: &[&'static Field]) {
        match fields {
            [] => {}
            _ if columns == 1 => fields.iter().for_each(|field| self.field(ui, field, 0.0)),
            _ => {
                // un interrupteur s'aligne sur la saisie voisine, pas sur son nom
                let only_switches = fields.iter().all(|field| matches!(field.kind, Kind::Switch));
                let top = if only_switches { 0.0 } else { 20.0 };
                ui.columns(columns, |uis| {
                    for (ui, field) in uis.iter_mut().zip(fields) {
                        self.field(ui, field, top);
                    }
                });
            }
        }
    }

    fn set(&mut self, key: &str, value: Option<Value>) {
        if !self.value.is_object() {
            self.value = Value::Object(Map::new());
        }
        let Some(object) = self.value.as_object_mut() else { return };
        match value {
            Some(value) => drop(object.insert(key.to_owned(), value)),
            // un champ absent au départ ne doit pas revenir vide : rien n'aurait changé
            None if self.original.get(key).is_none() => drop(object.shift_remove(key)),
            None => {
                let empty = match &self.original[key] {
                    Value::String(_) => "".into(),
                    Value::Array(_) => Value::Array(Vec::new()),
                    Value::Object(_) => Value::Object(Map::new()),
                    Value::Number(_) => 0.into(),
                    other => other.clone(),
                };
                object.insert(key.to_owned(), empty);
            }
        }
    }

    fn field(&mut self, ui: &mut Ui, field: &'static Field, top: f32) {
        let enabled = self.creating || !field.create_only;
        let current = self.value.get(field.key).cloned().unwrap_or(Value::Null);
        if let Kind::Switch = field.kind {
            ui.vertical(|ui| {
                ui.add_space(top);
                let mut on = current == true;
                if input::switch_if(ui, enabled, &mut on, field.label) {
                    self.set(field.key, Some(on.into()));
                }
                if !field.help.is_empty() {
                    widgets::small(ui, field.help);
                }
                ui.add_space(6.0);
            });
            return;
        }
        let mut draft = self.drafts.remove(field.key).unwrap_or_else(|| Draft::from(&field.kind, &current));
        let help = if enabled { field.help } else { "Fixé à la création" };
        let mut changed = None;
        input::field(ui, field.label, help, |ui| {
            ui.push_id(field.key, |ui| {
                ui.add_enabled_ui(enabled, |ui| changed = edit(ui, field, &current, &mut draft));
            });
            if !draft.error.is_empty() {
                let color = Palette::of(ui).danger;
                ui.add(Label::new(RichText::new(&draft.error).small().color(color)).wrap());
            }
        });
        if let Some(value) = changed {
            self.set(field.key, value);
        }
        self.drafts.insert(field.key, draft);
    }
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

impl Draft {
    fn from(kind: &Kind, value: &Value) -> Self {
        let mut draft = Self { unit: 1, ..Self::default() };
        match kind {
            Kind::Text | Kind::Name { .. } => draft.text = value.as_str().unwrap_or_default().to_owned(),
            Kind::Number { empty } => {
                draft.text =
                    value.as_i64().filter(|n| Some(*n) != *empty).map(|n| n.to_string()).unwrap_or_default();
            }
            Kind::Bytes { empty } => {
                let bytes = value.as_i64().filter(|n| Some(*n) != *empty && *n > 0).unwrap_or_default();
                draft.unit = best_unit(&BYTE_UNITS, bytes, 1 << 20);
                draft.text = if bytes == 0 { String::new() } else { (bytes / draft.unit).to_string() };
            }
            Kind::Duration => {
                let nanos = value.as_i64().filter(|n| *n > 0).unwrap_or_default();
                draft.unit = best_unit(&TIME_UNITS, nanos, 1_000_000_000);
                draft.text = amount(nanos, draft.unit);
            }
            Kind::Date => {
                let date = value.as_str().and_then(|text| DateTime::parse_from_rfc3339(text).ok());
                draft.text = date
                    .filter(|date| date.timestamp() > 0)
                    .map(|date| date.with_timezone(&Local).format(DATE_FORMAT).to_string())
                    .unwrap_or_default();
            }
            Kind::Subjects => {
                let subjects = value.as_array().into_iter().flatten().filter_map(Value::as_str);
                draft.text = subjects.collect::<Vec<_>>().join("\n");
            }
            Kind::Pairs => {
                let pairs = value.as_object().into_iter().flatten();
                draft.pairs = pairs
                    .filter(|(key, _)| !is_reserved(key))
                    .map(|(key, value)| {
                        (key.clone(), value.as_str().map_or_else(|| value.to_string(), str::to_owned))
                    })
                    .collect();
            }
            Kind::Switch | Kind::Select(_) => {}
        }
        draft
    }
}

/// Métadonnées que le serveur tient lui-même : elles sont gardées sans être montrées.
fn is_reserved(key: &str) -> bool {
    key.starts_with("_nats.")
}

fn copy((key, value): (&String, &Value)) -> (String, Value) {
    (key.clone(), value.clone())
}

/// La plus grande unité qui tombe juste.
fn best_unit(units: &[(i64, &str)], value: i64, usual: i64) -> i64 {
    if value == 0 {
        return usual;
    }
    units.iter().rev().map(|(size, _)| *size).find(|size| value % size == 0).unwrap_or(units[0].0)
}

fn amount(value: i64, unit: i64) -> String {
    match value {
        0 => String::new(),
        value if value % unit == 0 => (value / unit).to_string(),
        value => (value as f64 / unit as f64).to_string().replace('.', ","),
    }
}

/// Lit une date écrite `31/01/2026 08:30`, à l'heure locale.
pub fn read_date(text: &str) -> Option<DateTime<Local>> {
    let date = NaiveDateTime::parse_from_str(text.trim(), DATE_FORMAT)
        .or_else(|_| NaiveDateTime::parse_from_str(text.trim(), "%d/%m/%Y %H:%M:%S"))
        .or_else(|_| NaiveDateTime::parse_from_str(&format!("{} 00:00", text.trim()), DATE_FORMAT))
        .ok()?;
    Local.from_local_datetime(&date).earliest()
}

/// Rend la nouvelle valeur du champ s'il vient de changer ; `None` à l'intérieur l'efface.
fn edit(ui: &mut Ui, field: &Field, current: &Value, draft: &mut Draft) -> Option<Option<Value>> {
    match &field.kind {
        Kind::Switch => None,
        Kind::Text => {
            let changed = input::add(ui, input::text(&mut draft.text, "")).changed();
            changed.then(|| (!draft.text.is_empty()).then(|| draft.text.clone().into()))
        }
        Kind::Name { forbidden, hint } => {
            let changed = input::add(ui, input::text(&mut draft.text, hint)).changed();
            if changed {
                let refused: Vec<char> = draft.text.chars().filter(|c| forbidden(*c)).collect();
                draft.text.retain(|c| !forbidden(c));
                let id = ui.scope_id().with("caractères refusés");
                ui.data_mut(|data| data.insert_temp(id, refused.first().copied()));
            }
            let id = ui.scope_id().with("caractères refusés");
            if let Some(Some(c)) = ui.data(|data| data.get_temp::<Option<char>>(id)) {
                let name = if c.is_whitespace() {
                    "Les espaces ne sont pas permis".into()
                } else {
                    format!("Le caractère « {c} » n'est pas permis")
                };
                widgets::small(ui, format!("{name} dans un nom."));
            }
            changed.then(|| (!draft.text.is_empty()).then(|| draft.text.clone().into()))
        }
        Kind::Subjects => {
            let rows = (draft.text.lines().count() + 1).clamp(2, 8);
            let hint = "un sujet par ligne, par exemple recolte.>";
            input::add(ui, input::mono(input::area(&mut draft.text, hint, rows))).changed().then(|| {
                let subjects = draft.text.split(|c: char| c.is_whitespace() || c == ',');
                let subjects: Vec<Value> =
                    subjects.filter(|subject| !subject.is_empty()).map(Value::from).collect();
                (!subjects.is_empty()).then(|| subjects.into())
            })
        }
        Kind::Number { empty } => {
            let hint = if empty.is_some() { "sans limite" } else { "" };
            input::add(ui, input::text(&mut draft.text, hint)).changed().then(|| {
                let text: String = draft.text.chars().filter(|c| !c.is_whitespace()).collect();
                let number = text.parse::<i64>().ok().filter(|n| *n >= 0);
                draft.error = if text.is_empty() || number.is_some() {
                    String::new()
                } else {
                    "un nombre entier est attendu".into()
                };
                number.or(*empty).map(Value::from)
            })
        }
        Kind::Bytes { empty } => amount_field(ui, draft, &BYTE_UNITS, "sans limite", *empty),
        Kind::Duration => {
            let hint = if current.as_i64().unwrap_or_default() == 0 { "aucune" } else { "" };
            amount_field(ui, draft, &TIME_UNITS, hint, Some(0))
        }
        Kind::Select(choices) => {
            let mut value = current.as_str().unwrap_or(choices[0].0).to_owned();
            let choices: Vec<_> = choices.iter().map(|(value, name)| ((*value).to_owned(), *name)).collect();
            input::select(ui, field.key, &mut value, &choices, f32::INFINITY).then(|| Some(value.into()))
        }
        Kind::Date => {
            let example = Local::now().format(DATE_FORMAT).to_string();
            input::add(ui, input::text(&mut draft.text, &example)).changed().then(|| {
                let date = read_date(&draft.text);
                let blank = draft.text.trim().is_empty();
                draft.error = if blank || date.is_some() {
                    String::new()
                } else {
                    "date attendue, par exemple 31/01/2026 08:30".into()
                };
                date.map(|date| date.to_rfc3339().into())
            })
        }
        Kind::Pairs => {
            let before = draft.pairs.clone();
            let mut removed = None;
            for (i, (key, value)) in draft.pairs.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - 40.0) / 2.0;
                    input::add(ui, input::text(key, "nom").desired_width(width));
                    input::add(ui, input::text(value, "valeur").desired_width(width - 8.0));
                    if icon_button(ui, icon::X, "Retirer").clicked() {
                        removed = Some(i);
                    }
                });
            }
            if let Some(removed) = removed {
                draft.pairs.remove(removed);
            }
            if button(ui, Look::Quiet, icon::PLUS, "Ajouter").clicked() {
                draft.pairs.push(Default::default());
            }
            (before != draft.pairs).then(|| {
                let named = draft.pairs.iter().filter(|(key, _)| !key.is_empty());
                let mut pairs: Map<String, Value> = current
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(key, _)| is_reserved(key))
                    .map(copy)
                    .collect();
                pairs.extend(named.map(|(key, value)| (key.clone(), value.clone().into())));
                (!pairs.is_empty()).then(|| pairs.into())
            })
        }
    }
}

fn amount_field(
    ui: &mut Ui,
    draft: &mut Draft,
    units: &[(i64, &str)],
    hint: &str,
    empty: Option<i64>,
) -> Option<Option<Value>> {
    let changed = ui
        .horizontal(|ui| {
            let width = ui.available_width() - 92.0;
            let typed = input::add(ui, input::text(&mut draft.text, hint).desired_width(width)).changed();
            input::select(ui, "Unité", &mut draft.unit, units, 82.0) | typed
        })
        .inner;
    changed.then(|| {
        let text: String = draft.text.chars().filter(|c| !c.is_whitespace()).collect();
        let number = text.replace(',', ".").parse::<f64>().ok().filter(|n| *n >= 0.0 && n.is_finite());
        draft.error =
            if text.is_empty() || number.is_some() { String::new() } else { "un nombre est attendu".into() };
        let value = number.map(|n| (n * draft.unit as f64).round() as i64);
        value.or(empty).map(Value::from)
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn unknown_settings_survive_an_edition() {
        let mut form =
            ConfigForm::edit(&STREAM, json!({ "name": "A", "max_msgs": -1, "republish": { "src": ">" } }));
        assert!(!form.is_dirty());
        form.set("description", Some("x".into()));
        assert!(form.is_dirty());
        assert_eq!(form.result().unwrap()["republish"], json!({ "src": ">" }));
        form.set("description", None);
        assert!(!form.is_dirty(), "un champ ajouté puis vidé ne change rien");
    }

    #[test]
    fn amounts_use_the_largest_exact_unit() {
        let draft = Draft::from(&Kind::Duration, &json!(120_000_000_000_i64));
        assert_eq!((draft.text.as_str(), draft.unit), ("2", 60_000_000_000));
        let draft = Draft::from(&Kind::Bytes { empty: Some(-1) }, &json!(-1));
        assert_eq!(draft.text, "");
        let draft = Draft::from(&Kind::Bytes { empty: Some(-1) }, &json!(3 << 20));
        assert_eq!((draft.text.as_str(), draft.unit), ("3", 1 << 20));
    }

    #[test]
    fn dates_are_read_at_local_time() {
        assert!(read_date("31/01/2026 08:30").is_some());
        assert!(read_date("31/01/2026").is_some());
        assert!(read_date("2026-01-31").is_none());
        assert!(read_date("32/01/2026 08:30").is_none());
    }

    #[test]
    fn a_server_change_never_erases_typing() {
        let mut form = ConfigForm::edit(&STREAM, json!({ "name": "A" }));
        form.follow(&json!({ "name": "A", "description": "neuve" }));
        assert_eq!(form.result().unwrap()["description"], "neuve");
        form.set("description", Some("la mienne".into()));
        form.follow(&json!({ "name": "A", "description": "autre" }));
        assert_eq!(form.result().unwrap()["description"], "la mienne");
    }
}
