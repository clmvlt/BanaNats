//! `bananats-web` : BanaNats dans un navigateur, sans installer l'application.

use std::path::PathBuf;

use anyhow::Context as _;
use bananats_server::{
    AppState,
    guard::{Policy, is_loopback},
    logging,
    settings::Settings,
    web,
};
use clap::Parser;
use tokio::net::TcpListener;

#[derive(Parser)]
#[command(name = "bananats-web", version = bananats_server::VERSION, about = "BanaNats, client NATS dans le navigateur", args_override_self = true)]
struct Cli {
    /// Adresse d'écoute. Toute personne qui l'atteint peut lire les identifiants enregistrés :
    /// ne pas quitter 127.0.0.1 sans protection devant
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    #[arg(long, default_value_t = web::DEFAULT_PORT)]
    port: u16,

    /// Dossier de l'interface web compilée
    #[arg(long, default_value = "dist")]
    ui_path: PathBuf,

    #[command(flatten)]
    settings: Settings,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut cli = Cli::parse();
    if cli.settings.nats_cli_contexts.is_empty() && std::path::Path::new("clicontexts").is_dir() {
        cli.settings.nats_cli_contexts = "./clicontexts".into();
    }
    logging::start(&cli.settings)?;
    let policy = Policy { loopback: is_loopback(&cli.host) };
    let app = AppState::open(&cli.settings, policy)?;
    let listener = TcpListener::bind((cli.host.as_str(), cli.port))
        .await
        .with_context(|| format!("écoute sur {}:{}", cli.host, cli.port))?;
    println!("BanaNats est prêt : http://{}", listener.local_addr()?);
    let ui = cli.ui_path.join("index.html").is_file().then_some(cli.ui_path.as_path());
    web::serve(app, listener, ui).await?;
    Ok(())
}
