//! Le moteur de BanaNats : connexions, JetStream, statistiques, schémas.
//!
//! L'application native appelle [`router`] directement en mémoire ; `bananats-web`
//! l'expose sur le réseau derrière [`guard`].

pub mod error;
pub mod guard;
pub mod import;
pub mod live;
pub mod logging;
pub mod metrics;
pub mod model;
pub mod nats;
mod routes;
pub mod schemas;
pub mod settings;
pub mod store;
pub mod update;
pub mod web;

use std::sync::Arc;

pub use routes::router;

use crate::{guard::Policy, nats::pool::Pool, schemas::SchemaDir, settings::Settings, store::Store};

/// Version affichée ; les publications la fixent à partir du tag Git.
pub const VERSION: &str = match option_env!("BANANATS_VERSION") {
    Some(version) if !version.is_empty() => version,
    _ => "dev",
};

#[derive(Clone)]
pub struct AppState(Arc<Services>);

pub struct Services {
    pub store: Arc<Store>,
    pub pool: Pool,
    pub proto: SchemaDir,
    pub cddl: SchemaDir,
    pub policy: Policy,
}

impl std::ops::Deref for AppState {
    type Target = Services;

    fn deref(&self) -> &Services {
        &self.0
    }
}

impl AppState {
    /// Ouvre la base et importe les contextes demandés au lancement.
    pub fn open(settings: &Settings, policy: Policy) -> anyhow::Result<Self> {
        // une seule implémentation cryptographique pour NATS et pour HTTP ; `ring` se
        // compile partout sans outil supplémentaire
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        tracing::info!(version = VERSION, db = settings.db_path, "démarrage de BanaNats");
        let store = Arc::new(Store::open(&settings.db_path)?);
        for dir in settings.context_dirs() {
            match import::import_dir(&store, dir) {
                Ok(report) => {
                    let names: Vec<_> = report.connections.iter().map(|c| c.name.as_str()).collect();
                    tracing::info!(dir, connections = names.join(", "), "contextes importés");
                    for failed in report.imports.iter().filter(|import| !import.error.is_empty()) {
                        tracing::warn!(path = failed.path, "contexte ignoré : {}", failed.error);
                    }
                }
                Err(error) => tracing::warn!("import impossible : {error:#}"),
            }
        }
        Ok(Self(Arc::new(Services {
            pool: Pool::new(store.clone()),
            store,
            proto: SchemaDir::new(&settings.proto_schemas_path, "proto"),
            cddl: SchemaDir::new(&settings.cddl_schemas_path, "cddl"),
            policy,
        })))
    }
}
