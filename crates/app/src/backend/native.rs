use std::time::Duration;

use axum::{Router, body::Body, http};
use bananats_server::{
    AppState, live,
    nats::{jetstream::JetStream, objects::ObjectStore},
};
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tower::ServiceExt;

use super::{Failure, LiveChannel, MaybeSend, Method, PickedFile, Reply, Request, Source};

/// Attente avant de rouvrir un suivi interrompu.
const RETRY: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub struct Backend {
    app: AppState,
    router: Router,
    runtime: Handle,
}

impl Backend {
    pub fn new(app: AppState, runtime: Handle) -> Self {
        Self { router: bananats_server::router(app.clone()), app, runtime }
    }

    pub fn spawn(&self, work: impl Future<Output = ()> + MaybeSend + 'static) {
        self.runtime.spawn(work);
    }

    pub async fn sleep(duration: Duration) {
        tokio::time::sleep(duration).await;
    }

    pub async fn send(&self, request: Request) -> Reply<Vec<u8>> {
        let method = match request.method {
            Method::Get => http::Method::GET,
            Method::Post => http::Method::POST,
            Method::Delete => http::Method::DELETE,
        };
        let request = http::Request::builder()
            .method(method)
            .uri(&request.path)
            .body(Body::from(request.body))
            .map_err(|error| Failure::local(error.to_string()))?;
        let response = self.router.clone().oneshot(request).await.unwrap_or_else(|never| match never {});
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .map_err(|error| Failure::local(error.to_string()))?;
        if status.is_success() { Ok(body.to_vec()) } else { Err(Failure::from_reply(status.as_u16(), &body)) }
    }

    /// Ouvre un suivi, et le rouvre s'il s'interrompt. `wake` réveille l'affichage.
    pub fn follow(&self, id: &str, wake: impl Fn() + Send + 'static) -> LiveChannel {
        let (to_live, mut requests) = tokio::sync::mpsc::unbounded_channel::<Value>();
        let (to_ui, events) = std::sync::mpsc::channel();
        let (app, id) = (self.app.clone(), id.to_owned());
        self.runtime.spawn(async move {
            // la dernière demande de chaque sorte est rejouée après une interruption
            let mut wanted: Vec<Value> = Vec::new();
            loop {
                match live::follow(&app, &id).await {
                    Ok(mut live) => {
                        for request in &wanted {
                            let _ = live.requests.send(request.clone()).await;
                        }
                        loop {
                            tokio::select! {
                                request = requests.recv() => {
                                    let Some(request) = request else { return };
                                    wanted.retain(|known| known["type"] != request["type"]);
                                    wanted.push(request.clone());
                                    if live.requests.send(request).await.is_err() {
                                        break;
                                    }
                                }
                                event = live.events.recv() => {
                                    let Some(event) = event else { break };
                                    if to_ui.send(event).is_err() {
                                        return;
                                    }
                                    wake();
                                }
                            }
                        }
                    }
                    Err(error) => {
                        let payload = json!({ "status": "disconnected", "error": error.to_string() });
                        let event = json!({ "type": "connection_status", "payload": payload });
                        if to_ui.send(event).is_err() {
                            return;
                        }
                        wake();
                    }
                }
                tokio::time::sleep(RETRY).await;
                if requests.is_closed() {
                    return;
                }
            }
        });
        LiveChannel {
            send: Box::new(move |request| {
                let _ = to_live.send(request);
            }),
            events,
        }
    }

    async fn store<R, F>(&self, connection: &str, bucket: &str, work: F) -> Reply<R>
    where
        F: AsyncFnOnce(ObjectStore<'_>) -> Result<R, Failure>,
    {
        let failed = |error: &dyn std::fmt::Display| Failure { status: 500, message: error.to_string() };
        let client = self.app.pool.client(connection).await.map_err(|error| failed(&error))?;
        let js = JetStream::new(client);
        let store = ObjectStore::open(&js, bucket).await.map_err(|error| failed(&error))?;
        work(store).await
    }

    /// Envoie un fichier dans un object store sans le charger en mémoire.
    pub async fn upload(
        self,
        connection: String,
        bucket: String,
        name: String,
        file: PickedFile,
    ) -> Reply<()> {
        self.store(&connection, &bucket, async |store| {
            let written = match file.source {
                Source::Path(path) => {
                    let file = tokio::fs::File::open(&path)
                        .await
                        .map_err(|error| Failure::local(format!("fichier illisible : {error}")))?;
                    store.write(&name, file).await
                }
                Source::Bytes(bytes) => store.write(&name, &*bytes).await,
            };
            written.map_err(|error| Failure { status: 500, message: error.to_string() })
        })
        .await
    }

    /// Écrit un fichier du store à l'endroit choisi.
    pub async fn download(
        self,
        connection: String,
        bucket: String,
        name: String,
        target: Target,
    ) -> Reply<()> {
        self.store(&connection, &bucket, async |store| {
            save(&store, &name, &target).await.map_err(|error| Failure::local(error.to_string()))
        })
        .await
    }
}

pub type Target = std::path::PathBuf;

/// Demande où enregistrer un fichier.
pub async fn pick_target(name: String) -> Option<Target> {
    let file_name = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_owned();
    let file = rfd::AsyncFileDialog::new().set_file_name(file_name).save_file().await?;
    Some(file.path().to_owned())
}

/// Le fichier n'apparaît sous son nom qu'une fois complet.
async fn save(store: &ObjectStore<'_>, name: &str, target: &std::path::Path) -> anyhow::Result<()> {
    let mut partial = target.as_os_str().to_owned();
    partial.push(".partiel");
    let partial = std::path::PathBuf::from(partial);
    let copy = async {
        let mut content = store.read(name).await?;
        let mut file = tokio::fs::File::create(&partial).await?;
        tokio::io::copy(&mut content, &mut file).await?;
        file.sync_all().await?;
        tokio::fs::rename(&partial, target).await?;
        anyhow::Ok(())
    };
    let result = copy.await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&partial).await;
    }
    result
}

/// Laisse choisir un ou plusieurs fichiers.
pub async fn pick_files() -> Vec<PickedFile> {
    let files = rfd::AsyncFileDialog::new().pick_files().await.unwrap_or_default();
    let picked = |file: rfd::FileHandle| PickedFile {
        name: file.file_name(),
        source: Source::Path(file.path().to_owned()),
    };
    files.into_iter().map(picked).collect()
}

/// Les fichiers déposés sur la fenêtre. Les dossiers sont ignorés.
pub async fn read_dropped(files: Vec<eframe::egui::DroppedFileHandle>) -> Vec<PickedFile> {
    let paths = files.iter().map(|file| file.path().to_owned()).filter(|path| path.is_file());
    let named = paths.filter_map(|path| {
        let name = path.file_name()?.to_string_lossy().into_owned();
        Some(PickedFile { name, source: Source::Path(path) })
    });
    named.collect()
}
