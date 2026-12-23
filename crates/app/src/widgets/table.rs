//! Un tableau qui ne dessine que ses lignes visibles : cent mille lignes coûtent autant
//! que trente.

use std::{
    collections::HashSet,
    fmt::{Debug, Display},
    hash::Hash,
};

use eframe::egui::{
    self, Align, Color32, CursorIcon, EventFilter, Id, Key, Layout, Modifiers, Rect, RichText, Role,
    ScrollArea, Sense, Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use super::icon;
use crate::{format, services::Services, theme::Palette};

const ROW: f32 = 30.0;
const HEAD: f32 = 28.0;
const PADDING: f32 = 8.0;
const CHECK: f32 = 30.0;

pub struct Column {
    pub id: &'static str,
    pub title: &'static str,
    /// Largeur minimale.
    pub width: f32,
    /// Part de la place restante ; zéro pour une largeur fixe.
    pub grow: f32,
    pub right: bool,
    pub sortable: bool,
    /// Les colonnes au rang le plus élevé disparaissent d'abord quand la place manque.
    pub drop: u8,
}

impl Column {
    pub const fn fixed(id: &'static str, title: &'static str, width: f32) -> Self {
        Self { id, title, width, grow: 0.0, right: false, sortable: true, drop: 0 }
    }

    pub const fn flex(id: &'static str, title: &'static str, width: f32, grow: f32) -> Self {
        Self { id, title, width, grow, right: false, sortable: true, drop: 0 }
    }

    pub const fn right(mut self) -> Self {
        self.right = true;
        self
    }

    pub const fn drop(mut self, rank: u8) -> Self {
        self.drop = rank;
        self
    }

    pub const fn unsorted(mut self) -> Self {
        self.sortable = false;
        self
    }
}

/// De quoi comparer deux cellules.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub enum SortKey {
    Number(f64),
    Text(Vec<(u8, u64, String)>),
}

impl SortKey {
    pub fn text(text: &str) -> Self {
        Self::Text(format::natural_key(text))
    }

    pub fn count(n: u64) -> Self {
        Self::Number(n as f64)
    }
}

/// Ce dont dépend l'ordre des lignes : version des données, nombre, filtre et tri.
type Arranged = (u64, usize, String, Option<(String, bool)>);

pub struct TableState<K> {
    /// La ligne dont le détail est affiché.
    pub opened: Option<K>,
    pub checked: HashSet<K>,
    anchor: Option<K>,
    order: Vec<usize>,
    arranged: Option<Arranged>,
    offset: f32,
    shift: f32,
    reveal: Option<usize>,
}

impl<K> Default for TableState<K> {
    fn default() -> Self {
        Self {
            opened: None,
            checked: HashSet::new(),
            anchor: None,
            order: Vec::new(),
            arranged: None,
            offset: 0.0,
            shift: 0.0,
            reveal: None,
        }
    }
}

impl<K> TableState<K> {
    /// Compense des lignes ajoutées (ou retirées) au-dessus de ce que l'on regarde.
    pub fn shift(&mut self, rows: isize) {
        if self.offset > 1.0 {
            self.shift += rows as f32 * ROW;
        }
    }

    pub fn at_top(&self) -> bool {
        self.offset < ROW
    }

    pub fn scroll_to_top(&mut self) {
        self.shift = f32::NEG_INFINITY;
    }
}

#[derive(Default)]
pub struct TableOutput {
    pub clicked: Option<usize>,
    /// La touche Suppr a été pressée.
    pub delete: bool,
    /// Le bas de la liste approche.
    pub near_end: bool,
}

/// Donne la clé de tri d'une ligne pour une colonne.
type SortBy<'a> = &'a dyn Fn(usize, &str) -> SortKey;

pub struct Table<'a, K> {
    /// Nom sous lequel le tri est retenu.
    pub name: &'a str,
    pub columns: &'a [Column],
    pub len: usize,
    pub key: &'a dyn Fn(usize) -> K,
    pub sort_key: Option<SortBy<'a>>,
    pub filter: Option<&'a dyn Fn(usize) -> bool>,
    /// Change quand les lignes ou le filtre changent.
    pub stamp: (u64, String),
    pub checkable: bool,
}

