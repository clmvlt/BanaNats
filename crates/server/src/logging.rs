//! Journal technique en JSON, sur la sortie standard ou dans un fichier.

use std::{fs::OpenOptions, path::Path, sync::Mutex};

use anyhow::Context as _;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

use crate::settings::Settings;

pub fn start(settings: &Settings) -> anyhow::Result<()> {
    let level = settings.log_level.to_ascii_lowercase();
    let level = if ["debug", "info", "warn", "error"].contains(&level.as_str()) { &level } else { "info" };
    // les bibliothèques ne parlent que pour signaler un problème
    let filter = EnvFilter::new(format!("warn,bananats={level},bananats_server={level}"));
    let format = tracing_subscriber::fmt::layer().json().flatten_event(true);
    let registry = tracing_subscriber::registry().with(filter);
    if settings.log_output.is_empty() {
        registry.with(format).try_init()?;
        return Ok(());
    }
    let path = Path::new(&settings.log_output);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("dossier {}", dir.display()))?;
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("journal {}", path.display()))?;
    registry.with(format.with_writer(Mutex::new(file))).try_init()?;
    Ok(())
}
