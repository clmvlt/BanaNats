//! Buckets clé-valeur. Un bucket est un stream `KV_<nom>` dont chaque clé est un sujet.

use async_nats::HeaderMap;
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, SecondsFormat};
use futures_util::{TryStreamExt, stream};
use serde::Serialize;
use serde_json::{Value, json};

use super::{
    NatsError,
    jetstream::{JetStream, Stored, check_name, config_name},
    messages::Reader,
};

pub const PREFIX: &str = "KV_";
const MAX_HISTORY: i64 = 64;
const DUPLICATE_WINDOW: i64 = 120_000_000_000;

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub key: String,
    pub payload: Option<String>,
    pub last_update: String,
    pub operation: &'static str,
    pub revision: u64,
    pub is_deleted: bool,
    pub history: Option<Vec<Entry>>,
}

const PUT: &str = "KeyValuePutOp";
const DELETE: &str = "KeyValueDeleteOp";
const PURGE: &str = "KeyValuePurgeOp";

pub struct Bucket<'a> {
    js: &'a JetStream,
    stream: String,
    pub info: Value,
    /// Préfixe des sujets lus : celui du bucket d'origine pour un miroir.
    read: String,
    write: String,
}

impl<'a> Bucket<'a> {
    pub async fn open(js: &'a JetStream, name: &str) -> Result<Bucket<'a>, NatsError> {
        let stream = format!("{PREFIX}{name}");
        let info = js.stream(&stream).await?;
        let mirror = &info["config"]["mirror"];
        let origin = mirror["name"].as_str().and_then(|name| name.strip_prefix(PREFIX)).unwrap_or(name);
        let read = format!("$KV.{origin}.");
        let write = match mirror["external"]["api"].as_str().filter(|api| !api.is_empty()) {
            Some(api) => format!("{api}.{read}"),
            None => read.clone(),
        };
        Ok(Self { js, stream, info, read, write })
    }

    /// L'état courant de chaque clé, sans sa valeur.
    pub async fn entries(&self) -> Result<Vec<Entry>, NatsError> {
        let messages = self.js.last_per_subject(&self.stream, format!("{}>", self.read), true).await?;
        Ok(messages.iter().map(|message| Entry { payload: None, ..self.entry(message) }).collect())
    }

    /// La dernière version de la clé et toutes les précédentes encore conservées.
    pub async fn history(&self, key: &str) -> Result<Option<Entry>, NatsError> {
        let subjects = [format!("{}{key}", self.read)];
        let reader = Reader { js: self.js, stream: &self.stream, subjects: &subjects };
        let last = self.info["state"]["last_seq"].as_u64().unwrap_or_default();
        let versions = reader.forward(1, last, MAX_HISTORY as usize).await?;
        let history: Vec<Entry> = versions.iter().map(|message| self.entry(message)).collect();
        Ok(history.last().cloned().map(|latest| Entry { history: Some(history), ..latest }))
    }

    async fn last(&self, key: &str) -> Result<Option<Stored>, NatsError> {
        self.js.message(&self.stream, json!({ "last_by_subj": format!("{}{key}", self.read) })).await
    }

    /// Crée la clé ou en ajoute une version. L'écriture échoue si quelqu'un d'autre a
    /// modifié la clé entre-temps. `ttl` ne vaut que pour une création.
    pub async fn put(&self, key: &str, value: Vec<u8>, ttl: i64) -> Result<Entry, NatsError> {
        check_key(key)?;
        let current = self.last(key).await?;
        let exists = current.as_ref().is_some_and(|message| operation(message) == PUT);
        let mut headers = HeaderMap::new();
        let revision = current.map_or(0, |message| message.seq);
        headers.insert("Nats-Expected-Last-Subject-Sequence", revision.to_string());
        if ttl > 0 && !exists {
            headers.insert("Nats-TTL", format!("{}s", (ttl as f64 / 1e9).ceil() as i64));
        }
        let seq = self.js.store(format!("{}{key}", self.write), headers, value).await?;
        let stored = self.js.message(&self.stream, json!({ "seq": seq })).await?;
        stored
            .map(|message| self.entry(&message))
            .ok_or_else(|| NatsError::other("la version écrite a déjà disparu"))
    }

    /// Pose une marque de suppression ; les anciennes versions restent consultables.
    pub async fn delete(&self, key: &str) -> Result<(), NatsError> {
        self.mark(key, "DEL", false).await
    }

    /// Supprime la clé et tout son historique.
    pub async fn purge(&self, key: &str) -> Result<(), NatsError> {
        self.mark(key, "PURGE", true).await
    }

    async fn mark(&self, key: &str, operation: &str, rollup: bool) -> Result<(), NatsError> {
        check_key(key)?;
        let mut headers = HeaderMap::new();
        headers.insert("KV-Operation", operation);
        if rollup {
            headers.insert("Nats-Rollup", "sub");
        }
        self.js.store(format!("{}{key}", self.write), headers, Vec::new()).await.map(drop)
    }

    /// Retire définitivement les clés supprimées, marques comprises.
    pub async fn purge_deleted(&self) -> Result<(), NatsError> {
        let deleted = self.js.last_per_subject(&self.stream, format!("{}>", self.read), true).await?;
        stream::iter(deleted.iter().filter(|message| operation(message) != PUT).map(Ok))
            .try_for_each_concurrent(8, |message| {
                self.js.purge(&self.stream, json!({ "filter": message.subject }))
            })
            .await
    }

    fn entry(&self, message: &Stored) -> Entry {
        let operation = operation(message);
        Entry {
            key: message.subject.strip_prefix(&self.read).unwrap_or(&message.subject).to_owned(),
            payload: Some(STANDARD.encode(&message.data)),
            last_update: DateTime::parse_from_rfc3339(&message.time)
                .map(|time| time.to_rfc3339_opts(SecondsFormat::Secs, true))
                .unwrap_or_default(),
            operation,
            revision: message.seq,
            is_deleted: operation != PUT,
            history: None,
        }
    }
}

fn operation(message: &Stored) -> &'static str {
    let header = |name: &str| message.headers.get(name).and_then(|values| values.first()).map(String::as_str);
    match (header("KV-Operation"), header("Nats-Marker-Reason")) {
        (Some("DEL"), _) => DELETE,
        (Some("PURGE"), _) | (_, Some("MaxAge" | "Purge")) => PURGE,
        (_, Some("Remove")) => DELETE,
        _ => PUT,
    }
}

