use axum::{
    Json,
    body::{Body, Bytes},
    extract::{Multipart, Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
};
use futures_util::TryStreamExt;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
use serde_json::Value;
use tokio_util::io::{ReaderStream, StreamReader};

use super::{body, jetstream};
use crate::{
    AppState,
    error::{ApiError, ApiResult},
    nats::{
        jetstream::JetStream,
        objects::{self, ObjectStore},
    },
};

type OnStore = Path<(String, String)>;
type OnObject = Path<(String, String, String)>;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Listing {
    show_deleted: String,
}

impl Listing {
    fn deleted(&self) -> bool {
        self.show_deleted == "true"
    }
}

async fn open<'a>(js: &'a JetStream, name: &str) -> ApiResult<ObjectStore<'a>> {
    ObjectStore::open(js, name).await.map_err(ApiError::missing_or_internal)
}

async fn find(store: &ObjectStore<'_>, object: &str, listing: &Listing) -> ApiResult<Value> {
    let sheet = store.object(object, listing.deleted()).await?;
    sheet.ok_or_else(|| ApiError::not_found("fichier introuvable"))
}

pub async fn list(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Vec<Value>>> {
    let streams = jetstream(&app, &id).await?.streams_named(objects::PREFIX, "$O.*.C.>").await?;
    Ok(Json(streams.iter().map(|info| objects::state(info, Value::Null)).collect()))
}

pub async fn show(State(app): State<AppState>, Path((id, bucket)): OnStore) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    let store = open(&js, &bucket).await?;
    Ok(Json(objects::state(&store.info, objects::config_of(&store.info))))
}

pub async fn create(
    State(app): State<AppState>,
    Path(id): Path<String>,
    bytes: Bytes,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    let info = js.create_stream(objects::stream_config(&body(&bytes)?)?).await?;
    Ok(Json(objects::state(&info, objects::config_of(&info))))
}

pub async fn update(
    State(app): State<AppState>,
    Path((id, bucket)): OnStore,
    bytes: Bytes,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    let mut config: Value = body(&bytes)?;
    if !config.is_object() {
        return Err(ApiError::invalid("la configuration doit être un objet"));
    }
    config["bucket"] = bucket.into();
    let info =
        js.update_stream(objects::stream_config(&config)?).await.map_err(ApiError::missing_or_internal)?;
    Ok(Json(objects::state(&info, objects::config_of(&info))))
}

pub async fn remove(State(app): State<AppState>, Path((id, bucket)): OnStore) -> ApiResult<()> {
    let js = jetstream(&app, &id).await?;
    let name = format!("{}{bucket}", objects::PREFIX);
    js.delete_stream(&name).await.map_err(ApiError::missing_or_internal)
}

pub async fn list_objects(
    State(app): State<AppState>,
    Path((id, bucket)): OnStore,
    Query(listing): Query<Listing>,
) -> ApiResult<Json<Vec<Value>>> {
    let js = jetstream(&app, &id).await?;
    Ok(Json(open(&js, &bucket).await?.list(listing.deleted()).await?))
}

pub async fn show_object(
    State(app): State<AppState>,
    Path((id, bucket, object)): OnObject,
    Query(listing): Query<Listing>,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    find(&open(&js, &bucket).await?, &object, &listing).await.map(Json)
}

pub async fn update_object(
    State(app): State<AppState>,
    Path((id, bucket, object)): OnObject,
    Query(listing): Query<Listing>,
    bytes: Bytes,
) -> ApiResult<Json<Value>> {
    let js = jetstream(&app, &id).await?;
    let store = open(&js, &bucket).await?;
    let current = find(&store, &object, &listing).await?;
    let changes: Value = body(&bytes)?;
    Ok(Json(store.update(&object, current, &changes).await?))
}

pub async fn remove_object(
    State(app): State<AppState>,
    Path((id, bucket, object)): OnObject,
    Query(listing): Query<Listing>,
) -> ApiResult<()> {
    let js = jetstream(&app, &id).await?;
    let store = open(&js, &bucket).await?;
    let current = find(&store, &object, &listing).await?;
    Ok(store.delete(&object, current).await?)
}

pub async fn download(
    State(app): State<AppState>,
    Path((id, bucket, object)): OnObject,
) -> ApiResult<Response> {
    let js = jetstream(&app, &id).await?;
    let store = open(&js, &bucket).await?;
    find(&store, &object, &Listing::default()).await?;
    let content = store.read(&object).await?;
    let file = object.rsplit(['/', '\\']).next().unwrap_or(&object);
    let disposition = format!("attachment; filename*=UTF-8''{}", utf8_percent_encode(file, NON_ALPHANUMERIC));
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
        (header::CONTENT_LENGTH, content.info().size.to_string()),
        (header::CONTENT_DISPOSITION, disposition),
    ];
    Ok((headers, Body::from_stream(ReaderStream::new(content))).into_response())
}

/// Le fichier passe directement du réseau au store : sa taille n'est pas chargée en mémoire.
pub async fn upload(
    State(app): State<AppState>,
    Path((id, bucket, object)): OnObject,
    mut form: Multipart,
) -> ApiResult<()> {
    let js = jetstream(&app, &id).await?;
    let store = open(&js, &bucket).await?;
    while let Some(field) = form.next_field().await.map_err(ApiError::invalid)? {
        if field.name() == Some("payload") {
            let content = StreamReader::new(field.map_err(std::io::Error::other));
            return Ok(store.write(&object, Box::pin(content)).await?);
        }
    }
    Err(ApiError::invalid("le champ payload est obligatoire"))
}
