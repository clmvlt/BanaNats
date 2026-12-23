//! Traduit un type du schéma en ce qu'il faut demander à l'utilisateur.

use super::{
    Base, Body, Choice, Entry, Group, Item, Key, Operator, Schema, Type,
    check::{Checker, Scope},
};
use crate::cbor::{self, Value};

/// Un type et le contexte où il est écrit, prêt à remplir un nouveau champ.
#[derive(Debug, Clone)]
pub struct Template {
    types: Type,
    scope: Scope,
    depth: usize,
}

impl Template {
    pub(crate) fn depth(&self) -> usize {
        self.depth
    }
}

pub(crate) struct Described {
    pub shape: Shape,
    pub hint: String,
    pub tags: Vec<u64>,
    pub default: Option<Value>,
}

pub(crate) enum Shape {
    Constant(Value),
    Toggle,
    Select(Vec<(String, Value)>),
    Text,
    Integer,
    Float,
    Number,
    Bytes,
    Map(Vec<Member>),
    List { item: Template, min: usize, max: usize },
    Tuple(Vec<(String, Template)>),
    Variants(Vec<(String, Template)>),
    Any,
}

pub(crate) struct Member {
    pub key: Option<Value>,
    pub open_key: Option<Template>,
    pub value: Template,
    pub optional: bool,
    pub hint: String,
}

const MAX_NAMES: usize = 32;

impl Schema {
    pub(crate) fn template(&self, rule: &str) -> Option<Template> {
        self.rule(rule)?;
        let base = Base::Name(rule.to_owned(), Vec::new());
        Some(Template {
            types: Type(vec![Choice { base, operator: None }]),
            scope: Scope::default(),
            depth: 0,
        })
    }

    pub(crate) fn fits(&self, template: &Template, value: &Value) -> bool {
        Checker::new(self).types(&template.types, value, &template.scope, 0)
    }

    pub(crate) fn describe(&self, template: &Template) -> Described {
        let mut found = Described { shape: Shape::Any, hint: String::new(), tags: Vec::new(), default: None };
        self.shape(&template.types, &template.scope, template.depth, 0, &mut found);
        found
    }

    fn shape(&self, types: &Type, scope: &Scope, depth: usize, names: usize, found: &mut Described) {
        let template =
            |types: Type, scope: &Scope| Template { types, scope: scope.clone(), depth: depth + 1 };
        if names > MAX_NAMES {
            return;
        }
        let choice = match types.0.as_slice() {
            [choice] => choice,
            choices => {
                let constants: Option<Vec<Value>> = choices
                    .iter()
                    .map(|choice| match choice.operator {
                        None => self.constant(&choice.base, scope, 0),
                        Some(_) => None,
                    })
                    .collect();
                found.shape = match constants {
                    Some(values) => {
                        Shape::Select(values.into_iter().map(|v| (option_label(&v), v)).collect())
                    }
                    None => Shape::Variants(
                        choices
                            .iter()
                            .map(|choice| {
                                (self.choice_label(choice), template(Type(vec![choice.clone()]), scope))
                            })
                            .collect(),
                    ),
                };
                return;
            }
        };
        if let Some((operator, operand)) = &choice.operator {
            self.explain(&choice.base, operator, operand, scope, found);
        }
        if let Some((Operator::Range { .. }, _)) = &choice.operator {
            let float = matches!(self.constant(&choice.base, scope, 0), Some(Value::Float(..)));
            found.shape = if float { Shape::Float } else { Shape::Integer };
            return;
        }
        match &choice.base {
            Base::Any | Base::Unwrap(..) | Base::Tag(None, _) => {}
            Base::Literal(value) => found.shape = Shape::Constant(value.clone()),
            Base::Parens(inner) => self.shape(inner, scope, depth, names + 1, found),
            Base::Tag(Some(tag), inner) => {
                found.tags.push(*tag);
                self.shape(inner, scope, depth, names + 1, found);
            }
            Base::Major(major, info) => {
                found.shape = match (major, info) {
                    (0 | 1, _) => Shape::Integer,
                    (2, _) => Shape::Bytes,
                    (3, _) => Shape::Text,
                    (7, Some(20)) => Shape::Constant(Value::Bool(false)),
                    (7, Some(21)) => Shape::Constant(Value::Bool(true)),
                    (7, Some(22)) => Shape::Constant(Value::Null),
                    (7, Some(23)) => Shape::Constant(Value::Undefined),
                    (7, Some(25..=27)) => Shape::Float,
                    _ => Shape::Any,
                };
            }
            Base::Values(group) => {
                let named = self.named_values(group, scope);
                found.shape = if named.is_empty() { Shape::Any } else { Shape::Select(named) };
            }
            Base::Map(group) => found.shape = self.map_shape(group, scope, depth),
            Base::Array(group) => found.shape = self.array_shape(group, scope, depth),
            Base::Name(name, args) => {
                if let Some((types, outer)) = scope.find(name) {
                    return self.shape(&types, &outer, depth, names + 1, found);
                }
                let Some(rule) = self.rule(name) else { return };
                if found.hint.is_empty() {
                    found.hint.clone_from(&rule.hint);
                }
                if !self.names.contains(name) {
                    match name.as_str() {
                        "bool" => return found.shape = Shape::Toggle,
                        "int" | "integer" | "unsigned" | "bigint" => return found.shape = Shape::Integer,
                        "number" => return found.shape = Shape::Number,
                        "float" | "float16-32" | "float32-64" => return found.shape = Shape::Float,
                        "tdate" => push_hint(&mut found.hint, "date, par exemple 2026-01-31T08:00:00Z"),
                        "time" => push_hint(&mut found.hint, "secondes depuis 1970"),
                        "biguint" | "bignint" => return found.shape = Shape::Integer,
                        _ => {}
                    }
                }
                if let Body::Type(types) = &rule.body {
                    let scope = Scope::bind(&rule.params, args, scope);
                    self.shape(types, &scope, depth, names + 1, found);
                }
            }
        }
    }

