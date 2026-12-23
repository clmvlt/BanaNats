use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::Value;

use super::{body, jetstream};
use crate::{
    AppState,
    error::{ApiError, ApiResult},
    model::nullable,
    nats::{
        jetstream::JetStream,
        kv::{self, Bucket, Entry},
    },
};

type OnBucket = Path<(String, String)>;
type OnKey = Path<(String, String, String)>;

async fn open<'a>(js: &'a JetStream, name: &str) -> ApiResult<Bucket<'a>> {
    Bucket::open(js, name).await.map_err(ApiError::missing_or_internal)
}

pub async fn list(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Vec<Value>>> {
    let streams = jetstream(&app, &id).await?.streams_named(kv::PREFIX, "$KV.*.>").await?;
    Ok(Json(streams.iter().map(|info| kv::state(info, Value::Null)).collect()))
}

pub async fn show(State(app): State<AppState>, Path((id, bucket)): OnBucket) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    let bucket = open(&js, &bucket).await?;
    Ok(Json(kv::state(&bucket.info, kv::config_of(&bucket.info))))
}

pub async fn create(
    State(app): State<AppState>,
    Path(id): Path<String>,
    bytes: Bytes,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    let info = js.create_stream(kv::stream_config(&body(&bytes)?)?).await?;
    Ok(Json(kv::state(&info, kv::config_of(&info))))
}

pub async fn update(
    State(app): State<AppState>,
    Path((id, bucket)): OnBucket,
    bytes: Bytes,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    open(&js, &bucket).await?;
    let mut config: Value = body(&bytes)?;
    if !config.is_object() {
        return Err(ApiError::invalid("la configuration doit être un objet"));
    }
    config["bucket"] = bucket.into();
    let info = js.update_stream(kv::stream_config(&config)?).await?;
    Ok(Json(kv::state(&info, kv::config_of(&info))))
}

pub async fn remove(State(app): State<AppState>, Path((id, bucket)): OnBucket) -> ApiResult<()> {
    let js = jetstream(&app, &id).await?;
    let name = format!("{}{bucket}", kv::PREFIX);
    js.delete_stream(&name).await.map_err(ApiError::missing_or_internal)
}

pub async fn purge_deleted(
    State(app): State<AppState>,
    Path((id, bucket)): OnBucket,
) -> ApiResult<StatusCode> {
    let js = jetstream(&app, &id).await?;
    open(&js, &bucket).await?.purge_deleted().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn keys(State(app): State<AppState>, Path((id, bucket)): OnBucket) -> ApiResult<Json<Vec<Entry>>> {
    let js = jetstream(&app, &id).await?;
    Ok(Json(open(&js, &bucket).await?.entries().await?))
}

pub async fn show_key(State(app): State<AppState>, Path((id, bucket, key)): OnKey) -> ApiResult<Json<Entry>> {
    let js = jetstream(&app, &id).await?;
    let entry = open(&js, &bucket).await?.history(&key).await?;
    entry.map(Json).ok_or_else(|| ApiError::not_found("clé introuvable"))
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PutRequest {
    #[serde(deserialize_with = "nullable")]
    payload: String,
    #[serde(deserialize_with = "nullable")]
    ttl: i64,
}

pub async fn put_key(
    State(app): State<AppState>,
    Path((id, bucket, key)): OnKey,
    bytes: Bytes,
) -> ApiResult<Json<Entry>> {
    let request: PutRequest = body(&bytes)?;
    let value =
        STANDARD.decode(&request.payload).map_err(|_| ApiError::invalid("contenu base64 invalide"))?;
    let js = jetstream(&app, &id).await?;
    Ok(Json(open(&js, &bucket).await?.put(&key, value, request.ttl).await?))
}

pub async fn remove_key(
    State(app): State<AppState>,
    Path((id, bucket, key)): OnKey,
) -> ApiResult<StatusCode> {
    let js = jetstream(&app, &id).await?;
    open(&js, &bucket).await?.delete(&key).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn purge_key(State(app): State<AppState>, Path((id, bucket, key)): OnKey) -> ApiResult<StatusCode> {
    let js = jetstream(&app, &id).await?;
    open(&js, &bucket).await?.purge(&key).await?;
    Ok(StatusCode::NO_CONTENT)
}
