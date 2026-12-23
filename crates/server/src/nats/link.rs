//! Un lien vivant vers un serveur NATS : il se rétablit seul et dit pourquoi il est coupé.

use std::{path::PathBuf, sync::Arc, time::Duration};

use async_nats::{Client, ConnectOptions, Event};
use tokio::{
    sync::{mpsc, watch},
    task::JoinHandle,
};

use crate::model::{Auth, AuthMode, Connection, Tls};

const PING_INTERVAL: Duration = Duration::from_secs(2);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const RETRY_DELAY: Duration = Duration::from_secs(2);
/// Au-delà, le client abandonne et le lien repart d'une nouvelle connexion.
const QUICK_RECONNECTS: usize = 3;

#[derive(Clone, Default)]
pub struct LinkState {
    /// Vrai dès que la première tentative a abouti ou échoué.
    pub settled: bool,
    pub connected: bool,
    pub error: String,
    pub client: Option<Client>,
}

pub struct Link {
    state: watch::Receiver<LinkState>,
    supervisor: JoinHandle<()>,
}

impl Drop for Link {
    fn drop(&mut self) {
        self.supervisor.abort();
    }
}

impl Link {
    /// Vérifie la configuration, puis laisse une tâche de fond établir et garder la connexion.
    pub fn open(connection: &Connection) -> anyhow::Result<Self> {
        let auth = connection.active_auth().cloned().unwrap_or_default();
        Self::open_as(connection, &auth, connection.name.clone())
    }

    pub fn open_as(connection: &Connection, auth: &Auth, label: String) -> anyhow::Result<Self> {
        let plan = Plan {
            servers: server_urls(&connection.hosts)?,
            auth: auth.clone(),
            tls: connection.tls_auth.clone(),
            inbox_prefix: connection.inbox_prefix.trim().to_owned(),
            name: format!("bananats-{label}"),
        };
        plan.check()?;
        let (tx, state) = watch::channel(LinkState::default());
        let supervisor = tokio::spawn(supervise(Arc::new(plan), tx));
        Ok(Self { state, supervisor })
    }

    pub fn watch(&self) -> watch::Receiver<LinkState> {
        self.state.clone()
    }

    /// Attend l'issue de la première tentative de connexion.
    pub async fn settled(&self) -> LinkState {
        let mut state = self.state.clone();
        match state.wait_for(|state| state.settled).await {
            Ok(state) => state.clone(),
            Err(_) => LinkState { settled: true, error: "connexion fermée".into(), ..Default::default() },
        }
    }
}

struct Plan {
    servers: Vec<async_nats::ServerAddr>,
    auth: Auth,
    tls: Tls,
    inbox_prefix: String,
    name: String,
}

impl Plan {
    /// Repère les fichiers absents avant toute tentative : réessayer n'y changerait rien.
    fn check(&self) -> anyhow::Result<()> {
        let mut files = Vec::new();
        if self.tls.enabled {
            files.extend([&self.tls.ca_path, &self.tls.cert_path, &self.tls.key_path]);
            anyhow::ensure!(
                self.tls.cert_path.is_empty() == self.tls.key_path.is_empty(),
                "le certificat client et sa clé vont ensemble"
            );
        }
        if self.auth.mode == AuthMode::CredsFile {
            anyhow::ensure!(!self.auth.creds.is_empty(), "le chemin du fichier .creds est vide");
            files.push(&self.auth.creds);
        }
        for file in files.into_iter().filter(|file| !file.is_empty()) {
            std::fs::File::open(file)
                .map_err(|error| anyhow::anyhow!("fichier {file} illisible : {error}"))?;
        }
        if matches!(self.auth.mode, AuthMode::NKey | AuthMode::Jwt) {
            nkeys::KeyPair::from_seed(self.auth.n_key_seed.trim())
                .map_err(|error| anyhow::anyhow!("clé privée (seed) invalide : {error}"))?;
        }
        Ok(())
    }

    async fn options(&self) -> anyhow::Result<ConnectOptions> {
        let auth = &self.auth;
        let mut options = match auth.mode {
            AuthMode::None => ConnectOptions::new(),
            AuthMode::Token => ConnectOptions::with_token(auth.token.clone()),
            AuthMode::UserPassword => {
                ConnectOptions::with_user_and_password(auth.username.clone(), auth.password.clone())
            }
            AuthMode::NKey => ConnectOptions::with_nkey(auth.n_key_seed.trim().to_owned()),
            AuthMode::Jwt => {
                let key = Arc::new(nkeys::KeyPair::from_seed(auth.n_key_seed.trim())?);
                ConnectOptions::with_jwt(auth.jwt.trim().to_owned(), move |nonce| {
                    let key = key.clone();
                    async move { key.sign(&nonce).map_err(async_nats::AuthError::new) }
                })
            }
            // un jeton « bearer » suffit seul : rien à signer
            AuthMode::JwtBearer => {
                let jwt = auth.jwt.trim().to_owned();
                ConnectOptions::with_auth_callback(move |_nonce| {
                    let jwt = jwt.clone();
                    async move {
                        let mut auth = async_nats::Auth::new();
                        auth.jwt = Some(jwt);
                        Ok(auth)
                    }
                })
            }
            AuthMode::CredsFile => ConnectOptions::with_credentials_file(&auth.creds).await?,
        }
        .name(&self.name)
        .ping_interval(PING_INTERVAL)
        .connection_timeout(CONNECT_TIMEOUT)
        .max_reconnects(QUICK_RECONNECTS);
        if !self.inbox_prefix.is_empty() {
            options = options.custom_inbox_prefix(&self.inbox_prefix);
        }
        if self.tls.enabled {
            options = options.require_tls(true);
            if !self.tls.ca_path.is_empty() {
                options = options.add_root_certificates(PathBuf::from(&self.tls.ca_path));
            }
            if !self.tls.cert_path.is_empty() {
                options = options.add_client_certificate(
                    PathBuf::from(&self.tls.cert_path),
                    PathBuf::from(&self.tls.key_path),
                );
            }
            if self.tls.handshake_first {
                options = options.tls_first();
            }
        }
        Ok(options)
    }
}

