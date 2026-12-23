//! Accès au moteur. L'application native l'appelle dans le même processus ; dans un
//! navigateur, les mêmes demandes passent par HTTP.

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod web;

use std::{
    fmt,
    sync::{Arc, Mutex},
};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

#[cfg(not(target_arch = "wasm32"))]
pub use native::{Backend, Target, pick_files, pick_target, read_dropped};
#[cfg(target_arch = "wasm32")]
pub use web::{Backend, Target, pick_files, pick_target, read_dropped};

/// `Send` partout sauf dans un navigateur, où tout se passe sur un seul fil.
#[cfg(not(target_arch = "wasm32"))]
pub trait MaybeSend: Send {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send> MaybeSend for T {}
#[cfg(target_arch = "wasm32")]
pub trait MaybeSend {}
#[cfg(target_arch = "wasm32")]
impl<T> MaybeSend for T {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Delete,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub body: Vec<u8>,
}

impl Request {
    pub fn get(path: impl Into<String>) -> Self {
        Self { method: Method::Get, path: path.into(), body: Vec::new() }
    }

    pub fn delete(path: impl Into<String>) -> Self {
        Self { method: Method::Delete, path: path.into(), body: Vec::new() }
    }

    pub fn post(path: impl Into<String>, body: &impl Serialize) -> Self {
        let body = serde_json::to_vec(body).unwrap_or_default();
        Self { method: Method::Post, path: path.into(), body }
    }

    pub fn post_empty(path: impl Into<String>) -> Self {
        Self { method: Method::Post, path: path.into(), body: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    /// Zéro quand le moteur n'a pas pu être joint.
    pub status: u16,
    pub message: String,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Failure {
    pub fn local(message: impl Into<String>) -> Self {
        Self { status: 0, message: message.into() }
    }

    fn from_reply(status: u16, body: &[u8]) -> Self {
        let detail = serde_json::from_slice::<Value>(body).ok();
        let message = detail
            .as_ref()
            .and_then(|detail| detail["error"].as_str())
            .map(str::to_owned)
            .filter(|message| !message.is_empty())
            .unwrap_or_else(|| format!("le moteur a répondu {status}"));
        Self { status, message }
    }
}

pub type Reply<T> = Result<T, Failure>;

/// Lit une réponse JSON ; un corps vide vaut `null`.
pub fn read<T: DeserializeOwned>(body: &[u8]) -> Reply<T> {
    let body = if body.is_empty() { b"null" } else { body };
    serde_json::from_slice(body).map_err(|error| Failure::local(format!("réponse illisible : {error}")))
}

/// Le résultat d'un travail en arrière-plan, à relever à chaque image.
pub struct Task<T>(Arc<Mutex<Option<T>>>);

impl<T> Clone for Task<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Default for Task<T> {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(None)))
    }
}

impl<T> Task<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn finish(&self, value: T) {
        *self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(value);
    }

    pub fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take()
    }
}

/// Un fichier choisi par l'utilisateur ou déposé sur la fenêtre.
#[derive(Debug, Clone)]
pub enum Source {
    #[cfg(not(target_arch = "wasm32"))]
    Path(std::path::PathBuf),
    Bytes(Arc<[u8]>),
}

#[derive(Debug, Clone)]
pub struct PickedFile {
    pub name: String,
    pub source: Source,
}

/// Les deux bouts d'un suivi en direct, vus de l'interface.
pub struct LiveChannel {
    pub send: Box<dyn Fn(Value)>,
    pub events: std::sync::mpsc::Receiver<Value>,
}
