//! Reprise des contextes de la commande `nats`.

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use chrono::{Local, SecondsFormat};
use serde::{Deserialize, Serialize};

use crate::{
    model::{Auth, AuthMode, Connection, Tls, nullable},
    store::Store,
};

const TYPE_KEY: &str = "import-type";
const PATH_KEY: &str = "import-path";
const DATE_KEY: &str = "import-datetime";
const TYPE: &str = "nats-cli";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CliContext {
    #[serde(deserialize_with = "nullable")]
    pub description: String,
    #[serde(deserialize_with = "nullable")]
    pub url: String,
    #[serde(deserialize_with = "nullable")]
    pub socks_proxy: String,
    #[serde(deserialize_with = "nullable")]
    pub token: String,
    #[serde(deserialize_with = "nullable")]
    pub user: String,
    #[serde(deserialize_with = "nullable")]
    pub password: String,
    #[serde(deserialize_with = "nullable")]
    pub creds: String,
    #[serde(deserialize_with = "nullable")]
    pub nkey: String,
    #[serde(deserialize_with = "nullable")]
    pub cert: String,
    #[serde(deserialize_with = "nullable")]
    pub key: String,
    #[serde(deserialize_with = "nullable")]
    pub ca: String,
    #[serde(deserialize_with = "nullable")]
    pub nsc: String,
    #[serde(deserialize_with = "nullable")]
    pub jetstream_domain: String,
    #[serde(deserialize_with = "nullable")]
    pub jetstream_api_prefix: String,
    #[serde(deserialize_with = "nullable")]
    pub jetstream_event_prefix: String,
    #[serde(deserialize_with = "nullable")]
    pub inbox_prefix: String,
    #[serde(deserialize_with = "nullable")]
    pub user_jwt: String,
    #[serde(deserialize_with = "nullable")]
    pub color_scheme: String,
    #[serde(deserialize_with = "nullable")]
    pub tls_first: bool,
}

/// Le sort de chaque fichier trouvé, réussi ou non.
#[derive(Debug, Serialize)]
pub struct Import {
    pub name: String,
    pub path: String,
    pub imported_context: Option<CliContext>,
    pub error: String,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub connections: Vec<Connection>,
    pub imports: Vec<Import>,
}

/// Importe tous les `*.json` du dossier. Un contexte déjà importé met à jour sa connexion.
pub fn import_dir(store: &Store, dir: &str) -> anyhow::Result<Report> {
    let dir = expand_home(dir);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .with_context(|| format!("dossier {} illisible", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file() && path.extension().is_some_and(|extension| extension == "json"))
        .collect();
    files.sort();

    let mut report = Report { connections: Vec::new(), imports: Vec::new() };
    for file in files {
        let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let path = std::path::absolute(&file).unwrap_or(file).display().to_string();
        let mut import = Import { name, path, imported_context: None, error: String::new() };
        match read_context(&import.path) {
            Ok(context) => {
                let connection = merge(store, &import.name, &import.path, &context);
                import.imported_context = Some(context);
                match store.save(connection) {
                    Ok(connection) => report.connections.push(connection),
                    Err(error) => import.error = format!("{error:#}"),
                }
            }
            Err(error) => import.error = format!("{error:#}"),
        }
        report.imports.push(import);
    }
    Ok(report)
}

fn read_context(path: &str) -> anyhow::Result<CliContext> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

fn expand_home(path: &str) -> PathBuf {
    match (path.strip_prefix('~'), std::env::home_dir()) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
            home.join(rest.trim_start_matches(['/', '\\']))
        }
        _ => Path::new(path).to_owned(),
    }
}

