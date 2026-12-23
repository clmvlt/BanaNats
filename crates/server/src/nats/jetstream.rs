//! Appels directs à l'API JetStream. Les réponses restent en JSON : rien de ce que
//! renvoie le serveur n'est perdu, même des champs plus récents que ce programme.

use std::time::Duration;

use async_nats::{Client, HeaderMap, client::RequestErrorKind, jetstream};
use axum::body::Bytes;
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::StreamExt;
use serde_json::{Map, Value, json};

use super::{Headers, NatsError, parse_header_block};

const TIMEOUT: Duration = Duration::from_secs(5);

const NO_MESSAGE_FOUND: u64 = 10037;

#[derive(Clone)]
pub struct JetStream {
    pub client: Client,
}

/// Un message lu dans un stream.
#[derive(Debug, Clone)]
pub struct Stored {
    pub subject: String,
    pub seq: u64,
    pub time: String,
    pub headers: Headers,
    pub data: Vec<u8>,
}

impl JetStream {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    pub async fn api(&self, action: &str, body: Option<Value>) -> Result<Value, NatsError> {
        let payload = body.map(|body| body.to_string()).unwrap_or_default();
        let reply = self.request(format!("$JS.API.{action}"), None, payload.into()).await?;
        let mut reply: Value = serde_json::from_slice(&reply).map_err(NatsError::other)?;
        if let Some(error) = reply.get("error") {
            return Err(api_error(error));
        }
        if let Some(fields) = reply.as_object_mut() {
            fields.shift_remove("type");
        }
        Ok(reply)
    }

    async fn request(
        &self,
        subject: String,
        headers: Option<HeaderMap>,
        payload: Bytes,
    ) -> Result<Bytes, NatsError> {
        let mut request = async_nats::Request::new().payload(payload).timeout(Some(TIMEOUT));
        if let Some(headers) = headers {
            request = request.headers(headers);
        }
        match self.client.send_request(subject, request).await {
            Ok(message) => Ok(message.payload),
            Err(error) => Err(match error.kind() {
                RequestErrorKind::TimedOut => NatsError::Timeout,
                RequestErrorKind::NoResponders => NatsError::NoResponders,
                _ => NatsError::other(error),
            }),
        }
    }

    /// Publie dans un stream et attend l'accusé ; renvoie le numéro du message.
    pub async fn store(
        &self,
        subject: String,
        headers: HeaderMap,
        payload: Vec<u8>,
    ) -> Result<u64, NatsError> {
        let reply = self.request(subject, Some(headers), payload.into()).await?;
        let reply: Value = serde_json::from_slice(&reply).map_err(NatsError::other)?;
        if let Some(error) = reply.get("error") {
            return Err(api_error(error));
        }
        Ok(reply["seq"].as_u64().unwrap_or_default())
    }

    /// Publie sans attendre : le futur renvoyé se termine à l'accusé du stream.
    pub async fn send(
        &self,
        subject: String,
        headers: HeaderMap,
        payload: Vec<u8>,
    ) -> Result<impl Future<Output = Result<(), NatsError>> + use<>, NatsError> {
        let ack = jetstream::new(self.client.clone())
            .publish_with_headers(subject, headers, payload.into())
            .await
            .map_err(NatsError::other)?;
        Ok(async move { ack.await.map(drop).map_err(NatsError::other) })
    }

    /// Parcourt toutes les pages d'une liste.
    async fn pages(&self, action: &str, key: &str, filter: Value) -> Result<Vec<Value>, NatsError> {
        let mut items = Vec::new();
        loop {
            let mut query = filter.clone();
            query["offset"] = items.len().into();
            let mut page = self.api(action, Some(query)).await?;
            let Value::Array(batch) = page[key].take() else { break };
            let total = page["total"].as_u64().unwrap_or_default() as usize;
            let received = batch.len();
            items.extend(batch);
            if received == 0 || items.len() >= total {
                break;
            }
        }
        Ok(items)
    }

    pub async fn streams(&self) -> Result<Vec<Value>, NatsError> {
        self.pages("STREAM.LIST", "streams", json!({})).await
    }

    /// Les streams d'un type interne (`KV_`, `OBJ_`), reconnus au préfixe de leur nom.
    pub async fn streams_named(&self, prefix: &str, subject: &str) -> Result<Vec<Value>, NatsError> {
        let mut streams = self.pages("STREAM.LIST", "streams", json!({ "subject": subject })).await?;
        streams.retain(|info| config_name(info).starts_with(prefix));
        Ok(streams)
    }

