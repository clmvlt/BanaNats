use axum::{
    Json,
    extract::{Path, State},
    http::header,
    response::{IntoResponse, Response},
};

use crate::{
    AppState,
    error::{ApiError, ApiResult},
    schemas::{Schema, SchemaDir},
};

fn list(schemas: &SchemaDir) -> ApiResult<Json<Vec<Schema>>> {
    schemas.all().map(Json).map_err(ApiError::internal)
}

fn show(schemas: &SchemaDir, id: &str) -> ApiResult<Schema> {
    schemas.get(id).ok_or_else(|| ApiError::not_found("schéma introuvable"))
}

fn content(schemas: &SchemaDir, id: &str) -> ApiResult<Response> {
    let schema = show(schemas, id)?;
    let name = schema.name.replace(['"', '\\', '\r', '\n'], "_");
    let headers = [
        (header::CONTENT_TYPE, "text/plain; charset=utf-8".to_owned()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
    ];
    // un nom de fichier non ASCII n'a pas sa place dans l'en-tête : on s'en passe alors
    if name.is_ascii() {
        Ok((headers, schema.content).into_response())
    } else {
        Ok(schema.content.into_response())
    }
}

pub async fn list_proto(State(app): State<AppState>) -> ApiResult<Json<Vec<Schema>>> {
    list(&app.proto)
}

pub async fn show_proto(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Schema>> {
    show(&app.proto, &id).map(Json)
}

pub async fn proto_content(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Response> {
    content(&app.proto, &id)
}

pub async fn list_cddl(State(app): State<AppState>) -> ApiResult<Json<Vec<Schema>>> {
    list(&app.cddl)
}

pub async fn show_cddl(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Schema>> {
    show(&app.cddl, &id).map(Json)
}

pub async fn cddl_content(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Response> {
    content(&app.cddl, &id)
}
