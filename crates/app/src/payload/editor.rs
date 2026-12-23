//! Saisie du contenu d'un message.

use std::sync::Arc;

use bananats_codec::{cbor as codec, form::Node, json};
use eframe::egui::Ui;

use super::{Format, cbor, fields, schemas};
use crate::{
    services::Services,
    theme::Palette,
    widgets::{self, Look, button, code, icon, input},
};

/// Montre au plus ce nombre d'erreurs de saisie à la fois.
const MAX_ISSUES: usize = 4;

pub struct PayloadEditor {
    pub format: Format,
    text: String,
    /// Le contenu de départ, renvoyé tel quel tant que rien n'a été modifié.
    original: Option<Arc<[u8]>>,
    touched: bool,
    /// Pourquoi le contenu de départ n'est pas modifiable dans ce format.
    locked: String,
    rule: Option<String>,
    manual: Option<String>,
    form: Option<Node>,
    prepared: bool,
}

impl PayloadEditor {
    pub fn empty(format: Format) -> Self {
        Self::build(format, None)
    }

    pub fn with(format: Format, bytes: Arc<[u8]>) -> Self {
        Self::build(format, Some(bytes))
    }

    fn build(format: Format, original: Option<Arc<[u8]>>) -> Self {
        let mut editor = Self {
            format: if format.is_editable() { format } else { Format::Json },
            text: String::new(),
            original,
            touched: false,
            locked: String::new(),
            rule: None,
            manual: None,
            form: None,
            prepared: false,
        };
        editor.show_original();
        editor
    }

    /// Un éditeur au format le plus parlant pour ce contenu.
    pub fn guess(cx: &Services, bytes: Arc<[u8]>) -> Self {
        let preferred = cx.prefs.borrow().edit_format;
        let format = match std::str::from_utf8(&bytes) {
            Ok(text) if json::compact(text).is_some() => Format::Json,
            Ok(_) if preferred == Format::Cbor || preferred == Format::Json => Format::Text,
            Ok(_) => preferred,
            Err(_) if cbor::decode(&bytes).is_ok() => Format::Cbor,
            Err(_) => preferred,
        };
        Self::with(format, bytes)
    }

    fn show_original(&mut self) {
        self.locked.clear();
        self.form = None;
        self.prepared = false;
        let Some(bytes) = self.original.clone() else { return };
        if self.format == Format::Cbor {
            match cbor::decode(&bytes) {
                Ok((value, false)) => self.text = codec::format(&value),
                Ok((_, true)) => self
                    .lock("Ce message contient plusieurs valeurs CBOR à la suite : il n'est pas modifiable."),
                Err(_) if bytes.is_empty() => self.text.clear(),
                Err(error) => self.lock(&format!("Ce contenu n'est pas du CBOR : {error}.")),
            }
            return;
        }
        match std::str::from_utf8(&bytes) {
            Ok(text) if self.format == Format::Json => {
                self.text = json::pretty(text).unwrap_or_else(|| text.to_owned());
            }
            Ok(text) => self.text = text.to_owned(),
            Err(_) => self.lock("Ce contenu est binaire : il n'est pas modifiable dans ce format."),
        }
    }

    fn lock(&mut self, reason: &str) {
        self.locked = reason.to_owned();
        self.text.clear();
    }

