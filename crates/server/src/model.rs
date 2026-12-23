//! Les connexions NATS telles qu'elles sont enregistrées et échangées en JSON.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

/// Accepte `null` partout où une valeur par défaut existe.
pub fn nullable<'de, D, T>(input: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(input)?.unwrap_or_default())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Connection {
    #[serde(deserialize_with = "nullable")]
    pub id: String,
    #[serde(deserialize_with = "nullable")]
    pub name: String,
    #[serde(deserialize_with = "nullable")]
    pub hosts: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub inbox_prefix: String,
    #[serde(deserialize_with = "nullable")]
    pub subscriptions: Vec<Subscription>,
    #[serde(deserialize_with = "nullable")]
    pub auth: Vec<Auth>,
    #[serde(deserialize_with = "nullable")]
    pub tls_auth: Tls,
    #[serde(deserialize_with = "nullable")]
    pub metrics: Metrics,
    #[serde(deserialize_with = "nullable")]
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Subscription {
    #[serde(deserialize_with = "nullable")]
    pub subject: String,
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

/// Une méthode d'authentification. Une connexion peut en garder plusieurs,
/// une seule est active à la fois.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Auth {
    #[serde(deserialize_with = "nullable")]
    pub active: bool,
    #[serde(deserialize_with = "nullable")]
    pub mode: AuthMode,
    #[serde(deserialize_with = "nullable")]
    pub username: String,
    #[serde(deserialize_with = "nullable")]
    pub password: String,
    #[serde(deserialize_with = "nullable")]
    pub token: String,
    #[serde(deserialize_with = "nullable")]
    pub jwt: String,
    #[serde(deserialize_with = "nullable")]
    pub n_key_seed: String,
    #[serde(deserialize_with = "nullable")]
    pub creds: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tls {
    #[serde(deserialize_with = "nullable")]
    pub enabled: bool,
    #[serde(deserialize_with = "nullable")]
    pub cert_path: String,
    #[serde(deserialize_with = "nullable")]
    pub key_path: String,
    #[serde(deserialize_with = "nullable")]
    pub ca_path: String,
    #[serde(deserialize_with = "nullable")]
    pub handshake_first: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Metrics {
    #[serde(deserialize_with = "nullable")]
    pub http_source: HttpSource,
    #[serde(deserialize_with = "nullable")]
    pub nats_source: NatsSource,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HttpSource {
    #[serde(deserialize_with = "nullable")]
    pub active: bool,
    #[serde(deserialize_with = "nullable")]
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NatsSource {
    #[serde(deserialize_with = "nullable")]
    pub active: bool,
    #[serde(deserialize_with = "nullable")]
    pub auth: Auth,
}

impl Connection {
    pub fn active_auth(&self) -> Option<&Auth> {
        self.auth.iter().find(|auth| auth.active)
    }
}
