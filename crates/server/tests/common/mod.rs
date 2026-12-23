//! Un serveur NATS et un moteur BanaNats neufs pour chaque test.
// chaque fichier de tests ne se sert que d'une partie de ces outils
#![allow(dead_code)]

use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

use axum::{Router, body::Body, http::Request};
use bananats_server::{AppState, guard::Policy, settings::Settings};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

pub struct Nats {
    process: Child,
    pub port: u16,
    pub monitoring: u16,
    _dir: TempDir,
}

impl Drop for Nats {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Les ports que le serveur s'est attribués, une fois qu'il est prêt.
fn assigned_ports(dir: &Path) -> Option<(u16, u16)> {
    let mut files = std::fs::read_dir(dir).ok()?.flatten().map(|entry| entry.path());
    let file = files.find(|path| path.extension().is_some_and(|extension| extension == "ports"))?;
    let ports: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    let port = |kind: &str| ports[kind][0].as_str()?.rsplit(':').next()?.parse().ok();
    Some((port("nats")?, port("monitoring")?))
}

/// `extra` complète la configuration (TLS, comptes…). Le binaire vient de
/// `NATS_SERVER`, ou du `PATH`.
pub fn start_nats(extra: &str) -> Nats {
    let dir = tempfile::tempdir().unwrap();
    let place = |name: &str| dir.path().join(name).display().to_string().replace('\\', "/");
    let (store, ports) = (place("jetstream"), place(""));
    let config = dir.path().join("nats.conf");
    std::fs::write(
        &config,
        format!(
            r#"
            host: 127.0.0.1
            port: -1
            http: "127.0.0.1:-1"
            ports_file_dir: "{ports}"
            jetstream {{ store_dir: "{store}" }}
            system_account: SYS
            no_auth_user: app
            accounts {{
              SYS: {{ users: [ {{ user: admin, password: admin }} ] }}
              APP: {{ jetstream: enabled, users: [ {{ user: app, password: app }} ] }}
            }}
            {extra}
            "#
        ),
    )
    .unwrap();
    let binary = std::env::var("NATS_SERVER").unwrap_or_else(|_| "nats-server".into());
    let process = Command::new(&binary)
        .arg("-c")
        .arg(&config)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap_or_else(|error| {
            panic!("{binary} introuvable ({error}) : installez nats-server ou définissez NATS_SERVER")
        });
    let mut nats = Nats { process, port: 0, monitoring: 0, _dir: dir };
    for _ in 0..200 {
        if let Some((port, monitoring)) = assigned_ports(nats._dir.path()) {
            (nats.port, nats.monitoring) = (port, monitoring);
            return nats;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("nats-server n'a pas démarré");
}

pub struct Bench {
    pub app: AppState,
    pub router: Router,
    pub nats: Nats,
    /// Identifiant de la connexion au serveur de test.
    pub id: String,
}

pub fn open_app() -> AppState {
    let demo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let settings = Settings {
        log_level: "error".into(),
        log_output: String::new(),
        db_path: ":memory:".into(),
        proto_schemas_path: demo.join("proto").display().to_string(),
        cddl_schemas_path: demo.join("cddl").display().to_string(),
        nats_cli_contexts: String::new(),
    };
    AppState::open(&settings, Policy { loopback: true }).unwrap()
}

impl Bench {
    pub async fn new() -> Self {
        let nats = start_nats("");
        let app = open_app();
        let mut bench = Self { router: bananats_server::router(app.clone()), app, nats, id: String::new() };
        let host = format!("127.0.0.1:{}", bench.nats.port);
        let saved = bench.ok("POST /api/connection", json!({ "name": "test", "hosts": [host] })).await;
        bench.id = saved["id"].as_str().unwrap().to_owned();
        bench
    }

    /// `route` : « MÉTHODE chemin », où `~` désigne la connexion de test.
    pub async fn call(&self, route: &str, body: impl Into<Body>) -> (u16, Value) {
        let (method, path) = route.split_once(' ').unwrap();
        let path = path.replace('~', &format!("/api/connection/{}", self.id));
        let request = Request::builder().method(method).uri(path).body(body.into()).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = || Value::String(String::from_utf8_lossy(&bytes).into_owned());
        (status, serde_json::from_slice(&bytes).unwrap_or_else(|_| text()))
    }

    pub async fn status(&self, route: &str, body: Value) -> u16 {
        self.call(route, body.to_string()).await.0
    }

    pub async fn ok(&self, route: &str, body: Value) -> Value {
        let body = if body.is_null() { String::new() } else { body.to_string() };
        let (status, reply) = self.call(route, body).await;
        assert!(status < 300, "{route} : {status} {reply}");
        reply
    }

    pub async fn get(&self, path: &str) -> Value {
        self.ok(&format!("GET {path}"), Value::Null).await
    }

    pub async fn publish(&self, subject: &str, payload: &str) {
        let body = json!({ "subject": subject, "payload": base64(payload) });
        self.ok("POST ~/messages/publish", body).await;
    }

    /// Publie et attend que le stream ait enregistré le message.
    pub async fn store(&self, subject: &str, payload: &str) {
        self.store_raw(subject, &base64(payload)).await;
    }

    pub async fn store_raw(&self, subject: &str, payload: &str) {
        let receipt = self.ok("POST ~/request", json!({ "subject": subject, "payload": payload })).await;
        assert!(receipt["payload"].is_string(), "{receipt}");
    }
}

pub fn base64(text: &str) -> String {
    use base64::{Engine, engine::general_purpose::STANDARD};
    STANDARD.encode(text)
}

pub fn column(list: &Value, key: &str) -> Vec<Value> {
    list.as_array().unwrap().iter().map(|item| item[key].clone()).collect()
}