fn check_key(key: &str) -> Result<(), NatsError> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || "-/_=.".contains(c);
    if key.is_empty() || key.starts_with('.') || key.ends_with('.') || !key.chars().all(allowed) {
        return Err(NatsError::Other(format!("clé invalide : « {key} »")));
    }
    Ok(())
}

pub fn check_bucket(name: &str) -> Result<(), NatsError> {
    check_name("bucket", name)?;
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) {
        return Err(NatsError::Other(format!("nom de bucket invalide : « {name} »")));
    }
    Ok(())
}

pub fn bare<'a>(name: &'a str, prefix: &str) -> &'a str {
    name.strip_prefix(prefix).unwrap_or(name)
}

/// Le nom du bucket, sans le préfixe de son stream.
pub fn bare_name<'a>(info: &'a Value, prefix: &str) -> &'a str {
    bare(config_name(info), prefix)
}

pub fn state(info: &Value, config: Value) -> Value {
    let stream = &info["config"];
    json!({
        "bucket": bare_name(info, PREFIX),
        "values": info["state"]["messages"],
        "history": stream["max_msgs_per_subject"],
        "ttl": number(stream, "max_age"),
        "backing_store": "JetStream",
        "bytes": info["state"]["bytes"],
        "compressed": is_compressed(stream),
        "config": config,
    })
}

/// La configuration du bucket déduite de celle de son stream.
pub fn config_of(info: &Value) -> Value {
    let stream = &info["config"];
    compact(json!({
        "bucket": bare_name(info, PREFIX),
        "description": stream["description"],
        "max_value_size": number(stream, "max_msg_size"),
        "history": stream["max_msgs_per_subject"],
        "ttl": number(stream, "max_age"),
        "max_bytes": number(stream, "max_bytes"),
        "storage": stream["storage"],
        "num_replicas": stream["num_replicas"],
        "placement": stream["placement"],
        "republish": stream["republish"],
        "mirror": stream["mirror"],
        "sources": stream["sources"],
        "compression": is_compressed(stream),
        "metadata": stream["metadata"],
        "limit_marker_ttl": stream["subject_delete_marker_ttl"],
    }))
}

