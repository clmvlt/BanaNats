//! Suivi en direct d'une connexion : état, messages des sujets écoutés, statistiques.
//! Un suivi échange des messages `{type, payload}` par deux canaux ; la route
//! WebSocket et l'application native s'y branchent de la même façon.

use std::sync::Arc;

use async_nats::Client;
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{SecondsFormat, Utc};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{
    sync::{mpsc, watch},
    task::{AbortHandle, JoinSet},
    time::MissedTickBehavior,
};

use crate::{
    AppState,
    metrics::{Collector, POLL_INTERVAL, Source},
    nats::{
        headers_from_nats,
        link::{Link, LinkState},
        pool::PoolError,
    },
};

/// Messages en attente d'envoi avant que NATS ne commence à en écarter.
const OUTBOX: usize = 1024;

pub struct Live {
    pub requests: mpsc::Sender<Value>,
    pub events: mpsc::Receiver<Value>,
}

/// Commence le suivi. Il s'arrête quand l'appelant lâche un des deux canaux, ou
/// quand la connexion est supprimée.
pub async fn follow(app: &AppState, id: &str) -> Result<Live, PoolError> {
    let links = app.pool.follow(id).await?;
    let (requests, inbox) = mpsc::channel(16);
    let (outbox, events) = mpsc::channel(OUTBOX);
    let session = Session {
        app: app.clone(),
        id: id.to_owned(),
        outbox,
        subjects: Vec::new(),
        client: None,
        tasks: JoinSet::new(),
        subscriptions: Vec::new(),
        metrics: None,
    };
    tokio::spawn(session.run(links, inbox));
    Ok(Live { requests, events })
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Incoming {
    r#type: String,
    payload: Value,
}

struct Session {
    app: AppState,
    id: String,
    outbox: mpsc::Sender<Value>,
    subjects: Vec<String>,
    client: Option<Client>,
    tasks: JoinSet<()>,
    subscriptions: Vec<AbortHandle>,
    metrics: Option<AbortHandle>,
}

impl Session {
    async fn run(mut self, mut links: watch::Receiver<Option<Arc<Link>>>, mut inbox: mpsc::Receiver<Value>) {
        let mut state = current_state(&links.borrow_and_update());
        let first = state.borrow_and_update().clone();
        self.apply(&first).await;
        loop {
            tokio::select! {
                request = inbox.recv() => match request {
                    Some(request) => self.handle(request).await,
                    None => return,
                },
                changed = links.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    // réglages modifiés : l'ancien lien est fermé, on suit le nouveau
                    state = current_state(&links.borrow_and_update());
                    let next = state.borrow_and_update().clone();
                    self.apply(&next).await;
                    if self.metrics.is_some() {
                        self.start_metrics();
                    }
                }
                Ok(()) = state.changed() => {
                    let next = state.borrow_and_update().clone();
                    self.apply(&next).await;
                }
                () = self.outbox.closed() => return,
                Some(_) = self.tasks.join_next(), if !self.tasks.is_empty() => {}
            }
        }
    }

    async fn apply(&mut self, state: &LinkState) {
        if !state.settled {
            return;
        }
        let same = match (&self.client, &state.client) {
            (Some(old), Some(new)) => Arc::ptr_eq(&old.statistics(), &new.statistics()),
            (old, new) => old.is_none() && new.is_none(),
        };
        if !same {
            self.client = state.client.clone();
            self.subscribe().await;
        }
        let status = if state.connected { "connected" } else { "disconnected" };
        self.send("connection_status", json!({ "status": status, "error": state.error })).await;
    }

    async fn handle(&mut self, request: Value) {
        let request: Incoming = serde_json::from_value(request).unwrap_or_default();
        match request.r#type.as_str() {
            "subscriptions_req" => {
                let subjects = request.payload["subjects"].as_array().cloned().unwrap_or_default();
                self.subjects = subjects
                    .iter()
                    .filter_map(|subject| subject.as_str().map(str::trim))
                    .filter(|subject| !subject.is_empty())
                    .map(str::to_owned)
                    .collect();
                self.subscribe().await;
            }
            "metrics_req" => {
                if request.payload["enabled"] == true {
                    self.start_metrics();
                } else if let Some(task) = self.metrics.take() {
                    task.abort();
                }
            }
            _ => self.error("type de demande inconnu").await,
        }
    }

    async fn subscribe(&mut self) {
        for task in self.subscriptions.drain(..) {
            task.abort();
        }
        let Some(client) = self.client.clone() else { return };
        for subject in self.subjects.clone() {
            let mut messages = match client.subscribe(subject.clone()).await {
                Ok(messages) => messages,
                Err(error) => {
                    self.error(&format!("écoute de {subject} impossible : {error}")).await;
                    continue;
                }
            };
            let outbox = self.outbox.clone();
            let task = self.tasks.spawn(async move {
                while let Some(message) = messages.next().await {
                    let event = json!({ "type": "nats_msg", "payload": {
                        "subject": message.subject.as_str(),
                        "payload": STANDARD.encode(&message.payload),
                        "seq_num": 0,
                        "received_at": Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
                        "headers": headers_from_nats(message.headers.as_ref()),
                    }});
                    if outbox.send(event).await.is_err() {
                        return;
                    }
                }
            });
            self.subscriptions.push(task);
        }
        // la demande doit être en place côté serveur avant de répondre à la suivante
        let _ = client.flush().await;
    }

    fn start_metrics(&mut self) {
        if let Some(task) = self.metrics.take() {
            task.abort();
        }
        let Some(connection) = self.app.store.get(&self.id) else { return };
        let outbox = self.outbox.clone();
        self.metrics = Some(self.tasks.spawn(async move {
            let source = match Source::open(&connection) {
                Ok(source) => source,
                Err(error) => {
                    let payload = json!({ "nats": {}, "error": format!("{error:#}") });
                    let _ = outbox.send(json!({ "type": "metrics_resp", "payload": payload })).await;
                    return;
                }
            };
            let mut collector = Collector::new(source);
            let mut clock = tokio::time::interval(POLL_INTERVAL);
            clock.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                clock.tick().await;
                let payload = collector.collect().await;
                if outbox.send(json!({ "type": "metrics_resp", "payload": payload })).await.is_err() {
                    return;
                }
            }
        }));
    }

    async fn error(&self, message: &str) {
        self.send("error", json!({ "error": message })).await;
    }

    async fn send(&self, kind: &str, payload: Value) {
        let _ = self.outbox.send(json!({ "type": kind, "payload": payload })).await;
    }
}

fn current_state(link: &Option<Arc<Link>>) -> watch::Receiver<LinkState> {
    match link {
        Some(link) => link.watch(),
        None => watch::channel(LinkState::default()).1,
    }
}
