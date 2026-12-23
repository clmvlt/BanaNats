use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
};
use chrono::DateTime;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{body, jetstream, streams::already_gone};
use crate::{
    AppState,
    error::{ApiError, ApiResult},
    nats::messages::{MessageView, Reader},
};

const DEFAULT_COUNT: i64 = 25;
const MAX_COUNT: u64 = 10_000;
const MAX_DELETIONS: usize = 1000;

#[derive(Deserialize)]
pub struct Window {
    /// Nombre de messages ; négatif : ceux qui précèdent `seq_start`.
    interval: Option<String>,
    seq_start: Option<String>,
    start_time: Option<String>,
    subjects: Option<String>,
}

fn integer<T: std::str::FromStr>(name: &str, text: Option<&String>) -> ApiResult<Option<T>> {
    text.filter(|text| !text.is_empty())
        .map(|text| text.parse().map_err(|_| ApiError::invalid(format!("{name} doit être un nombre entier"))))
        .transpose()
}

pub async fn list(
    State(app): State<AppState>,
    Path((id, stream)): Path<(String, String)>,
    Query(window): Query<Window>,
) -> ApiResult<Json<Vec<MessageView>>> {
    let count = integer::<i64>("interval", window.interval.as_ref())?.unwrap_or(DEFAULT_COUNT);
    let start = integer::<u64>("seq_start", window.seq_start.as_ref())?.filter(|seq| *seq > 0);
    let since = window
        .start_time
        .filter(|time| !time.is_empty())
        .map(|time| DateTime::parse_from_rfc3339(&time))
        .transpose()
        .map_err(|_| ApiError::invalid("start_time doit être une date RFC 3339"))?;
    let subjects: Vec<String> = window
        .subjects
        .iter()
        .flat_map(|subjects| subjects.split(','))
        .map(|subject| subject.trim().to_owned())
        .filter(|subject| !subject.is_empty())
        .collect();

    let js = jetstream(&app, &id).await?;
    let info = js.stream(&stream).await.map_err(ApiError::invalid)?;
    let state = |key: &str| info["state"][key].as_u64().unwrap_or_default();
    let (messages, first, last) = (state("messages"), state("first_seq"), state("last_seq"));
    if count == 0 || messages == 0 {
        return Ok(Json(Vec::new()));
    }
    let reader = Reader { js: &js, stream: &stream, subjects: &subjects };
    let wanted = count.unsigned_abs().min(MAX_COUNT) as usize;
    let found = match since {
        // à partir d'une date, on avance toujours dans le temps
        Some(since) => match reader.first_since(since, first, last).await? {
            Some(seq) => reader.forward(seq, last, wanted).await?,
            None => Vec::new(),
        },
        None if count > 0 => reader.forward(start.unwrap_or(first).max(first), last, wanted).await?,
        None => reader.backward(start.unwrap_or(last).min(last), first, wanted).await?,
    };
    Ok(Json(found.into_iter().map(MessageView::from).collect()))
}

pub async fn remove(
    State(app): State<AppState>,
    Path((id, stream, seq)): Path<(String, String, String)>,
) -> ApiResult<()> {
    let seq: u64 = seq.parse().map_err(|_| ApiError::invalid("seq doit être un nombre entier"))?;
    if seq == 0 {
        return Err(ApiError::invalid("seq doit être supérieur à zéro"));
    }
    let js = jetstream(&app, &id).await?;
    js.stream(&stream).await.map_err(ApiError::missing_or_internal)?;
    js.delete_message(&stream, seq).await.map_err(|error| match already_gone(&error) {
        true => ApiError::not_found("ce message n'existe plus"),
        false => ApiError::internal(error),
    })
}

#[derive(Deserialize)]
struct Batch {
    seqs: Vec<u64>,
}

#[derive(Default, Serialize)]
pub struct Deletions {
    deleted: Vec<u64>,
    failed: Vec<Failure>,
}

#[derive(Serialize)]
struct Failure {
    seq: u64,
    error: String,
}

pub async fn remove_many(
    State(app): State<AppState>,
    Path((id, stream)): Path<(String, String)>,
    bytes: Bytes,
) -> ApiResult<Json<Deletions>> {
    let batch: Batch = body(&bytes)?;
    if batch.seqs.is_empty() || batch.seqs.len() > MAX_DELETIONS || batch.seqs.contains(&0) {
        let reason = format!("seqs doit contenir de 1 à {MAX_DELETIONS} numéros supérieurs à zéro");
        return Err(ApiError::invalid(reason));
    }
    let js = jetstream(&app, &id).await?;
    let _: Value = js.stream(&stream).await.map_err(ApiError::missing_or_internal)?;
    let mut result = Deletions::default();
    for seq in batch.seqs {
        match js.delete_message(&stream, seq).await {
            Ok(()) => result.deleted.push(seq),
            Err(error) => result.failed.push(Failure { seq, error: error.to_string() }),
        }
    }
    Ok(Json(result))
}
