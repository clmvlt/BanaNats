//! Options de lancement communes à l'application et au serveur web.

use std::path::PathBuf;

use clap::Args;

#[derive(Debug, Clone, Args)]
pub struct Settings {
    /// Niveau du journal technique : debug, info, warn ou error
    #[arg(long, default_value = "info")]
    pub log_level: String,

    /// Fichier où écrire le journal technique (sortie standard si vide)
    #[arg(long, default_value = "")]
    pub log_output: String,

    /// Dossier où enregistrer les connexions, ou « :memory: » pour ne rien garder
    #[arg(long, default_value = crate::store::IN_MEMORY)]
    pub db_path: String,

    /// Dossier des schémas Protobuf (.proto)
    #[arg(long, default_value = "./protoschemas/default")]
    pub proto_schemas_path: String,

    /// Dossier des schémas CDDL (.cddl)
    #[arg(long, default_value = "./cddlschemas/default")]
    pub cddl_schemas_path: String,

    /// Dossiers de contextes de la commande `nats` à importer, séparés par des virgules
    #[arg(long, default_value = "")]
    pub nats_cli_contexts: String,
}

impl Settings {
    pub fn context_dirs(&self) -> impl Iterator<Item = &str> {
        self.nats_cli_contexts.split(',').map(str::trim).filter(|dir| !dir.is_empty())
    }
}

/// Le dossier de données de l'application pour l'utilisateur courant.
pub fn data_dir() -> PathBuf {
    let env = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let home = || std::env::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let base = if cfg!(windows) {
        env("LOCALAPPDATA").unwrap_or_else(|| home().join("AppData").join("Local"))
    } else if cfg!(target_os = "macos") {
        home().join("Library").join("Application Support")
    } else {
        env("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local").join("share"))
    };
    base.join("bananats")
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        settings: Settings,
    }

    #[test]
    fn context_directories_are_split_and_trimmed() {
        let cli = Cli::parse_from(["bananats", "--nats-cli-contexts", " ./a , /b/c,,"]);
        assert_eq!(cli.settings.context_dirs().collect::<Vec<_>>(), ["./a", "/b/c"]);
        assert_eq!(cli.settings.db_path, ":memory:");
    }
}
