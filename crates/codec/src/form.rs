//! Un formulaire déduit d'un schéma CDDL : chaque champ sait comment se saisir et se
//! relit en CBOR. L'affichage est laissé à l'interface.

use crate::{
    cbor::{self, Value, Width},
    cddl::{Mismatch, Schema, Shape, Template},
};

/// Au-delà, le champ se saisit en notation de diagnostic.
const MAX_DEPTH: usize = 12;

#[derive(Debug, Clone)]
pub struct Node {
    /// Explication tirée des commentaires et des contraintes du schéma.
    pub hint: String,
    pub tags: Vec<u64>,
    pub control: Control,
}

#[derive(Debug, Clone)]
pub enum Control {
    Constant(Value),
    Toggle(bool),
    Select {
        options: Vec<(String, Value)>,
        chosen: Option<usize>,
    },
    Text(String),
    Number {
        text: String,
        kind: NumberKind,
    },
    /// En hexadécimal.
    Bytes(String),
    Map(Vec<Row>),
    List {
        items: Vec<Node>,
        template: Template,
        min: usize,
        max: usize,
    },
    /// Une liste dont chaque position a son propre rôle.
    Tuple(Vec<(String, Node)>),
    Variants {
        labels: Vec<String>,
        templates: Vec<Template>,
        chosen: usize,
        node: Box<Node>,
    },
    /// Tout ce qu'un champ simple ne sait pas décrire.
    Notation(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumberKind {
    Integer,
    Float(Width),
    Any,
}

#[derive(Debug, Clone)]
pub enum Row {
    /// `node` est absent tant qu'un champ facultatif n'est pas ajouté.
    Fixed { key: Value, label: String, hint: String, optional: bool, template: Template, node: Option<Node> },
    /// `* tstr => int` : des paires libres.
    Open { hint: String, key: Template, value: Template, pairs: Vec<(Node, Node)> },
    /// Présent dans la valeur de départ mais inconnu du schéma : gardé tel quel.
    Extra { label: String, key: Value, node: Node },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub path: String,
    pub message: String,
    /// Champ laissé vide, plutôt que mal rempli.
    pub missing: bool,
}

impl Node {
    /// Le formulaire d'une règle, rempli avec `value` si elle est fournie.
    pub fn new(schema: &Schema, rule: &str, value: Option<&Value>) -> Option<Self> {
        Some(build(schema, &schema.template(rule)?, value, 0))
    }

    pub fn from_template(schema: &Schema, template: &Template) -> Self {
        build(schema, template, None, template.depth())
    }

    fn plain(control: Control) -> Self {
        Self { hint: String::new(), tags: Vec::new(), control }
    }

    /// La valeur saisie, ou tout ce qui empêche de la former.
    pub fn read(&self) -> Result<Value, Vec<Issue>> {
        let mut issues = Vec::new();
        let value = self.collect("", &mut issues);
        if issues.is_empty() { Ok(value) } else { Err(issues) }
    }

    fn collect(&self, path: &str, issues: &mut Vec<Issue>) -> Value {
        let mut fail = |missing: bool, message: &str| {
            issues.push(Issue { path: path.to_owned(), message: message.to_owned(), missing });
            Value::Null
        };
        let value = match &self.control {
            Control::Constant(value) => value.clone(),
            Control::Toggle(on) => Value::Bool(*on),
            Control::Select { options, chosen } => match chosen.and_then(|chosen| options.get(chosen)) {
                Some((_, value)) => value.clone(),
                None => fail(true, "à choisir"),
            },
            Control::Text(text) => Value::text(text),
            Control::Number { text, .. } if text.trim().is_empty() => fail(true, "à remplir"),
            Control::Number { text, kind } => read_number(text.trim(), *kind).unwrap_or_else(|| {
                fail(
                    false,
                    if *kind == NumberKind::Integer { "nombre entier attendu" } else { "nombre attendu" },
                )
            }),
            Control::Bytes(text) => {
                let digits: String = text.chars().filter(|c| !c.is_whitespace()).collect();
                let digits = digits.strip_prefix("h'").and_then(|d| d.strip_suffix('\'')).unwrap_or(&digits);
                match crate::hex::parse(digits) {
                    Some(bytes) => Value::Bytes(bytes),
                    None => fail(false, "hexadécimal attendu, par exemple 01ff"),
                }
            }
            Control::Notation(text) if text.trim().is_empty() => fail(true, "à remplir"),
            Control::Notation(text) => match cbor::parse(text) {
                Ok(value) => value,
                Err(error) => fail(false, &error.to_string()),
            },
            Control::Map(rows) => {
                let mut pairs = Vec::new();
                for row in rows {
                    match row {
                        Row::Fixed { key, label, node: Some(node), .. } | Row::Extra { key, label, node } => {
                            pairs.push((key.clone(), node.collect(&join(path, label), issues)));
                        }
                        Row::Fixed { .. } => {}
                        Row::Open { pairs: open, .. } => {
                            for (key, value) in open {
                                let key = key.collect(&join(path, "clé"), issues);
                                let label = label(&key);
                                let value = value.collect(&join(path, &label), issues);
                                if pairs.iter().any(|(known, _)| *known == key) {
                                    let message = "cette clé est déjà utilisée".to_owned();
                                    issues.push(Issue { path: join(path, &label), message, missing: false });
                                }
                                pairs.push((key, value));
                            }
                        }
                    }
                }
                Value::Map(pairs)
            }
            Control::List { items, .. } => {
                let item = |(i, item): (usize, &Self)| item.collect(&format!("{path}[{i}]"), issues);
                Value::Array(items.iter().enumerate().map(item).collect())
            }
            Control::Tuple(items) => Value::Array(
                items.iter().map(|(label, item)| item.collect(&join(path, label), issues)).collect(),
            ),
            Control::Variants { node, .. } => node.collect(path, issues),
        };
        self.tags.iter().rev().fold(value, |value, tag| Value::Tag(*tag, Box::new(value)))
    }

    /// Lit la valeur et la vérifie contre le schéma.
    pub fn check(&self, schema: &Schema, rule: &str) -> Result<Value, Vec<Issue>> {
        let value = self.read()?;
        match schema.check(rule, &value) {
            Ok(()) => Ok(value),
            Err(Mismatch { path, reason }) => Err(vec![Issue { path, message: reason, missing: false }]),
        }
    }

    /// Passe à une autre des possibilités du schéma.
    pub fn choose_variant(&mut self, schema: &Schema, index: usize) {
        if let Control::Variants { templates, chosen, node, .. } = &mut self.control
            && let Some(template) = templates.get(index)
            && *chosen != index
        {
            *chosen = index;
            **node = Self::from_template(schema, template);
        }
    }
}

fn join(path: &str, label: &str) -> String {
    if path.is_empty() { label.to_owned() } else { format!("{path}.{label}") }
}

fn label(key: &Value) -> String {
    match key {
        Value::Text(text) => text.clone(),
        other => cbor::format(other),
    }
}

fn read_number(text: &str, kind: NumberKind) -> Option<Value> {
    // la virgule décimale est l'habitude française
    let text = text.replace(',', ".");
    match kind {
        NumberKind::Integer => Value::integer(&text),
        NumberKind::Float(width) => text.parse().ok().map(|n| Value::Float(n, width)),
        NumberKind::Any => Value::integer(&text).or_else(|| text.parse().ok().map(Value::float)),
    }
}

fn number_text(value: &Value) -> Option<String> {
    match value {
        Value::Int(n) => Some(n.to_string()),
        Value::Float(n, _) => Some(n.to_string()),
        other => other.bignum(),
    }
}

fn build(schema: &Schema, template: &Template, value: Option<&Value>, depth: usize) -> Node {
    let notation = |value: Option<&Value>| Control::Notation(value.map(cbor::format).unwrap_or_default());
    if depth > MAX_DEPTH {
        return Node::plain(notation(value));
    }
    let described = schema.describe(template);
    let mut value = value.cloned().or(described.default);
    let mut tags = Vec::new();
    for tag in described.tags {
        match value {
            Some(Value::Tag(found, inner)) if found == tag => value = Some(*inner),
            // la valeur ne correspond pas au schéma : la montrer brute, sans rien perdre
            Some(other) => {
                let whole = tags.iter().rev().fold(other, |value, tag| Value::Tag(*tag, Box::new(value)));
                return Node { hint: described.hint, tags: Vec::new(), control: notation(Some(&whole)) };
            }
            None => {}
        }
        tags.push(tag);
    }
    let value = value.as_ref();
    let known = match (&described.shape, value) {
        (_, None) => true,
        (Shape::Constant(expected), Some(value)) => crate::cddl::same(expected, value),
        (Shape::Toggle, Some(value)) => matches!(value, Value::Bool(_)),
        (Shape::Text, Some(value)) => matches!(value, Value::Text(_)),
        (Shape::Integer, Some(value)) => matches!(value, Value::Int(_)) || value.bignum().is_some(),
        (Shape::Float, Some(value)) => matches!(value, Value::Float(..)),
        (Shape::Number, Some(value)) => number_text(value).is_some(),
        (Shape::Bytes, Some(value)) => matches!(value, Value::Bytes(_)),
        (Shape::Map(_), Some(value)) => matches!(value, Value::Map(_)),
        (Shape::List { .. }, Some(value)) => matches!(value, Value::Array(_)),
        (Shape::Tuple(places), Some(value)) => {
            matches!(value, Value::Array(items) if items.len() == places.len())
        }
        (Shape::Select(options), Some(value)) => {
            options.iter().any(|(_, option)| crate::cddl::same(option, value))
        }
        (Shape::Variants(_) | Shape::Any, _) => true,
    };
    let control = if !known {
        notation(value)
    } else {
        match described.shape {
            Shape::Constant(value) => Control::Constant(value),
            Shape::Toggle => Control::Toggle(value == Some(&Value::Bool(true))),
            Shape::Select(options) => {
                let chosen = value.and_then(|value| {
                    options.iter().position(|(_, option)| crate::cddl::same(option, value))
                });
                Control::Select { options, chosen }
            }
            Shape::Text => Control::Text(match value {
                Some(Value::Text(text)) => text.clone(),
                _ => String::new(),
            }),
            Shape::Integer => number(value, NumberKind::Integer),
            Shape::Float => number(
                value,
                match value {
                    Some(Value::Float(_, width)) => NumberKind::Float(*width),
                    _ => NumberKind::Float(Width::Double),
                },
            ),
            Shape::Number => number(value, NumberKind::Any),
            Shape::Bytes => Control::Bytes(match value {
                Some(Value::Bytes(bytes)) => crate::hex::compact(bytes),
                _ => String::new(),
            }),
            Shape::Any => notation(value),
            Shape::Map(members) => build_map(schema, members, value, depth),
            Shape::List { item, min, max } => {
                let items: Vec<Node> = match value {
                    Some(Value::Array(items)) => {
                        items.iter().map(|value| build(schema, &item, Some(value), depth + 1)).collect()
                    }
                    _ => (0..min.min(8)).map(|_| build(schema, &item, None, depth + 1)).collect(),
                };
                Control::List { items, template: item, min, max }
            }
            Shape::Tuple(places) => {
                let values = match value {
                    Some(Value::Array(items)) => items.iter().map(Some).collect(),
                    _ => vec![None; places.len()],
                };
                let build = |((label, place), value)| (label, build(schema, &place, value, depth + 1));
                Control::Tuple(places.into_iter().zip(values).map(build).collect())
            }
            Shape::Variants(variants) => {
                let fits = |value: &Value| variants.iter().position(|(_, option)| schema.fits(option, value));
                let chosen = value.and_then(fits);
                if let (Some(value), None) = (value, chosen) {
                    return Node { hint: described.hint, tags, control: notation(Some(value)) };
                }
                let chosen = chosen.unwrap_or_default();
                let node = Box::new(build(schema, &variants[chosen].1, value, depth + 1));
                let (labels, templates) = variants.into_iter().unzip();
                Control::Variants { labels, templates, chosen, node }
            }
        }
    };
    Node { hint: described.hint, tags, control }
}

fn number(value: Option<&Value>, kind: NumberKind) -> Control {
    Control::Number { text: value.and_then(number_text).unwrap_or_default(), kind }
}

fn build_map(
    schema: &Schema,
    members: Vec<crate::cddl::Member>,
    value: Option<&Value>,
    depth: usize,
) -> Control {
    let mut left: Vec<&(Value, Value)> = match value {
        Some(Value::Map(pairs)) => pairs.iter().collect(),
        _ => Vec::new(),
    };
    let editing = value.is_some();
    let mut rows = Vec::new();
    // les clés fixes prennent leurs valeurs avant les clés libres
    for member in members.iter() {
        if let Some(key) = &member.key {
            let found = left.iter().position(|(found, _)| crate::cddl::same(key, found));
            let found = found.map(|found| &left.remove(found).1);
            let shown = found.is_some() || (!member.optional && !editing) || !member.optional;
            let node = shown.then(|| build(schema, &member.value, found, depth + 1));
            rows.push(Row::Fixed {
                key: key.clone(),
                label: label(key),
                hint: member.hint.clone(),
                optional: member.optional,
                template: member.value.clone(),
                node,
            });
        }
    }
    for member in members {
        if let (None, Some(key)) = (&member.key, member.open_key) {
            let fitting = left.extract_if(.., |(found, _)| schema.fits(&key, found));
            let build = |template: &Template, value| build(schema, template, Some(value), depth + 1);
            let pairs = fitting.map(|(k, v)| (build(&key, k), build(&member.value, v))).collect();
            rows.push(Row::Open { hint: member.hint, key, value: member.value, pairs });
        }
    }
    rows.extend(left.into_iter().map(|(key, value)| Row::Extra {
        label: label(key),
        key: key.clone(),
        node: Node::plain(Control::Notation(cbor::format(value))),
    }));
    Control::Map(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order() -> Schema {
        Schema::parse(include_str!("../../../demo/cddl/commande.cddl")).unwrap()
    }

    fn rows(node: &Node) -> &[Row] {
        match &node.control {
            Control::Map(rows) => rows,
            other => panic!("objet attendu : {other:?}"),
        }
    }

    fn row<'a>(node: &'a Node, name: &str) -> &'a Node {
        let found = rows(node).iter().find_map(|row| match row {
            Row::Fixed { label, node, .. } if label == name => node.as_ref(),
            _ => None,
        });
        found.unwrap_or_else(|| panic!("champ {name} absent"))
    }

    const MESSAGE: &str = r#"{
        "id": 37(h'000102030405060708090a0b0c0d0e0f'),
        "date": 0("2026-01-01T08:00:00Z"),
        "etat": "preparee",
        "lignes": [{"code": "CA-102", "caisses": 3, "prix": {"devise": "EUR", "centimes": 420}}],
        "relevés": {1: 13.5, 2: 13.25_1},
        "inconnu": [1, 2]
    }"#;