/// Garde l'identité et les abonnements d'une connexion déjà importée du même fichier.
fn merge(store: &Store, name: &str, path: &str, context: &CliContext) -> Connection {
    let known = store.all().into_iter().find(|connection| {
        connection.metadata.get(TYPE_KEY).is_some_and(|kind| kind == TYPE)
            && connection.metadata.get(PATH_KEY).is_some_and(|known| known == path)
    });
    let mut connection = Connection { name: name.to_owned(), ..known.unwrap_or_default() };
    connection.hosts =
        context.url.split(',').map(|host| host.trim().to_owned()).filter(|host| !host.is_empty()).collect();
    connection.inbox_prefix = context.inbox_prefix.clone();
    connection.auth = auth_methods(context);
    connection.tls_auth = Tls {
        enabled: !context.cert.is_empty() && !context.key.is_empty(),
        cert_path: context.cert.clone(),
        key_path: context.key.clone(),
        ca_path: context.ca.clone(),
        handshake_first: context.tls_first,
    };
    connection.metadata.extend([
        (TYPE_KEY.into(), TYPE.into()),
        (PATH_KEY.into(), path.into()),
        (DATE_KEY.into(), Local::now().to_rfc3339_opts(SecondsFormat::Secs, true)),
    ]);
    connection
}

/// Un contexte peut remplir plusieurs méthodes : toutes sont gardées, la première sert.
fn auth_methods(context: &CliContext) -> Vec<Auth> {
    let mut methods = Vec::new();
    if !context.user.is_empty() && !context.password.is_empty() {
        methods.push(Auth {
            mode: AuthMode::UserPassword,
            username: context.user.clone(),
            password: context.password.clone(),
            ..Default::default()
        });
    }
    if !context.token.is_empty() {
        methods.push(Auth { mode: AuthMode::Token, token: context.token.clone(), ..Default::default() });
    }
    if !context.user_jwt.is_empty() {
        methods.push(Auth { mode: AuthMode::JwtBearer, jwt: context.user_jwt.clone(), ..Default::default() });
    }
    if !context.nkey.is_empty() {
        methods.push(Auth { mode: AuthMode::NKey, n_key_seed: context.nkey.clone(), ..Default::default() });
    }
    if !context.creds.is_empty() {
        methods.push(Auth { mode: AuthMode::CredsFile, creds: context.creds.clone(), ..Default::default() });
    }
    if let Some(first) = methods.first_mut() {
        first.active = true;
    }
    methods
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::Subscription, store::IN_MEMORY};

    #[test]
    fn imports_contexts_and_reports_unreadable_ones() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, content: &str| std::fs::write(dir.path().join(name), content).unwrap();
        write("a.json", r#"{"url":"nats://h1:4222, nats://h2:4222","user":"u","password":"p","token":"t"}"#);
        write("b.json", r#"{"url":"h3","cert":"c.pem","key":"k.pem","tls_first":true}"#);
        write("broken.json", "{");
        write("notes.txt", "rien");
        let store = Store::open(IN_MEMORY).unwrap();

        let report = import_dir(&store, dir.path().to_str().unwrap()).unwrap();
        assert_eq!(report.imports.len(), 3);
        assert_eq!(report.connections.len(), 2);
        assert!(!report.imports[2].error.is_empty());
        let first = &report.connections[0];
        assert_eq!(first.hosts, ["nats://h1:4222", "nats://h2:4222"]);
        assert_eq!(first.auth.len(), 2);
        assert_eq!(first.active_auth().unwrap().mode, AuthMode::UserPassword);
        assert!(report.connections[1].tls_auth.enabled && report.connections[1].tls_auth.handshake_first);
    }

    #[test]
    fn importing_again_updates_the_same_connection() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        let path = dir.path().to_str().unwrap();
        std::fs::write(&file, r#"{"url":"h1"}"#).unwrap();
        let store = Store::open(IN_MEMORY).unwrap();
        let mut first = import_dir(&store, path).unwrap().connections.remove(0);
        first.subscriptions = vec![Subscription { subject: "fruits.>".into() }];
        store.save(first.clone()).unwrap();

        std::fs::write(&file, r#"{"url":"h2"}"#).unwrap();
        import_dir(&store, path).unwrap();
        let all = store.all();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, first.id);
        assert_eq!(all[0].hosts, ["h2"]);
        assert_eq!(all[0].subscriptions, first.subscriptions);
    }

    #[test]
    fn a_missing_directory_is_an_error() {
        let store = Store::open(IN_MEMORY).unwrap();
        assert!(import_dir(&store, "/nulle/part").is_err());
    }
}