    pub async fn stream(&self, name: &str) -> Result<Value, NatsError> {
        check_name("stream", name)?;
        self.api(&format!("STREAM.INFO.{name}"), None).await
    }

    /// Comme [`Self::stream`], avec le nombre de messages par sujet dans `state.subjects`.
    pub async fn stream_with_subjects(&self, name: &str) -> Result<Value, NatsError> {
        check_name("stream", name)?;
        let action = format!("STREAM.INFO.{name}");
        let mut subjects = Map::new();
        loop {
            let query = json!({ "subjects_filter": ">", "offset": subjects.len() });
            let mut info = self.api(&action, Some(query)).await?;
            let total = info["total"].as_u64().unwrap_or_default() as usize;
            let page = match info["state"]["subjects"].take() {
                Value::Object(page) => page,
                _ => Map::new(),
            };
            let received = page.len();
            subjects.extend(page);
            if received > 0 && subjects.len() < total {
                continue;
            }
            let fields = info.as_object_mut().ok_or_else(|| NatsError::other("réponse inattendue"))?;
            for paging in ["total", "offset", "limit"] {
                fields.shift_remove(paging);
            }
            match subjects.is_empty() {
                true => drop(info["state"].as_object_mut().and_then(|s| s.shift_remove("subjects"))),
                false => info["state"]["subjects"] = subjects.into(),
            }
            return Ok(info);
        }
    }

    pub async fn create_stream(&self, config: Value) -> Result<Value, NatsError> {
        self.write_stream("CREATE", config).await
    }

    pub async fn update_stream(&self, config: Value) -> Result<Value, NatsError> {
        self.write_stream("UPDATE", config).await
    }

    async fn write_stream(&self, verb: &str, config: Value) -> Result<Value, NatsError> {
        let name = config["name"].as_str().unwrap_or_default().to_owned();
        check_name("stream", &name)?;
        let mut info = self.api(&format!("STREAM.{verb}.{name}"), Some(config)).await?;
        if let Some(fields) = info.as_object_mut() {
            fields.shift_remove("did_create");
        }
        Ok(info)
    }

    pub async fn delete_stream(&self, name: &str) -> Result<(), NatsError> {
        check_name("stream", name)?;
        self.api(&format!("STREAM.DELETE.{name}"), None).await.map(drop)
    }

    /// `options` : `filter`, `seq`, `keep`.
    pub async fn purge(&self, name: &str, options: Value) -> Result<(), NatsError> {
        check_name("stream", name)?;
        self.api(&format!("STREAM.PURGE.{name}"), Some(options)).await.map(drop)
    }

    pub async fn delete_message(&self, stream: &str, seq: u64) -> Result<(), NatsError> {
        self.api(&format!("STREAM.MSG.DELETE.{stream}"), Some(json!({ "seq": seq, "no_erase": true })))
            .await
            .map(drop)
    }

    /// `query` : `{seq}`, `{seq, next_by_subj}` ou `{last_by_subj}`. `None` si rien ne correspond.
    pub async fn message(&self, stream: &str, query: Value) -> Result<Option<Stored>, NatsError> {
        let reply = match self.api(&format!("STREAM.MSG.GET.{stream}"), Some(query)).await {
            Ok(reply) => reply,
            Err(NatsError::Api { err_code: NO_MESSAGE_FOUND, .. }) => return Ok(None),
            Err(error) => return Err(error),
        };
        let message = &reply["message"];
        let bytes =
            |key: &str| message[key].as_str().and_then(|text| STANDARD.decode(text).ok()).unwrap_or_default();
        Ok(Some(Stored {
            subject: message["subject"].as_str().unwrap_or_default().to_owned(),
            seq: message["seq"].as_u64().unwrap_or_default(),
            time: message["time"].as_str().unwrap_or_default().to_owned(),
            headers: parse_header_block(&bytes("hdrs")),
            data: bytes("data"),
        }))
    }

