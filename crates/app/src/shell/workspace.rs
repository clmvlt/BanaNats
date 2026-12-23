//! L'espace de travail : des onglets que l'on range dans des zones côte à côte.

use std::collections::{HashMap, HashSet};

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Id, PointerButton, Response, Role, Sense, Stroke, Style, Ui,
    Visuals, WidgetInfo, WidgetText, vec2,
};
use egui_tiles::{
    Behavior, Container, EditAction, Linear, LinearDir, SimplificationOptions, TabState, Tile, TileId, Tiles,
    Tree, UiResponse,
};

use super::{icon_of, title_of};
use crate::{
    model::Connection,
    services::{Cx, Move, Tab, TabKind},
    theme::Palette,
    views::{self, View},
    widgets::{icon, icon_button},
};

pub struct Workspace {
    tree: Tree<Tab>,
    views: HashMap<Tab, Box<dyn View>>,
    /// Les onglets utilisés, le plus récent à la fin.
    recent: Vec<Tab>,
    /// L'onglet que l'on glisse, gardé jusqu'à ce qu'il soit posé.
    dragged: Option<TileId>,
    home: Box<dyn View>,
}

impl Workspace {
    pub fn new(cx: &Cx) -> Self {
        let layout = std::mem::take(&mut cx.prefs.borrow_mut().layout);
        let mut tree: Tree<Tab> = serde_json::from_value(layout.clone())
            .unwrap_or_else(|_| Tree::empty(Id::unique("espace de travail")));
        let mut seen = HashSet::new();
        // une disposition abîmée ne doit pas afficher deux fois le même onglet
        let doubles: Vec<TileId> = tree
            .tiles
            .iter()
            .filter(|(_, tile)| matches!(tile, Tile::Pane(tab) if !seen.insert(tab.clone())))
            .map(|(id, _)| *id)
            .collect();
        for id in doubles {
            tree.remove_recursively(id);
        }
        flatten(&mut tree, None);
        cx.prefs.borrow_mut().layout = layout;
        let home = views::create(&Tab::alone(TabKind::Home));
        Self { tree, views: HashMap::new(), recent: Vec::new(), dragged: None, home }
    }

    /// L'onglet utilisé en dernier.
    pub fn current(&self) -> Option<&Tab> {
        self.recent.last().filter(|tab| self.tree.tiles.find_pane(tab).is_some())
    }

    /// Ferme les onglets des connexions qui n'existent plus.
    pub fn keep_known(&mut self, cx: &Cx, connections: &[Connection]) {
        let known: HashSet<&str> = connections.iter().map(|connection| connection.id.as_str()).collect();
        let gone: Vec<Tab> = self
            .tree
            .tiles
            .tiles()
            .filter_map(|tile| match tile {
                Tile::Pane(tab) if !tab.connection.is_empty() && !known.contains(tab.connection.as_str()) => {
                    Some(tab.clone())
                }
                _ => None,
            })
            .collect();
        for tab in gone {
            cx.live.reset(&tab.connection);
            self.close(&tab);
        }
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &Cx, names: &HashMap<String, String>) {
        for change in cx.take_moves() {
            match change {
                Move::Open(tab) => self.open(tab),
                Move::Close(tab) => self.close(&tab),
            }
        }
        if self.tree.is_empty() {
            self.recent.clear();
            self.home.ui(ui, cx);
            return;
        }
        let mut desk = Desk {
            cx,
            names,
            views: &mut self.views,
            recent: &mut self.recent,
            closing: Vec::new(),
            splitting: None,
            changed: false,
        };
        self.dragged = self.tree.dragged_id(ui.ctx()).or(self.dragged);
        self.tree.ui(&mut desk, ui);
        let (closing, splitting, changed) = (desk.closing, desk.splitting, desk.changed);
        for tab in closing {
            self.close(&tab);
        }
        if let Some((zone, direction)) = splitting {
            self.split(zone, direction);
        }
        if changed {
            flatten(&mut self.tree, self.dragged.take());
            let tree = &self.tree;
            self.views.retain(|tab, _| tree.tiles.find_pane(tab).is_some());
        }
        let layout = serde_json::to_value(&self.tree).unwrap_or_default();
        let mut prefs = cx.prefs.borrow_mut();
        if prefs.layout != layout {
            prefs.layout = layout;
        }
    }

