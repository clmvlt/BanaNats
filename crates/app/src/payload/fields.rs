//! Un message CBOR champ par champ : lecture, et formulaire de saisie.

use bananats_codec::{
    cbor::{self, Value},
    cddl::Schema,
    form::{Control, Node, NumberKind, Row},
};
use eframe::egui::{CollapsingHeader, Label, RichText, Ui};

use crate::{
    format,
    theme::Palette,
    widgets::{self, Look, button, icon, icon_button, input},
};

/// Des listes plus longues sont coupées : la vue « Texte » les montre en entier.
const MAX_ITEMS: usize = 500;

fn label_of(key: &Value) -> String {
    match key {
        Value::Text(text) => text.clone(),
        other => cbor::format(other),
    }
}

fn leaf(ui: &mut Ui, name: &str, hint: &str, text: &str) {
    ui.horizontal_top(|ui| {
        let palette = Palette::of(ui);
        let response = ui.label(RichText::new(name).color(palette.muted));
        if !hint.is_empty() {
            response.on_hover_text(hint);
        }
        widgets::value(ui, text);
    });
}

fn branch(ui: &mut Ui, name: &str, hint: &str, summary: String, content: impl FnOnce(&mut Ui)) {
    let palette = Palette::of(ui);
    let title = RichText::new(format!("{name}  {summary}")).color(palette.text);
    let header = CollapsingHeader::new(title).id_salt((name, "branche")).default_open(true);
    let response = header.show(ui, content).header_response;
    if !hint.is_empty() {
        response.on_hover_text(hint);
    }
}

/// Une valeur sans schéma.
pub fn show_value(ui: &mut Ui, value: &Value) {
    match value {
        Value::Map(_) | Value::Array(_) => children(ui, value),
        _ => value_row(ui, "valeur", "", value),
    }
}

fn children(ui: &mut Ui, value: &Value) {
    match value {
        Value::Map(pairs) => {
            for (i, (key, value)) in pairs.iter().enumerate().take(MAX_ITEMS) {
                ui.push_id(i, |ui| value_row(ui, &label_of(key), "", value));
            }
            more(ui, pairs.len());
        }
        Value::Array(items) => {
            for (i, value) in items.iter().enumerate().take(MAX_ITEMS) {
                ui.push_id(i, |ui| value_row(ui, &format!("{}", i + 1), "", value));
            }
            more(ui, items.len());
        }
        _ => {}
    }
}

fn more(ui: &mut Ui, len: usize) {
    if len > MAX_ITEMS {
        let left = format::count((len - MAX_ITEMS) as u64, "élément", "éléments");
        widgets::small(ui, format!("… et {left} de plus, visibles dans l'onglet Texte"));
    }
}

fn value_row(ui: &mut Ui, name: &str, hint: &str, value: &Value) {
    match value {
        Value::Map(pairs) if !pairs.is_empty() => {
            let summary = format::count(pairs.len() as u64, "champ", "champs");
            branch(ui, name, hint, summary, |ui| children(ui, value));
        }
        Value::Array(items) if !items.is_empty() => {
            let summary = format::count(items.len() as u64, "élément", "éléments");
            branch(ui, name, hint, summary, |ui| children(ui, value));
        }
        Value::Tag(_, inner) if matches!(**inner, Value::Map(_) | Value::Array(_)) => {
            value_row(ui, name, hint, inner);
        }
        _ => leaf(ui, name, hint, &readable(value)),
    }
}

/// Le texte d'une valeur simple, avec sa traduction quand elle en a une.
fn readable(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        Value::Bool(value) => if *value { "vrai" } else { "faux" }.into(),
        Value::Bytes(bytes) => {
            let size = format::count(bytes.len() as u64, "octet", "octets");
            format!("{}  ({size})", bananats_codec::hex::compact(bytes))
        }
        Value::Tag(0, inner) => match &**inner {
            Value::Text(date) => format::precise_date(date),
            _ => cbor::format(value),
        },
        Value::Tag(1, inner) => {
            let seconds = match &**inner {
                Value::Int(n) => *n as f64,
                Value::Float(n, _) => *n,
                _ => return cbor::format(value),
            };
            match chrono::DateTime::from_timestamp_millis((seconds * 1000.0) as i64) {
                Some(date) => format::precise_date(&date.to_rfc3339()),
                None => cbor::format(value),
            }
        }
        Value::Tag(37, inner) => match &**inner {
            Value::Bytes(bytes) if bytes.len() == 16 => {
                let hex = bananats_codec::hex::compact(bytes);
                let cut = [0, 8, 12, 16, 20, 32].windows(2).map(|w| &hex[w[0]..w[1]]).collect::<Vec<_>>();
                cut.join("-")
            }
            _ => cbor::format(value),
        },
        other => cbor::format(other),
    }
}

