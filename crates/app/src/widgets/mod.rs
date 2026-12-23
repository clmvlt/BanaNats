//! Les éléments communs à toutes les vues.

pub mod code;
pub mod dialog;
pub mod input;
pub mod split;
pub mod table;

use eframe::egui::{
    self, Align, Button, Color32, CursorIcon, Frame, Label, Layout, Margin, Response, RichText, Role, Sense,
    Stroke, Ui, WidgetInfo, vec2,
};
pub use egui_phosphor::regular as icon;

use crate::{
    backend::Failure,
    theme::{CONTROL, Palette, RADIUS, strong, strong_font},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Primary,
    Normal,
    /// Sans cadre au repos.
    Quiet,
    Danger,
}

pub fn button(ui: &mut Ui, look: Look, icon: &str, text: &str) -> Response {
    button_if(ui, true, look, icon, text)
}

pub fn button_if(ui: &mut Ui, enabled: bool, look: Look, icon: &str, text: &str) -> Response {
    let palette = Palette::of(ui);
    let color = match look {
        Look::Primary => palette.on_accent,
        Look::Danger => palette.danger,
        Look::Normal | Look::Quiet => palette.text,
    };
    let label = if icon.is_empty() { text.to_owned() } else { format!("{icon}  {text}") };
    let label = RichText::new(label).color(color);
    let mut button = Button::new(label).min_size(vec2(0.0, CONTROL)).corner_radius(RADIUS);
    ui.scope(|ui| {
        match look {
            Look::Primary => {
                let widgets = &mut ui.visuals_mut().widgets;
                for (state, fill) in [
                    (&mut widgets.inactive, palette.accent),
                    (&mut widgets.hovered, palette.accent_hover),
                    (&mut widgets.active, palette.accent_hover),
                ] {
                    state.weak_bg_fill = fill;
                    state.bg_stroke = Stroke::new(1.0, fill);
                }
            }
            Look::Quiet => {
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
            }
            Look::Danger => {
                ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::new(1.0, palette.danger);
            }
            Look::Normal => {}
        }
        button = std::mem::replace(&mut button, Button::new("")).wrap_mode(egui::TextWrapMode::Extend);
        let response = ui.add_enabled(enabled, std::mem::replace(&mut button, Button::new("")));
        // le nom lu par les lecteurs d'écran ne doit pas contenir le pictogramme
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
        if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
    })
    .inner
}

pub fn icon_button(ui: &mut Ui, icon: &str, name: &str) -> Response {
    icon_button_if(ui, true, icon, name, None)
}

/// Un bouton réduit à son pictogramme ; `name` s'affiche au survol.
pub fn icon_button_if(
    ui: &mut Ui,
    enabled: bool,
    icon: &str,
    name: &str,
    color: Option<Color32>,
) -> Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(CONTROL - 2.0, CONTROL - 2.0), Sense::click());
    let color = color.unwrap_or(palette.muted);
    let color = match enabled {
        false => color.gamma_multiply(0.4),
        true if response.hovered() || response.has_focus() => {
            ui.painter().rect_filled(rect, RADIUS, palette.hover);
            if color == palette.muted { palette.text } else { color }
        }
        true => color,
    };
    let font = egui::FontId::proportional(16.0);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, icon, font, color);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    let response = response.on_hover_text(name);
    // un bouton inactif garde son explication mais ne répond plus au clic
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response.interact(Sense::hover())
    }
}

pub fn title(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.add(Label::new(RichText::new(text).font(strong_font(17.0))).truncate())
}

pub fn subtitle(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.add(Label::new(RichText::new(text).font(strong_font(13.5))).truncate())
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) -> Response {
    let color = Palette::of(ui).muted;
    ui.label(RichText::new(text).color(color))
}

pub fn small(ui: &mut Ui, text: impl Into<String>) -> Response {
    let color = Palette::of(ui).muted;
    ui.label(RichText::new(text).small().color(color))
}

/// Une valeur que l'on peut sélectionner et copier.
pub fn value(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.add(Label::new(RichText::new(text)).selectable(true).wrap())
}

pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let font = egui::TextStyle::Small.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(12.0, 5.0), Sense::hover());
    ui.painter().rect_filled(rect, 5.0, color.gamma_multiply(0.14));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    response
}

/// La barre du haut d'une vue : un titre à gauche, des actions à droite.
pub fn header(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 34.0),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.set_min_height(34.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            right(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                left(ui);
            });
        },
    );
}

