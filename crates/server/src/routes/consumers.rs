use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::DateTime;
use serde_json::Value;

use super::{body, jetstream};
use crate::{
    AppState,
    error::{ApiError, ApiResult},
    nats::kv::compact,
};

type OnStream = Path<(String, String)>;
type OnConsumer = Path<(String, String, String)>;

pub async fn list(State(app): State<AppState>, Path((id, stream)): OnStream) -> ApiResult<Json<Vec<Value>>> {
    let js = jetstream(&app, &id).await?;
    js.consumers(&stream).await.map(Json).map_err(ApiError::invalid)
}

pub async fn show(
    State(app): State<AppState>,
    Path((id, stream, consumer)): OnConsumer,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    js.consumer(&stream, &consumer).await.map(Json).map_err(ApiError::invalid)
}

pub async fn create(
    State(app): State<AppState>,
    Path((id, stream)): OnStream,
    bytes: Bytes,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    let config = compact(body(&bytes)?);
    js.write_consumer(&stream, config, "create").await.map(Json).map_err(ApiError::invalid)
}

pub async fn update(
    State(app): State<AppState>,
    Path((id, stream, consumer)): OnConsumer,
    bytes: Bytes,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    let current = js.consumer(&stream, &consumer).await.map_err(ApiError::invalid)?;
    let mut config: Value = compact(body(&bytes)?);
    if !config.is_object() {
        return Err(ApiError::invalid("la configuration doit être un objet"));
    }
    config["name"] = consumer.into();
    // le nom durable est figé : l'omettre voudrait dire le retirer, ce que NATS refuse
    match current["config"]["durable_name"].as_str() {
        Some(durable) => config["durable_name"] = durable.into(),
        None => drop(config.as_object_mut().and_then(|fields| fields.shift_remove("durable_name"))),
    }
    js.write_consumer(&stream, config, "update").await.map(Json).map_err(ApiError::invalid)
}

pub async fn remove(
    State(app): State<AppState>,
    Path((id, stream, consumer)): OnConsumer,
) -> ApiResult<StatusCode> {
    let js = jetstream(&app, &id).await?;
    js.delete_consumer(&stream, &consumer).await.map_err(|error| {
        if error.is_not_found() { ApiError::invalid(error) } else { ApiError::internal(error) }
    })?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn pause_or_resume(
    State(app): State<AppState>,
    Path((id, stream, consumer)): OnConsumer,
    bytes: Bytes,
) -> ApiResult<Json<Value>> {
    let request: Value = body(&bytes)?;
    let until = match request["action"].as_str() {
        Some("resume") => None,
        Some("pause") => {
            let until = request["pause_until"].as_str();
            let until = until.ok_or_else(|| ApiError::invalid("pause_until est obligatoire"))?;
            DateTime::parse_from_rfc3339(until)
                .map_err(|_| ApiError::invalid("pause_until doit être une date RFC 3339"))?;
            Some(until)
        }
        _ => return Err(ApiError::invalid("action doit valoir pause ou resume")),
    };
    let js = jetstream(&app, &id).await?;
    js.pause_consumer(&stream, &consumer, until).await?;
    Ok(Json(js.consumer(&stream, &consumer).await?))
}