impl<K: Clone + Eq + Hash + Debug + Display> Table<'_, K> {
    pub fn show(
        self,
        ui: &mut Ui,
        cx: &Services,
        state: &mut TableState<K>,
        mut cell: impl FnMut(&mut Ui, usize, &str),
    ) -> TableOutput {
        let mut output = TableOutput::default();
        self.arrange(cx, state);
        let id = ui.scope_id().with(("tableau", self.name));
        let width = ui.available_width();
        let columns = self.layout(width - if self.checkable { CHECK } else { 0.0 });
        let focus = ui.interact(ui.available_rect_before_wrap(), id, Sense::focusable_noninteractive());
        let spacing = std::mem::take(&mut ui.spacing_mut().item_spacing.y);
        self.head(ui, cx, state, &columns);

        let page = ((ui.available_height() / ROW) as usize).max(1);
        if focus.has_focus() {
            self.keyboard(ui, id, state, page, &mut output);
        }
        let mut area = ScrollArea::vertical().id_salt(id).auto_shrink(false);
        if state.shift != 0.0 {
            area = area.vertical_scroll_offset((state.offset + std::mem::take(&mut state.shift)).max(0.0));
        }
        if let Some(row) = state.reveal.take() {
            let (top, room) = (row as f32 * ROW, ui.available_height());
            if top < state.offset {
                area = area.vertical_scroll_offset(top);
            } else if top + ROW > state.offset + room {
                area = area.vertical_scroll_offset(top + ROW - room);
            }
        }
        let total = state.order.len();
        let scrolled = area.show_viewport(ui, |ui, viewport| {
            ui.set_height(total as f32 * ROW);
            ui.set_width(ui.available_width());
            let origin = ui.min_rect().min;
            let first = (viewport.top() / ROW).max(0.0) as usize;
            let last = ((viewport.bottom() / ROW).ceil().max(0.0) as usize).min(total);
            output.near_end = last + page >= total;
            for position in first..last {
                let row = state.order[position];
                let top = origin.y + position as f32 * ROW;
                let rect = Rect::from_min_size(pos2(origin.x, top), vec2(ui.available_width(), ROW));
                self.row(ui, id, state, &columns, (position, row, rect), &mut output, &mut cell);
            }
        });
        ui.spacing_mut().item_spacing.y = spacing;
        state.offset = scrolled.state.unclamped_offset().y;
        if output.clicked.is_some() {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        output
    }

    /// Recalcule l'ordre des lignes seulement si quelque chose a changé.
    fn arrange(&self, cx: &Services, state: &mut TableState<K>) {
        let sort = cx.prefs.borrow().sort.get(self.name).cloned();
        let stamp = (self.stamp.0, self.len, self.stamp.1.clone(), sort);
        if state.arranged.as_ref() == Some(&stamp) {
            return;
        }
        state.order = (0..self.len).filter(|row| self.filter.is_none_or(|filter| filter(*row))).collect();
        if let (Some(sort_key), Some((column, descending))) = (self.sort_key, &stamp.3) {
            let compare = |a: &SortKey, b: &SortKey| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal);
            let mut keyed: Vec<_> = state.order.iter().map(|row| (sort_key(*row, column), *row)).collect();
            keyed.sort_by(|(a, _), (b, _)| if *descending { compare(b, a) } else { compare(a, b) });
            state.order = keyed.into_iter().map(|(_, row)| row).collect();
        }
        if !state.checked.is_empty() {
            let present: HashSet<K> = state.order.iter().map(|row| (self.key)(*row)).collect();
            state.checked.retain(|key| present.contains(key));
        }
        state.arranged = Some(stamp);
    }

    /// Les colonnes affichées, avec leur position et leur largeur.
    fn layout(&self, room: f32) -> Vec<(&Column, f32, f32)> {
        let mut shown: Vec<&Column> = self.columns.iter().collect();
        while shown.iter().map(|column| column.width).sum::<f32>() > room {
            let Some(rank) = shown.iter().map(|column| column.drop).max().filter(|rank| *rank > 0) else {
                break;
            };
            let last = shown.iter().rposition(|column| column.drop == rank).unwrap_or_default();
            shown.remove(last);
        }
        let spare = (room - shown.iter().map(|column| column.width).sum::<f32>()).max(0.0);
        let shares: f32 = shown.iter().map(|column| column.grow).sum();
        let mut x = if self.checkable { CHECK } else { 0.0 };
        let place = |column| {
            let column: &Column = column;
            let extra = if shares > 0.0 { spare * column.grow / shares } else { 0.0 };
            let start = x;
            x += column.width + extra;
            (column, start, column.width + extra)
        };
        shown.into_iter().map(place).collect()
    }

    fn head(&self, ui: &mut Ui, cx: &Services, state: &mut TableState<K>, columns: &[(&Column, f32, f32)]) {
        let palette = Palette::of(ui);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD), Sense::hover());
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, palette.line));
        ui.spacing_mut().item_spacing.y = 0.0;
        if self.checkable {
            let all = !state.order.is_empty() && state.checked.len() == state.order.len();
            let some = !state.checked.is_empty();
            let place = Rect::from_min_size(rect.min, vec2(CHECK, HEAD));
            let response = ui.interact(place, ui.scope_id().with("tout cocher"), Sense::click());
            let name = if all { "Tout décocher" } else { "Tout cocher" };
            check(ui, place, all, some && !all, response.hovered());
            response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, all, name));
            if response.on_hover_text(name).clicked() {
                state.checked = if all {
                    HashSet::new()
                } else {
                    state.order.iter().map(|row| (self.key)(*row)).collect()
                };
            }
        }
        let sort = cx.prefs.borrow().sort.get(self.name).cloned();
        for (column, x, width) in columns {
            let place = Rect::from_min_size(pos2(rect.left() + x, rect.top()), vec2(*width, HEAD));
            let sortable = column.sortable && self.sort_key.is_some();
            let sense = if sortable { Sense::click() } else { Sense::hover() };
            let response = ui.interact(place, ui.scope_id().with((self.name, column.id)), sense);
            let direction =
                sort.as_ref().filter(|(id, _)| id == column.id).map(|(_, descending)| *descending);
            let arrow = match direction {
                Some(true) => format!(" {}", icon::ARROW_DOWN),
                Some(false) => format!(" {}", icon::ARROW_UP),
                None => String::new(),
            };
            let color = if direction.is_some() || (sortable && response.hovered()) {
                palette.text
            } else {
                palette.muted
            };
            let (align, at) = match column.right {
                true => (egui::Align2::RIGHT_CENTER, place.right_center() - vec2(PADDING, 0.0)),
                false => (egui::Align2::LEFT_CENTER, place.left_center() + vec2(PADDING, 0.0)),
            };
            let font = egui::TextStyle::Small.resolve(ui.style());
            let painter = ui.painter().with_clip_rect(place.intersect(ui.clip_rect()));
            painter.text(at, align, format!("{}{arrow}", column.title), font, color);
            if !sortable {
                continue;
            }
            response.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Trier par {}", column.title))
            });
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                let mut prefs = cx.prefs.borrow_mut();
                // croissant, puis décroissant, puis l'ordre d'origine
                match direction {
                    None => drop(prefs.sort.insert(self.name.to_owned(), (column.id.to_owned(), false))),
                    Some(false) => {
                        drop(prefs.sort.insert(self.name.to_owned(), (column.id.to_owned(), true)))
                    }
                    Some(true) => drop(prefs.sort.remove(self.name)),
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        ui: &mut Ui,
        id: Id,
        state: &mut TableState<K>,
        columns: &[(&Column, f32, f32)],
        (position, row, rect): (usize, usize, Rect),
        output: &mut TableOutput,
        cell: &mut impl FnMut(&mut Ui, usize, &str),
    ) {
        let palette = Palette::of(ui);
        let key = (self.key)(row);
        let row_id = id.with(&key);
        let response = ui.interact(rect, row_id, Sense::click());
        let opened = state.opened.as_ref() == Some(&key);
        let checked = state.checked.contains(&key);
        let hovered = ui.rect_contains_pointer(rect);
        let fill = match (opened, checked, hovered) {
            (true, ..) => palette.selected,
            (_, true, _) => palette.selected.gamma_multiply(0.55),
            (.., true) => palette.hover.gamma_multiply(0.75),
            _ => Color32::TRANSPARENT,
        };
        ui.painter().rect_filled(rect, 0.0, fill);
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, palette.line.gamma_multiply(0.55)),
        );
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, opened, format!("Ouvrir {key}")));
        if response.clicked() {
            state.anchor = Some(key.clone());
            output.clicked = Some(row);
        }
        if self.checkable {
            let place = Rect::from_min_size(rect.min, vec2(CHECK, ROW));
            let response = ui.interact(place, row_id.with("case"), Sense::click());
            response.widget_info(|| {
                WidgetInfo::selected(Role::CheckBox, true, checked, format!("Sélectionner {key}"))
            });
            check(ui, place, checked, false, response.hovered());
            if response.clicked() {
                let range = ui
                    .input(|input| input.modifiers.shift)
                    .then(|| self.position(state, state.anchor.as_ref()));
                match range.flatten() {
                    Some(from) => {
                        let (from, to) = (from.min(position), from.max(position));
                        let keys = state.order[from..=to].iter().map(|row| (self.key)(*row));
                        state.checked.extend(keys);
                    }
                    None if checked => drop(state.checked.remove(&key)),
                    None => drop(state.checked.insert(key.clone())),
                }
                state.anchor = Some(key.clone());
            }
        }
        for (column, x, width) in columns {
            let place = Rect::from_min_size(pos2(rect.left() + x, rect.top()), vec2(*width, ROW))
                .shrink2(vec2(PADDING, 0.0));
            let layout = match column.right {
                true => Layout::right_to_left(Align::Center),
                false => Layout::left_to_right(Align::Center),
            };
            let mut inner =
                ui.new_child(UiBuilder::new().id_salt((&key, column.id)).max_rect(place).layout(layout));
            inner.set_clip_rect(place.expand2(vec2(4.0, 0.0)).intersect(ui.clip_rect()));
            inner.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            inner.spacing_mut().item_spacing.x = 4.0;
            cell(&mut inner, row, column.id);
        }
    }

    fn position(&self, state: &TableState<K>, key: Option<&K>) -> Option<usize> {
        let key = key?;
        state.order.iter().position(|row| (self.key)(*row) == *key)
    }

    fn keyboard(&self, ui: &Ui, id: Id, state: &mut TableState<K>, page: usize, output: &mut TableOutput) {
        let filter = EventFilter { vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
        let pressed = |key: Key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if self.checkable && ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::A)) {
            state.checked = state.order.iter().map(|row| (self.key)(*row)).collect();
        }
        output.delete = pressed(Key::Delete);
        let last = state.order.len().saturating_sub(1);
        let current = self.position(state, state.anchor.as_ref());
        if self.checkable
            && pressed(Key::Space)
            && let Some(position) = current
        {
            let key = (self.key)(state.order[position]);
            if !state.checked.remove(&key) {
                state.checked.insert(key);
            }
        }
        let at = current.unwrap_or_default();
        let target = if pressed(Key::ArrowDown) {
            Some(if current.is_some() { at + 1 } else { 0 })
        } else if pressed(Key::ArrowUp) {
            Some(at.saturating_sub(1))
        } else if pressed(Key::PageDown) {
            Some(at + page)
        } else if pressed(Key::PageUp) {
            Some(at.saturating_sub(page))
        } else if pressed(Key::Home) {
            Some(0)
        } else if pressed(Key::End) {
            Some(last)
        } else {
            None
        };
        if let (Some(target), false) = (target, state.order.is_empty()) {
            let target = target.min(last);
            state.anchor = Some((self.key)(state.order[target]));
            state.reveal = Some(target);
            // le détail suit la ligne courante
            if state.opened.is_some() {
                output.clicked = Some(state.order[target]);
            }
        } else if pressed(Key::Enter)
            && let Some(position) = current
        {
            output.clicked = Some(state.order[position]);
        }
    }
}