    /// Dit la contrainte en clair ; `.default` donne aussi la valeur de départ.
    fn explain(
        &self,
        base: &Base,
        operator: &Operator,
        operand: &Base,
        scope: &Scope,
        found: &mut Described,
    ) {
        let shown = |base: &Base| self.constant(base, scope, 0).map(|value| cbor::format(&value));
        let hint = match operator {
            Operator::Range { inclusive } => match (shown(base), shown(operand)) {
                (Some(low), Some(high)) => {
                    format!("de {low} à {high}{}", if *inclusive { "" } else { " exclu" })
                }
                _ => return,
            },
            Operator::Control(name) => {
                if name == "default" {
                    found.default = self.constant(operand, scope, 0);
                    return;
                }
                let size = match operand {
                    Base::Parens(Type(choices)) => match choices.as_slice() {
                        [Choice { base, operator: Some((Operator::Range { .. }, high)) }] => {
                            shown(base).zip(shown(high)).map(|(low, high)| format!("{low} à {high}"))
                        }
                        _ => None,
                    },
                    _ => shown(operand),
                };
                let Some(value) = size else { return };
                match name.as_str() {
                    "size" => format!("{value} octets"),
                    "regexp" | "pcre" => format!("motif {}", value.trim_matches('"')),
                    "lt" => format!("inférieur à {value}"),
                    "le" => format!("au plus {value}"),
                    "gt" => format!("supérieur à {value}"),
                    "ge" => format!("au moins {value}"),
                    "ne" => format!("sauf {value}"),
                    "eq" => format!("égal à {value}"),
                    _ => return,
                }
            }
        };
        push_hint(&mut found.hint, &hint);
    }

    fn map_shape(&self, group: &Group, scope: &Scope, depth: usize) -> Shape {
        if let [entries] = group.0.as_slice() {
            let mut members = Vec::new();
            return match self.flatten(entries, scope, depth, false, 0, &mut members) {
                Some(()) => Shape::Map(members),
                None => Shape::Any,
            };
        }
        self.group_variants(group, scope, depth, Base::Map)
    }

    fn group_variants(&self, group: &Group, scope: &Scope, depth: usize, wrap: fn(Group) -> Base) -> Shape {
        let variant = |(i, entries): (usize, &Vec<Entry>)| {
            let first = entries.iter().find_map(|entry| match &entry.item {
                Item::Member { key: Key::Literal(key), .. } => Some(option_label(key)),
                _ => None,
            });
            let base = wrap(Group(vec![entries.clone()]));
            let types = Type(vec![Choice { base, operator: None }]);
            let label = first.map_or_else(|| format!("forme {}", i + 1), |first| format!("avec {first}"));
            (label, Template { types, scope: scope.clone(), depth: depth + 1 })
        };
        Shape::Variants(group.0.iter().enumerate().map(variant).collect())
    }

