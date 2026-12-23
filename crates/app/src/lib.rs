//! L'interface de BanaNats, dessinée directement par la carte graphique.

pub mod backend;
mod cache;
mod config;
mod format;
mod live;
mod model;
mod payload;
pub mod prefs;
pub mod services;
mod shell;
mod theme;
mod views;
mod widgets;

pub use shell::App;