    #[test]
    fn an_existing_message_survives_the_form() {
        let value = cbor::parse(MESSAGE).unwrap();
        let schema = order();
        let form = Node::new(&schema, "commande", Some(&value)).unwrap();
        let mut read = form.read().unwrap();
        let mut value = value;
        for value in [&mut read, &mut value] {
            if let Value::Map(pairs) = value {
                pairs.sort_by_key(|(key, _)| label(key));
            }
        }
        assert_eq!(read, value);
        assert_eq!(row(&form, "id").tags, [37]);
        assert!(
            matches!(&row(&form, "etat").control, Control::Select { chosen: Some(1), options } if options.len() == 3)
        );
        assert!(rows(&form).iter().any(|row| matches!(row, Row::Extra { label, .. } if label == "inconnu")));
    }

    #[test]
    fn an_empty_form_says_what_is_missing() {
        let schema = order();
        let form = Node::new(&schema, "commande", None).unwrap();
        let issues = form.read().unwrap_err();
        let missing: Vec<&str> =
            issues.iter().filter(|issue| issue.missing).map(|issue| issue.path.as_str()).collect();
        assert_eq!(
            missing,
            ["etat", "lignes[0].caisses", "lignes[0].prix.devise", "lignes[0].prix.centimes"]
        );
        assert!(rows(&form).iter().any(|row| {
            matches!(row, Row::Fixed { label, optional: true, node: None, hint, .. }
                if label == "commentaire" && hint.contains("visible"))
        }));
    }

