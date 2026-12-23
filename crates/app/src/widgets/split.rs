//! Une liste et le détail de l'élément choisi.

use eframe::egui::{Frame, Margin, Panel, Ui};

use crate::theme::Palette;

const NARROW: f32 = 620.0;
const SHORT: f32 = 440.0;

/// Le détail se place à droite, dessous si la vue est étroite, ou prend toute la place
/// si elle est aussi trop basse.
pub fn split(ui: &mut Ui, id: &str, open: bool, list: impl FnOnce(&mut Ui), detail: impl FnOnce(&mut Ui)) {
    if !open {
        return list(ui);
    }
    let size = ui.available_size();
    let frame = Frame::new().fill(Palette::of(ui).base).inner_margin(Margin::symmetric(14, 10));
    let id = ui.scope_id().with(id);
    if size.x >= NARROW {
        let panel = Panel::right(id.with("droite")).resizable(true).frame(frame);
        let panel = panel.default_size(size.x * 0.45).size_range(280.0..=size.x - 240.0);
        panel.show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            detail(ui);
        });
    } else if size.y >= SHORT {
        let panel = Panel::bottom(id.with("bas")).resizable(true).frame(frame);
        let panel = panel.default_size(size.y * 0.55).size_range(160.0..=size.y - 140.0);
        panel.show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            detail(ui);
        });
    } else {
        frame.show(ui, detail);
        return;
    }
    list(ui);
}
