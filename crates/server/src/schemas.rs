//! Les schémas Protobuf et CDDL déposés par l'utilisateur dans un dossier.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;

/// Au-delà, une boucle de liens symboliques est plus probable qu'une vraie arborescence.
const MAX_DEPTH: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Schema {
    /// Chemin relatif sans extension, avec des `/` sur tous les systèmes.
    pub id: String,
    pub name: String,
    pub content: String,
}

pub struct SchemaDir {
    root: PathBuf,
    extension: &'static str,
}

impl SchemaDir {
    pub fn new(root: impl Into<PathBuf>, extension: &'static str) -> Self {
        Self { root: root.into(), extension }
    }

    /// Tous les schémas lisibles, triés. Le dossier est créé s'il manque, pour que
    /// l'utilisateur trouve où déposer les siens.
    pub fn all(&self) -> std::io::Result<Vec<Schema>> {
        std::fs::create_dir_all(&self.root)?;
        let mut files = Vec::new();
        self.collect(&self.root, 0, &mut files);
        files.sort();
        Ok(files.iter().filter_map(|file| self.read(file)).collect())
    }

    pub fn get(&self, id: &str) -> Option<Schema> {
        let relative = Path::new(id);
        // un identifiant ne doit jamais mener hors du dossier
        let inside = relative.components().all(|part| matches!(part, Component::Normal(_)));
        if id.is_empty() || !inside || id.contains('\\') {
            return None;
        }
        self.read(&self.root.join(format!("{id}.{}", self.extension)))
    }

    fn collect(&self, dir: &Path, depth: usize, files: &mut Vec<PathBuf>) {
        for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path()) {
            if path.is_dir() && depth < MAX_DEPTH {
                self.collect(&path, depth + 1, files);
            } else if path.extension().is_some_and(|extension| extension == self.extension) {
                files.push(path);
            }
        }
    }

    fn read(&self, file: &Path) -> Option<Schema> {
        let content = std::fs::read(file).ok()?;
        let relative = file.strip_prefix(&self.root).ok()?.with_extension("");
        let parts: Vec<_> = relative.iter().map(|part| part.to_string_lossy()).collect();
        Some(Schema {
            id: parts.join("/"),
            name: file.file_name()?.to_string_lossy().into_owned(),
            content: String::from_utf8_lossy(&content).into_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_nested_schemas_only_of_its_kind() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("cddl");
        std::fs::create_dir_all(root.join("fruits")).unwrap();
        std::fs::write(root.join("fruits/banane.cddl"), "banane = int").unwrap();
        std::fs::write(root.join("a.cddl"), "a = int").unwrap();
        std::fs::write(root.join("b.proto"), "").unwrap();
        let schemas = SchemaDir::new(&root, "cddl");
        let ids: Vec<_> = schemas.all().unwrap().into_iter().map(|schema| schema.id).collect();
        assert_eq!(ids, ["a", "fruits/banane"]);
        assert_eq!(schemas.get("fruits/banane").unwrap().name, "banane.cddl");
    }

    #[test]
    fn never_reads_outside_its_directory() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("secret.cddl"), "x = int").unwrap();
        let schemas = SchemaDir::new(dir.path().join("sous-dossier"), "cddl");
        schemas.all().unwrap();
        let absolute = dir.path().join("secret").display().to_string();
        for id in ["../secret", "..\\secret", absolute.as_str(), "", "./../secret"] {
            assert!(schemas.get(id).is_none(), "{id}");
        }
    }
}
