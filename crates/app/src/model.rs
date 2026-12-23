//! Les données du moteur telles que l'interface les manipule.

use std::{collections::BTreeMap, sync::Arc};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::payload;

fn nullable<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(input: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(input)?.unwrap_or_default())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Connection {
    pub id: String,
    pub name: String,
    #[serde(deserialize_with = "nullable")]
    pub hosts: Vec<String>,
    pub inbox_prefix: String,
    #[serde(deserialize_with = "nullable")]
    pub subscriptions: Vec<Value>,
    #[serde(deserialize_with = "nullable")]
    pub auth: Vec<Auth>,
    pub tls_auth: Tls,
    pub metrics: Metrics,
    #[serde(deserialize_with = "nullable")]
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthMode {
    #[default]
    #[serde(rename = "auth_none", alias = "")]
    None,
    #[serde(rename = "auth_token")]
    Token,
    #[serde(rename = "auth_user_password")]
    UserPassword,
    #[serde(rename = "auth_nkey")]
    NKey,
    #[serde(rename = "auth_jwt")]
    Jwt,
    #[serde(rename = "auth_jwt_bearer")]
    JwtBearer,
    #[serde(rename = "auth_creds_file")]
    CredsFile,
}

impl AuthMode {
    pub const ALL: [(Self, &'static str); 7] = [
        (Self::None, "Aucune"),
        (Self::UserPassword, "Utilisateur et mot de passe"),
        (Self::Token, "Jeton"),
        (Self::NKey, "NKey"),
        (Self::Jwt, "JWT et graine NKey"),
        (Self::JwtBearer, "JWT au porteur"),
        (Self::CredsFile, "Fichier .creds"),
    ];
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Auth {
    pub active: bool,
    pub mode: AuthMode,
    pub username: String,
    pub password: String,
    pub token: String,
    pub jwt: String,
    pub n_key_seed: String,
    pub creds: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tls {
    pub enabled: bool,
    pub cert_path: String,
    pub key_path: String,
    pub ca_path: String,
    pub handshake_first: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Metrics {
    pub http_source: HttpSource,
    pub nats_source: NatsSource,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HttpSource {
    pub active: bool,
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NatsSource {
    pub active: bool,
    pub auth: Auth,
}

pub type Headers = BTreeMap<String, Vec<String>>;

/// Un message, décodé une seule fois à son arrivée.
#[derive(Debug, Clone, Deserialize)]
#[serde(from = "RawMessage")]
pub struct Message {
    pub subject: String,
    pub bytes: Arc<[u8]>,
    pub preview: String,
    pub seq: u64,
    pub time: String,
    pub headers: Headers,
}

#[derive(Deserialize)]
struct RawMessage {
    #[serde(default)]
    subject: String,
    #[serde(default, deserialize_with = "nullable")]
    payload: String,
    #[serde(default)]
    seq_num: u64,
    #[serde(default)]
    received_at: String,
    #[serde(default, deserialize_with = "nullable")]
    headers: Headers,
}

impl From<RawMessage> for Message {
    fn from(raw: RawMessage) -> Self {
        let bytes = payload::decode_base64(&raw.payload);
        Self {
            preview: payload::preview(&bytes),
            bytes: bytes.into(),
            subject: raw.subject,
            seq: raw.seq_num,
            time: raw.received_at,
            headers: raw.headers,
        }
    }
}

/// Une version d'une clé.
#[derive(Debug, Clone, Deserialize)]
#[serde(from = "RawEntry")]
pub struct KeyEntry {
    pub key: String,
    pub bytes: Arc<[u8]>,
    pub time: String,
    pub revision: u64,
    pub deleted: bool,
    pub purged: bool,
    pub history: Vec<KeyEntry>,
}

#[derive(Deserialize)]
struct RawEntry {
    key: String,
    #[serde(default, deserialize_with = "nullable")]
    payload: String,
    #[serde(default)]
    last_update: String,
    #[serde(default)]
    operation: String,
    #[serde(default)]
    revision: u64,
    #[serde(default)]
    is_deleted: bool,
    #[serde(default, deserialize_with = "nullable")]
    history: Vec<KeyEntry>,
}

impl From<RawEntry> for KeyEntry {
    fn from(raw: RawEntry) -> Self {
        Self {
            key: raw.key,
            bytes: payload::decode_base64(&raw.payload).into(),
            time: raw.last_update,
            revision: raw.revision,
            deleted: raw.is_deleted,
            purged: raw.operation == "KeyValuePurgeOp",
            history: raw.history,
        }
    }
}

/// Les en-têtes tels qu'on les écrit : `Nom: valeur`, un par ligne.
pub fn headers_text(headers: &Headers) -> String {
    let lines =
        headers.iter().flat_map(|(name, values)| values.iter().map(move |value| format!("{name}: {value}")));
    lines.collect::<Vec<_>>().join("\n")
}

pub fn read_headers(text: &str) -> Result<Headers, String> {
    let mut headers = Headers::new();
    for (i, line) in text.lines().enumerate().filter(|(_, line)| !line.trim().is_empty()) {
        let (name, value) = line.split_once(':').unwrap_or_default();
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err(format!("Ligne {} : écrivez « Nom: valeur ».", i + 1));
        }
        headers.entry(name.to_owned()).or_default().push(value.trim().to_owned());
    }
    Ok(headers)
}

pub fn number(value: &Value, key: &str) -> u64 {
    value[key].as_u64().unwrap_or_default()
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

pub fn list(value: &Value) -> Vec<&str> {
    value.as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_accumulate_values() {
        let headers = read_headers("A: 1\n\nB: x:y\nA:2").unwrap();
        assert_eq!(headers["A"], ["1", "2"]);
        assert_eq!(headers["B"], ["x:y"]);
        assert_eq!(headers_text(&headers), "A: 1\nA: 2\nB: x:y");
        assert!(read_headers("bon: 1\nsans deux-points").unwrap_err().contains("Ligne 2"));
        assert!(read_headers(": vide").is_err());
    }

    #[test]
    fn a_message_tolerates_missing_parts() {
        let message: Message =
            serde_json::from_str(r#"{"subject":"a","payload":null,"headers":null}"#).unwrap();
        assert!(message.bytes.is_empty() && message.headers.is_empty());
    }
}
