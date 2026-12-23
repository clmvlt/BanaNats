//! Champs de saisie.

use eframe::egui::{
    self, Color32, ComboBox, CursorIcon, FontSelection, Id, Label, Response, RichText, Role, Sense, Stroke,
    TextEdit, Ui, WidgetInfo, vec2,
};

use super::icon;
use crate::theme::{CONTROL, Palette};

/// Où l'on retient le nom du champ en cours d'affichage.
fn field_name() -> Id {
    Id::unique("nom du champ")
}

/// Relie une saisie au nom de son champ, pour les lecteurs d'écran.
pub fn named(ui: &Ui, response: Response) -> Response {
    match ui.data(|data| data.get_temp::<Id>(field_name())) {
        Some(name) => response.labelled_by(name),
        None => response,
    }
}

pub fn add(ui: &mut Ui, edit: TextEdit<'_>) -> Response {
    let response = ui.add(edit);
    named(ui, response)
}

/// Le nom d'un champ au-dessus de sa saisie, et une explication dessous.
pub fn field<R>(ui: &mut Ui, name: &str, help: &str, content: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let label = ui.label(RichText::new(name).size(12.5)).id;
        ui.data_mut(|data| data.insert_temp(field_name(), label));
        let result = content(ui);
        ui.data_mut(|data| data.remove::<Id>(field_name()));
        if !help.is_empty() {
            let color = Palette::of(ui).muted;
            ui.add(Label::new(RichText::new(help).small().color(color)).wrap());
        }
        ui.add_space(6.0);
        result
    })
    .inner
}

pub fn text<'t>(value: &'t mut String, hint: &str) -> TextEdit<'t> {
    TextEdit::singleline(value)
        .hint_text(hint.to_owned())
        .desired_width(f32::INFINITY)
        .min_size(vec2(0.0, CONTROL))
        .margin(vec2(9.0, 5.0))
}

pub fn area<'t>(value: &'t mut String, hint: &str, rows: usize) -> TextEdit<'t> {
    TextEdit::multiline(value)
        .hint_text(hint.to_owned())
        .desired_width(f32::INFINITY)
        .desired_rows(rows)
        .margin(vec2(9.0, 7.0))
}

pub fn mono(edit: TextEdit<'_>) -> TextEdit<'_> {
    edit.font(FontSelection::Style(egui::TextStyle::Monospace))
}

/// Un secret, qu'un bouton permet de relire.
pub fn secret(ui: &mut Ui, value: &mut String, hint: &str) -> Response {
    let id = ui.next_auto_id().with("secret visible");
    let mut visible = ui.data(|data| data.get_temp(id)).unwrap_or(false);
    ui.horizontal(|ui| {
        let width = ui.available_width() - CONTROL - 6.0;
        let response = add(ui, text(value, hint).password(!visible).desired_width(width));
        let (symbol, name) = if visible { (icon::EYE_SLASH, "Masquer") } else { (icon::EYE, "Afficher") };
        if super::icon_button(ui, symbol, name).clicked() {
            visible = !visible;
            ui.data_mut(|data| data.insert_temp(id, visible));
        }
        response
    })
    .inner
}

pub fn search(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let color = Palette::of(ui).muted;
    let edit =
        text(value, hint).prefix(RichText::new(icon::MAGNIFYING_GLASS).color(color)).desired_width(width);
    let response = ui.add(edit);
    if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        value.clear();
    }
    response
}

/// Un interrupteur. Vrai si l'on vient de le basculer.
pub fn switch(ui: &mut Ui, on: &mut bool, name: &str) -> bool {
    switch_if(ui, true, on, name)
}

pub fn switch_if(ui: &mut Ui, enabled: bool, on: &mut bool, name: &str) -> bool {
    let palette = Palette::of(ui);
    let before = *on;
    ui.horizontal(|ui| {
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let (rect, mut response) = ui.allocate_exact_size(vec2(32.0, 18.0), sense);
        let label = ui.add(Label::new(name).sense(sense).wrap());
        if response.clicked() || label.clicked() {
            *on = !*on;
            response.mark_changed();
        }
        let progress = ui.ctx().animate_bool_responsive(response.id, *on);
        let fade = |color: Color32| if enabled { color } else { color.gamma_multiply(0.5) };
        let off = palette.line.lerp_to_gamma(palette.muted, 0.35);
        let track = off.lerp_to_gamma(palette.accent, progress);
        ui.painter().rect_filled(rect, 9.0, fade(track));
        let x = egui::lerp(rect.left() + 9.0..=rect.right() - 9.0, progress);
        let knob = if *on { palette.on_accent } else { palette.raised };
        ui.painter().circle_filled(egui::pos2(x, rect.center().y), 6.5, fade(knob));
        if response.has_focus() {
            let line = Stroke::new(1.5, palette.accent_text);
            ui.painter().rect_stroke(rect.expand(2.0), 11.0, line, egui::StrokeKind::Outside);
        }
        response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, *on, name));
        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand);
        }
    });
    before != *on
}

/// Une liste déroulante. Vrai si le choix a changé. `name` la désigne quand elle n'est
/// pas dans un champ nommé.
pub fn select<T: Clone + PartialEq, S: AsRef<str>>(
    ui: &mut Ui,
    name: &str,
    value: &mut T,
    choices: &[(T, S)],
    width: f32,
) -> bool {
    let shown = choices.iter().find(|(choice, _)| choice == value).map_or("—", |(_, name)| name.as_ref());
    let before = value.clone();
    let room = ui.available_width();
    let list = ComboBox::from_id_salt(("choix", name))
        .selected_text(shown)
        .width(if width.is_finite() { width } else { room })
        .height(320.0)
        .truncate()
        .show_ui(ui, |ui| {
            for (choice, shown) in choices {
                ui.selectable_value(value, choice.clone(), shown.as_ref());
            }
        });
    let response = named(ui, list.response);
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, true, name);
        info.current_text_value = Some(shown.to_owned());
        info
    });
    before != *value
}

/// Une pastille d'état, avec son explication au survol.
pub fn dot(ui: &mut Ui, color: Color32, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
    response.on_hover_text(name)
}
