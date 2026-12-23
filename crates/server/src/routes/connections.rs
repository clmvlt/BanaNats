use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
};
use serde::Deserialize;

use super::body;
use crate::{
    AppState,
    error::{ApiError, ApiResult},
    import::{self, Report},
    model::{Connection, Subscription},
    nats::pool::PoolError,
};

pub async fn list(State(app): State<AppState>) -> Json<Vec<Connection>> {
    Json(app.store.all())
}

pub async fn show(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Connection>> {
    find(&app, &id).map(Json)
}

pub fn find(app: &AppState, id: &str) -> ApiResult<Connection> {
    app.store.get(id).ok_or_else(|| ApiError::not_found("connexion inconnue"))
}

pub async fn create(State(app): State<AppState>, bytes: Bytes) -> ApiResult<Json<Connection>> {
    let connection: Connection = body(&bytes)?;
    save(&app, connection).await
}

pub async fn update(
    State(app): State<AppState>,
    Path(id): Path<String>,
    bytes: Bytes,
) -> ApiResult<Json<Connection>> {
    let connection: Connection = body(&bytes)?;
    let subscriptions = find(&app, &id)?.subscriptions;
    save(&app, Connection { id, subscriptions, ..connection }).await
}

/// La connexion est gardée même si le serveur la refuse : l'utilisateur la corrigera.
async fn save(app: &AppState, connection: Connection) -> ApiResult<Json<Connection>> {
    let connection = app.store.save(connection)?;
    match app.pool.refresh(&connection.id).await {
        Ok(()) => Ok(Json(connection)),
        Err(PoolError::Broken(reason)) => Err(ApiError::internal(reason)),
        Err(PoolError::Unknown) => Err(ApiError::not_found("connexion inconnue")),
    }
}

pub async fn remove(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<()> {
    app.store.delete(&id)?;
    app.pool.purge().await;
    Ok(())
}

#[derive(Deserialize)]
pub struct ImportRequest {
    path: String,
}

pub async fn import(State(app): State<AppState>, bytes: Bytes) -> ApiResult<Json<Report>> {
    let request: ImportRequest = body(&bytes)?;
    let report = import::import_dir(&app.store, &request.path)?;
    for connection in &report.connections {
        // une connexion injoignable n'empêche pas d'importer les autres
        if let Err(PoolError::Broken(reason)) = app.pool.refresh(&connection.id).await {
            tracing::warn!(connection = connection.name, "{reason}");
        }
    }
    Ok(Json(report))
}

pub async fn subscriptions(
    State(app): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Vec<Subscription>>> {
    Ok(Json(find(&app, &id)?.subscriptions))
}

pub async fn set_subscriptions(
    State(app): State<AppState>,
    Path(id): Path<String>,
    bytes: Bytes,
) -> ApiResult<Json<Vec<Subscription>>> {
    let connection = find(&app, &id)?;
    let subscriptions = body::<Option<Vec<Subscription>>>(&bytes)?.unwrap_or_default();
    Ok(Json(app.store.save(Connection { subscriptions, ..connection })?.subscriptions))
}