    /// Le dernier message de chaque sujet couvert par `filter`, dans l'ordre du stream.
    pub async fn last_per_subject(
        &self,
        stream: &str,
        filter: String,
        headers_only: bool,
    ) -> Result<Vec<Stored>, NatsError> {
        use jetstream::consumer::{DeliverPolicy, push::OrderedConfig};
        let config = OrderedConfig {
            deliver_subject: self.client.new_inbox(),
            filter_subject: filter,
            deliver_policy: DeliverPolicy::LastPerSubject,
            headers_only,
            ..Default::default()
        };
        let consumer = jetstream::new(self.client.clone())
            .get_stream_no_info(stream)
            .await
            .map_err(NatsError::other)?
            .create_consumer(config)
            .await
            .map_err(NatsError::other)?;
        let expected = consumer.cached_info().num_pending;
        let mut found = Vec::new();
        if expected == 0 {
            return Ok(found);
        }
        let mut messages = consumer.messages().await.map_err(NatsError::other)?;
        while let Some(message) = messages.next().await {
            let message = message.map_err(NatsError::other)?;
            let info = message.info().map_err(NatsError::other)?;
            let (seq, pending) = (info.stream_sequence, info.pending);
            let time = chrono::DateTime::from_timestamp(
                info.published.unix_timestamp(),
                info.published.nanosecond(),
            )
            .map(|time| time.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true))
            .unwrap_or_default();
            found.push(Stored {
                subject: message.subject.to_string(),
                seq,
                time,
                headers: super::headers_from_nats(message.headers.as_ref()),
                data: message.payload.to_vec(),
            });
            if pending == 0 {
                break;
            }
        }
        Ok(found)
    }

    pub async fn consumers(&self, stream: &str) -> Result<Vec<Value>, NatsError> {
        check_name("stream", stream)?;
        self.pages(&format!("CONSUMER.LIST.{stream}"), "consumers", json!({})).await
    }

    pub async fn consumer(&self, stream: &str, name: &str) -> Result<Value, NatsError> {
        check_name("stream", stream)?;
        check_name("consumer", name)?;
        self.api(&format!("CONSUMER.INFO.{stream}.{name}"), None).await
    }

    /// `action` : `create` refuse un consumer existant différent, `update` exige qu'il existe.
    pub async fn write_consumer(
        &self,
        stream: &str,
        mut config: Value,
        action: &str,
    ) -> Result<Value, NatsError> {
        check_name("stream", stream)?;
        let text = |key: &str| config[key].as_str().unwrap_or_default().to_owned();
        let (name, durable, filter) = (text("name"), text("durable_name"), text("filter_subject"));
        let name = match (name.is_empty(), durable.is_empty()) {
            (false, _) => name,
            (true, false) => durable,
            (true, true) => self.client.new_inbox().rsplit('.').next().unwrap_or_default().to_owned(),
        };
        check_name("consumer", &name)?;
        if !config.is_object() {
            return Err(NatsError::other("la configuration doit être un objet"));
        }
        config["name"] = name.clone().into();
        let mut target = format!("CONSUMER.CREATE.{stream}.{name}");
        if !filter.is_empty() {
            target = format!("{target}.{filter}");
        }
        let body = json!({ "stream_name": stream, "config": config, "action": action });
        self.api(&target, Some(body)).await
    }

    pub async fn delete_consumer(&self, stream: &str, name: &str) -> Result<(), NatsError> {
        check_name("stream", stream)?;
        check_name("consumer", name)?;
        self.api(&format!("CONSUMER.DELETE.{stream}.{name}"), None).await.map(drop)
    }

    /// Une date passée ou absente relance le consumer.
    pub async fn pause_consumer(
        &self,
        stream: &str,
        name: &str,
        until: Option<&str>,
    ) -> Result<(), NatsError> {
        check_name("stream", stream)?;
        check_name("consumer", name)?;
        let body = until.map_or_else(|| json!({}), |until| json!({ "pause_until": until }));
        self.api(&format!("CONSUMER.PAUSE.{stream}.{name}"), Some(body)).await.map(drop)
    }
}

pub fn config_name(info: &Value) -> &str {
    info["config"]["name"].as_str().unwrap_or_default()
}

/// Le nom fait partie du sujet de la requête : un caractère spécial viserait autre chose.
pub fn check_name(kind: &str, name: &str) -> Result<(), NatsError> {
    let forbidden = |c: char| c.is_whitespace() || c.is_control() || ".*>/\\".contains(c);
    if name.is_empty() || name.contains(forbidden) {
        return Err(NatsError::Other(format!("nom de {kind} invalide : « {name} »")));
    }
    Ok(())
}

fn api_error(error: &Value) -> NatsError {
    NatsError::Api {
        code: error["code"].as_u64().unwrap_or_default(),
        err_code: error["err_code"].as_u64().unwrap_or_default(),
        description: error["description"].as_str().unwrap_or("erreur inconnue").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_never_escape_the_request_subject() {
        assert!(check_name("stream", "commandes_2024").is_ok());
        for name in ["", "a.b", "a>", "*", "a b", "a/b", "a\\b", "a\nb"] {
            assert!(check_name("stream", name).is_err(), "{name:?}");
        }
    }
}
