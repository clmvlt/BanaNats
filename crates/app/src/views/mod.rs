//! Un écran par sorte d'onglet.

mod about;
mod connection;
mod connections;
mod consumers;
mod create;
mod journal;
mod keys;
mod kv;
mod messages;
mod objects;
mod publish;
mod purge;
mod settings;
mod stream;
mod streams;

use eframe::egui::Ui;

use crate::{
    backend::Failure,
    services::{Cx, Tab, TabKind},
};

pub trait View {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx);
}

pub fn create(tab: &Tab) -> Box<dyn View> {
    let connection = tab.connection.clone();
    let name = tab.name.clone();
    match tab.kind {
        TabKind::Home => Box::new(connections::Connections::default()),
        TabKind::Connection => Box::new(connection::ConnectionView::new(connection)),
        TabKind::Publish => Box::new(publish::PublishView::new(connection)),
        TabKind::Streams => Box::new(streams::Streams::new(connection)),
        TabKind::Stream => Box::new(stream::StreamView::new(connection, name)),
        TabKind::Buckets => Box::new(kv::Buckets::new(connection)),
        TabKind::Bucket => Box::new(kv::BucketView::new(connection, name)),
        TabKind::Stores => Box::new(objects::Stores::new(connection)),
        TabKind::Store => Box::new(objects::StoreView::new(connection, name)),
        TabKind::Journal => Box::new(journal::Journal::default()),
        TabKind::Settings => Box::new(settings::SettingsView),
        TabKind::About => Box::new(about::About),
    }
}

/// Vrai si l'erreur dit que la ressource n'existe plus.
fn is_gone(error: &Failure) -> bool {
    let text = error.message.to_lowercase();
    error.status == 404 || (text.contains("not found") && !text.contains("consumer"))
}
