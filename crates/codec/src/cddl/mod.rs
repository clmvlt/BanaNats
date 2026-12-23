//! CDDL (RFC 8610) : décrit la forme d'un message CBOR.

mod check;
mod parse;
mod shape;

use std::{collections::HashMap, sync::OnceLock};

pub use check::Mismatch;
pub(crate) use check::same;
pub use shape::Template;
pub(crate) use shape::{Member, Shape};

use crate::cbor::Value;

/// Un schéma prêt à servir : ses règles et celles que la RFC définit d'avance.
#[derive(Debug)]
pub struct Schema {
    rules: HashMap<String, Rule>,
    /// Noms des règles du fichier, dans l'ordre d'écriture.
    names: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct Rule {
    pub params: Vec<String>,
    pub body: Body,
    pub hint: String,
}

#[derive(Debug, Clone)]
pub(crate) enum Body {
    Type(Type),
    Group(Group),
}

/// Des possibilités séparées par `/`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Type(pub Vec<Choice>);

#[derive(Debug, Clone)]
pub(crate) struct Choice {
    pub base: Base,
    pub operator: Option<(Operator, Base)>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Operator {
    /// `..`, ou `...` qui exclut la borne haute.
    Range {
        inclusive: bool,
    },
    Control(String),
}

#[derive(Debug, Clone)]
pub(crate) enum Base {
    Any,
    Literal(Value),
    Name(String, Vec<Type>),
    Parens(Type),
    Map(Group),
    Array(Group),
    /// `~nom` : le contenu d'une liste, d'un objet ou d'une étiquette.
    Unwrap(String, Vec<Type>),
    /// `&groupe` : une des valeurs du groupe.
    Values(Box<Base>),
    Tag(Option<u64>, Box<Type>),
    /// `#majeur.info`
    Major(u8, Option<u64>),
}

/// Des possibilités séparées par `//`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Group(pub Vec<Vec<Entry>>);

#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub min: usize,
    pub max: usize,
    pub item: Item,
    /// Commentaire écrit en bout de ligne.
    pub hint: String,
}

#[derive(Debug, Clone)]
pub(crate) enum Item {
    /// `cut` : si la clé est là, sa valeur doit convenir.
    Member {
        key: Key,
        cut: bool,
        value: Type,
    },
    /// Sans clé : une valeur, ou un groupe désigné par son nom.
    Type(Type),
    Group(Group),
}

#[derive(Debug, Clone)]
pub(crate) enum Key {
    Literal(Value),
    Type(Box<Choice>),
}

const PRELUDE: &str = include_str!("prelude.cddl");

fn prelude() -> &'static HashMap<String, Rule> {
    static RULES: OnceLock<HashMap<String, Rule>> = OnceLock::new();
    RULES.get_or_init(|| parse::parse(PRELUDE).expect("prélude valide").0)
}

impl Schema {
    pub fn parse(source: &str) -> Result<Self, String> {
        let (rules, names) = parse::parse(source)?;
        if names.is_empty() {
            return Err("aucune règle dans ce schéma".into());
        }
        let schema = Self { rules, names };
        schema.check_references()?;
        Ok(schema)
    }

    /// Les règles contre lesquelles un message peut être vérifié. Celle qui porte le
    /// nom du fichier passe devant : c'est presque toujours le message lui-même.
    pub fn messages(&self, file_stem: &str) -> Vec<&str> {
        let mut names: Vec<&str> = self
            .names
            .iter()
            .filter(|name| {
                let rule = &self.rules[*name];
                rule.params.is_empty() && matches!(rule.body, Body::Type(_)) && !name.starts_with('$')
            })
            .map(String::as_str)
            .collect();
        names.sort_by_key(|name| *name != file_stem);
        names
    }

    pub(crate) fn rule(&self, name: &str) -> Option<&Rule> {
        self.rules.get(name).or_else(|| prelude().get(name))
    }

    /// Vérifie qu'une valeur respecte une règle.
    pub fn check(&self, rule: &str, value: &Value) -> Result<(), Mismatch> {
        check::check(self, rule, value)
    }

    fn check_references(&self) -> Result<(), String> {
        for name in &self.names {
            let rule = &self.rules[name];
            let mut missing = None;
            let mut visit = |used: &str| {
                // une prise `$nom` peut rester vide
                let known = rule.params.iter().any(|param| param == used)
                    || used.starts_with('$')
                    || self.rule(used).is_some();
                if !known {
                    missing.get_or_insert_with(|| used.to_owned());
                }
            };
            match &rule.body {
                Body::Type(body) => body.visit(&mut visit),
                Body::Group(body) => body.visit(&mut visit),
            }
            if let Some(missing) = missing {
                return Err(format!("la règle « {name} » utilise « {missing} », qui n'existe pas"));
            }
        }
        Ok(())
    }
}

impl Type {
    fn visit(&self, visit: &mut impl FnMut(&str)) {
        for choice in &self.0 {
            choice.base.visit(visit);
            if let Some((_, operand)) = &choice.operator {
                operand.visit(visit);
            }
        }
    }
}

impl Base {
    fn visit(&self, visit: &mut impl FnMut(&str)) {
        match self {
            Self::Any | Self::Literal(_) | Self::Major(..) => {}
            Self::Name(name, args) | Self::Unwrap(name, args) => {
                visit(name);
                args.iter().for_each(|arg| arg.visit(visit));
            }
            Self::Parens(inner) => inner.visit(visit),
            Self::Tag(_, inner) => inner.visit(visit),
            Self::Map(group) | Self::Array(group) => group.visit(visit),
            Self::Values(inner) => inner.visit(visit),
        }
    }
}

impl Group {
    fn visit(&self, visit: &mut impl FnMut(&str)) {
        for entry in self.0.iter().flatten() {
            match &entry.item {
                Item::Member { key, value, .. } => {
                    if let Key::Type(key) = key {
                        key.base.visit(visit);
                    }
                    value.visit(visit);
                }
                Item::Type(value) => value.visit(visit),
                Item::Group(group) => group.visit(visit),
            }
        }
    }
}