    /// Le contenu à envoyer, ou ce qui l'empêche.
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        if let (Some(original), false) = (&self.original, self.touched) {
            return Ok(original.to_vec());
        }
        match self.format {
            Format::Cbor => match &self.form {
                Some(form) => {
                    form.read().map(|value| codec::encode(&value)).map_err(|issues| describe(&issues))
                }
                None if self.text.trim().is_empty() => Ok(Vec::new()),
                None => codec::parse(&self.text)
                    .map(|value| codec::encode(&value))
                    .map_err(|error| error.to_string()),
            },
            _ => Ok(self.text.as_bytes().to_vec()),
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &Services, subject: &str, rows: usize) {
        let mut format = self.format;
        let palette = Palette::of(ui);
        let query = (self.format == Format::Cbor).then(|| schemas::get(cx));
        let loaded = query.as_ref().and_then(|query| query.data.clone());
        if self.format == Format::Cbor && !self.prepared && loaded.is_some() {
            self.prepare(cx, loaded.as_deref(), subject);
        }
        ui.horizontal_wrapped(|ui| {
            if input::select(ui, "Format de saisie", &mut format, &Format::EDITABLE, 110.0) {
                self.change_format(cx, format);
            }
            if self.format == Format::Json && self.locked.is_empty() {
                let pretty = json::pretty(&self.text);
                let can = pretty.as_ref().is_some_and(|pretty| *pretty != self.text);
                if widgets::button_if(ui, can, Look::Quiet, icon::MAGIC_WAND, "Mettre en forme").clicked()
                    && let Some(pretty) = pretty
                {
                    self.text = pretty;
                    self.touched = true;
                }
            }
            let Some(schemas) = loaded.as_ref().filter(|schemas| !schemas.cddl.is_empty()) else { return };
            if !self.locked.is_empty() {
                return;
            }
            widgets::muted(ui, "Schéma");
            if let Some(rule) = cbor::rule_select(ui, cx, schemas, subject, self.rule.as_deref()) {
                self.leave_form();
                self.manual = Some(rule);
                self.prepare(cx, Some(schemas), subject);
            }
            let mut as_form = self.form.is_some();
            if self.rule.is_some() && ui.checkbox(&mut as_form, "Formulaire").changed() {
                let incomplete = self.form.as_ref().is_some_and(|form| form.read().is_err());
                if as_form {
                    self.enter_form(cx, schemas);
                } else if incomplete {
                    cx.toast(
                        "Terminez d'abord le formulaire",
                        "Il manque des valeurs pour écrire le texte.",
                        true,
                    );
                } else {
                    self.leave_form();
                }
            }
        });
        if !self.locked.is_empty() {
            widgets::notice(ui, palette.warning, icon::INFO, &self.locked);
            widgets::small(ui, "Il sera envoyé sans changement.");
            if button(ui, Look::Normal, icon::PENCIL_SIMPLE, "Écrire un autre contenu").clicked() {
                self.original = None;
                self.locked.clear();
                self.touched = true;
            }
            return;
        }
        let rule = self.rule.clone();
        let schema = rule.as_deref().and_then(|rule| loaded.as_ref()?.rule(rule));
        if let (Some(form), Some((schema, rule))) = (&mut self.form, schema) {
            // le formulaire ne prévient pas de ses changements : on compare ce qu'il produit
            let before = form.read();
            ui.scope(|ui| fields::edit_node(ui, schema, form));
            let after = form.read();
            self.touched |= before != after;
            if let Err(issues) = form.check(schema, rule) {
                let missing = issues.iter().all(|issue| issue.missing);
                let color = if missing { palette.muted } else { palette.danger };
                widgets::notice(ui, color, icon::INFO, &describe(&issues));
            }
            return;
        }
        let response = code::editor(ui, "saisie du contenu", &mut self.text, self.format.language(), rows);
        self.touched |= response.changed();
        let blank = self.text.trim().is_empty();
        let warning = match self.format {
            Format::Json if !blank && json::compact(&self.text).is_none() => {
                Some("Ce n'est pas du JSON valide. Il peut être envoyé quand même.".to_owned())
            }
            Format::Cbor if !blank => match codec::parse(&self.text) {
                Err(error) => Some(error.to_string()),
                Ok(value) => schema
                    .and_then(|(schema, rule)| schema.check(rule, &value).err())
                    .map(|mismatch| format!("Ne respecte pas le schéma — {mismatch}")),
            },
            _ => None,
        };
        if let Some(warning) = warning {
            widgets::notice(ui, palette.warning, icon::WARNING, &warning);
        }
    }

