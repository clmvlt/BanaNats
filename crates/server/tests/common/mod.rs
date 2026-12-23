//! Un serveur NATS et un moteur BanaNats neufs pour chaque test.
// chaque fichier de tests ne se sert que d'une partie de ces outils
#![allow(dead_code)]

use std::{
    net::TcpListener,
    path::PathBuf,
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

pub fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

/// `extra` complète la configuration (TLS, comptes…). Le binaire vient de
/// `NATS_SERVER`, ou du `PATH`.
pub fn start_nats(extra: &str) -> Nats {
    let dir = tempfile::tempdir().unwrap();
    let (port, monitoring) = (free_port(), free_port());
    let store = dir.path().join("jetstream").display().to_string().replace('\\', "/");
    let config = dir.path().join("nats.conf");
    std::fs::write(
        &config,
        format!(
            r#"
            host: 127.0.0.1
            port: {port}
            http: "127.0.0.1:{monitoring}"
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
    let nats = Nats { process, port, monitoring, _dir: dir };
    for _ in 0..100 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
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

pub fn open_app(desktop: bool) -> AppState {
    let demo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let settings = Settings {
        log_level: "error".into(),
        log_output: String::new(),
        db_path: ":memory:".into(),
        proto_schemas_path: demo.join("proto").display().to_string(),
        cddl_schemas_path: demo.join("cddl").display().to_string(),
        nats_cli_contexts: String::new(),
    };
    AppState::open(&settings, Policy { loopback: true, desktop }).unwrap()
}

impl Bench {
    pub async fn new() -> Self {
        let nats = start_nats("");
        let app = open_app(false);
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
}

pub fn base64(text: &str) -> String {
    use base64::{Engine, engine::general_purpose::STANDARD};
    STANDARD.encode(text)
}

pub fn column(list: &Value, key: &str) -> Vec<Value> {
    list.as_array().unwrap().iter().map(|item| item[key].clone()).collect()
}
