//! Envoi d'un message, avec ou sans attente de réponse.

use std::time::Duration;

use async_nats::{Client, HeaderMap, client::RequestErrorKind};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};

use super::body;
use crate::{
    AppState,
    error::{ApiError, ApiResult},
    model::nullable,
    nats::{Headers, headers_from_nats, headers_to_nats, pool::ClientError},
};

const DEFAULT_TIMEOUT_MS: u64 = 2000;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Outgoing {
    #[serde(deserialize_with = "nullable")]
    subject: String,
    #[serde(deserialize_with = "nullable")]
    payload: String,
    #[serde(deserialize_with = "nullable")]
    headers: Headers,
    #[serde(deserialize_with = "nullable")]
    timeout_ms: u64,
}

struct Prepared {
    client: Client,
    subject: String,
    payload: Vec<u8>,
    headers: HeaderMap,
    timeout_ms: u64,
}

async fn prepare(app: &AppState, id: &str, bytes: &Bytes) -> ApiResult<Prepared> {
    let client = match app.pool.client(id).await {
        Ok(client) => client,
        Err(ClientError::Unknown) => return Err(ApiError::not_found("connexion inconnue")),
        Err(ClientError::Nats(error)) => return Err(error.into()),
    };
    let message: Outgoing = body(bytes)?;
    if message.subject.is_empty() || message.subject.contains(char::is_whitespace) {
        return Err(ApiError::internal("sujet invalide"));
    }
    Ok(Prepared {
        client,
        payload: STANDARD
            .decode(&message.payload)
            .map_err(|_| ApiError::invalid("contenu base64 invalide"))?,
        headers: headers_to_nats(&message.headers)?,
        subject: message.subject,
        timeout_ms: message.timeout_ms,
    })
}

pub async fn publish(State(app): State<AppState>, Path(id): Path<String>, bytes: Bytes) -> ApiResult<()> {
    let Prepared { client, subject, payload, headers, .. } = prepare(&app, &id, &bytes).await?;
    let sent = if headers.is_empty() {
        client.publish(subject, payload.into()).await
    } else {
        client.publish_with_headers(subject, headers, payload.into()).await
    };
    sent.map_err(ApiError::internal)?;
    client.flush().await.map_err(ApiError::internal)
}

pub async fn request(
    State(app): State<AppState>,
    Path(id): Path<String>,
    bytes: Bytes,
) -> ApiResult<Json<Value>> {
    let Prepared { client, subject, payload, headers, timeout_ms } = prepare(&app, &id, &bytes).await?;
    let timeout = Duration::from_millis(if timeout_ms > 0 { timeout_ms } else { DEFAULT_TIMEOUT_MS });
    let mut request = async_nats::Request::new().payload(payload.into()).timeout(Some(timeout));
    if !headers.is_empty() {
        request = request.headers(headers);
    }
    let reply = client.send_request(subject, request).await.map_err(|error| match error.kind() {
        RequestErrorKind::TimedOut => {
            ApiError::new(StatusCode::REQUEST_TIMEOUT, "aucune réponse dans le délai")
        }
        RequestErrorKind::NoResponders => ApiError::internal("aucun service n'écoute ce sujet"),
        _ => ApiError::internal(error),
    })?;
    Ok(Json(json!({
        "subject": reply.subject.as_str(),
        "payload": STANDARD.encode(&reply.payload),
        "headers": headers_from_nats(reply.headers.as_ref()),
    })))
}
