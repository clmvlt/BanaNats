//! Ce que toutes les vues partagent.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::mpsc,
};

use chrono::{DateTime, Utc};
use eframe::egui;
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    backend::{self, Backend, Failure, MaybeSend, Reply, Request, Task},
    cache::Cache,
    live::Live,
    prefs::{Prefs, Storage},
};

const MAX_TOASTS: usize = 4;
const MAX_JOURNAL: usize = 1000;
/// Les préférences sont enregistrées une fois l'utilisateur au calme.
const SAVE_DELAY: f64 = 0.6;

pub type Cx = Rc<Services>;

pub struct Services {
    pub ctx: egui::Context,
    pub backend: Backend,
    pub cache: Cache,
    pub live: Live,
    pub prefs: RefCell<Prefs>,
    pub toasts: RefCell<Vec<Toast>>,
    pub journal: RefCell<Vec<JournalEntry>>,
    pub logo: egui::TextureHandle,
    storage: Storage,
    saved: RefCell<String>,
    changed_at: Cell<Option<f64>>,
    outcomes: (mpsc::Sender<Outcome>, mpsc::Receiver<Outcome>),
    moves: RefCell<Vec<Move>>,
}

/// Une demande de changement d'onglet, traitée en fin d'image.
pub enum Move {
    Open(Tab),
    Close(Tab),
}

/// Ce qu'un onglet montre.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Tab {
    pub kind: TabKind,
    #[serde(default)]
    pub connection: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabKind {
    Home,
    Connection,
    Publish,
    Streams,
    Stream,
    Buckets,
    Bucket,
    Stores,
    Store,
    Journal,
    Settings,
    About,
}

impl Tab {
    pub fn new(kind: TabKind, connection: impl Into<String>, name: impl Into<String>) -> Self {
        Self { kind, connection: connection.into(), name: name.into() }
    }

    pub fn alone(kind: TabKind) -> Self {
        Self::new(kind, "", "")
    }
}

pub struct Toast {
    pub text: String,
    pub detail: String,
    pub error: bool,
    pub until: f64,
}

#[derive(Debug, Clone)]
pub struct JournalEntry {
    pub time: DateTime<Utc>,
    pub connection: String,
    pub text: String,
    /// Vide si tout s'est bien passé.
    pub error: String,
}

/// Une action de l'utilisateur, et ce qu'il faudra en dire.
#[derive(Debug, Clone, Default)]
pub struct Act {
    pub connection: String,
    pub done: String,
    pub failed: String,
    /// Données à relire ensuite, désignées par le début de leur chemin.
    pub refresh: Vec<String>,
}

struct Outcome {
    act: Act,
    error: Option<Failure>,
}

impl Services {
    pub fn new(ctx: &egui::Context, backend: Backend, storage: Storage) -> Cx {
        let prefs = storage.load();
        prefs.theme.apply(ctx);
        Rc::new(Self {
            cache: Cache::new(ctx.clone(), backend.clone()),
            live: Live::new(ctx.clone(), backend.clone()),
            saved: RefCell::new(serde_json::to_string(&prefs).unwrap_or_default()),
            prefs: RefCell::new(prefs),
            toasts: RefCell::default(),
            journal: RefCell::default(),
            logo: load_logo(ctx),
            storage,
            changed_at: Cell::new(None),
            outcomes: mpsc::channel(),
            moves: RefCell::default(),
            ctx: ctx.clone(),
            backend,
        })
    }

