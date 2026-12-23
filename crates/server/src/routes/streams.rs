use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{body, jetstream};
use crate::{
    AppState,
    error::{ApiError, ApiResult},
    nats::{NatsError, jetstream::JetStream, kv::compact},
};

pub async fn list(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Vec<Value>>> {
    Ok(Json(jetstream(&app, &id).await?.streams().await?))
}

pub async fn show(
    State(app): State<AppState>,
    Path((id, stream)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    js.stream_with_subjects(&stream).await.map(Json).map_err(ApiError::invalid)
}

pub async fn create(
    State(app): State<AppState>,
    Path(id): Path<String>,
    bytes: Bytes,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    js.create_stream(compact(body(&bytes)?)).await.map(Json).map_err(ApiError::invalid)
}

pub async fn update(
    State(app): State<AppState>,
    Path((id, _)): Path<(String, String)>,
    bytes: Bytes,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    js.update_stream(compact(body(&bytes)?)).await.map(Json).map_err(ApiError::invalid)
}

pub async fn remove(
    State(app): State<AppState>,
    Path((id, stream)): Path<(String, String)>,
) -> ApiResult<()> {
    let js = jetstream(&app, &id).await?;
    js.delete_stream(&stream).await.map_err(ApiError::invalid)
}

/// Un champ mal orthographié ne doit pas transformer une purge ciblée en purge totale.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct PurgeRequest {
    seq: Option<u64>,
    keep: Option<u64>,
    subject: Option<String>,
    last: Option<u64>,
}

impl PurgeRequest {
    fn parse(bytes: &Bytes) -> ApiResult<Self> {
        if bytes.iter().all(u8::is_ascii_whitespace) {
            return Ok(Self::default());
        }
        let request = body::<Option<Self>>(bytes)?.unwrap_or_default();
        let refused = if [request.seq, request.keep, request.last].contains(&Some(0)) {
            "seq, keep et last doivent être supérieurs à zéro"
        } else if request.subject.as_deref() == Some("") {
            "subject ne peut pas être vide"
        } else if request.last.is_some()
            && (request.seq.is_some() || request.keep.is_some() || request.subject.is_some())
        {
            "last ne se combine avec aucune autre option"
        } else if request.seq.is_some() && request.keep.is_some() {
            "seq et keep s'excluent"
        } else {
            return Ok(request);
        };
        Err(ApiError::invalid(refused))
    }
}

pub async fn purge(
    State(app): State<AppState>,
    Path((id, stream)): Path<(String, String)>,
    bytes: Bytes,
) -> ApiResult<StatusCode> {
    let request = PurgeRequest::parse(&bytes)?;
    let js = jetstream(&app, &id).await?;
    if let Some(count) = request.last {
        purge_last(&js, &stream, count).await?;
        return Ok(StatusCode::NO_CONTENT);
    }
    let mut options = Map::new();
    if let Some(seq) = request.seq {
        options.insert("seq".into(), seq.into());
    }
    if let Some(keep) = request.keep {
        options.insert("keep".into(), keep.into());
    }
    if let Some(subject) = request.subject {
        options.insert("filter".into(), subject.into());
    }
    js.stream(&stream).await.map_err(ApiError::invalid)?;
    js.purge(&stream, options.into()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Supprime les `count` messages les plus récents. NATS ne sait purger que le début
/// d'un stream : on efface donc un par un, à partir de l'état relevé au départ, pour ne
/// jamais toucher aux messages arrivés entre-temps.
async fn purge_last(js: &JetStream, stream: &str, count: u64) -> ApiResult<()> {
    let info = js.stream(stream).await.map_err(ApiError::invalid)?;
    let state = |key: &str| info["state"][key].as_u64().unwrap_or_default();
    let (messages, first, last) = (state("messages"), state("first_seq"), state("last_seq"));
    if count >= messages {
        js.purge(stream, json!({ "seq": last + 1 })).await?;
        return Ok(());
    }
    let mut left = count;
    let mut seq = last;
    while left > 0 && seq >= first.max(1) {
        match js.delete_message(stream, seq).await {
            Ok(()) => left -= 1,
            Err(error) if already_gone(&error) => {}
            Err(error) => return Err(error.into()),
        }
        seq -= 1;
    }
    Ok(())
}

/// NATS répond différemment selon que le message manque au milieu ou au début du stream.
pub fn already_gone(error: &NatsError) -> bool {
    matches!(error, NatsError::Api { description, .. }
        if description.ends_with("not found") || description.contains("no message found"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> ApiResult<PurgeRequest> {
        PurgeRequest::parse(&Bytes::copy_from_slice(text.as_bytes()))
    }

    #[test]
    fn an_empty_body_purges_everything() {
        for text in ["", "  ", "{}", "null", r#"{"seq":null,"keep":null,"subject":null}"#] {
            assert!(parse(text).is_ok(), "{text:?}");
        }
    }

    #[test]
    fn ambiguous_requests_never_become_a_full_purge() {
        for text in [
            r#"{"seq":0}"#,
            r#"{"keep":0}"#,
            r#"{"last":0}"#,
            r#"{"subject":""}"#,
            r#"{"sujet":"a"}"#,
            r#"{"seq":1,"keep":1}"#,
            r#"{"last":1,"subject":"a"}"#,
            r#"{"last":-1}"#,
            "[",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }
}