    fn touch(&mut self, tab: &Tab) {
        self.recent.retain(|known| known != tab);
        self.recent.push(tab.clone());
    }

    fn open(&mut self, tab: Tab) {
        if let Some(id) = self.tree.tiles.find_pane(&tab) {
            self.tree.make_active(|tile, _| tile == id);
            return self.touch(&tab);
        }
        let zone = self.last_zone();
        let pane = self.tree.tiles.insert_pane(tab.clone());
        match zone.and_then(|zone| self.tree.tiles.get_mut(zone)) {
            Some(Tile::Container(Container::Tabs(tabs))) => {
                tabs.add_child(pane);
                tabs.set_active(pane);
            }
            _ => {
                let tabs = self.tree.tiles.insert_tab_tile(vec![pane]);
                self.tree.root = Some(match self.tree.root {
                    // ne devrait pas arriver : on garde ce qui est ouvert, à gauche
                    Some(root) => self.tree.tiles.insert_horizontal_tile(vec![root, tabs]),
                    None => tabs,
                });
            }
        }
        self.touch(&tab);
    }

    /// La zone de l'onglet utilisé en dernier, sinon n'importe laquelle.
    fn last_zone(&self) -> Option<TileId> {
        let tiles = &self.tree.tiles;
        let used = self.recent.iter().rev().find_map(|tab| tiles.parent_of(tiles.find_pane(tab)?));
        let any = || {
            let mut zones: Vec<TileId> = tiles
                .iter()
                .filter(|(_, tile)| matches!(tile, Tile::Container(Container::Tabs(_))))
                .map(|(id, _)| *id)
                .collect();
            zones.sort_by_key(|id| id.0);
            zones.first().copied()
        };
        used.or_else(any)
    }

    fn close(&mut self, tab: &Tab) {
        self.views.remove(tab);
        self.recent.retain(|known| known != tab);
        let Some(id) = self.tree.tiles.find_pane(tab) else { return };
        let zone = self.tree.tiles.parent_of(id);
        self.tree.remove_recursively(id);
        let Some(zone) = zone else { return };
        let left = match self.tree.tiles.get_mut(zone) {
            Some(Tile::Container(Container::Tabs(tabs))) => {
                tabs.children.retain(|child| *child != id);
                tabs.children.clone()
            }
            _ => return,
        };
        // l'onglet qui prend la place est le dernier que l'on a regardé dans cette zone
        let tiles = &self.tree.tiles;
        let next =
            self.recent.iter().rev().find_map(|tab| tiles.find_pane(tab).filter(|id| left.contains(id)));
        if let (Some(next), Some(Tile::Container(Container::Tabs(tabs)))) =
            (next, self.tree.tiles.get_mut(zone))
        {
            tabs.set_active(next);
        }
        if left.is_empty() && self.tree.root == Some(zone) {
            self.tree.root = None;
        }
    }

    /// Déplace l'onglet actif d'une zone dans une nouvelle zone voisine.
    fn split(&mut self, zone: TileId, direction: LinearDir) {
        let tiles = &mut self.tree.tiles;
        let Some(Tile::Container(Container::Tabs(tabs))) = tiles.get_mut(zone) else { return };
        let Some(active) = tabs.active.filter(|_| tabs.children.len() > 1) else { return };
        tabs.children.retain(|child| *child != active);
        tabs.active = tabs.children.last().copied();
        let parent = tiles.parent_of(zone);
        let beside = tiles.insert_tab_tile(vec![active]);
        let pair = tiles.insert_container(Linear::new(direction, vec![zone, beside]));
        match parent.and_then(|parent| tiles.get_mut(parent)) {
            Some(Tile::Container(parent)) => drop(parent.replace_child(zone, pair)),
            _ => self.tree.root = Some(pair),
        }
    }
}