/// Des onglets internes à une vue. Rend le choix fait par un clic.
pub fn tabs<T: Copy + PartialEq>(ui: &mut Ui, current: &mut T, choices: &[(T, &str)]) {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (choice, name) in choices {
            let active = current == choice;
            let color = if active { palette.text } else { palette.muted };
            let family = if active { strong() } else { egui::FontFamily::Proportional };
            let text = RichText::new(*name).family(family).color(color);
            let response =
                ui.add(Label::new(text).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, active, *name));
            if active || response.hovered() {
                let line = if active { palette.accent } else { palette.line };
                let y = response.rect.bottom() + 5.0;
                ui.painter().hline(response.rect.x_range(), y, Stroke::new(2.5, line));
            }
            if response.clicked() {
                *current = *choice;
            }
        }
    });
    ui.add_space(3.0);
    ui.separator();
}

/// Un message au milieu d'une zone vide.
pub fn empty(ui: &mut Ui, icon: &str, text: &str, hint: &str) {
    let palette = Palette::of(ui);
    let room = ui.available_height();
    ui.vertical_centered(|ui| {
        ui.add_space((room * 0.3).clamp(12.0, 160.0));
        ui.label(RichText::new(icon).size(34.0).color(palette.line.lerp_to_gamma(palette.muted, 0.45)));
        ui.label(RichText::new(text).font(strong_font(14.5)));
        if !hint.is_empty() {
            ui.label(RichText::new(hint).color(palette.muted));
        }
    });
}

pub fn loading(ui: &mut Ui) {
    let room = ui.available_height();
    ui.vertical_centered(|ui| {
        ui.add_space((room * 0.3).clamp(12.0, 160.0));
        let color = Palette::of(ui).accent;
        ui.add(egui::Spinner::new().size(26.0).color(color));
    });
}

/// Une erreur à la place du contenu attendu. Vrai si l'on demande de réessayer.
pub fn failure(ui: &mut Ui, text: &str, error: &Failure) -> bool {
    let palette = Palette::of(ui);
    let room = ui.available_height();
    let mut retry = false;
    ui.vertical_centered(|ui| {
        ui.add_space((room * 0.25).clamp(12.0, 140.0));
        ui.label(RichText::new(icon::WARNING_CIRCLE).size(34.0).color(palette.danger));
        ui.label(RichText::new(text).font(strong_font(14.5)));
        ui.add(Label::new(RichText::new(&error.message).color(palette.muted)).selectable(true).wrap());
        ui.add_space(6.0);
        retry = button(ui, Look::Normal, icon::ARROW_CLOCKWISE, "Réessayer").clicked();
    });
    retry
}

/// Un encadré d'avertissement ou d'erreur dans le fil d'une vue.
pub fn notice(ui: &mut Ui, color: Color32, icon: &str, text: &str) {
    let frame = Frame::new()
        .fill(color.gamma_multiply(0.10))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(RADIUS)
        .inner_margin(Margin::symmetric(10, 7));
    frame.show(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.label(RichText::new(icon).size(15.0).color(color));
            ui.add(Label::new(text).selectable(true).wrap());
        });
    });
}

pub fn card<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    let palette = Palette::of(ui);
    let frame = Frame::new()
        .fill(palette.raised)
        .stroke(Stroke::new(1.0, palette.line))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(14, 12));
    frame.show(ui, content).inner
}

/// Le détail d'une fiche : le nom d'une donnée et sa valeur.
pub fn fact(ui: &mut Ui, name: &str, content: impl Into<String>) {
    let content = content.into();
    ui.horizontal_top(|ui| {
        let palette = Palette::of(ui);
        let width = 120.0_f32.min(ui.available_width() * 0.4);
        ui.allocate_ui(vec2(width, 18.0), |ui| {
            ui.set_min_width(width);
            ui.add(Label::new(RichText::new(name).color(palette.muted)).truncate());
        });
        value(ui, content);
    });
}

/// Les marges habituelles d'une vue.
pub fn page<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new().inner_margin(Margin { left: 16, right: 16, top: 10, bottom: 10 }).show(ui, content).inner
}

/// Une page qui défile, dont le texte ne s'étire pas sur toute la largeur de l'écran.
pub fn scroll_page(ui: &mut Ui, width: f32, content: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        page(ui, |ui| {
            ui.set_max_width(ui.available_width().min(width));
            content(ui);
        });
    });
}