    /// Met à plat les groupes inclus. `None` si l'objet ne se résume pas à des champs.
    fn flatten(
        &self,
        entries: &[Entry],
        scope: &Scope,
        depth: usize,
        optional: bool,
        nesting: usize,
        members: &mut Vec<Member>,
    ) -> Option<()> {
        if nesting > MAX_NAMES {
            return None;
        }
        let template = |types: Type| Template { types, scope: scope.clone(), depth: depth + 1 };
        for entry in entries {
            let optional = optional || entry.min == 0;
            match &entry.item {
                Item::Member { key: Key::Literal(key), value, .. } => members.push(Member {
                    key: Some(key.clone()),
                    open_key: None,
                    value: template(value.clone()),
                    optional,
                    hint: entry.hint.clone(),
                }),
                Item::Member { key: Key::Type(key), value, .. } => members.push(Member {
                    key: None,
                    open_key: Some(template(Type(vec![(**key).clone()]))),
                    value: template(value.clone()),
                    optional,
                    hint: entry.hint.clone(),
                }),
                Item::Group(Group(choices)) if choices.len() == 1 && entry.max == 1 => {
                    self.flatten(&choices[0], scope, depth, optional, nesting + 1, members)?;
                }
                Item::Type(Type(choices)) if choices.len() == 1 && entry.max == 1 => {
                    let (group, inner) = self.as_group(&choices[0].base, scope, 0)?;
                    let [entries] = group.0.as_slice() else { return None };
                    self.flatten(entries, &inner, depth, optional, nesting + 1, members)?;
                }
                _ => return None,
            }
        }
        Some(())
    }

    fn array_shape(&self, group: &Group, scope: &Scope, depth: usize) -> Shape {
        let entries = match group.0.as_slice() {
            [entries] => entries,
            _ => return self.group_variants(group, scope, depth, Base::Array),
        };
        let template =
            |types: &Type| Template { types: types.clone(), scope: scope.clone(), depth: depth + 1 };
        let value = |entry: &Entry| match &entry.item {
            Item::Member { value, .. } => Some(template(value)),
            // un groupe répété prend plusieurs places : trop pour une simple liste
            Item::Type(types) => {
                let group = types.0.iter().any(|choice| self.as_group(&choice.base, scope, 0).is_some());
                (!group).then(|| template(types))
            }
            Item::Group(_) => None,
        };
        if let [entry] = entries.as_slice()
            && (entry.min, entry.max) != (1, 1)
        {
            let list = value(entry).map(|item| Shape::List { item, min: entry.min, max: entry.max });
            return list.unwrap_or(Shape::Any);
        }
        let place = |(i, entry): (usize, &Entry)| {
            let label = match &entry.item {
                Item::Member { key: Key::Literal(key), .. } => option_label(key),
                _ => (i + 1).to_string(),
            };
            value(entry).filter(|_| (entry.min, entry.max) == (1, 1)).map(|template| (label, template))
        };
        entries.iter().enumerate().map(place).collect::<Option<_>>().map_or(Shape::Any, Shape::Tuple)
    }

    fn named_values(&self, base: &Base, scope: &Scope) -> Vec<(String, Value)> {
        let group = match base {
            Base::Map(group) => Some((group.clone(), scope.clone())),
            other => self.as_group(other, scope, 0),
        };
        let Some((group, scope)) = group else { return Vec::new() };
        let mut found = Vec::new();
        for entry in group.0.iter().flatten() {
            let (name, types) = match &entry.item {
                Item::Member { key: Key::Literal(key), value, .. } => (Some(option_label(key)), value),
                Item::Member { value, .. } | Item::Type(value) => (None, value),
                Item::Group(_) => continue,
            };
            if let [Choice { base, operator: None }] = types.0.as_slice()
                && let Some(value) = self.constant(base, &scope, 0)
            {
                let text = option_label(&value);
                found.push((name.map_or(text.clone(), |name| format!("{name} ({text})")), value));
            }
        }
        found
    }

    fn choice_label(&self, choice: &Choice) -> String {
        match &choice.base {
            Base::Any | Base::Unwrap(..) => "autre".into(),
            Base::Literal(value) => option_label(value),
            Base::Name(name, _) => match name.as_str() {
                "tstr" | "text" => "texte".into(),
                "bstr" | "bytes" => "octets".into(),
                "int" | "uint" | "nint" | "integer" => "entier".into(),
                "float" | "float16" | "float32" | "float64" | "number" => "nombre".into(),
                "bool" => "vrai ou faux".into(),
                "nil" | "null" => "null".into(),
                "any" => "autre".into(),
                _ => name.clone(),
            },
            Base::Parens(Type(choices)) => match choices.as_slice() {
                [choice] => self.choice_label(choice),
                _ => "autre".into(),
            },
            Base::Map(_) => "objet".into(),
            Base::Array(_) => "liste".into(),
            Base::Values(_) => "valeur nommée".into(),
            Base::Tag(Some(tag), _) => format!("étiquette {tag}"),
            Base::Tag(None, _) => "étiquette".into(),
            Base::Major(major, info) => super::check::major_name(*major, *info).into(),
        }
    }
}

fn option_label(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        other => cbor::format(other),
    }
}

fn push_hint(hint: &mut String, more: &str) {
    if !hint.is_empty() {
        hint.push_str(" · ");
    }
    hint.push_str(more);
}
