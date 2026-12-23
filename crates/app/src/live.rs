//! Le suivi en direct des connexions que l'interface regarde.

use std::{cell::RefCell, collections::HashMap, sync::Arc};

use eframe::egui;
use serde_json::{Value, json};

use crate::backend::{Backend, LiveChannel};

/// Une connexion que plus rien n'affiche est quittée après ce délai.
const LINGER_SECONDS: f64 = 20.0;

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Status {
    #[default]
    Connecting,
    Connected,
    Disconnected(String),
}

struct Session {
    channel: LiveChannel,
    status: Status,
    watched: f64,
    metrics: Option<Arc<Value>>,
    metrics_error: String,
    metrics_asked: f64,
    metrics_on: bool,
}

pub struct Live {
    ctx: egui::Context,
    backend: Backend,
    sessions: RefCell<HashMap<String, Session>>,
}

#[derive(Default, Clone)]
pub struct Metrics {
    pub report: Option<Arc<Value>>,
    pub error: String,
}

impl Live {
    pub fn new(ctx: egui::Context, backend: Backend) -> Self {
        Self { ctx, backend, sessions: RefCell::default() }
    }

    /// L'état de la connexion, qui reste suivie tant qu'on la demande.
    pub fn status(&self, id: &str) -> Status {
        let now = self.now();
        let mut sessions = self.sessions.borrow_mut();
        let session = sessions.entry(id.to_owned()).or_insert_with(|| self.open(id, now));
        session.watched = now;
        session.status.clone()
    }

    /// L'état s'il est déjà connu, sans ouvrir de suivi.
    pub fn peek(&self, id: &str) -> Option<Status> {
        self.sessions.borrow().get(id).map(|session| session.status.clone())
    }

    /// Les statistiques du serveur, relevées seulement pendant qu'on les demande.
    pub fn metrics(&self, id: &str) -> Metrics {
        self.status(id);
        let now = self.now();
        let mut sessions = self.sessions.borrow_mut();
        let Some(session) = sessions.get_mut(id) else { return Metrics::default() };
        session.metrics_asked = now;
        if !session.metrics_on {
            session.metrics_on = true;
            (session.channel.send)(json!({ "type": "metrics_req", "payload": { "enabled": true } }));
        }
        Metrics { report: session.metrics.clone(), error: session.metrics_error.clone() }
    }

    /// Relève ce qui est arrivé. Rend les connexions qui viennent de se rétablir.
    pub fn pump(&self) -> Vec<String> {
        let now = self.now();
        let mut restored = Vec::new();
        let mut sessions = self.sessions.borrow_mut();
        sessions.retain(|_, session| now - session.watched < LINGER_SECONDS);
        for (id, session) in sessions.iter_mut() {
            if session.metrics_on && now - session.metrics_asked > 1.0 {
                session.metrics_on = false;
                session.metrics = None;
                (session.channel.send)(json!({ "type": "metrics_req", "payload": { "enabled": false } }));
            }
            while let Ok(event) = session.channel.events.try_recv() {
                let payload = &event["payload"];
                match event["type"].as_str() {
                    Some("connection_status") => {
                        let status = match payload["status"].as_str() {
                            Some("connected") => Status::Connected,
                            _ => {
                                let error = payload["error"].as_str().unwrap_or_default();
                                Status::Disconnected(error.to_owned())
                            }
                        };
                        let was_down = matches!(session.status, Status::Disconnected(_));
                        if was_down && status == Status::Connected {
                            restored.push(id.clone());
                        }
                        session.status = status;
                    }
                    Some("metrics_resp") => {
                        session.metrics_error = payload["error"].as_str().unwrap_or_default().to_owned();
                        if payload["nats"]["varz"].is_object() {
                            session.metrics = Some(Arc::new(payload["nats"].clone()));
                        }
                    }
                    _ => {}
                }
            }
        }
        restored
    }

    /// Oublie une connexion supprimée ou modifiée.
    pub fn reset(&self, id: &str) {
        self.sessions.borrow_mut().remove(id);
    }

    fn open(&self, id: &str, now: f64) -> Session {
        let ctx = self.ctx.clone();
        Session {
            channel: self.backend.follow(id, move || ctx.request_repaint()),
            status: Status::Connecting,
            watched: now,
            metrics: None,
            metrics_error: String::new(),
            metrics_asked: 0.0,
            metrics_on: false,
        }
    }

    fn now(&self) -> f64 {
        self.ctx.input(|input| input.time)
    }
}