/// Un message lu à travers son schéma : les explications sont au survol.
pub fn show_node(ui: &mut Ui, node: &Node) {
    match &node.control {
        Control::Map(rows) => show_rows(ui, rows),
        _ => node_row(ui, "valeur", "", node),
    }
}

fn show_rows(ui: &mut Ui, rows: &[Row]) {
    for (i, row) in rows.iter().enumerate() {
        ui.push_id(i, |ui| match row {
            Row::Fixed { label, hint, node: Some(node), .. } => node_row(ui, label, hint, node),
            Row::Fixed { .. } => {}
            Row::Extra { label, node, .. } => node_row(ui, label, "champ absent du schéma", node),
            Row::Open { pairs, .. } => {
                for (i, (key, node)) in pairs.iter().enumerate() {
                    let name = key.read().map(|key| label_of(&key)).unwrap_or_default();
                    ui.push_id(i, |ui| node_row(ui, &name, "", node));
                }
            }
        });
    }
}

fn node_row(ui: &mut Ui, name: &str, hint: &str, node: &Node) {
    let hint = [hint, &node.hint].into_iter().filter(|hint| !hint.is_empty()).collect::<Vec<_>>().join("\n");
    match &node.control {
        Control::Map(rows) => branch(ui, name, &hint, String::new(), |ui| show_rows(ui, rows)),
        Control::List { items, .. } => {
            let summary = format::count(items.len() as u64, "élément", "éléments");
            branch(ui, name, &hint, summary, |ui| {
                for (i, item) in items.iter().enumerate().take(MAX_ITEMS) {
                    ui.push_id(i, |ui| node_row(ui, &format!("{}", i + 1), "", item));
                }
                more(ui, items.len());
            });
        }
        Control::Tuple(items) => branch(ui, name, &hint, String::new(), |ui| {
            for (i, (label, item)) in items.iter().enumerate() {
                ui.push_id(i, |ui| node_row(ui, label, "", item));
            }
        }),
        Control::Variants { node, .. } => node_row(ui, name, &hint, node),
        Control::Select { options, chosen: Some(chosen) } if node.tags.is_empty() => {
            leaf(ui, name, &hint, &options[*chosen].0);
        }
        _ => match node.read() {
            Ok(value) => value_row(ui, name, &hint, &value),
            Err(_) => leaf(ui, name, &hint, "—"),
        },
    }
}

/// Le formulaire de saisie d'un message.
pub fn edit_node(ui: &mut Ui, schema: &Schema, node: &mut Node) {
    match &mut node.control {
        Control::Map(rows) => edit_rows(ui, schema, rows),
        _ => edit_control(ui, schema, node),
    }
}

fn edit_field(ui: &mut Ui, schema: &Schema, name: &str, hint: &str, node: &mut Node) -> bool {
    edit_field_removable(ui, schema, name, hint, node, false)
}

/// Vrai si l'on veut retirer ce champ.
fn edit_field_removable(
    ui: &mut Ui,
    schema: &Schema,
    name: &str,
    hint: &str,
    node: &mut Node,
    removable: bool,
) -> bool {
    let mut remove = false;
    let hints =
        [hint, &node.hint].into_iter().filter(|hint| !hint.is_empty()).collect::<Vec<_>>().join(" · ");
    let title = |ui: &mut Ui, remove: &mut bool| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).size(12.5));
            if removable && icon_button(ui, icon::X, &format!("Retirer {name}")).clicked() {
                *remove = true;
            }
        });
    };
    match &mut node.control {
        Control::Toggle(on) => {
            ui.horizontal(|ui| {
                input::switch(ui, on, name);
                remove = removable && icon_button(ui, icon::X, &format!("Retirer {name}")).clicked();
            });
        }
        Control::Map(_) | Control::List { .. } | Control::Tuple(_) => {
            title(ui, &mut remove);
            widgets::card(ui, |ui| edit_control(ui, schema, node));
        }
        _ => {
            title(ui, &mut remove);
            edit_control(ui, schema, node);
        }
    }
    if !hints.is_empty() {
        let color = Palette::of(ui).muted;
        ui.add(Label::new(RichText::new(hints).small().color(color)).wrap());
    }
    ui.add_space(5.0);
    remove
}

