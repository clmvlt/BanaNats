//! Couleurs, polices et réglages d'affichage.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke,
    Style, TextStyle, Theme, Ui, Visuals, vec2,
};
use serde::{Deserialize, Serialize};

pub struct Palette {
    /// Fond des vues.
    pub base: Color32,
    /// Fond de la barre latérale et des barres d'onglets.
    pub side: Color32,
    /// Champs, cartes et fenêtres.
    pub raised: Color32,
    pub line: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    /// Jaune lisible sur le fond, pour les liens et les icônes.
    pub accent_text: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub code_key: Color32,
    pub code_string: Color32,
    pub code_number: Color32,
    pub code_keyword: Color32,
}

const LIGHT: Palette = Palette {
    base: Color32::from_rgb(0xfc, 0xf9, 0xf0),
    side: Color32::from_rgb(0xf5, 0xee, 0xdc),
    raised: Color32::from_rgb(0xff, 0xff, 0xff),
    line: Color32::from_rgb(0xe5, 0xdb, 0xc3),
    hover: Color32::from_rgb(0xf3, 0xea, 0xd2),
    selected: Color32::from_rgb(0xff, 0xec, 0xa6),
    text: Color32::from_rgb(0x2e, 0x20, 0x13),
    muted: Color32::from_rgb(0x75, 0x65, 0x50),
    accent: Color32::from_rgb(0xff, 0xd2, 0x3f),
    accent_hover: Color32::from_rgb(0xff, 0xc4, 0x14),
    on_accent: Color32::from_rgb(0x2e, 0x20, 0x13),
    accent_text: Color32::from_rgb(0x8a, 0x60, 0x00),
    danger: Color32::from_rgb(0xb3, 0x38, 0x2c),
    success: Color32::from_rgb(0x4b, 0x77, 0x26),
    warning: Color32::from_rgb(0xa8, 0x5f, 0x00),
    code_key: Color32::from_rgb(0x7a, 0x45, 0x12),
    code_string: Color32::from_rgb(0x4b, 0x77, 0x26),
    code_number: Color32::from_rgb(0x1f, 0x62, 0x8e),
    code_keyword: Color32::from_rgb(0xa1, 0x3b, 0x6b),
};

const DARK: Palette = Palette {
    base: Color32::from_rgb(0x1c, 0x15, 0x0e),
    side: Color32::from_rgb(0x15, 0x0f, 0x09),
    raised: Color32::from_rgb(0x29, 0x1f, 0x15),
    line: Color32::from_rgb(0x3f, 0x31, 0x20),
    hover: Color32::from_rgb(0x32, 0x27, 0x1a),
    selected: Color32::from_rgb(0x4c, 0x3b, 0x14),
    text: Color32::from_rgb(0xf5, 0xeb, 0xd8),
    muted: Color32::from_rgb(0xb2, 0xa0, 0x87),
    accent: Color32::from_rgb(0xff, 0xd2, 0x3f),
    accent_hover: Color32::from_rgb(0xff, 0xde, 0x70),
    on_accent: Color32::from_rgb(0x2e, 0x20, 0x13),
    accent_text: Color32::from_rgb(0xff, 0xd8, 0x5e),
    danger: Color32::from_rgb(0xff, 0x8f, 0x7f),
    success: Color32::from_rgb(0xa2, 0xd1, 0x70),
    warning: Color32::from_rgb(0xff, 0xb8, 0x57),
    code_key: Color32::from_rgb(0xff, 0xd0, 0x8a),
    code_string: Color32::from_rgb(0xb4, 0xd9, 0x8b),
    code_number: Color32::from_rgb(0x8f, 0xcb, 0xee),
    code_keyword: Color32::from_rgb(0xf0, 0xa6, 0xc6),
};

impl Palette {
    pub fn of(ui: &Ui) -> &'static Self {
        Self::pick(ui.visuals().dark_mode)
    }

    pub fn of_ctx(ctx: &egui::Context) -> &'static Self {
        Self::pick(ctx.theme() == Theme::Dark)
    }

    pub fn pick(dark: bool) -> &'static Self {
        if dark { &DARK } else { &LIGHT }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Light,
    Dark,
    #[default]
    System,
}