fn check(ui: &Ui, place: Rect, on: bool, partial: bool, hovered: bool) {
    let palette = Palette::of(ui);
    let square = Rect::from_center_size(place.center(), vec2(15.0, 15.0));
    let filled = on || partial;
    let (fill, line) = match (filled, hovered) {
        (true, _) => (palette.accent, palette.accent_hover),
        (false, true) => (palette.raised, palette.muted),
        (false, false) => (palette.raised, palette.line),
    };
    ui.painter().rect(square, 4.0, fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
    if filled {
        let mark = if partial { icon::MINUS } else { icon::CHECK };
        let font = egui::FontId::proportional(12.0);
        ui.painter().text(square.center(), egui::Align2::CENTER_CENTER, mark, font, palette.on_accent);
    }
}

/// Le texte d'une cellule, coupé s'il déborde.
pub fn text(ui: &mut Ui, text: impl Into<String>) {
    ui.add(egui::Label::new(RichText::new(text)).truncate());
}

pub fn faded(ui: &mut Ui, text: impl Into<String>) {
    let color = Palette::of(ui).muted;
    ui.add(egui::Label::new(RichText::new(text).color(color)).truncate());
}

pub fn code(ui: &mut Ui, text: impl Into<String>) {
    let color = Palette::of(ui).muted;
    ui.add(egui::Label::new(RichText::new(text).monospace().size(12.0).color(color)).truncate());
}
