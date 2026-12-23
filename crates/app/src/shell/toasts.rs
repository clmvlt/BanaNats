//! Les annonces brèves en bas à droite.

use eframe::egui::{self, Align2, Area, Frame, Label, Margin, Order, RichText, Stroke, vec2};

use crate::{
    services::Services,
    theme::Palette,
    widgets::{icon, icon_button},
};

pub fn show(ctx: &egui::Context, cx: &Services) {
    let mut closed = None;
    let toasts = cx.toasts.borrow();
    let Some(next) = toasts.iter().map(|toast| toast.until).min_by(f64::total_cmp) else { return };
    let left = (next - cx.now()).max(0.05);
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
    let palette = Palette::of_ctx(ctx);
    let area = Area::new(egui::Id::unique("annonces"))
        .order(Order::Tooltip)
        .anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, -16.0));
    area.show(ctx, |ui| {
        for (i, toast) in toasts.iter().enumerate() {
            let (symbol, color) = if toast.error {
                (icon::WARNING_CIRCLE, palette.danger)
            } else {
                (icon::CHECK_CIRCLE, palette.success)
            };
            let frame = Frame::new()
                .fill(palette.raised)
                .stroke(Stroke::new(1.0, palette.line))
                .corner_radius(10)
                .shadow(ui.visuals().popup_shadow)
                .inner_margin(Margin::symmetric(12, 8));
            frame.show(ui, |ui| {
                ui.set_width(330.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(1.0);
                    ui.label(RichText::new(symbol).size(17.0).color(color));
                    ui.vertical(|ui| {
                        ui.set_width(250.0);
                        ui.add(Label::new(&toast.text).wrap());
                        if !toast.detail.is_empty() {
                            let detail = RichText::new(&toast.detail).small().color(palette.muted);
                            ui.add(Label::new(detail).selectable(true).wrap());
                        }
                    });
                    if icon_button(ui, icon::X, "Fermer").clicked() {
                        closed = Some(i);
                    }
                });
            });
        }
    });
    drop(toasts);
    if let Some(closed) = closed {
        cx.toasts.borrow_mut().remove(closed);
    }
}
