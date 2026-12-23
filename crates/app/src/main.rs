//! `bananats` : l'application de bureau.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use bananats_app::{App, backend::Backend, prefs::Storage, services::logo};
    use bananats_server::{
        AppState,
        guard::Policy,
        logging,
        settings::{Settings, data_dir},
    };
    use clap::{CommandFactory, FromArgMatches, Parser};
    use eframe::{NativeOptions, egui::ViewportBuilder};

    #[derive(Parser)]
    #[command(
        name = "bananats",
        version = bananats_server::VERSION,
        about = "BanaNats, client natif pour NATS et JetStream",
        args_override_self = true
    )]
    pub struct Cli {
        #[command(flatten)]
        settings: Settings,
    }

    impl Cli {
        /// Les mêmes options que le serveur web, rangées par défaut dans le dossier de l'utilisateur.
        pub fn read(args: impl Iterator<Item = std::ffi::OsString>) -> Self {
            let data = data_dir();
            let places = [
                ("log_output", data.join("logs").join("logs.log")),
                ("db_path", data.join("databases").join("bananats")),
                ("proto_schemas_path", data.join("protoschemas").join("default")),
                ("cddl_schemas_path", data.join("cddlschemas").join("default")),
            ];
            let command = places.into_iter().fold(Self::command(), |command, (id, place)| {
                command.mut_arg(id, |arg| arg.default_value(place.into_os_string()))
            });
            Self::from_arg_matches(&command.get_matches_from(args)).unwrap_or_else(|error| error.exit())
        }
    }

    pub fn run(cli: &Cli) -> anyhow::Result<()> {
        logging::start(&cli.settings)?;
        for folder in [&cli.settings.proto_schemas_path, &cli.settings.cddl_schemas_path] {
            if let Err(error) = std::fs::create_dir_all(folder) {
                tracing::warn!("dossier de schémas {folder} : {error}");
            }
        }
        let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
        let app = {
            let _context = runtime.enter();
            AppState::open(&cli.settings, Policy { loopback: true })?
        };
        let backend = Backend::new(app, runtime.handle().clone());
        let storage = Storage::File(data_dir().join("interface.json"));
        let window = ViewportBuilder::default()
            .with_title("BanaNats")
            .with_app_id("bananats")
            .with_icon(logo())
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 600.0])
            .with_maximized(true);
        let options = NativeOptions { viewport: window, persist_window: false, ..NativeOptions::default() };
        let create: eframe::AppCreator<'_> =
            Box::new(move |context| Ok(Box::new(App::new(&context.egui_ctx, backend, storage))));
        eframe::run_native("bananats", options, create).map_err(|error| anyhow::anyhow!("{error}"))?;
        // les liens NATS encore ouverts ne doivent pas retarder la fermeture
        runtime.shutdown_background();
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn read(args: &[&str]) -> Settings {
            Cli::read(args.iter().map(std::ffi::OsString::from)).settings
        }

        #[test]
        fn everything_lives_in_the_user_directory_by_default() {
            let settings = read(&["bananats"]);
            let data = data_dir().display().to_string();
            for place in [
                &settings.db_path,
                &settings.log_output,
                &settings.proto_schemas_path,
                &settings.cddl_schemas_path,
            ] {
                assert!(place.starts_with(&data), "{place}");
            }
            assert_eq!(read(&["bananats", "--db-path", ":memory:"]).db_path, ":memory:");
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    let cli = desktop::Cli::read(std::env::args_os());
    let Err(error) = desktop::run(&cli) else { return std::process::ExitCode::SUCCESS };
    eprintln!("BanaNats n'a pas pu démarrer : {error:#}");
    // sans console, une fenêtre est le seul moyen de dire ce qui ne va pas
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("BanaNats")
        .set_description(format!("BanaNats n'a pas pu démarrer.\n\n{error:#}"))
        .show();
    std::process::ExitCode::FAILURE
}

#[cfg(target_arch = "wasm32")]
fn main() {}
