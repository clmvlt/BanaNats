//! L'API REST. Chaque route est décrite dans `docs/api.md`.

mod connections;
mod consumers;
mod exchange;
mod kv;
mod messages;
mod objects;
mod schemas;
mod streams;
mod ws;

use axum::{
    Json, Router,
    body::Bytes,
    extract::DefaultBodyLimit,
    http::StatusCode,
    routing::{delete, get, post},
};
use serde::de::DeserializeOwned;

use crate::{
    AppState, VERSION,
    error::{ApiError, ApiResult},
    nats::{jetstream::JetStream, pool::ClientError},
    update::{self, About},
};

const MAX_BODY: usize = 512 * 1024 * 1024;

pub fn router(app: AppState) -> Router {
    let stream = "/api/connection/{id}/stream";
    let bucket = "/api/connection/{id}/kv";
    let store = "/api/connection/{id}/obj";
    let on = |root: &str, path: &str| format!("{root}{path}");
    Router::new()
        .route("/health", get(|| async { StatusCode::OK }))
        .route("/api/about", get(about))
        .route("/api/connection", get(connections::list).post(connections::create))
        .route("/api/connection/import/nats-cli", post(connections::import))
        .route(
            "/api/connection/{id}",
            get(connections::show).post(connections::update).delete(connections::remove),
        )
        .route(
            "/api/connection/{id}/messages/subscription",
            get(connections::subscriptions).post(connections::set_subscriptions),
        )
        .route("/api/connection/{id}/messages/publish", post(exchange::publish))
        .route("/api/connection/{id}/request", post(exchange::request))
        .route(stream, get(streams::list).post(streams::create))
        .route(&on(stream, "/{stream}"), get(streams::show).post(streams::update).delete(streams::remove))
        .route(&on(stream, "/{stream}/purge"), post(streams::purge))
        .route(&on(stream, "/{stream}/consumer"), get(consumers::list).post(consumers::create))
        .route(
            &on(stream, "/{stream}/consumer/{consumer}"),
            get(consumers::show).post(consumers::update).delete(consumers::remove),
        )
        .route(&on(stream, "/{stream}/consumer/{consumer}/pause_resume"), post(consumers::pause_or_resume))
        .route(&on(stream, "/{stream}/messages"), get(messages::list))
        .route(&on(stream, "/{stream}/messages/delete"), post(messages::remove_many))
        .route(&on(stream, "/{stream}/messages/{seq}"), delete(messages::remove))
        .route(bucket, get(kv::list).post(kv::create))
        .route(&on(bucket, "/{bucket}"), get(kv::show).post(kv::update).delete(kv::remove))
        .route(&on(bucket, "/{bucket}/purge_deleted"), post(kv::purge_deleted))
        .route(&on(bucket, "/{bucket}/key"), get(kv::keys))
        .route(&on(bucket, "/{bucket}/key/{key}"), get(kv::show_key).post(kv::put_key).delete(kv::remove_key))
        .route(&on(bucket, "/{bucket}/key/{key}/purge"), post(kv::purge_key))
        .route(store, get(objects::list).post(objects::create))
        .route(&on(store, "/{bucket}"), get(objects::show).post(objects::update).delete(objects::remove))
        .route(&on(store, "/{bucket}/object"), get(objects::list_objects))
        .route(
            &on(store, "/{bucket}/object/{object}"),
            get(objects::show_object).post(objects::update_object).delete(objects::remove_object),
        )
        .route(&on(store, "/{bucket}/object/{object}/content"), get(objects::download).post(objects::upload))
        .route("/api/proto", get(schemas::list_proto))
        .route("/api/proto/{id}", get(schemas::show_proto))
        .route("/api/proto/{id}/content", get(schemas::proto_content))
        .route("/api/cddl", get(schemas::list_cddl))
        .route("/api/cddl/{id}", get(schemas::show_cddl))
        .route("/api/cddl/{id}/content", get(schemas::cddl_content))
        .route("/ws/sub", get(ws::upgrade))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(app)
}

async fn about() -> ApiResult<Json<About>> {
    Ok(Json(update::check(VERSION).await?))
}

/// Lit le corps sans exiger d'en-tête `Content-Type`.
fn body<T: DeserializeOwned>(bytes: &Bytes) -> ApiResult<T> {
    serde_json::from_slice(bytes).map_err(|error| ApiError::invalid(format!("corps illisible : {error}")))
}

async fn jetstream(app: &AppState, id: &str) -> ApiResult<JetStream> {
    match app.pool.client(id).await {
        Ok(client) => Ok(JetStream::new(client)),
        Err(ClientError::Unknown) => Err(ApiError::invalid("connexion inconnue")),
        Err(ClientError::Nats(error)) => Err(error.into()),
    }
}
