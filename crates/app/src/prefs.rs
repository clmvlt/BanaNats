//! Ce que l'interface retient d'une session à l'autre.

use std::collections::{BTreeMap, BTreeSet};

use bananats_codec::learn::Memory;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{payload::Format, theme::Mode};

pub const PAGE_SIZES: [usize; 4] = [50, 100, 250, 500];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub theme: Mode,
    pub page_size: usize,
    pub show_internal_streams: bool,
    pub show_deleted_keys: bool,
    /// Connexions dépliées dans la barre latérale.
    pub expanded: BTreeSet<String>,
    pub view_format: Format,
    pub edit_format: Format,
    /// Tri de chaque tableau : colonne, et vrai pour décroissant.
    pub sort: BTreeMap<String, (String, bool)>,
    /// Point de départ de la lecture de chaque stream.
    pub starts: BTreeMap<String, Start>,
    /// Type Protobuf et règle CDDL retenus par sujet.
    pub proto_types: Memory,
    pub cddl_rules: Memory,
    /// Disposition des onglets.
    pub layout: Value,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: Mode::default(),
            page_size: 100,
            show_internal_streams: false,
            show_deleted_keys: false,
            expanded: BTreeSet::new(),
            view_format: Format::Json,
            edit_format: Format::Json,
            sort: BTreeMap::new(),
            starts: BTreeMap::new(),
            proto_types: Memory::default(),
            cddl_rules: Memory::default(),
            layout: Value::Null,
        }
    }
}

/// Par où commence la lecture d'un stream.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Start {
    #[default]
    Latest,
    Sequence(u64),
    /// Date RFC 3339.
    Date(String),
}

/// Là où les préférences sont gardées.
#[derive(Debug, Clone)]
pub enum Storage {
    /// Rien n'est gardé : démonstrations et tests.
    Nowhere,
    #[cfg(not(target_arch = "wasm32"))]
    File(std::path::PathBuf),
    #[cfg(target_arch = "wasm32")]
    Browser,
}

impl Storage {
    pub fn load(&self) -> Prefs {
        let mut prefs: Prefs =
            self.read().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        if !PAGE_SIZES.contains(&prefs.page_size) {
            prefs.page_size = 100;
        }
        prefs
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn read(&self) -> Option<String> {
        match self {
            Self::Nowhere => None,
            Self::File(path) => std::fs::read_to_string(path).ok(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn write(&self, text: &str) {
        let Self::File(path) = self else { return };
        let partial = path.with_extension("tmp");
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&partial, text))
            .and_then(|()| std::fs::rename(&partial, path));
        if let Err(error) = written {
            tracing::warn!("préférences non enregistrées : {error}");
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn browser() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    #[cfg(target_arch = "wasm32")]
    fn read(&self) -> Option<String> {
        Self::browser()?.get_item("bananats").ok().flatten()
    }

    #[cfg(target_arch = "wasm32")]
    pub fn write(&self, text: &str) {
        if let (Self::Browser, Some(storage)) = (self, Self::browser()) {
            let _ = storage.set_item("bananats", text);
        }
    }
}
