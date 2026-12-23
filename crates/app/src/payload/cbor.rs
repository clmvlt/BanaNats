//! Affichage d'un message CBOR, avec ou sans schéma CDDL.

use bananats_codec::{
    cbor::{self, Value},
    form::Node,
    highlight::Language,
};
use eframe::egui::{ScrollArea, Ui};

use super::{fields, schemas};
use crate::{
    services::Services,
    theme::Palette,
    widgets::{self, code, icon, icon_button, input},
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Fields,
    Json,
    Notation,
}

/// Sans schéma, la règle vaut ce texte.
pub const NO_RULE: &str = "";

#[derive(Default)]
pub struct CborView {
    mode: Mode,
    /// Choix explicite, qui peut être « aucun schéma ».
    manual: Option<String>,
    read: Option<Read>,
}

struct Read {
    stamp: (u64, u64),
    result: Result<Document, String>,
}

struct Document {
    value: Value,
    sequence: bool,
    rule: Option<String>,
    mismatch: Option<String>,
    form: Option<Node>,
    json: String,
    notation: String,
}

/// Lit un contenu CBOR. Vrai si plusieurs valeurs se suivaient : elles sont alors
/// présentées comme une liste.
pub fn decode(bytes: &[u8]) -> Result<(Value, bool), String> {
    let mut values = cbor::decode_all(bytes).map_err(|error| error.to_string())?;
    if values.len() == 1 {
        return Ok((values.remove(0), false));
    }
    if values.is_empty() {
        return Err("le contenu est vide".into());
    }
    Ok((Value::Array(values), true))
}

/// La règle à appliquer : choisie à la main, retenue pour ce sujet, ou devinée.
pub fn find_rule(
    cx: &Services,
    schemas: &schemas::Schemas,
    manual: Option<&String>,
    subject: &str,
    value: Option<&Value>,
) -> Option<String> {
    if let Some(manual) = manual {
        return (manual != NO_RULE).then(|| manual.clone());
    }
    let mut prefs = cx.prefs.borrow_mut();
    let known = prefs.cddl_rules.recall(subject).map(str::to_owned);
    if let Some(known) = known.filter(|known| schemas.rule(known).is_some()) {
        let fits = value.is_none_or(|value| {
            schemas.rule(&known).is_some_and(|(schema, rule)| schema.check(rule, value).is_ok())
        });
        if fits {
            if value.is_some() {
                prefs.cddl_rules.confirm(subject, &known);
            }
            return Some(known);
        }
        prefs.cddl_rules.reject(subject, &known);
        if prefs.cddl_rules.recall(subject) == Some(known.as_str()) {
            return Some(known);
        }
    }
    let found = schemas.detect(value?)?;
    prefs.cddl_rules.confirm(subject, &found);
    Some(found)
}

pub fn rule_select(
    ui: &mut Ui,
    cx: &Services,
    schemas: &schemas::Schemas,
    subject: &str,
    current: Option<&str>,
) -> Option<String> {
    let mut choices = vec![(NO_RULE.to_owned(), "aucun schéma".to_owned())];
    choices.extend(schemas.choices());
    let mut rule = current.unwrap_or(NO_RULE).to_owned();
    let width = (ui.available_width() - 40.0).clamp(120.0, 300.0);
    let changed = input::select(ui, "Règle CDDL", &mut rule, &choices, width);
    if icon_button(ui, icon::ARROW_CLOCKWISE, "Recharger les schémas").clicked() {
        schemas::reload(cx);
    }
    if !changed {
        return None;
    }
    let mut prefs = cx.prefs.borrow_mut();
    if rule == NO_RULE {
        prefs.cddl_rules.forget(subject);
    } else {
        prefs.cddl_rules.choose(subject, &rule);
    }
    Some(rule)
}

impl CborView {
    pub fn forget(&mut self) {
        self.manual = None;
        self.read = None;
    }

    /// Le texte affiché, pour le copier.
    pub fn text(&self) -> Option<&str> {
        let document = self.read.as_ref()?.result.as_ref().ok()?;
        Some(if self.mode == Mode::Json { &document.json } else { &document.notation })
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &Services, subject: &str, bytes: &[u8], hash: u64) {
        let query = schemas::get(cx);
        let palette = Palette::of(ui);
        let stamp = (hash, query.stamp);
        if self.read.as_ref().is_none_or(|read| read.stamp != stamp) {
            let schemas = query.data.as_deref();
            self.read = Some(Read { stamp, result: self.document(cx, schemas, subject, bytes) });
        }
        let Some(Read { result, .. }) = &self.read else { return };
        let document = match result {
            Ok(document) => document,
            Err(error) => {
                let text = format!("Ce contenu n'est pas du CBOR : {error}.");
                return widgets::notice(ui, palette.danger, icon::WARNING_CIRCLE, &text);
            }
        };
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            let modes = [(Mode::Fields, "Champs"), (Mode::Json, "JSON"), (Mode::Notation, "Texte")];
            for (mode, name) in modes {
                ui.selectable_value(&mut self.mode, mode, name);
            }
            if let Some(schemas) = query.data.as_ref().filter(|schemas| !schemas.cddl.is_empty()) {
                widgets::muted(ui, "Schéma");
                chosen = rule_select(ui, cx, schemas, subject, document.rule.as_deref());
            }
        });
        if document.sequence {
            let text =
                "Plusieurs valeurs CBOR se suivent dans ce message ; elles sont présentées comme une liste.";
            widgets::notice(ui, palette.warning, icon::INFO, text);
        }
        if let Some(mismatch) = &document.mismatch {
            let text = format!("Ce message ne respecte pas son schéma — {mismatch}");
            widgets::notice(ui, palette.warning, icon::WARNING, &text);
        }
        match self.mode {
            Mode::Fields => {
                ScrollArea::vertical().id_salt("champs").auto_shrink(false).show(ui, |ui| {
                    match &document.form {
                        Some(form) => fields::show_node(ui, form),
                        None => fields::show_value(ui, &document.value),
                    }
                });
            }
            Mode::Json => code::viewer(ui, "cbor en json", &document.json, Language::Json),
            Mode::Notation => code::viewer(ui, "cbor", &document.notation, Language::Notation),
        }
        if chosen.is_some() {
            self.manual = chosen;
            self.read = None;
        }
    }

    fn document(
        &self,
        cx: &Services,
        schemas: Option<&schemas::Schemas>,
        subject: &str,
        bytes: &[u8],
    ) -> Result<Document, String> {
        let (value, sequence) = decode(bytes)?;
        let rule =
            schemas.and_then(|schemas| find_rule(cx, schemas, self.manual.as_ref(), subject, Some(&value)));
        let schema = rule.as_deref().and_then(|rule| schemas?.rule(rule));
        let mismatch = schema.and_then(|(schema, rule)| schema.check(rule, &value).err());
        let form = schema.and_then(|(schema, rule)| Node::new(schema, rule, Some(&value)));
        let json = serde_json::to_string_pretty(&value.to_json()).unwrap_or_default();
        Ok(Document {
            mismatch: mismatch.map(|mismatch| mismatch.to_string()),
            form,
            json,
            notation: cbor::format(&value),
            sequence,
            rule,
            value,
        })
    }
}