    /// Lance une action en arrière-plan. Son issue est annoncée et notée au journal même
    /// si la vue qui l'a demandée a disparu entre-temps.
    pub fn act<T: MaybeSend + 'static>(
        &self,
        act: Act,
        work: impl Future<Output = Reply<T>> + MaybeSend + 'static,
    ) -> Task<Reply<T>> {
        let task = Task::new();
        let (result, outcomes, ctx) = (task.clone(), self.outcomes.0.clone(), self.ctx.clone());
        self.backend.spawn(async move {
            let reply = work.await;
            let error = reply.as_ref().err().cloned();
            result.finish(reply);
            let _ = outcomes.send(Outcome { act, error });
            ctx.request_repaint();
        });
        task
    }

    pub fn request<T: DeserializeOwned + Send + 'static>(
        &self,
        act: Act,
        request: Request,
    ) -> Task<Reply<T>> {
        let backend = self.backend.clone();
        self.act(act, async move { backend::read(&backend.send(request).await?) })
    }

    /// Un travail silencieux : pas d'annonce, pas de trace.
    pub fn quietly<T: MaybeSend + 'static>(
        &self,
        work: impl Future<Output = T> + MaybeSend + 'static,
    ) -> Task<T> {
        let task = Task::new();
        let (result, ctx) = (task.clone(), self.ctx.clone());
        self.backend.spawn(async move {
            result.finish(work.await);
            ctx.request_repaint();
        });
        task
    }

    /// À appeler au début de chaque image.
    pub fn begin(&self) {
        while let Ok(Outcome { act, error }) = self.outcomes.1.try_recv() {
            for prefix in &act.refresh {
                self.cache.refresh(prefix);
            }
            let detail = error.map(|failure| failure.message).unwrap_or_default();
            let text = if detail.is_empty() { act.done } else { act.failed };
            self.note(act.connection, text, detail);
        }
        for id in self.live.pump() {
            self.cache.refresh(&format!("/api/connection/{id}"));
        }
        let now = self.now();
        self.toasts.borrow_mut().retain(|toast| toast.until > now);
    }

    fn note(&self, connection: String, text: String, detail: String) {
        if text.is_empty() {
            return;
        }
        let failed = !detail.is_empty();
        let mut journal = self.journal.borrow_mut();
        journal.push(JournalEntry {
            time: Utc::now(),
            connection,
            text: text.clone(),
            error: detail.clone(),
        });
        if journal.len() > MAX_JOURNAL {
            journal.remove(0);
        }
        self.toast(text, detail, failed);
    }

    pub fn toast(&self, text: impl Into<String>, detail: impl Into<String>, error: bool) {
        let until = self.now() + if error { 9.0 } else { 4.0 };
        let mut toasts = self.toasts.borrow_mut();
        toasts.push(Toast { text: text.into(), detail: detail.into(), error, until });
        if toasts.len() > MAX_TOASTS {
            toasts.remove(0);
        }
        self.ctx.request_repaint();
    }

    pub fn copy(&self, text: impl Into<String>) {
        self.ctx.copy_text(text.into());
        self.toast("Copié", "", false);
    }

    /// À appeler à la fin de chaque image : enregistre les préférences si elles ont changé.
    pub fn end(&self) {
        let text = serde_json::to_string(&*self.prefs.borrow()).unwrap_or_default();
        if text == *self.saved.borrow() {
            self.changed_at.set(None);
            return;
        }
        let since = self.changed_at.get().unwrap_or_else(|| self.now());
        self.changed_at.set(Some(since));
        if self.now() - since < SAVE_DELAY {
            self.ctx.request_repaint_after(std::time::Duration::from_secs_f64(SAVE_DELAY));
            return;
        }
        self.save_now();
    }

    pub fn save_now(&self) {
        let text = serde_json::to_string(&*self.prefs.borrow()).unwrap_or_default();
        if text != *self.saved.borrow() {
            self.storage.write(&text);
            *self.saved.borrow_mut() = text;
        }
        self.changed_at.set(None);
    }

    pub fn open(&self, tab: Tab) {
        self.moves.borrow_mut().push(Move::Open(tab));
        self.ctx.request_repaint();
    }

    pub fn close(&self, tab: Tab) {
        self.moves.borrow_mut().push(Move::Close(tab));
        self.ctx.request_repaint();
    }

    pub fn take_moves(&self) -> Vec<Move> {
        self.moves.take()
    }

    pub fn now(&self) -> f64 {
        self.ctx.input(|input| input.time)
    }
}

fn load_logo(ctx: &egui::Context) -> egui::TextureHandle {
    let icon = logo();
    let size = [icon.width as usize, icon.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    ctx.load_texture(
        "logo",
        image,
        egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
    )
}

pub fn logo() -> egui::IconData {
    let mut image = png::Decoder::new(std::io::Cursor::new(include_bytes!("../assets/logo.png")));
    image.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
    let mut reader = image.read_info().expect("logo valide");
    let mut rgba = vec![0; reader.output_buffer_size().expect("logo de taille raisonnable")];
    let frame = reader.next_frame(&mut rgba).expect("logo valide");
    egui::IconData { rgba, width: frame.width, height: frame.height }
}

/// Tout ce qui ne peut pas figurer tel quel dans un segment de chemin.
const SEGMENT: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'&')
    .add(b'+')
    .add(b',')
    .add(b'/')
    .add(b':')
    .add(b';')
    .add(b'<')
    .add(b'=')
    .add(b'>')
    .add(b'?')
    .add(b'@')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

pub fn segment(text: &str) -> String {
    utf8_percent_encode(text, SEGMENT).to_string()
}

/// Assemble le chemin d'une ressource d'une connexion en échappant chaque nom.
pub fn path(connection: &str, parts: &[&str]) -> String {
    let mut path = format!("/api/connection/{}", segment(connection));
    for part in parts {
        path.push('/');
        path.push_str(&segment(part));
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_escaped_in_paths() {
        assert_eq!(path("c", &["kv", "b", "key", "a/b=1"]), "/api/connection/c/kv/b/key/a%2Fb%3D1");
        assert_eq!(segment("été"), "%C3%A9t%C3%A9");
    }
}
