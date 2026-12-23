//! Le moteur joint par le réseau, depuis un navigateur.

use std::time::Duration;

use futures_channel::mpsc;
use futures_util::{FutureExt, SinkExt, StreamExt, future::Either};
use gloo_net::websocket::{Message, futures::WebSocket};
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Blob, FormData, HtmlAnchorElement};

use super::{Failure, LiveChannel, MaybeSend, Method, PickedFile, Reply, Request, Source};
use crate::services::path;

const RETRY: Duration = Duration::from_secs(2);

#[derive(Clone, Default)]
pub struct Backend;

fn unreachable(error: impl std::fmt::Display) -> Failure {
    Failure::local(format!("serveur BanaNats injoignable : {error}"))
}

fn refused(error: JsValue) -> Failure {
    Failure::local(error.as_string().unwrap_or_else(|| "refusé par le navigateur".into()))
}

async fn body(response: gloo_net::http::Response) -> Reply<Vec<u8>> {
    let content = response.binary().await.map_err(unreachable)?;
    if response.ok() { Ok(content) } else { Err(Failure::from_reply(response.status(), &content)) }
}

impl Backend {
    pub fn spawn(&self, work: impl Future<Output = ()> + MaybeSend + 'static) {
        wasm_bindgen_futures::spawn_local(work);
    }

    pub async fn sleep(duration: Duration) {
        gloo_timers::future::sleep(duration).await;
    }

    pub async fn send(&self, request: Request) -> Reply<Vec<u8>> {
        use gloo_net::http::Request as Http;
        let builder = match request.method {
            Method::Get => Http::get(&request.path),
            Method::Post => Http::post(&request.path),
            Method::Delete => Http::delete(&request.path),
        };
        let response = if request.body.is_empty() {
            builder.send().await
        } else {
            let request =
                builder.header("Content-Type", "application/json").body(request.body).map_err(unreachable)?;
            request.send().await
        };
        body(response.map_err(unreachable)?).await
    }

    /// Ouvre un suivi, et le rouvre s'il s'interrompt. `wake` réveille l'affichage.
    pub fn follow(&self, id: &str, wake: impl Fn() + Send + 'static) -> LiveChannel {
        let (to_live, mut requests) = mpsc::unbounded::<Value>();
        let (to_ui, events) = std::sync::mpsc::channel();
        let target = web_sys::window().map(|window| window.location()).map(|location| {
            let scheme = if location.protocol().as_deref() == Ok("https:") { "wss" } else { "ws" };
            format!("{scheme}://{}/ws/sub?id={id}", location.host().unwrap_or_default())
        });
        self.spawn(async move {
            let mut wanted: Vec<Value> = Vec::new();
            loop {
                if let Some(Ok(socket)) = target.as_deref().map(WebSocket::open) {
                    let (mut sink, mut source) = socket.split();
                    for request in &wanted {
                        let _ = sink.send(Message::Text(request.to_string())).await;
                    }
                    loop {
                        let next = futures_util::future::select(requests.next(), source.next()).await;
                        match next {
                            Either::Left((None, _)) => return,
                            Either::Left((Some(request), _)) => {
                                wanted.retain(|known| known["type"] != request["type"]);
                                wanted.push(request.clone());
                                if sink.send(Message::Text(request.to_string())).await.is_err() {
                                    break;
                                }
                            }
                            Either::Right((Some(Ok(Message::Text(text))), _)) => {
                                let event = serde_json::from_str(&text).unwrap_or_default();
                                if to_ui.send(event).is_err() {
                                    return;
                                }
                                wake();
                            }
                            Either::Right((Some(Ok(_)), _)) => {}
                            Either::Right(_) => break,
                        }
                    }
                }
                let payload =
                    json!({ "status": "disconnected", "error": "liaison avec le serveur BanaNats perdue" });
                if to_ui.send(json!({ "type": "connection_status", "payload": payload })).is_err() {
                    return;
                }
                wake();
                Self::sleep(RETRY).await;
                // l'onglet a pu se fermer pendant l'attente
                while let Some(request) = requests.next().now_or_never() {
                    let Some(request) = request else { return };
                    wanted.retain(|known| known["type"] != request["type"]);
                    wanted.push(request);
                }
            }
        });
        LiveChannel {
            send: Box::new(move |request| {
                let _ = to_live.unbounded_send(request);
            }),
            events,
        }
    }

    pub async fn upload(
        self,
        connection: String,
        bucket: String,
        name: String,
        file: PickedFile,
    ) -> Reply<()> {
        let Source::Bytes(bytes) = file.source;
        let form = FormData::new().map_err(refused)?;
        let content = js_sys::Array::of1(&js_sys::Uint8Array::from(&*bytes));
        let content = Blob::new_with_u8_array_sequence(&content).map_err(refused)?;
        form.append_with_blob_and_filename("payload", &content, &file.name).map_err(refused)?;
        let target = path(&connection, &["obj", &bucket, "object", &name, "content"]);
        let request = gloo_net::http::Request::post(&target).body(form).map_err(unreachable)?;
        body(request.send().await.map_err(unreachable)?).await.map(drop)
    }

    /// Le navigateur se charge du téléchargement et de l'endroit où ranger le fichier.
    pub async fn download(self, connection: String, bucket: String, name: String, (): Target) -> Reply<()> {
        let document = web_sys::window().and_then(|window| window.document());
        let link = document.and_then(|document| document.create_element("a").ok());
        let link = link.and_then(|link| link.dyn_into::<HtmlAnchorElement>().ok());
        let link = link.ok_or_else(|| Failure::local("page inaccessible"))?;
        link.set_href(&path(&connection, &["obj", &bucket, "object", &name, "content"]));
        link.set_download(name.rsplit('/').next().unwrap_or(&name));
        link.click();
        Ok(())
    }
}

pub type Target = ();

pub async fn pick_target(_name: String) -> Option<Target> {
    Some(())
}

/// Laisse choisir un ou plusieurs fichiers.
pub async fn pick_files() -> Vec<PickedFile> {
    let mut picked = Vec::new();
    for file in rfd::AsyncFileDialog::new().pick_files().await.unwrap_or_default() {
        picked.push(PickedFile { name: file.file_name(), source: Source::Bytes(file.read().await.into()) });
    }
    picked
}

/// Les fichiers déposés sur la page.
pub async fn read_dropped(files: Vec<eframe::egui::DroppedFileHandle>) -> Vec<PickedFile> {
    let mut picked = Vec::new();
    for file in files {
        let name = file.path().to_string_lossy().into_owned();
        if let Ok(bytes) = file.bytes_async().await {
            picked.push(PickedFile { name, source: Source::Bytes(bytes.into()) });
        }
    }
    picked
}
