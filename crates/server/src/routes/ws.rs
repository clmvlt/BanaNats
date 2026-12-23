//! Le suivi en direct, exposé en WebSocket.

use axum::{
    extract::{
        Query, State,
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::Value;

use crate::{AppState, live, nats::pool::PoolError};

const BAD_REQUEST: u16 = 4422;
const UNKNOWN_CONNECTION: u16 = 4404;
const INTERNAL_ERROR: u16 = 4500;

#[derive(Deserialize)]
pub struct Target {
    #[serde(default)]
    id: String,
}

pub async fn upgrade(
    State(app): State<AppState>,
    Query(target): Query<Target>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade.on_upgrade(move |socket| relay(app, target.id, socket))
}

async fn relay(app: AppState, id: String, mut socket: WebSocket) {
    if id.is_empty() {
        return close(&mut socket, BAD_REQUEST, "le paramètre id est obligatoire").await;
    }
    let mut live = match live::follow(&app, &id).await {
        Ok(live) => live,
        Err(PoolError::Unknown) => return close(&mut socket, UNKNOWN_CONNECTION, "connexion inconnue").await,
        Err(PoolError::Broken(reason)) => return close(&mut socket, INTERNAL_ERROR, &reason).await,
    };
    let (mut sink, mut source) = socket.split();
    loop {
        tokio::select! {
            event = live.events.recv() => {
                let Some(event) = event else { break };
                if sink.send(Message::text(event.to_string())).await.is_err() {
                    break;
                }
            }
            message = source.next() => match message {
                Some(Ok(Message::Text(text))) => {
                    let request = serde_json::from_str(&text).unwrap_or(Value::Null);
                    if live.requests.send(request).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            }
        }
    }
    let gone = CloseFrame { code: UNKNOWN_CONNECTION, reason: "connexion supprimée".into() };
    let _ = sink.send(Message::Close(Some(gone))).await;
}

async fn close(socket: &mut WebSocket, code: u16, reason: &str) {
    // une trame de fermeture porte au plus 123 octets de texte
    let end = (0..=reason.len().min(123)).rev().find(|end| reason.is_char_boundary(*end));
    let reason = reason[..end.unwrap_or_default()].into();
    let _ = socket.send(Message::Close(Some(CloseFrame { code, reason }))).await;
}