/// Le stream qui porte un bucket, selon l'ADR-8 de NATS.
pub fn stream_config(bucket: &Value) -> Result<Value, NatsError> {
    let name = bucket["bucket"].as_str().unwrap_or_default();
    check_bucket(name)?;
    let history = number(bucket, "history").max(1);
    if history > MAX_HISTORY {
        return Err(NatsError::Other(format!("l'historique est limité à {MAX_HISTORY} versions")));
    }
    let ttl = number(bucket, "ttl");
    let marker_ttl = number(bucket, "limit_marker_ttl");
    let mut config = compact(json!({
        "name": format!("{PREFIX}{name}"),
        "description": bucket["description"],
        "max_msgs_per_subject": history,
        "max_bytes": or_unlimited(number(bucket, "max_bytes")),
        "max_age": ttl,
        "max_msg_size": or_unlimited(number(bucket, "max_value_size")),
        "max_msgs": -1,
        "max_consumers": -1,
        "storage": bucket["storage"].as_str().filter(|s| !s.is_empty()).unwrap_or("file"),
        "retention": "limits",
        "discard": "new",
        "num_replicas": number(bucket, "num_replicas").max(1),
        "placement": bucket["placement"],
        "republish": bucket["republish"],
        "duplicate_window": if ttl > 0 { ttl.min(DUPLICATE_WINDOW) } else { DUPLICATE_WINDOW },
        "allow_rollup_hdrs": true,
        "deny_delete": true,
        "allow_direct": true,
        "compression": if bucket["compression"] == true { "s2" } else { "none" },
        "metadata": bucket["metadata"],
    }));
    if marker_ttl > 0 {
        config["allow_msg_ttl"] = true.into();
        config["subject_delete_marker_ttl"] = marker_ttl.into();
    }
    if bucket["mirror"].is_object() {
        config["mirror"] = kv_source(&bucket["mirror"]);
        config["mirror_direct"] = true.into();
    } else {
        if let Some(sources) = bucket["sources"].as_array().filter(|sources| !sources.is_empty()) {
            config["sources"] = sources
                .iter()
                .map(|source| {
                    let mut source = kv_source(source);
                    let origin = bare(source["name"].as_str().unwrap_or_default(), PREFIX).to_owned();
                    if source["subject_transforms"].is_null() {
                        source["subject_transforms"] =
                            json!([{ "src": format!("$KV.{origin}.>"), "dest": format!("$KV.{name}.>") }]);
                    }
                    source
                })
                .collect();
        }
        config["subjects"] = json!([format!("$KV.{name}.>")]);
    }
    Ok(config)
}

fn kv_source(source: &Value) -> Value {
    let mut source = source.clone();
    let name = source["name"].as_str().unwrap_or_default();
    if !name.starts_with(PREFIX) {
        source["name"] = format!("{PREFIX}{name}").into();
    }
    source
}

pub fn number(value: &Value, key: &str) -> i64 {
    value[key].as_i64().unwrap_or_default()
}

pub fn or_unlimited(limit: i64) -> i64 {
    if limit == 0 { -1 } else { limit }
}

pub fn is_compressed(stream: &Value) -> bool {
    stream["compression"].as_str().is_some_and(|algorithm| algorithm != "none" && !algorithm.is_empty())
}

/// Retire les champs `null` : JetStream refuse ce qu'il ne connaît pas.
pub fn compact(mut value: Value) -> Value {
    if let Some(fields) = value.as_object_mut() {
        fields.retain(|_, field| !field.is_null());
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_defaults_follow_the_specification() {
        let config = stream_config(&json!({ "bucket": "mûr" }));
        assert!(config.is_err(), "les accents sont refusés");
        let config = stream_config(&json!({ "bucket": "recolte" })).unwrap();
        assert_eq!(config["name"], "KV_recolte");
        assert_eq!(config["subjects"], json!(["$KV.recolte.>"]));
        assert_eq!(config["max_msgs_per_subject"], 1);
        assert_eq!(config["max_bytes"], -1);
        assert_eq!(config["deny_delete"], true);
        assert!(config.get("placement").is_none());
    }

    #[test]
    fn a_short_ttl_shortens_the_duplicate_window() {
        let config = stream_config(&json!({ "bucket": "b", "ttl": 5_000_000_000_i64 })).unwrap();
        assert_eq!(config["duplicate_window"], 5_000_000_000_i64);
    }

    #[test]
    fn sources_are_renamed_into_the_bucket() {
        let config = stream_config(&json!({ "bucket": "b", "sources": [{ "name": "autre" }] })).unwrap();
        assert_eq!(config["sources"][0]["name"], "KV_autre");
        assert_eq!(config["sources"][0]["subject_transforms"][0]["dest"], "$KV.b.>");
    }

    #[test]
    fn history_is_bounded() {
        assert!(stream_config(&json!({ "bucket": "b", "history": 65 })).is_err());
    }

    #[test]
    fn keys_are_checked() {
        for key in ["a", "a/b", "a.b-c_d=1"] {
            assert!(check_key(key).is_ok(), "{key}");
        }
        for key in ["", ".a", "a.", "a b", "a*", "é"] {
            assert!(check_key(key).is_err(), "{key}");
        }
    }
}