    #[test]
    fn bad_input_is_reported_where_it_is() {
        let schema = Schema::parse("m = { n: 1..5, b: bstr, f: float }").unwrap();
        let mut form = Node::new(&schema, "m", None).unwrap();
        let fill = |form: &mut Node, texts: [&str; 3]| {
            let Control::Map(rows) = &mut form.control else { panic!() };
            for (row, value) in rows.iter_mut().zip(texts) {
                let Row::Fixed { node: Some(node), .. } = row else { panic!() };
                match &mut node.control {
                    Control::Number { text, .. } | Control::Bytes(text) => *text = value.into(),
                    other => panic!("{other:?}"),
                }
            }
        };
        fill(&mut form, ["abc", "0", "1,5"]);
        let paths: Vec<String> = form.read().unwrap_err().into_iter().map(|issue| issue.path).collect();
        assert_eq!(paths, ["n", "b"]);
        fill(&mut form, ["9", "00", "1,5"]);
        assert_eq!(form.check(&schema, "m").unwrap_err()[0].path, "n");
        fill(&mut form, ["5", "h'00'", "1,5"]);
        assert_eq!(
            form.check(&schema, "m").unwrap(),
            cbor::parse("{\"n\": 5, \"b\": h'00', \"f\": 1.5}").unwrap()
        );
    }