fn server_urls(hosts: &[String]) -> anyhow::Result<Vec<async_nats::ServerAddr>> {
    let servers = hosts
        .iter()
        .map(|host| host.trim())
        .filter(|host| !host.is_empty())
        .map(|host| host.parse().map_err(|error| anyhow::anyhow!("adresse {host} invalide : {error}")))
        .collect::<Result<Vec<_>, _>>()?;
    anyhow::ensure!(!servers.is_empty(), "aucune adresse de serveur");
    Ok(servers)
}

async fn supervise(plan: Arc<Plan>, state: watch::Sender<LinkState>) {
    loop {
        let (events_tx, mut events) = mpsc::unbounded_channel();
        let attempt = async {
            let options = plan.options().await?.event_callback(move |event| {
                let events_tx = events_tx.clone();
                async move {
                    let _ = events_tx.send(event);
                }
            });
            anyhow::Ok(options.connect(plan.servers.clone()).await?)
        };
        match attempt.await {
            Ok(client) => {
                tracing::info!(connection = plan.name, "connecté à NATS");
                state.send_replace(LinkState {
                    settled: true,
                    connected: true,
                    error: String::new(),
                    client: Some(client),
                });
                follow(&state, &mut events).await;
                tracing::warn!(connection = plan.name, "connexion NATS perdue");
            }
            Err(error) => {
                let reason = explain(&error);
                if state.borrow().error != reason {
                    tracing::warn!(connection = plan.name, "connexion impossible : {reason}");
                }
                state.send_replace(LinkState { settled: true, error: reason, ..Default::default() });
            }
        }
        tokio::time::sleep(RETRY_DELAY).await;
    }
}

/// Reporte les coupures et reprises jusqu'à ce que le client renonce.
async fn follow(state: &watch::Sender<LinkState>, events: &mut mpsc::UnboundedReceiver<Event>) {
    let mut last_error = String::new();
    while let Some(event) = events.recv().await {
        match event {
            Event::Connected => {
                last_error.clear();
                state.send_if_modified(|state| {
                    let changed = !state.connected;
                    state.connected = true;
                    state.error.clear();
                    changed
                });
            }
            Event::Disconnected => {
                let reason = if last_error.is_empty() { "connexion interrompue" } else { &last_error };
                state.send_modify(|state| {
                    state.connected = false;
                    state.error = reason.to_owned();
                });
            }
            Event::ServerError(error) => last_error = error.to_string(),
            Event::ClientError(error) => last_error = error.to_string(),
            Event::Closed => break,
            Event::SlowConsumer(_) | Event::LameDuckMode | Event::Draining => {}
        }
    }
    state.send_modify(|state| {
        state.connected = false;
        state.client = None;
        if state.error.is_empty() {
            state.error = "connexion interrompue".into();
        }
    });
}

/// La cause la plus profonde est la plus parlante (« connexion refusée », « accès refusé »…).
fn explain(error: &anyhow::Error) -> String {
    let mut parts: Vec<String> = Vec::new();
    for cause in error.chain() {
        let text = cause.to_string();
        if !parts.iter().any(|part| part.contains(&text)) {
            parts.push(text);
        }
    }
    parts.join(" : ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connection(edit: impl FnOnce(&mut Connection)) -> Connection {
        let mut connection =
            Connection { name: "t".into(), hosts: vec!["127.0.0.1:1".into()], ..Default::default() };
        edit(&mut connection);
        connection
    }

    #[tokio::test]
    async fn refuses_a_configuration_that_can_never_work() {
        let missing_ca = connection(|c| {
            c.tls_auth = Tls { enabled: true, ca_path: "/absent/ca.pem".into(), ..Default::default() }
        });
        assert!(Link::open(&missing_ca).is_err());
        let bad_seed = connection(|c| {
            c.auth = vec![Auth {
                active: true,
                mode: AuthMode::NKey,
                n_key_seed: "pas une clé".into(),
                ..Default::default()
            }]
        });
        assert!(Link::open(&bad_seed).is_err());
        assert!(Link::open(&connection(|c| c.hosts.clear())).is_err());
    }

    #[tokio::test]
    async fn an_unreachable_server_is_reported_not_fatal() {
        let link = Link::open(&connection(|_| {})).unwrap();
        let state = link.settled().await;
        assert!(!state.connected && state.client.is_none());
        assert!(!state.error.is_empty());
    }
}