impl Mode {
    pub const ALL: [(Self, &'static str); 3] =
        [(Self::Light, "Clair"), (Self::Dark, "Sombre"), (Self::System, "Comme le système")];

    pub fn next(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
            Self::System => Self::Light,
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        ctx.set_theme(match self {
            Self::Light => egui::ThemePreference::Light,
            Self::Dark => egui::ThemePreference::Dark,
            Self::System => egui::ThemePreference::System,
        });
    }
}

pub const RADIUS: u8 = 7;
/// Hauteur commune des boutons et des champs.
pub const CONTROL: f32 = 28.0;

/// La graisse des titres et de ce qui doit ressortir.
pub fn strong() -> FontFamily {
    FontFamily::Name("fort".into())
}

pub fn strong_font(size: f32) -> FontId {
    FontId::new(size, strong())
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    for theme in [Theme::Light, Theme::Dark] {
        let mut style = Style::default();
        dress(&mut style, theme == Theme::Dark);
        ctx.set_style_of(theme, style);
    }
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add("texte", include_bytes!("../assets/fonts/Inter-Regular.ttf"));
    add("fort", include_bytes!("../assets/fonts/Inter-SemiBold.ttf"));
    add("code", include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"));
    let icons = "phosphor".to_owned();
    fonts.font_data.insert(icons.clone(), Arc::new(egui_phosphor::Variant::Regular.font_data()));
    let family = |first: &str, second: &str| vec![first.to_owned(), icons.clone(), second.to_owned()];
    fonts.families.insert(FontFamily::Proportional, family("texte", "code"));
    fonts.families.insert(FontFamily::Monospace, family("code", "texte"));
    fonts.families.insert(strong(), family("fort", "code"));
    fonts
}

fn dress(style: &mut Style, dark: bool) {
    let palette = Palette::pick(dark);
    let mut visuals = if dark { Visuals::dark() } else { Visuals::light() };
    let radius = CornerRadius::same(RADIUS);
    visuals.panel_fill = palette.base;
    visuals.window_fill = palette.raised;
    visuals.window_stroke = Stroke::new(1.0, palette.line);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(9);
    let shadow = Shadow {
        offset: [0, 6],
        blur: 22,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 110 } else { 36 }),
    };
    visuals.window_shadow = shadow;
    visuals.popup_shadow = shadow;
    visuals.extreme_bg_color = palette.raised;
    visuals.text_edit_bg_color = Some(palette.raised);
    visuals.faint_bg_color = palette.side;
    visuals.code.bg_color = palette.side;
    visuals.hyperlink_color = palette.accent_text;
    visuals.warn_fg_color = palette.warning;
    visuals.error_fg_color = palette.danger;
    visuals.weak_text_color = Some(palette.muted);
    visuals.selection.bg_fill =
        if dark { Color32::from_rgb(0x6b, 0x52, 0x12) } else { Color32::from_rgb(0xff, 0xe0, 0x7a) };
    visuals.selection.stroke =
        Stroke::new(1.5, if dark { palette.accent } else { Color32::from_rgb(0xd9, 0xa4, 0x00) });
    visuals.indent_has_left_vline = false;
    let widget = |fill: Color32, line: Color32, text: Color32| egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0, line),
        corner_radius: radius,
        fg_stroke: Stroke::new(1.0, text),
        expansion: 0.0,
    };
    let strong_line =
        if dark { Color32::from_rgb(0x5d, 0x49, 0x2f) } else { Color32::from_rgb(0xcf, 0xc0, 0x9c) };
    visuals.widgets.noninteractive = widget(palette.base, palette.line, palette.text);
    visuals.widgets.inactive = widget(palette.raised, palette.line, palette.text);
    visuals.widgets.hovered = widget(palette.hover, strong_line, palette.text);
    visuals.widgets.active = widget(palette.selected, strong_line, palette.text);
    visuals.widgets.open = widget(palette.hover, strong_line, palette.text);
    style.visuals = visuals;

    let spacing = &mut style.spacing;
    spacing.item_spacing = vec2(8.0, 6.0);
    spacing.button_padding = vec2(10.0, 5.0);
    spacing.interact_size = vec2(CONTROL, CONTROL);
    spacing.menu_margin = Margin::same(6);
    spacing.window_margin = Margin::same(18);
    spacing.icon_width = 16.0;
    spacing.icon_width_inner = 9.0;
    spacing.icon_spacing = 7.0;
    spacing.combo_width = 60.0;
    spacing.tooltip_width = 380.0;
    spacing.scroll.floating = true;
    spacing.scroll.bar_width = 9.0;
    spacing.scroll.floating_width = 5.0;
    spacing.scroll.floating_allocated_width = 0.0;
    style.interaction.tooltip_delay = 0.35;
    style.interaction.selectable_labels = false;
    style.animation_time = 0.12;
    style.text_styles = [
        (TextStyle::Heading, strong_font(18.0)),
        (TextStyle::Body, FontId::proportional(13.5)),
        (TextStyle::Button, FontId::proportional(13.5)),
        (TextStyle::Small, FontId::proportional(11.5)),
        (TextStyle::Monospace, FontId::monospace(12.5)),
    ]
    .into();
}
