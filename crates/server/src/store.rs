//! Enregistrement des connexions, en mémoire ou dans un fichier JSON.

use std::{
    path::{Path, PathBuf},
    sync::RwLock,
};

use anyhow::Context as _;
use uuid::Uuid;

use crate::model::Connection;

/// Valeur de `--db-path` qui demande de ne rien écrire sur le disque.
pub const IN_MEMORY: &str = ":memory:";

pub struct Store {
    file: Option<PathBuf>,
    connections: RwLock<Vec<Connection>>,
}

impl Store {
    pub fn open(location: &str) -> anyhow::Result<Self> {
        if location == IN_MEMORY {
            return Ok(Self { file: None, connections: RwLock::default() });
        }
        let dir = Path::new(location);
        create_private_dir(dir).with_context(|| format!("dossier de données {}", dir.display()))?;
        let file = dir.join("connections.json");
        let connections = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .with_context(|| format!("fichier {} illisible", file.display()))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error).with_context(|| format!("lecture de {}", file.display())),
        };
        Ok(Self { file: Some(file), connections: RwLock::new(connections) })
    }

    pub fn all(&self) -> Vec<Connection> {
        self.connections.read().unwrap().clone()
    }

    pub fn get(&self, id: &str) -> Option<Connection> {
        self.connections.read().unwrap().iter().find(|c| c.id == id).cloned()
    }

    /// Ajoute la connexion, ou remplace celle qui porte le même identifiant.
    pub fn save(&self, mut connection: Connection) -> anyhow::Result<Connection> {
        if connection.id.is_empty() {
            connection.id = Uuid::new_v4().to_string();
        }
        let mut connections = self.connections.write().unwrap();
        let mut next = connections.clone();
        match next.iter_mut().find(|c| c.id == connection.id) {
            Some(existing) => *existing = connection.clone(),
            None => next.push(connection.clone()),
        }
        self.persist(&next)?;
        *connections = next;
        Ok(connection)
    }

    pub fn delete(&self, id: &str) -> anyhow::Result<()> {
        let mut connections = self.connections.write().unwrap();
        let next: Vec<_> = connections.iter().filter(|c| c.id != id).cloned().collect();
        if next.len() != connections.len() {
            self.persist(&next)?;
            *connections = next;
        }
        Ok(())
    }

    /// Écrit à côté puis renomme : une coupure ne laisse jamais un fichier tronqué.
    fn persist(&self, connections: &[Connection]) -> anyhow::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        let draft = file.with_extension("json.tmp");
        write_private(&draft, &serde_json::to_vec_pretty(connections)?)
            .and_then(|()| std::fs::rename(&draft, file))
            .with_context(|| format!("écriture de {}", file.display()))
    }
}

/// Les identifiants NATS y sont en clair : seul l'utilisateur doit pouvoir lire.
fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

fn write_private(path: &Path, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.write_all(content)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Connection {
        Connection { name: name.into(), ..Default::default() }
    }

    #[test]
    fn saves_updates_and_deletes() {
        let store = Store::open(IN_MEMORY).unwrap();
        let first = store.save(named("plantation")).unwrap();
        assert!(!first.id.is_empty());
        store.save(Connection { name: "régime".into(), ..first.clone() }).unwrap();
        assert_eq!(store.all().len(), 1);
        assert_eq!(store.get(&first.id).unwrap().name, "régime");
        store.delete(&first.id).unwrap();
        assert!(store.get(&first.id).is_none());
    }

    #[test]
    fn survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("base").display().to_string();
        let saved = Store::open(&path).unwrap().save(named("plantation")).unwrap();
        assert_eq!(Store::open(&path).unwrap().all(), vec![saved]);
    }

    #[cfg(unix)]
    #[test]
    fn keeps_credentials_readable_by_the_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("base");
        Store::open(base.to_str().unwrap()).unwrap().save(named("secret")).unwrap();
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&base), 0o700);
        assert_eq!(mode(&base.join("connections.json")), 0o600);
    }

    #[test]
    fn refuses_a_corrupted_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("connections.json"), "{oups").unwrap();
        assert!(Store::open(dir.path().to_str().unwrap()).is_err());
    }
}