/// Un onglet posé au bord d'une page ne coupe que cette page, à l'intérieur de sa zone.
/// On coupe plutôt la zone entière, avec tous ses onglets, comme le fait `split`.
fn flatten(tree: &mut Tree<Tab>, dropped: Option<TileId>) {
    while let Some((zone, nested)) = nested_container(tree) {
        let Some(Tile::Container(inner)) = tree.tiles.get(nested) else { return };
        let inside = inner.children_vec();
        let sideways = !matches!(inner, Container::Tabs(_));
        // la page restée en place retrouve les autres onglets de sa zone
        let kept = inside.iter().copied().find(|child| !contains(&tree.tiles, *child, dropped));
        let rejoining = match kept.filter(|_| sideways) {
            Some(kept) => match tree.tiles.get(kept) {
                Some(Tile::Container(Container::Tabs(tabs))) => tabs.children.clone(),
                _ => vec![kept],
            },
            None => inside.clone(),
        };
        let parent = tree.tiles.parent_of(zone);
        if let Some(Tile::Container(Container::Tabs(tabs))) = tree.tiles.get_mut(zone) {
            let place = tabs.children.iter().position(|child| *child == nested).unwrap_or_default();
            tabs.active = rejoining.first().copied();
            tabs.children.splice(place..=place, rejoining.iter().copied());
        }
        let Some(kept) = kept.filter(|_| sideways) else {
            tree.tiles.remove(nested);
            continue;
        };
        if let Some(Tile::Container(inner)) = tree.tiles.get_mut(nested) {
            let _ = inner.replace_child(kept, zone);
        }
        if !rejoining.contains(&kept) {
            tree.tiles.remove(kept);
        }
        match parent.and_then(|parent| tree.tiles.get_mut(parent)) {
            Some(Tile::Container(parent)) => drop(parent.replace_child(zone, nested)),
            _ => tree.root = Some(nested),
        }
    }
}

/// Une zone d'onglets dont un onglet est lui-même un ensemble de zones.
fn nested_container(tree: &Tree<Tab>) -> Option<(TileId, TileId)> {
    tree.tiles.iter().find_map(|(zone, tile)| {
        let Tile::Container(Container::Tabs(tabs)) = tile else { return None };
        let nested = |child: &&TileId| tree.tiles.get(**child).is_some_and(Tile::is_container);
        tabs.children.iter().find(nested).map(|nested| (*zone, *nested))
    })
}

fn contains(tiles: &Tiles<Tab>, root: TileId, wanted: Option<TileId>) -> bool {
    wanted == Some(root)
        || matches!(tiles.get(root), Some(Tile::Container(container))
            if container.children().any(|child| contains(tiles, *child, wanted)))
}

/// Ce que l'espace de travail sait faire pendant qu'il se dessine.
struct Desk<'a> {
    cx: &'a Cx,
    names: &'a HashMap<String, String>,
    views: &'a mut HashMap<Tab, Box<dyn View>>,
    recent: &'a mut Vec<Tab>,
    closing: Vec<Tab>,
    splitting: Option<(TileId, LinearDir)>,
    changed: bool,
}

impl Desk<'_> {
    fn title(&self, tab: &Tab) -> String {
        match tab.kind {
            TabKind::Connection => self.names.get(&tab.connection).cloned().unwrap_or_default(),
            _ if tab.name.is_empty() => title_of(tab.kind).to_owned(),
            _ => tab.name.clone(),
        }
    }

    fn touch(&mut self, tab: &Tab) {
        if self.recent.last() != Some(tab) {
            self.recent.retain(|known| known != tab);
            self.recent.push(tab.clone());
        }
    }
}

