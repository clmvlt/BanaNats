//! La version de l'application et les mises à jour.

use eframe::egui::{Image, OpenUrl, Ui, vec2};
use serde_json::Value;

use super::View;
use crate::{
    model::text,
    services::Cx,
    theme::Palette,
    widgets::{self, Look, button, icon},
};

const RELEASES: &str = "https://github.com/clmvlt/BanaNats/releases";
const SOURCES: &str = "https://github.com/clmvlt/BanaNats";

pub struct About;

impl View for About {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        let about = cx.cache.get::<Value>("/api/about");
        widgets::scroll_page(ui, 620.0, |ui| {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add(Image::new(&cx.logo).fit_to_exact_size(vec2(64.0, 64.0)));
                ui.vertical(|ui| {
                    ui.add_space(8.0);
                    widgets::title(ui, "BanaNats");
                    widgets::muted(ui, "Un client natif pour NATS et JetStream");
                });
            });
            ui.add_space(14.0);
            let palette = Palette::of(ui);
            match (&about.data, &about.error) {
                (Some(about), _) => {
                    widgets::fact(ui, "Version", text(about, "current_version"));
                    ui.add_space(4.0);
                    if about["should_update"] == true {
                        let latest = text(about, "latest_version");
                        widgets::notice(
                            ui,
                            palette.warning,
                            icon::INFO,
                            &format!("La version {latest} est disponible."),
                        );
                    } else if text(about, "current_version") != "dev" {
                        widgets::notice(
                            ui,
                            palette.success,
                            icon::CHECK_CIRCLE,
                            "Vous avez la dernière version.",
                        );
                    }
                }
                (None, Some(_)) => {
                    widgets::muted(
                        ui,
                        "La recherche de mises à jour n'a pas abouti. Vérifiez la connexion à Internet.",
                    );
                }
                (None, None) => {
                    ui.add(eframe::egui::Spinner::new().size(16.0));
                }
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if button(ui, Look::Normal, icon::DOWNLOAD_SIMPLE, "Toutes les versions").clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(RELEASES));
                }
                if button(ui, Look::Quiet, icon::CODE, "Code source").clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(SOURCES));
                }
            });
        });
    }
}