    #[test]
    fn choices_can_be_switched() {
        let schema = Schema::parse("m = tstr / { a: int } / nil").unwrap();
        let mut form = Node::new(&schema, "m", Some(&cbor::parse("{\"a\": 1}").unwrap())).unwrap();
        assert!(matches!(form.control, Control::Variants { chosen: 1, .. }));
        form.choose_variant(&schema, 2);
        assert_eq!(form.read().unwrap(), Value::Null);
    }

    #[test]
    fn recursive_schemas_end() {
        let schema = Schema::parse("n = { v: int, ? suivant: n, enfants: [* n] }").unwrap();
        assert!(Node::new(&schema, "n", None).is_some());
        let endless = Schema::parse("n = { n: n }").unwrap();
        assert!(Node::new(&endless, "n", None).is_some());
    }

    #[test]
    fn defaults_and_constants_are_filled_in() {
        let schema =
            Schema::parse("m = { v: 2, p: uint .default 7, ok: bool, c: &(rouge: 1, vert: 2) }").unwrap();
        let mut form = Node::new(&schema, "m", None).unwrap();
        if let Control::Map(rows) = &mut form.control
            && let Some(Row::Fixed { node: Some(node), .. }) = rows.last_mut()
            && let Control::Select { options, chosen } = &mut node.control
        {
            assert_eq!(options[1].0, "vert (2)");
            *chosen = Some(1);
        }
        assert_eq!(
            form.read().unwrap(),
            cbor::parse("{\"v\": 2, \"p\": 7, \"ok\": false, \"c\": 2}").unwrap()
        );
    }
}
