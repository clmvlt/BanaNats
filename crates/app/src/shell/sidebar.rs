//! La barre latérale : connexions, sections et réglages.

use eframe::egui::{
    self, Align, Align2, CursorIcon, FontId, Image, Layout, Rect, Response, Role, ScrollArea, Sense, Ui,
    WidgetInfo, vec2,
};

use super::{Connections, SECTIONS, icon_of, title_of};
use crate::{
    live::Status,
    model::Connection,
    services::{Services, Tab, TabKind},
    theme::{Mode, Palette, RADIUS, strong_font},
    widgets::{self, icon, icon_button},
};

const ROW: f32 = 29.0;

struct Item<'a> {
    id: egui::Id,
    text: &'a str,
    icon: &'a str,
    indent: f32,
    active: bool,
    /// Place laissée à droite pour d'autres boutons.
    reserve: f32,
}

fn item(ui: &mut Ui, item: Item<'_>) -> Response {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let response = ui.interact(rect, item.id, Sense::click());
    let fill = match (item.active, response.hovered()) {
        (true, _) => palette.selected,
        (false, true) => palette.hover,
        _ => egui::Color32::TRANSPARENT,
    };
    ui.painter().rect_filled(rect, RADIUS, fill);
    let mut x = rect.left() + 8.0 + item.indent;
    if !item.icon.is_empty() {
        let color = if item.active { palette.accent_text } else { palette.muted };
        ui.painter().text(
            egui::pos2(x + 8.0, rect.center().y),
            Align2::CENTER_CENTER,
            item.icon,
            FontId::proportional(16.0),
            color,
        );
        x += 24.0;
    }
    let room = Rect::from_min_max(egui::pos2(x, rect.top()), rect.max - vec2(item.reserve + 4.0, 0.0));
    let galley = egui::WidgetText::from(item.text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        room.width().max(10.0),
        FontId::proportional(13.5),
    );
    ui.painter().galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, palette.text);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, item.active, item.text));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn show(ui: &mut Ui, cx: &Services, connections: &Connections, current: Option<&Tab>) {
    brand(ui, cx);
    ui.spacing_mut().item_spacing.y = 2.0;
    let is = |tab: &Tab| current == Some(tab);
    let home = Tab::alone(TabKind::Home);
    let entry = |ui: &mut Ui, tab: Tab| {
        let row = Item {
            id: ui.scope_id().with(tab.kind),
            text: title_of(tab.kind),
            icon: icon_of(tab.kind),
            indent: 0.0,
            active: is(&tab),
            reserve: 0.0,
        };
        if item(ui, row).clicked() {
            cx.open(tab);
        }
    };
    entry(ui, home);
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(2.0);
    let foot = 3.0 * (ROW + 2.0) + 14.0;
    let room = (ui.available_height() - foot).max(60.0);
    ScrollArea::vertical().id_salt("connexions").auto_shrink(false).max_height(room).show(ui, |ui| {
        for connection in connections.data.as_deref().into_iter().flatten() {
            ui.push_id(&connection.id, |ui| connection_rows(ui, cx, connection, current));
        }
    });
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(2.0);
    entry(ui, Tab::alone(TabKind::Journal));
    entry(ui, Tab::alone(TabKind::Settings));
    entry(ui, Tab::alone(TabKind::About));
}

fn brand(ui: &mut Ui, cx: &Services) {
    ui.horizontal(|ui| {
        ui.set_height(36.0);
        let logo = Image::new(&cx.logo).fit_to_exact_size(vec2(26.0, 26.0)).sense(Sense::click());
        ui.add_space(4.0);
        let picture = ui.add(logo);
        let name =
            egui::Label::new(egui::RichText::new("BanaNats").font(strong_font(16.0))).sense(Sense::click());
        let name = ui.add(name);
        for response in [&picture, &name] {
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Accueil"));
        }
        if picture.on_hover_cursor(CursorIcon::PointingHand).clicked()
            || name.on_hover_cursor(CursorIcon::PointingHand).clicked()
        {
            cx.open(Tab::alone(TabKind::Home));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mode = cx.prefs.borrow().theme;
            let (symbol, name) = match mode {
                Mode::Light => (icon::SUN, "Thème clair"),
                Mode::Dark => (icon::MOON, "Thème sombre"),
                Mode::System => (icon::MONITOR, "Thème du système"),
            };
            if icon_button(ui, symbol, name).clicked() {
                cx.prefs.borrow_mut().theme = mode.next();
                mode.next().apply(ui.ctx());
            }
        });
    });
    ui.add_space(4.0);
}

fn connection_rows(ui: &mut Ui, cx: &Services, connection: &Connection, current: Option<&Tab>) {
    let palette = Palette::of(ui);
    let id = &connection.id;
    let expanded = cx.prefs.borrow().expanded.contains(id);
    let status = if expanded { Some(cx.live.status(id)) } else { cx.live.peek(id) };
    let caret = if expanded { icon::CARET_DOWN } else { icon::CARET_RIGHT };
    let settings = Tab::new(TabKind::Connection, id, "");
    let row = Item {
        id: ui.scope_id().with("connexion"),
        text: &connection.name,
        icon: caret,
        indent: 0.0,
        active: current == Some(&settings),
        reserve: 48.0,
    };
    let response = item(ui, row);
    let mut side = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(response.rect.shrink2(vec2(4.0, 0.0)))
            .layout(Layout::right_to_left(Align::Center)),
    );
    side.spacing_mut().item_spacing.x = 2.0;
    if icon_button(&mut side, icon::GEAR_SIX, &format!("Réglages de {}", connection.name)).clicked() {
        cx.open(settings);
    }
    if let Some(status) = status {
        let (color, text) = match &status {
            Status::Connected => (palette.success, "Connecté".to_owned()),
            Status::Connecting => (palette.warning, "Connexion en cours".to_owned()),
            Status::Disconnected(error) if error.is_empty() => (palette.danger, "Déconnecté".to_owned()),
            Status::Disconnected(error) => (palette.danger, format!("Déconnecté : {error}")),
        };
        widgets::input::dot(&mut side, color, &text);
    }
    if response.clicked() {
        let mut prefs = cx.prefs.borrow_mut();
        if !prefs.expanded.remove(id) {
            prefs.expanded.insert(id.clone());
        }
    }
    if !expanded {
        return;
    }
    for (kind, name) in SECTIONS {
        // la section reste allumée quand l'onglet montre une de ses ressources
        let active = current.is_some_and(|tab| {
            tab.connection == *id && title_of(tab.kind) == name && tab.kind != TabKind::Connection
        });
        let row = Item {
            id: ui.scope_id().with(kind),
            text: name,
            icon: icon_of(kind),
            indent: 22.0,
            active,
            reserve: 0.0,
        };
        if item(ui, row).clicked() {
            cx.open(Tab::new(kind, id, ""));
        }
    }
    ui.add_space(4.0);
}