fn edit_rows(ui: &mut Ui, schema: &Schema, rows: &mut [Row]) {
    for (i, row) in rows.iter_mut().enumerate() {
        ui.push_id(i, |ui| match row {
            Row::Fixed { label, hint, node: Some(node), optional, .. } => {
                let remove = edit_field_removable(ui, schema, label, hint, node, *optional);
                if remove && let Row::Fixed { node, .. } = row {
                    *node = None;
                }
            }
            Row::Fixed { .. } => {}
            Row::Extra { label, node, .. } => {
                edit_field(ui, schema, label, "champ absent du schéma", node);
            }
            Row::Open { hint, key, value, pairs } => {
                let mut removed = None;
                for (i, (key, value)) in pairs.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        widgets::card(ui, |ui| {
                            edit_field(ui, schema, "clé", "", key);
                            if edit_field_removable(ui, schema, "valeur", "", value, true) {
                                removed = Some(i);
                            }
                        });
                    });
                }
                if let Some(removed) = removed {
                    pairs.remove(removed);
                }
                let text =
                    if hint.is_empty() { "Ajouter une entrée".into() } else { format!("Ajouter : {hint}") };
                if button(ui, Look::Quiet, icon::PLUS, &text).clicked() {
                    pairs.push((Node::from_template(schema, key), Node::from_template(schema, value)));
                }
            }
        });
    }
    let absent = |row: &Row| matches!(row, Row::Fixed { node: None, .. });
    if rows.iter().any(absent) {
        ui.horizontal_wrapped(|ui| {
            for row in rows.iter_mut() {
                if let Row::Fixed { label, hint, template, node: node @ None, .. } = row {
                    let response = button(ui, Look::Quiet, icon::PLUS, label);
                    let response =
                        if hint.is_empty() { response } else { response.on_hover_text(hint.as_str()) };
                    if response.clicked() {
                        *node = Some(Node::from_template(schema, template));
                    }
                }
            }
        });
    }
}

fn edit_control(ui: &mut Ui, schema: &Schema, node: &mut Node) {
    let mut variant = None;
    match &mut node.control {
        Control::Constant(value) => {
            widgets::muted(ui, cbor::format(value));
        }
        Control::Toggle(on) => {
            input::switch(ui, on, "activé");
        }
        Control::Select { options, chosen } => {
            let choices: Vec<_> =
                options.iter().enumerate().map(|(i, (name, _))| (Some(i), name.as_str())).collect();
            input::select(ui, "Option", chosen, &choices, f32::INFINITY);
        }
        Control::Text(text) => {
            let rows = text.lines().count().clamp(1, 8);
            if rows > 1 {
                input::add(ui, input::area(text, "", rows));
            } else {
                input::add(ui, input::text(text, ""));
            }
        }
        Control::Number { text, kind } => {
            let hint = if *kind == NumberKind::Integer { "nombre entier" } else { "nombre" };
            input::add(ui, input::text(text, hint));
        }
        Control::Bytes(text) => {
            input::add(ui, input::mono(input::text(text, "hexadécimal, par exemple 01ff")));
        }
        Control::Notation(text) => {
            input::add(
                ui,
                input::mono(input::area(text, "valeur en notation CBOR, par exemple [1, \"deux\"]", 2)),
            );
        }
        Control::Map(rows) => edit_rows(ui, schema, rows),
        Control::List { items, template, min, max } => {
            let mut removed = None;
            let removable = items.len() > *min;
            for (i, item) in items.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    if edit_field_removable(ui, schema, &format!("{}", i + 1), "", item, removable) {
                        removed = Some(i);
                    }
                });
            }
            if let Some(removed) = removed {
                items.remove(removed);
            }
            if items.len() < *max && button(ui, Look::Quiet, icon::PLUS, "Ajouter un élément").clicked() {
                items.push(Node::from_template(schema, template));
            }
        }
        Control::Tuple(items) => {
            for (i, (label, item)) in items.iter_mut().enumerate() {
                ui.push_id(i, |ui| edit_field(ui, schema, label, "", item));
            }
        }
        Control::Variants { labels, chosen, node: inner, .. } => {
            let choices: Vec<_> = labels.iter().enumerate().map(|(i, name)| (i, name.as_str())).collect();
            let mut index = *chosen;
            if input::select(ui, "Forme", &mut index, &choices, f32::INFINITY) {
                variant = Some(index);
            }
            ui.push_id("forme choisie", |ui| edit_node(ui, schema, inner));
        }
    }
    if let Some(index) = variant {
        node.choose_variant(schema, index);
    }
}
