//! La fenêtre : barre latérale, espace de travail et annonces.

mod sidebar;
mod toasts;
mod workspace;

use std::collections::HashMap;

use eframe::egui::{self, CentralPanel, Frame, Panel, Ui};

use crate::{
    backend::Backend,
    model::Connection,
    prefs::Storage,
    services::{Cx, Services, TabKind},
    theme::{self, Palette},
};
use workspace::Workspace;

pub struct App {
    cx: Cx,
    workspace: Workspace,
}

impl App {
    pub fn new(ctx: &egui::Context, backend: Backend, storage: Storage) -> Self {
        theme::install(ctx);
        let cx = Services::new(ctx, backend, storage);
        Self { workspace: Workspace::new(&cx), cx }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let cx = self.cx.clone();
        cx.begin();
        let palette = Palette::of(ui);
        let connections = cx.cache.get::<Vec<Connection>>("/api/connection");
        if let Some(connections) = &connections.data {
            self.workspace.keep_known(&cx, connections);
        }
        let side = Panel::left("barre latérale")
            .resizable(true)
            .default_size(236.0)
            .size_range(180.0..=420.0)
            .frame(Frame::new().fill(palette.side).inner_margin(8));
        side.show(ui, |ui| sidebar::show(ui, &cx, &connections, self.workspace.current()));
        CentralPanel::default().frame(Frame::new().fill(palette.base)).show(ui, |ui| {
            let names: HashMap<String, String> = connections
                .data
                .as_deref()
                .into_iter()
                .flatten()
                .map(|connection| (connection.id.clone(), connection.name.clone()))
                .collect();
            self.workspace.show(ui, &cx, &names);
        });
        toasts::show(ui.ctx(), &cx);
        cx.cache.forget_unused();
        cx.end();
    }

    pub fn services(&self) -> &Cx {
        &self.cx
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn on_exit(&mut self) {
        self.cx.save_now();
    }

    #[cfg(target_arch = "wasm32")]
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.cx.save_now();
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}

/// Les sections d'une connexion, telles qu'elles figurent dans la barre latérale.
const SECTIONS: [(TabKind, &str); 4] = [
    (TabKind::Publish, "Envoyer un message"),
    (TabKind::Streams, "Streams"),
    (TabKind::Buckets, "Clé-valeur"),
    (TabKind::Stores, "Object store"),
];

fn icon_of(kind: TabKind) -> &'static str {
    use crate::widgets::icon;
    match kind {
        TabKind::Home => icon::HOUSE,
        TabKind::Connection => icon::PLUGS_CONNECTED,
        TabKind::Publish => icon::PAPER_PLANE_TILT,
        TabKind::Streams => icon::STACK,
        TabKind::Stream => icon::ROWS,
        TabKind::Buckets => icon::KEY,
        TabKind::Bucket => icon::KEY,
        TabKind::Stores => icon::PACKAGE,
        TabKind::Store => icon::PACKAGE,
        TabKind::Journal => icon::NOTEBOOK,
        TabKind::Settings => icon::SLIDERS,
        TabKind::About => icon::INFO,
    }
}

fn title_of(kind: TabKind) -> &'static str {
    match kind {
        TabKind::Home => "Connexions",
        TabKind::Connection => "Connexion",
        TabKind::Publish => "Envoyer un message",
        TabKind::Streams | TabKind::Stream => "Streams",
        TabKind::Buckets | TabKind::Bucket => "Clé-valeur",
        TabKind::Stores | TabKind::Store => "Object store",
        TabKind::Journal => "Journal",
        TabKind::Settings => "Réglages",
        TabKind::About => "À propos",
    }
}

type Connections = crate::cache::Query<Vec<Connection>>;
