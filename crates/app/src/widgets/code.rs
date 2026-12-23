//! Affichage et saisie de contenus colorés.

use std::sync::Arc;

use bananats_codec::highlight::{Kind, Language, spans};
use eframe::egui::{
    self, Color32, FontId, Galley, Label, ScrollArea, TextBuffer, TextEdit, TextFormat, TextStyle, Ui,
    text::{ByteIndex, LayoutJob, LayoutSection},
    vec2,
};

use crate::theme::Palette;

/// Au-delà, le texte est affiché ligne par ligne pour rester fluide.
const WHOLE_TEXT: usize = 40_000;
/// Au-delà, la coloration coûterait plus qu'elle n'apporte pendant la saisie.
const COLOURED_EDIT: usize = 200_000;

fn color(palette: &Palette, kind: Kind) -> Color32 {
    match kind {
        Kind::Plain => palette.text,
        Kind::Key => palette.code_key,
        Kind::String => palette.code_string,
        Kind::Number => palette.code_number,
        Kind::Keyword => palette.code_keyword,
        Kind::Punctuation | Kind::Comment => palette.muted,
    }
}

fn job(text: &str, language: Language, font: &FontId, palette: &Palette, wrap: f32) -> LayoutJob {
    let mut job = LayoutJob { text: text.to_owned(), ..Default::default() };
    for (range, kind) in spans(text, language) {
        let bytes = ByteIndex(range.start)..ByteIndex(range.end);
        let format = TextFormat::simple(font.clone(), color(palette, kind));
        job.sections.push(LayoutSection::new(bytes, format));
    }
    job.wrap.max_width = wrap;
    job.wrap.break_anywhere = true;
    job
}

/// Garde la dernière mise en page de chaque texte affiché.
#[derive(Default)]
struct Colouring;

impl egui::cache::ComputerMut<(&str, Language, bool, u32), Arc<LayoutJob>> for Colouring {
    fn compute(&mut self, (text, language, dark, wrap): (&str, Language, bool, u32)) -> Arc<LayoutJob> {
        let palette = Palette::pick(dark);
        Arc::new(job(text, language, &FontId::monospace(12.5), palette, wrap as f32))
    }
}

type ColouringCache = egui::cache::FrameCache<Arc<LayoutJob>, Colouring>;

fn galley(ui: &Ui, text: &str, language: Language, wrap: f32) -> Arc<Galley> {
    let language = if text.len() > COLOURED_EDIT { Language::Plain } else { language };
    let key = (text, language, ui.visuals().dark_mode, wrap.max(1.0) as u32);
    let job = ui.memory_mut(|memory| memory.caches.cache::<ColouringCache>().get(key).clone());
    ui.fonts_mut(|fonts| fonts.layout_job((*job).clone()))
}

/// Un éditeur qui occupe toute la largeur et au moins `rows` lignes.
pub fn editor(ui: &mut Ui, id: &str, text: &mut String, language: Language, rows: usize) -> egui::Response {
    let mut layouter =
        |ui: &Ui, buffer: &dyn TextBuffer, wrap: f32| galley(ui, buffer.as_str(), language, wrap);
    let edit = TextEdit::multiline(text)
        .id_salt(id)
        .font(TextStyle::Monospace)
        .desired_width(f32::INFINITY)
        .desired_rows(rows)
        .margin(vec2(10.0, 8.0))
        .lock_focus(true)
        .layouter(&mut layouter);
    super::input::add(ui, edit)
}

/// Un texte en lecture seule, sélectionnable, qui remplit la place disponible.
pub fn viewer(ui: &mut Ui, id: &str, text: &str, language: Language) {
    let palette = Palette::of(ui);
    let frame = egui::Frame::new()
        .fill(palette.raised)
        .stroke(egui::Stroke::new(1.0, palette.line))
        .corner_radius(crate::theme::RADIUS);
    frame.show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        if text.len() <= WHOLE_TEXT {
            return short(ui, id, text, language);
        }
        long(ui, id, text, language);
    });
}

fn short(ui: &mut Ui, id: &str, text: &str, language: Language) {
    ScrollArea::vertical().id_salt(id).auto_shrink(false).show(ui, |ui| {
        let mut layouter =
            |ui: &Ui, buffer: &dyn TextBuffer, wrap: f32| galley(ui, buffer.as_str(), language, wrap);
        let mut shown = text;
        let edit = TextEdit::multiline(&mut shown)
            .id_salt(id)
            .font(TextStyle::Monospace)
            .desired_width(f32::INFINITY)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(10, 8)))
            .layouter(&mut layouter);
        ui.add(edit);
    });
}

/// Les débuts et fins de chaque ligne affichée, repliée à `width` caractères.
fn wrap(text: &str, width: usize) -> Vec<std::ops::Range<usize>> {
    let mut rows = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        let (mut from, mut count) = (0, 0);
        for (i, _) in body.char_indices() {
            if count == width {
                rows.push(start + from..start + i);
                (from, count) = (i, 0);
            }
            count += 1;
        }
        rows.push(start + from..start + body.len());
        start += line.len();
    }
    rows
}

#[derive(Clone)]
struct Wrapped {
    len: usize,
    head: u64,
    width: usize,
    rows: Arc<Vec<std::ops::Range<usize>>>,
}

fn long(ui: &mut Ui, id: &str, text: &str, language: Language) {
    let font = FontId::monospace(12.5);
    let (char_width, height) =
        ui.fonts_mut(|fonts| (fonts.glyph_width(&font, '0'), fonts.row_height(&font) + 2.0));
    let width = (((ui.available_width() - 28.0) / char_width) as usize).max(20);
    let memory = ui.scope_id().with(("repli", id));
    // relire tout le texte à chaque image serait trop long : on compare un échantillon
    let head = egui::util::hash((text.get(..256), text.as_ptr() as usize));
    let known = ui.data(|data| data.get_temp::<Wrapped>(memory));
    let wrapped = known
        .filter(|known| (known.len, known.head, known.width) == (text.len(), head, width))
        .unwrap_or_else(|| Wrapped { len: text.len(), head, width, rows: Arc::new(wrap(text, width)) });
    let rows = wrapped.rows.clone();
    ui.data_mut(|data| data.insert_temp(memory, wrapped));
    let palette = Palette::of(ui);
    ui.spacing_mut().item_spacing.y = 0.0;
    ScrollArea::vertical().id_salt(id).auto_shrink(false).show_rows(ui, height, rows.len(), |ui, visible| {
        for row in visible {
            let line = &text[rows[row].clone()];
            let job = job(line, language, &font, palette, f32::INFINITY);
            ui.horizontal(|ui| {
                ui.set_height(height);
                ui.add_space(10.0);
                ui.add(Label::new(job).selectable(true).extend());
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_are_folded_without_losing_anything() {
        let text = "abcdef\n\néèà\r\nfin";
        let rows: Vec<&str> = wrap(text, 4).into_iter().map(|range| &text[range]).collect();
        assert_eq!(rows, ["abcd", "ef", "", "éèà", "fin"]);
    }
}