    fn change_format(&mut self, cx: &Services, format: Format) {
        cx.prefs.borrow_mut().edit_format = format;
        let leaving_cbor = self.format == Format::Cbor;
        self.leave_form();
        self.format = format;
        if self.touched {
            // le texte déjà saisi est gardé : seule sa lecture change
            self.locked.clear();
            if leaving_cbor
                && format == Format::Json
                && let Ok(value) = codec::parse(&self.text)
            {
                self.text = serde_json::to_string_pretty(&value.to_json()).unwrap_or_default();
            }
            self.prepared = false;
        } else {
            self.show_original();
        }
    }

    /// Cherche le schéma du sujet et ouvre le formulaire s'il y en a un.
    fn prepare(&mut self, cx: &Services, schemas: Option<&schemas::Schemas>, subject: &str) {
        let Some(schemas) = schemas else { return };
        self.prepared = true;
        let value = codec::parse(&self.text).ok();
        self.rule = cbor::find_rule(cx, schemas, self.manual.as_ref(), subject, value.as_ref());
        self.enter_form(cx, schemas);
    }

    fn enter_form(&mut self, cx: &Services, schemas: &schemas::Schemas) {
        if !self.locked.is_empty() {
            return;
        }
        let blank = self.text.trim().is_empty();
        let value = codec::parse(&self.text);
        if let (Err(_), false) = (&value, blank) {
            cx.toast(
                "Corrigez d'abord le texte",
                "Le formulaire ne peut pas s'ouvrir sur un contenu illisible.",
                true,
            );
            return;
        }
        let rule = self.rule.as_deref().and_then(|rule| schemas.rule(rule));
        self.form = rule.and_then(|(schema, rule)| Node::new(schema, rule, value.ok().as_ref()));
    }

    fn leave_form(&mut self) {
        if let Some(form) = self.form.take()
            && let Ok(value) = form.read()
        {
            self.text = codec::format(&value);
        }
    }
}

fn describe(issues: &[bananats_codec::form::Issue]) -> String {
    let mut lines: Vec<String> = Vec::new();
    let missing: Vec<&str> =
        issues.iter().filter(|issue| issue.missing).map(|issue| issue.path.as_str()).collect();
    if !missing.is_empty() {
        let more = if missing.len() > MAX_ISSUES { "…" } else { "" };
        lines.push(format!(
            "Il reste à remplir : {}{more}",
            missing[..missing.len().min(MAX_ISSUES)].join(", ")
        ));
    }
    for issue in issues.iter().filter(|issue| !issue.missing).take(MAX_ISSUES) {
        lines.push(if issue.path.is_empty() {
            issue.message.clone()
        } else {
            format!("{} : {}", issue.path, issue.message)
        });
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untouched_content_is_sent_back_as_it_was() {
        let binary: Arc<[u8]> = Arc::from([0xff, 0x00, 0xfe]);
        let editor = PayloadEditor::with(Format::Text, binary.clone());
        assert!(!editor.locked.is_empty());
        assert_eq!(editor.bytes().unwrap(), &*binary);
        // mis en forme à l'écran, mais envoyé sans changement
        let json: Arc<[u8]> = Arc::from(&b"{\"a\":1}"[..]);
        let editor = PayloadEditor::with(Format::Json, json.clone());
        assert!(editor.text.contains('\n'));
        assert_eq!(editor.bytes().unwrap(), &*json);
    }

    #[test]
    fn cbor_is_written_from_its_notation() {
        let mut editor = PayloadEditor::empty(Format::Cbor);
        editor.text = "{\"a\": [1, h'ff']}".into();
        editor.touched = true;
        assert_eq!(editor.bytes().unwrap(), [0xa1, 0x61, b'a', 0x82, 0x01, 0x41, 0xff]);
        editor.text = "{".into();
        assert!(editor.bytes().is_err());
        let sequence = PayloadEditor::with(Format::Cbor, Arc::from([1, 2]));
        assert!(!sequence.locked.is_empty());
    }
}
