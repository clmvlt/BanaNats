//! Lecture et saisie du contenu des messages, dans tous les formats connus.

mod cbor;
mod editor;
mod fields;
mod proto;
pub mod schemas;
mod view;

use bananats_codec::{highlight::Language, json};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};

pub use editor::PayloadEditor;
pub use view::PayloadView;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Json,
    Text,
    Hex,
    Base64,
    Xml,
    Html,
    Protobuf,
    Cbor,
}

impl Format {
    pub const ALL: [(Self, &'static str); 8] = [
        (Self::Json, "JSON"),
        (Self::Text, "Texte"),
        (Self::Hex, "Hexadécimal"),
        (Self::Base64, "Base64"),
        (Self::Xml, "XML"),
        (Self::Html, "HTML"),
        (Self::Protobuf, "Protobuf"),
        (Self::Cbor, "CBOR"),
    ];
    /// Ceux dans lesquels on peut écrire un message.
    pub const EDITABLE: [(Self, &'static str); 5] = [
        (Self::Json, "JSON"),
        (Self::Text, "Texte"),
        (Self::Xml, "XML"),
        (Self::Html, "HTML"),
        (Self::Cbor, "CBOR"),
    ];

    pub fn is_editable(self) -> bool {
        Self::EDITABLE.iter().any(|(format, _)| *format == self)
    }

    fn language(self) -> Language {
        match self {
            Self::Json | Self::Protobuf => Language::Json,
            Self::Cbor => Language::Notation,
            Self::Xml | Self::Html => Language::Markup,
            Self::Text | Self::Hex | Self::Base64 => Language::Plain,
        }
    }
}

/// Un contenu prêt à afficher.
#[derive(Debug, Clone, PartialEq)]
pub struct Rendered {
    pub text: String,
    pub language: Language,
    /// Ce que l'utilisateur doit savoir de ce qu'il voit.
    pub notice: String,
}

/// Met en forme les formats qui ne dépendent d'aucun schéma.
pub fn render(bytes: &[u8], format: Format) -> Rendered {
    let plain =
        |text: String, notice: &str| Rendered { text, language: Language::Plain, notice: notice.into() };
    match format {
        Format::Hex => return plain(bananats_codec::hex::dump(bytes), ""),
        Format::Base64 => return plain(STANDARD.encode(bytes), ""),
        _ => {}
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => {
            let notice = "Ce contenu est binaire : certains octets n'ont pas d'équivalent en texte.";
            return plain(String::from_utf8_lossy(bytes).into_owned(), notice);
        }
    };
    if format == Format::Json && !text.trim().is_empty() {
        return match json::pretty(text) {
            Some(text) => Rendered { text, language: Language::Json, notice: String::new() },
            None => plain(text.to_owned(), "Ce n'est pas du JSON valide : le contenu est affiché tel quel."),
        };
    }
    Rendered { text: text.to_owned(), language: format.language(), notice: String::new() }
}

/// Un aperçu sur une ligne pour les tableaux.
pub fn preview(bytes: &[u8]) -> String {
    const LENGTH: usize = 240;
    if bytes.is_empty() {
        return "(vide)".into();
    }
    // quelques octets de plus, pour ne pas couper un caractère en deux
    let head = &bytes[..bytes.len().min(LENGTH * 4)];
    let text = match std::str::from_utf8(head) {
        Ok(text) => Some(text),
        Err(error) if error.error_len().is_none() => std::str::from_utf8(&head[..error.valid_up_to()]).ok(),
        Err(_) => None,
    };
    let readable = text.filter(|text| !text.chars().any(|c| c.is_control() && !c.is_whitespace()));
    match readable {
        Some(text) => text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LENGTH).collect(),
        None => {
            let shown: Vec<String> = head.iter().take(48).map(|byte| format!("{byte:02x}")).collect();
            shown.join(" ")
        }
    }
}

pub fn decode_base64(text: &str) -> Vec<u8> {
    STANDARD.decode(text).unwrap_or_default()
}

pub fn encode_base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_keeps_its_numbers() {
        let shown = render(br#"{"n":12345678901234567890,"z":1.10}"#, Format::Json);
        assert_eq!(shown.text, "{\n  \"n\": 12345678901234567890,\n  \"z\": 1.10\n}");
        let broken = render(b"{oups", Format::Json);
        assert_eq!(broken.text, "{oups");
        assert!(!broken.notice.is_empty());
        assert_eq!(render(b"", Format::Json).notice, "");
    }

    #[test]
    fn previews_fit_on_one_line() {
        assert_eq!(preview(b"{\n  \"a\": 1\n}"), "{ \"a\": 1 }");
        assert_eq!(preview(&[0, 255]), "00 ff");
        assert_eq!(preview("é".repeat(1000).as_bytes()).chars().count(), 240);
        assert_eq!(preview(b""), "(vide)");
    }
}