impl Behavior<Tab> for Desk<'_> {
    fn pane_ui(&mut self, ui: &mut Ui, _tile: TileId, tab: &mut Tab) -> UiResponse {
        let rect = ui.max_rect();
        let pressed =
            ui.input(|input| input.pointer.any_pressed().then(|| input.pointer.interact_pos()).flatten());
        if self.recent.is_empty()
            || pressed.is_some_and(|place| rect.contains(place) && ui.rect_contains_pointer(rect))
        {
            self.touch(tab);
        }
        let view = self.views.entry(tab.clone()).or_insert_with(|| views::create(tab));
        ui.push_id(&*tab, |ui| view.ui(ui, self.cx));
        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, tab: &Tab) -> WidgetText {
        self.title(tab).into()
    }

    fn tab_ui(
        &mut self,
        tiles: &mut Tiles<Tab>,
        ui: &mut Ui,
        id: Id,
        tile: TileId,
        state: &TabState,
    ) -> Response {
        let palette = Palette::of(ui);
        let Some(tab) = tiles.get_pane(&tile).cloned() else {
            return ui.allocate_response(vec2(0.0, 0.0), Sense::hover());
        };
        let title = self.title(&tab);
        let owner = match tab.kind {
            TabKind::Connection => String::new(),
            _ => self.names.get(&tab.connection).cloned().unwrap_or_default(),
        };
        let color = if state.active { palette.text } else { palette.muted };
        let lay = |text: String, size: f32, color: Color32, width: f32| {
            let text = egui::RichText::new(text).size(size).color(color);
            let wrap = Some(egui::TextWrapMode::Truncate);
            WidgetText::from(text).into_galley(ui, wrap, width, FontId::proportional(size))
        };
        let name = lay(title.clone(), 13.0, color, 190.0);
        let owner = lay(owner, 11.0, palette.muted, 110.0);
        let gap = if owner.size().x > 0.0 { 6.0 } else { 0.0 };
        let width = 32.0 + name.size().x + gap + owner.size().x + 28.0;
        let (_, rect) = ui.allocate_space(vec2(width, ui.available_height()));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, state.active, &title));
        // l'onglet actif reste visible quand il change ou quand sa zone change de taille
        let (memory, seen) = (ui.scope_id().with("onglet visible"), (tile, ui.clip_rect().width() as i32));
        if state.active && ui.data(|data| data.get_temp(memory)) != Some(seen) {
            ui.data_mut(|data| data.insert_temp(memory, seen));
            response.scroll_to_me(None);
        }
        if state.is_being_dragged || !ui.is_rect_visible(rect) {
            return response;
        }
        let fill = match (state.active, response.hovered()) {
            (true, _) => palette.base,
            (false, true) => palette.hover,
            _ => Color32::TRANSPARENT,
        };
        ui.painter().rect_filled(rect, 0.0, fill);
        if state.active {
            ui.painter().hline(rect.x_range(), rect.top() + 1.0, Stroke::new(2.0, palette.accent));
        }
        ui.painter().vline(rect.right(), rect.y_range(), Stroke::new(1.0, palette.line));
        let middle = rect.center().y;
        let mark = if state.active { palette.accent_text } else { palette.muted };
        let font = FontId::proportional(15.0);
        ui.painter().text(
            egui::pos2(rect.left() + 18.0, middle),
            Align2::CENTER_CENTER,
            icon_of(tab.kind),
            font,
            mark,
        );
        let mut x = rect.left() + 32.0;
        for galley in [name, owner] {
            let size = galley.size();
            ui.painter().galley(egui::pos2(x, middle - size.y / 2.0), galley, color);
            x += size.x + gap;
        }
        let cross = egui::Rect::from_center_size(egui::pos2(rect.right() - 14.0, middle), vec2(18.0, 18.0));
        let close =
            ui.interact(cross, id.with("fermer"), Sense::click()).on_hover_cursor(CursorIcon::Default);
        close.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Fermer {title}")));
        if state.active || response.hovered() || close.hovered() {
            if close.hovered() {
                ui.painter().rect_filled(cross, 5.0, palette.line);
            }
            ui.painter().text(
                cross.center(),
                Align2::CENTER_CENTER,
                icon::X,
                FontId::proportional(12.0),
                color,
            );
        }
        if close.clicked() || response.clicked_by(PointerButton::Middle) {
            self.closing.push(tab);
        } else if response.clicked() || response.drag_started() {
            self.touch(&tab);
        }
        response
    }

    fn top_bar_right_ui(
        &mut self,
        _tiles: &Tiles<Tab>,
        ui: &mut Ui,
        tile: TileId,
        tabs: &egui_tiles::Tabs,
        scroll: &mut f32,
    ) {
        if ui.ui_contains_pointer() || ui.rect_contains_pointer(ui.max_rect()) {
            let wheel = ui.input(|input| input.smooth_scroll_delta());
            *scroll -= wheel.x + wheel.y;
        }
        if tabs.children.len() < 2 {
            return;
        }
        ui.spacing_mut().item_spacing.x = 0.0;
        if icon_button(ui, icon::SQUARE_SPLIT_VERTICAL, "Partager vers le bas").clicked() {
            self.splitting = Some((tile, LinearDir::Vertical));
        }
        if icon_button(ui, icon::SQUARE_SPLIT_HORIZONTAL, "Partager vers la droite").clicked() {
            self.splitting = Some((tile, LinearDir::Horizontal));
        }
    }

    fn on_edit(&mut self, _action: EditAction) {
        self.changed = true;
    }

    fn tab_bar_height(&self, _style: &Style) -> f32 {
        34.0
    }

    fn gap_width(&self, _style: &Style) -> f32 {
        4.0
    }

    fn min_size(&self) -> f32 {
        180.0
    }

    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions { all_panes_must_have_tabs: true, ..Default::default() }
    }

    fn tab_bar_color(&self, visuals: &Visuals) -> Color32 {
        Palette::pick(visuals.dark_mode).side
    }

    fn tab_bar_hline_stroke(&self, visuals: &Visuals) -> Stroke {
        Stroke::new(1.0, Palette::pick(visuals.dark_mode).line)
    }

    fn drag_preview_color(&self, visuals: &Visuals) -> Color32 {
        Palette::pick(visuals.dark_mode).accent.gamma_multiply(0.25)
    }

    fn drag_preview_stroke(&self, visuals: &Visuals) -> Stroke {
        Stroke::new(1.5, Palette::pick(visuals.dark_mode).accent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La disposition en toutes lettres : `[a b*]` pour une zone, `(… | …)` côte à côte.
    fn drawn(tree: &Tree<Tab>, id: TileId) -> String {
        let all = |children: Vec<TileId>| children.into_iter().map(|child| drawn(tree, child));
        match tree.tiles.get(id).unwrap() {
            Tile::Pane(tab) => tab.name.clone(),
            Tile::Container(Container::Tabs(tabs)) => {
                let mark = |child: &TileId| if tabs.active == Some(*child) { "*" } else { "" };
                let shown = tabs.children.iter().map(|child| drawn(tree, *child) + mark(child));
                format!("[{}]", shown.collect::<Vec<_>>().join(" "))
            }
            Tile::Container(other) => {
                format!("({})", all(other.children_vec()).collect::<Vec<_>>().join(" | "))
            }
        }
    }

    fn pane(tiles: &mut Tiles<Tab>, name: &str) -> TileId {
        tiles.insert_pane(Tab::new(TabKind::Stream, "c", name))
    }

    #[test]
    fn a_tab_dropped_on_an_edge_splits_the_whole_zone() {
        let mut tiles = Tiles::default();
        let [a, b, c, d] = ["a", "b", "c", "d"].map(|name| pane(&mut tiles, name));
        // d vient d'être posé sous b
        let nested = tiles.insert_vertical_tile(vec![b, d]);
        let zone = tiles.insert_tab_tile(vec![a, nested, c]);
        let mut tree = Tree::new(Id::unique("essai"), zone, tiles);
        flatten(&mut tree, Some(d));
        assert_eq!(drawn(&tree, tree.root.unwrap()), "([a b* c] | d)");
        flatten(&mut tree, None);
        assert_eq!(drawn(&tree, tree.root.unwrap()), "([a b* c] | d)");
    }

    #[test]
    fn neighbours_stay_where_they_are() {
        let mut tiles = Tiles::default();
        let [a, b, c, d] = ["a", "b", "c", "d"].map(|name| pane(&mut tiles, name));
        // d vient d'être posé à gauche de b, dans la zone de droite
        let nested = tiles.insert_horizontal_tile(vec![d, b]);
        let left = tiles.insert_tab_tile(vec![a]);
        let right = tiles.insert_tab_tile(vec![nested, c]);
        let root = tiles.insert_vertical_tile(vec![left, right]);
        let mut tree = Tree::new(Id::unique("essai"), root, tiles);
        flatten(&mut tree, Some(d));
        assert_eq!(drawn(&tree, root), "([a*] | (d | [b* c]))");
    }

    #[test]
    fn a_zone_never_holds_another_one() {
        let mut tiles = Tiles::default();
        let [a, b, c] = ["a", "b", "c"].map(|name| pane(&mut tiles, name));
        let nested = tiles.insert_tab_tile(vec![b, c]);
        let zone = tiles.insert_tab_tile(vec![a, nested]);
        let mut tree = Tree::new(Id::unique("essai"), zone, tiles);
        flatten(&mut tree, None);
        assert_eq!(drawn(&tree, zone), "[a b* c]");
    }
}
