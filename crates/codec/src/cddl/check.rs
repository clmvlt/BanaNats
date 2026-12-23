//! Vérification d'une valeur contre un schéma.

use std::{cell::RefCell, collections::BTreeSet, fmt, rc::Rc};

use regex_lite::Regex;

use super::{Base, Body, Choice, Entry, Group, Item, Key, Operator, Schema, Type};
use crate::cbor::{self, Value};

/// Une règle récursive ne doit pas épuiser la pile.
const MAX_DEPTH: usize = 128;

/// L'écart le plus précis trouvé entre la valeur et le schéma.
#[derive(Debug, Clone, PartialEq)]
pub struct Mismatch {
    /// Chemin de l'élément fautif, vide pour la valeur entière.
    pub path: String,
    pub reason: String,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            return f.write_str(&self.reason);
        }
        write!(f, "{} : {}", self.path, self.reason)
    }
}

pub(super) fn check(schema: &Schema, rule: &str, value: &Value) -> Result<(), Mismatch> {
    let checker = Checker::new(schema);
    if checker.name(rule, &[], value, &Scope::default(), 0) {
        return Ok(());
    }
    Err(checker.worst.into_inner().map(|(_, mismatch)| mismatch).unwrap_or_else(|| Mismatch {
        path: String::new(),
        reason: format!("ne correspond pas à « {rule} »"),
    }))
}

/// Les arguments d'une règle générique, avec le contexte où ils ont été écrits.
#[derive(Debug, Clone, Default)]
pub(super) struct Scope(Option<Rc<Bound>>);

#[derive(Debug)]
struct Bound {
    args: Vec<(String, Type)>,
    outer: Scope,
}

pub(super) struct Checker<'a> {
    schema: &'a Schema,
    path: RefCell<Vec<String>>,
    worst: RefCell<Option<(usize, Mismatch)>>,
}

impl<'a> Checker<'a> {
    pub(super) fn new(schema: &'a Schema) -> Self {
        Self { schema, path: RefCell::default(), worst: RefCell::default() }
    }

    /// Garde l'écart situé le plus profondément : c'est lui qui explique le refus.
    fn fail(&self, reason: impl FnOnce() -> String) -> bool {
        let path = self.path.borrow();
        let mut worst = self.worst.borrow_mut();
        if worst.as_ref().is_none_or(|(depth, _)| path.len() > *depth) {
            let mut text = String::new();
            for part in path.iter() {
                if !text.is_empty() && !part.starts_with('[') {
                    text.push('.');
                }
                text.push_str(part);
            }
            *worst = Some((path.len(), Mismatch { path: text, reason: reason() }));
        }
        false
    }

    fn within(&self, part: String, check: impl FnOnce() -> bool) -> bool {
        self.path.borrow_mut().push(part);
        let fits = check();
        self.path.borrow_mut().pop();
        fits
    }

    /// Essaie sans retenir les écarts : une clé d'un autre type n'est pas une erreur.
    fn quietly(&self, check: impl FnOnce() -> bool) -> bool {
        let kept = self.worst.borrow().clone();
        let fits = check();
        *self.worst.borrow_mut() = kept;
        fits
    }

    pub(super) fn types(&self, types: &Type, value: &Value, scope: &Scope, depth: usize) -> bool {
        if depth > MAX_DEPTH {
            return self.fail(|| "imbrication trop profonde".into());
        }
        types.0.iter().any(|choice| self.choice(choice, value, scope, depth + 1))
    }

    fn choice(&self, choice: &Choice, value: &Value, scope: &Scope, depth: usize) -> bool {
        match &choice.operator {
            None => self.base(&choice.base, value, scope, depth),
            Some((Operator::Range { inclusive }, high)) => {
                self.range(&choice.base, high, *inclusive, value, scope)
            }
            Some((Operator::Control(name), operand)) => {
                self.base(&choice.base, value, scope, depth)
                    && self.control(name, operand, value, scope, depth)
            }
        }
    }

    fn base(&self, base: &Base, value: &Value, scope: &Scope, depth: usize) -> bool {
        if depth > MAX_DEPTH {
            return self.fail(|| "imbrication trop profonde".into());
        }
        match base {
            Base::Any => true,
            Base::Literal(expected) => {
                same(expected, value) || self.fail(|| format!("{} attendu", cbor::format(expected)))
            }
            Base::Name(name, args) => self.name(name, args, value, scope, depth),
            Base::Parens(inner) => self.types(inner, value, scope, depth),
            Base::Map(group) => match value {
                Value::Map(pairs) => self.map(group, pairs, scope, depth),
                _ => self.fail(|| format!("objet attendu, {} trouvé", value.kind())),
            },
            Base::Array(group) => match value {
                Value::Array(items) => self.array(group, items, scope, depth),
                _ => self.fail(|| format!("liste attendue, {} trouvé", value.kind())),
            },
            Base::Tag(tag, inner) => match value {
                Value::Tag(found, value) if tag.is_none_or(|tag| tag == *found) => {
                    self.types(inner, value, scope, depth)
                }
                _ => self.fail(|| match tag {
                    Some(tag) => format!("étiquette {tag} attendue, {} trouvé", value.kind()),
                    None => format!("étiquette attendue, {} trouvé", value.kind()),
                }),
            },
            Base::Major(major, info) => {
                is_major(*major, *info, value)
                    || self.fail(|| format!("{} attendu, {} trouvé", major_name(*major, *info), value.kind()))
            }
            Base::Unwrap(name, _) => match self.schema.rule(name).map(|rule| &rule.body) {
                Some(Body::Type(Type(choices))) => match choices.as_slice() {
                    [Choice { base: Base::Tag(_, inner), .. }] => self.types(inner, value, scope, depth),
                    _ => self.name(name, &[], value, scope, depth),
                },
                _ => self.name(name, &[], value, scope, depth),
            },
            Base::Values(group) => {
                let mut allowed = Vec::new();
                self.values(group, scope, &mut allowed, depth);
                allowed.iter().any(|(types, scope)| self.types(types, value, scope, depth + 1))
            }
        }
    }

    fn name(&self, name: &str, args: &[Type], value: &Value, scope: &Scope, depth: usize) -> bool {
        if let Some((bound, outer)) = scope.find(name) {
            return self.types(&bound, value, &outer, depth + 1);
        }
        let Some(rule) = self.schema.rule(name) else {
            return self.fail(|| format!("« {name} » n'est pas définie"));
        };
        let scope = Scope::bind(&rule.params, args, scope);
        match &rule.body {
            Body::Type(types) => self.types(types, value, &scope, depth + 1),
            // un groupe d'un seul élément sans clé vaut pour cet élément
            Body::Group(group) => group.0.iter().any(|entries| match entries.as_slice() {
                [Entry { item: Item::Type(types) | Item::Member { value: types, .. }, .. }] => {
                    self.types(types, value, &scope, depth + 1)
                }
                _ => self.fail(|| format!("« {name} » est un groupe, pas une valeur")),
            }),
        }
    }

    /// Les valeurs qu'énumère un groupe : `&(rouge: 1, vert: 2)`.
    fn values(&self, base: &Base, scope: &Scope, found: &mut Vec<(Type, Scope)>, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        let (group, scope) = match base {
            Base::Map(group) => (group, scope.clone()),
            Base::Name(name, args) => match self.schema.rule(name) {
                Some(rule) => match &rule.body {
                    Body::Group(group) => (group, Scope::bind(&rule.params, args, scope)),
                    Body::Type(types) => return found.push((types.clone(), scope.clone())),
                },
                None => return,
            },
            _ => return,
        };
        for entry in group.0.iter().flatten() {
            match &entry.item {
                Item::Member { value, .. } => found.push((value.clone(), scope.clone())),
                Item::Type(Type(choices)) => match choices.as_slice() {
                    [Choice { base: base @ Base::Name(..), operator: None }] => {
                        self.values(base, &scope, found, depth + 1);
                    }
                    _ => found.push((Type(choices.clone()), scope.clone())),
                },
                Item::Group(group) => self.values(&Base::Map(group.clone()), &scope, found, depth + 1),
            }
        }
    }

    fn range(&self, low: &Base, high: &Base, inclusive: bool, value: &Value, scope: &Scope) -> bool {
        let (Some(low), Some(high)) = (self.constant(low, scope), self.constant(high, scope)) else {
            return self.fail(|| "intervalle sans bornes numériques".into());
        };
        // un intervalle d'entiers n'accepte pas de décimaux, et inversement
        let same_kind = std::mem::discriminant(&low) == std::mem::discriminant(value);
        let fits = same_kind
            && matches!((order(&low, value), order(value, &high)), (Some(a), Some(b))
                if a.is_le() && (b.is_lt() || (inclusive && b.is_eq())));
        fits || self.fail(|| {
            let (low, high) = (cbor::format(&low), cbor::format(&high));
            format!("valeur de {low} à {high} attendue")
        })
    }

    /// Une valeur fixe, éventuellement désignée par un nom.
    fn constant(&self, base: &Base, scope: &Scope) -> Option<Value> {
        self.schema.constant(base, scope, 0)
    }

    fn control(&self, name: &str, operand: &Base, value: &Value, scope: &Scope, depth: usize) -> bool {
        let bound = || self.constant(operand, scope);
        let compare = |accept: fn(std::cmp::Ordering) -> bool, sign: &str| {
            let Some(bound) = bound() else { return true };
            order(value, &bound).is_some_and(accept)
                || self.fail(|| format!("doit être {sign} {}", cbor::format(&bound)))
        };
        match name {
            "lt" => compare(|order| order.is_lt(), "inférieur à"),
            "le" => compare(|order| order.is_le(), "inférieur ou égal à"),
            "gt" => compare(|order| order.is_gt(), "supérieur à"),
            "ge" => compare(|order| order.is_ge(), "supérieur ou égal à"),
            "eq" => bound().is_none_or(|bound| {
                same(&bound, value) || self.fail(|| format!("{} attendu", cbor::format(&bound)))
            }),
            "ne" => {
                bound().is_none_or(|bound| !same(&bound, value) || self.fail(|| "valeur interdite".into()))
            }
            "size" => {
                let size = match value {
                    Value::Text(text) => text.len(),
                    Value::Bytes(bytes) => bytes.len(),
                    // `uint .size 2` : un entier qui tient sur deux octets
                    Value::Int(n) => {
                        let Some(Value::Int(size)) = bound() else { return true };
                        let fits = size >= 16 || (0..1_i128 << (8 * size.max(0))).contains(n);
                        return fits || self.fail(|| format!("doit tenir sur {size} octets"));
                    }
                    _ => return true,
                };
                let size = Value::Int(size as i128);
                self.quietly(|| self.base(operand, &size, scope, depth + 1))
                    || self.fail(|| format!("taille {} refusée", cbor::format(&size)))
            }
            "regexp" | "pcre" => {
                let (Some(Value::Text(pattern)), Value::Text(text)) = (bound(), value) else { return true };
                let whole = if name == "regexp" { format!("^(?:{pattern})$") } else { pattern.clone() };
                match Regex::new(&whole) {
                    Ok(regex) => {
                        regex.is_match(text) || self.fail(|| format!("doit suivre le motif {pattern}"))
                    }
                    Err(_) => self.fail(|| format!("motif illisible : {pattern}")),
                }
            }
            "and" | "within" => self.base(operand, value, scope, depth + 1),
            "cbor" | "cborseq" => {
                let Value::Bytes(bytes) = value else { return true };
                let inner = match name {
                    "cbor" => cbor::decode(bytes),
                    _ => cbor::decode_all(bytes).map(Value::Array),
                };
                match inner {
                    Ok(inner) => self.base(operand, &inner, scope, depth + 1),
                    Err(error) => self.fail(|| format!("CBOR imbriqué illisible : {error}")),
                }
            }
            "bits" => {
                let set: Vec<i128> = match value {
                    Value::Int(n) => (0..64).filter(|bit| n >> bit & 1 == 1).collect(),
                    Value::Bytes(bytes) => (0..bytes.len() as i128 * 8)
                        .filter(|bit| bytes[(bit / 8) as usize] >> (bit % 8) & 1 == 1)
                        .collect(),
                    _ => return true,
                };
                set.iter().all(|bit| self.quietly(|| self.base(operand, &Value::Int(*bit), scope, depth + 1)))
                    || self.fail(|| "bit non prévu".into())
            }
            // `.default`, `.feature` et les contrôles plus récents n'excluent rien
            _ => true,
        }
    }

    fn map(&self, group: &Group, pairs: &[(Value, Value)], scope: &Scope, depth: usize) -> bool {
        group.0.iter().any(|entries| {
            let mut taken = vec![false; pairs.len()];
            if !self.members(entries, pairs, &mut taken, scope, depth) {
                return false;
            }
            match taken.iter().position(|taken| !taken) {
                None => true,
                Some(extra) => {
                    let part = label(&pairs[extra].0);
                    self.within(part, || self.fail(|| "champ non prévu".into()))
                }
            }
        })
    }

    /// Attribue des paires à chaque entrée. Les clés fixes passent d'abord, pour que
    /// `* tstr => any` ne prenne pas un champ décrit plus loin.
    fn members(
        &self,
        entries: &[Entry],
        pairs: &[(Value, Value)],
        taken: &mut Vec<bool>,
        scope: &Scope,
        depth: usize,
    ) -> bool {
        let open = |entry: &&Entry| matches!(entry.item, Item::Member { key: Key::Type(_), .. });
        let fixed = entries.iter().filter(|entry| !open(entry));
        fixed.chain(entries.iter().filter(open)).all(|entry| self.member(entry, pairs, taken, scope, depth))
    }

    fn member(
        &self,
        entry: &Entry,
        pairs: &[(Value, Value)],
        taken: &mut Vec<bool>,
        scope: &Scope,
        depth: usize,
    ) -> bool {
        if depth > MAX_DEPTH {
            return self.fail(|| "imbrication trop profonde".into());
        }
        match &entry.item {
            Item::Member { key: Key::Literal(key), cut, value } => {
                let found = (0..pairs.len()).find(|i| !taken[*i] && same(key, &pairs[*i].0));
                let Some(found) = found else {
                    return entry.min == 0
                        || self.within(label(key), || self.fail(|| "champ obligatoire absent".into()));
                };
                let fits = self.within(label(key), || self.types(value, &pairs[found].1, scope, depth + 1));
                taken[found] |= fits;
                fits || (!cut && entry.min == 0)
            }
            Item::Member { key: Key::Type(key), value, .. } => {
                let mut count = 0;
                for (i, (found, content)) in pairs.iter().enumerate() {
                    if count >= entry.max || taken[i] {
                        continue;
                    }
                    let key_fits = self.quietly(|| self.choice(key, found, scope, depth + 1));
                    if key_fits && self.within(label(found), || self.types(value, content, scope, depth + 1))
                    {
                        taken[i] = true;
                        count += 1;
                    }
                }
                count >= entry.min || self.fail(|| format!("au moins {} champs attendus", entry.min))
            }
            Item::Type(Type(choices)) => {
                let groups: Option<Vec<(Group, Scope)>> =
                    choices.iter().map(|choice| self.schema.as_group(&choice.base, scope, 0)).collect();
                match groups {
                    Some(groups) => self.inline(entry, &groups, pairs, taken, depth),
                    None => self.fail(|| "valeur sans clé dans un objet".into()),
                }
            }
            Item::Group(group) => self.inline(entry, &[(group.clone(), scope.clone())], pairs, taken, depth),
        }
    }

    fn inline(
        &self,
        entry: &Entry,
        groups: &[(Group, Scope)],
        pairs: &[(Value, Value)],
        taken: &mut Vec<bool>,
        depth: usize,
    ) -> bool {
        let mut count = 0;
        while count < entry.max {
            let before = taken.clone();
            let fits = groups.iter().any(|(group, scope)| {
                group.0.iter().any(|entries| {
                    taken.clone_from(&before);
                    self.members(entries, pairs, taken, scope, depth + 1)
                })
            });
            if !fits {
                *taken = before;
                break;
            }
            count += 1;
            // rien de nouveau n'a été pris : recommencer n'apporterait rien
            if *taken == before {
                return true;
            }
        }
        count >= entry.min
    }

    fn array(&self, group: &Group, items: &[Value], scope: &Scope, depth: usize) -> bool {
        let ends = self.sequence(group, items, 0, scope, depth);
        if ends.contains(&items.len()) {
            return true;
        }
        match ends.last() {
            Some(extra) => self.within(format!("[{extra}]"), || self.fail(|| "élément non prévu".into())),
            None => self.fail(|| "liste incomplète".into()),
        }
    }

    /// Toutes les positions où le groupe peut s'arrêter en partant de `start`.
    fn sequence(
        &self,
        group: &Group,
        items: &[Value],
        start: usize,
        scope: &Scope,
        depth: usize,
    ) -> BTreeSet<usize> {
        if depth > MAX_DEPTH {
            return BTreeSet::new();
        }
        let mut ends = BTreeSet::new();
        for entries in &group.0 {
            let mut reached = BTreeSet::from([start]);
            for entry in entries {
                reached = self.repeat(entry, items, &reached, scope, depth);
            }
            ends.extend(reached);
        }
        ends
    }

    fn repeat(
        &self,
        entry: &Entry,
        items: &[Value],
        starts: &BTreeSet<usize>,
        scope: &Scope,
        depth: usize,
    ) -> BTreeSet<usize> {
        let mut ends = if entry.min == 0 { starts.clone() } else { BTreeSet::new() };
        let mut frontier = starts.clone();
        let mut count = 0;
        while count < entry.max && !frontier.is_empty() {
            count += 1;
            let next: BTreeSet<usize> = frontier
                .iter()
                .flat_map(|start| self.once(&entry.item, items, *start, scope, depth))
                .collect();
            if count < entry.min {
                // au-delà de la liste, plus aucune progression n'est possible
                if next == frontier {
                    return next;
                }
                frontier = next;
                continue;
            }
            frontier = next.difference(&ends).copied().collect();
            ends.extend(next);
        }
        ends
    }

    fn once(
        &self,
        item: &Item,
        items: &[Value],
        start: usize,
        scope: &Scope,
        depth: usize,
    ) -> BTreeSet<usize> {
        let types = match item {
            Item::Group(group) => return self.sequence(group, items, start, scope, depth + 1),
            // dans une liste, la clé n'est qu'une explication
            Item::Member { value, .. } => value,
            Item::Type(types) => types,
        };
        let mut ends = BTreeSet::new();
        for choice in &types.0 {
            if let Some((group, scope)) = self.schema.as_group(&choice.base, scope, 0) {
                ends.extend(self.sequence(&group, items, start, &scope, depth + 1));
                continue;
            }
            let fits = |value| self.choice(choice, value, scope, depth + 1);
            match items.get(start) {
                Some(value) if self.within(format!("[{start}]"), || fits(value)) => {
                    ends.insert(start + 1);
                }
                Some(_) => {}
                None => {
                    self.within(format!("[{start}]"), || self.fail(|| "élément manquant".into()));
                }
            }
        }
        ends
    }
}

impl Schema {
    /// Le groupe que désigne un nom, ou que déplie `~nom`.
    pub(super) fn as_group(&self, base: &Base, scope: &Scope, depth: usize) -> Option<(Group, Scope)> {
        let (Base::Name(name, args) | Base::Unwrap(name, args)) = base else { return None };
        if depth > MAX_DEPTH || scope.find(name).is_some() {
            return None;
        }
        let rule = self.rule(name)?;
        let scope = Scope::bind(&rule.params, args, scope);
        match &rule.body {
            Body::Group(group) => Some((group.clone(), scope)),
            Body::Type(Type(choices)) => match (base, choices.as_slice()) {
                (Base::Unwrap(..), [Choice { base: Base::Map(group) | Base::Array(group), .. }]) => {
                    Some((group.clone(), scope))
                }
                (_, [Choice { base: inner @ (Base::Name(..) | Base::Unwrap(..)), operator: None }]) => {
                    self.as_group(inner, &scope, depth + 1)
                }
                _ => None,
            },
        }
    }

    pub(super) fn constant(&self, base: &Base, scope: &Scope, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        let single = |types: &Type, scope: &Scope| match types.0.as_slice() {
            [Choice { base, operator: None }] => self.constant(base, scope, depth + 1),
            _ => None,
        };
        match base {
            Base::Literal(value) => Some(value.clone()),
            Base::Parens(types) => single(types, scope),
            Base::Name(name, args) => {
                if let Some((types, outer)) = scope.find(name) {
                    return single(&types, &outer);
                }
                let rule = self.rule(name)?;
                match &rule.body {
                    Body::Type(types) => single(types, &Scope::bind(&rule.params, args, scope)),
                    Body::Group(_) => None,
                }
            }
            _ => None,
        }
    }
}

impl Scope {
    pub(super) fn bind(params: &[String], args: &[Type], outer: &Self) -> Self {
        if params.is_empty() {
            return Self::default();
        }
        let args = params.iter().cloned().zip(args.iter().cloned()).collect();
        Self(Some(Rc::new(Bound { args, outer: outer.clone() })))
    }

    pub(super) fn find(&self, name: &str) -> Option<(Type, Self)> {
        let bound = self.0.as_ref()?;
        let (_, types) = bound.args.iter().find(|(param, _)| param == name)?;
        Some((types.clone(), bound.outer.clone()))
    }
}

fn label(key: &Value) -> String {
    match key {
        Value::Text(text) => text.clone(),
        other => cbor::format(other),
    }
}

/// L'égalité du schéma : la taille d'un flottant ne compte pas.
pub(crate) fn same(expected: &Value, found: &Value) -> bool {
    match (expected, found) {
        (Value::Float(a, _), Value::Float(b, _)) => a == b || (a.is_nan() && b.is_nan()),
        _ => expected == found,
    }
}

fn order(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => Some(a.cmp(b)),
        (Value::Float(a, _), Value::Float(b, _)) => a.partial_cmp(b),
        (Value::Int(a), Value::Float(b, _)) => (*a as f64).partial_cmp(b),
        (Value::Float(a, _), Value::Int(b)) => a.partial_cmp(&(*b as f64)),
        _ => None,
    }
}

fn is_major(major: u8, info: Option<u64>, value: &Value) -> bool {
    match (major, value) {
        (0, Value::Int(n)) => *n >= 0 && info.is_none_or(|info| *n == i128::from(info)),
        (1, Value::Int(n)) => *n < 0 && info.is_none_or(|info| -1 - n == i128::from(info)),
        (2, Value::Bytes(_)) | (3, Value::Text(_)) | (4, Value::Array(_)) | (5, Value::Map(_)) => true,
        (6, Value::Tag(..)) => true,
        (7, Value::Bool(value)) => info.is_none_or(|info| info == 20 + u64::from(*value)),
        (7, Value::Null) => matches!(info, None | Some(22)),
        (7, Value::Undefined) => matches!(info, None | Some(23)),
        (7, Value::Simple(n)) => info.is_none_or(|info| info == u64::from(*n)),
        // les émetteurs raccourcissent les flottants : seule la précision doit suffire
        (7, Value::Float(n, _)) => match info {
            Some(25 | 26) => n.is_nan() || f64::from(*n as f32) == *n,
            Some(info) => info == 27,
            None => true,
        },
        _ => false,
    }
}

pub(super) fn major_name(major: u8, info: Option<u64>) -> &'static str {
    match (major, info) {
        (0, _) => "entier positif",
        (1, _) => "entier négatif",
        (2, _) => "octets",
        (3, _) => "texte",
        (4, _) => "liste",
        (5, _) => "objet",
        (6, _) => "valeur étiquetée",
        (_, Some(20)) => "false",
        (_, Some(21)) => "true",
        (_, Some(22)) => "null",
        (_, Some(23)) => "undefined",
        (_, Some(25..=27)) => "nombre décimal",
        _ => "valeur simple",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(schema: &str, value: &str) -> Result<(), String> {
        let schema = Schema::parse(schema).unwrap();
        let first = schema.names[0].clone();
        schema.check(&first, &cbor::parse(value).unwrap()).map_err(|mismatch| mismatch.to_string())
    }

    #[track_caller]
    fn accepts(schema: &str, values: &[&str]) {
        for value in values {
            assert_eq!(verdict(schema, value), Ok(()), "{schema} doit accepter {value}");
        }
    }

    #[track_caller]
    fn refuses(schema: &str, values: &[&str]) {
        for value in values {
            assert!(verdict(schema, value).is_err(), "{schema} doit refuser {value}");
        }
    }

    #[test]
    fn simple_types() {
        accepts("a = uint", &["0", "18446744073709551615"]);
        refuses("a = uint", &["-1", "1.0", "\"1\""]);
        accepts("a = int / tstr", &["-5", "\"x\""]);
        accepts("a = integer", &["99999999999999999999999"]);
        accepts("a = float64", &["1.5", "1.5_1"]);
        refuses("a = float32", &["1.1"]);
        accepts("a = bool", &["true", "false"]);
        accepts("a = tdate", &["0(\"2026-01-01T00:00:00Z\")"]);
        refuses("a = tdate", &["\"2026-01-01T00:00:00Z\"", "1(5)"]);
        accepts("a = \"x\" / 4 / nil / h'00'", &["\"x\"", "4", "null", "h'00'"]);
        accepts("a = any", &["[1, {}]"]);
        refuses("a = 1.5", &["1.25"]);
    }

    #[test]
    fn maps() {
        let person = "p = { nom: tstr, ? age: uint, * tstr => bool }";
        accepts(person, &["{\"nom\": \"a\"}", "{\"age\": 3, \"nom\": \"a\", \"x\": true}"]);
        refuses(person, &["{}", "{\"nom\": 1}", "{\"nom\": \"a\", \"x\": 1}", "{\"nom\": \"a\", 1: true}"]);
        assert_eq!(
            verdict(person, "{\"nom\": \"a\", \"age\": \"x\"}").unwrap_err(),
            "age : entier positif attendu, texte trouvé"
        );
        assert_eq!(verdict(person, "{\"age\": 1}").unwrap_err(), "nom : champ obligatoire absent");
        accepts("m = { 1 => int, -2: tstr }", &["{1: 5, -2: \"\"}"]);
        accepts("m = { + int => int }", &["{1: 1}"]);
        refuses("m = { + int => int }", &["{}"]);
        accepts("m = { * tstr => any, a: int }", &["{\"a\": 1, \"b\": \"x\"}"]);
        refuses("m = { * tstr => any, a: int }", &["{\"b\": 1}"]);
        accepts("m = { a: int // b: tstr }", &["{\"a\": 1}", "{\"b\": \"\"}"]);
        refuses("m = { a: int // b: tstr }", &["{\"a\": 1, \"b\": \"\"}", "{}"]);
    }

    #[test]
    fn groups_and_generics() {
        let schema = "m = { commun, x: int }\ncommun = (id: uint, ? note: tstr)";
        accepts(schema, &["{\"id\": 1, \"x\": 2}", "{\"id\": 1, \"x\": 2, \"note\": \"\"}"]);
        refuses(schema, &["{\"x\": 2}"]);
        accepts("m = { ? (a: int, b: int) }", &["{}", "{\"a\": 1, \"b\": 2}"]);
        refuses("m = { ? (a: int, b: int) }", &["{\"a\": 1}"]);
        accepts("m = env<int>\nenv<t> = { corps: t, suite: [* t] }", &["{\"corps\": 1, \"suite\": [2]}"]);
        refuses("m = env<int>\nenv<t> = { corps: t, suite: [* t] }", &["{\"corps\": 1, \"suite\": [\"\"]}"]);
        accepts("m = a<b<int>>\na<t> = [t]\nb<t> = { v: t }", &["[{\"v\": 1}]"]);
        accepts("c = &(rouge: 1, vert: 2)", &["1", "2"]);
        refuses("c = &couleurs\ncouleurs = (rouge: 1, vert: 2)", &["3"]);
        accepts("m = { ~base, z: int }\nbase = { a: int }", &["{\"a\": 1, \"z\": 2}"]);
        accepts("m = $ext\n$ext /= int\n$ext /= tstr", &["1", "\"\""]);
    }

    #[test]
    fn arrays() {
        accepts("a = [* int]", &["[]", "[1, 2]"]);
        refuses("a = [+ int]", &["[]", "[\"x\"]"]);
        accepts("a = [2*3 int]", &["[1, 2]", "[1, 2, 3]"]);
        refuses("a = [2*3 int]", &["[1]", "[1, 2, 3, 4]"]);
        accepts("a = [* int, tstr]", &["[\"x\"]", "[1, 2, \"x\"]"]);
        accepts("a = [* (int, tstr)]", &["[]", "[1, \"a\", 2, \"b\"]"]);
        refuses("a = [* (int, tstr)]", &["[1]", "[1, \"a\", 2]"]);
        accepts("a = [x: int, y: tstr]", &["[1, \"a\"]"]);
        accepts("a = [* int, int]", &["[1]", "[1, 2, 3]"]);
        assert_eq!(
            verdict("a = [* int]", "[1, \"x\"]").unwrap_err(),
            "[1] : entier positif attendu, texte trouvé"
        );
        accepts("a = [* []]", &["[[], []]"]);
        accepts("a = [* (? int)]", &["[1, 2]"]);
    }

    #[test]
    fn controls_and_ranges() {
        accepts("a = 1..10", &["1", "10"]);
        refuses("a = 1...10", &["10", "0", "1.5"]);
        accepts("a = -40.0..80.0", &["12.5"]);
        refuses("a = -40.0..80.0", &["81.0", "12"]);
        accepts("a = tstr .size (1..3)", &["\"abc\""]);
        refuses("a = tstr .size (1..3)", &["\"\"", "\"abcd\""]);
        accepts("a = bstr .size 2", &["h'0001'"]);
        refuses("a = uint .size 1", &["256"]);
        accepts("a = tstr .regexp \"[A-Z]{2}-\\\\d+\"", &["\"AB-12\""]);
        refuses("a = tstr .regexp \"[A-Z]{2}\"", &["\"ABC\"", "\"xAB\""]);
        refuses("a = int .lt 5", &["5"]);
        accepts("a = int .ge min\nmin = 3", &["3"]);
        refuses("a = int .ne 0", &["0"]);
        accepts("a = bstr .cbor [int]", &["h'8101'"]);
        refuses("a = bstr .cbor [int]", &["h'8161'", "h'ff'"]);
        accepts("a = uint .default 5", &["9"]);
        refuses("a = uint .bits b\nb = &(x: 0, y: 2)", &["2"]);
        accepts("a = uint .bits b\nb = &(x: 0, y: 2)", &["5"]);
    }

    #[test]
    fn recursion_ends() {
        let tree = "n = { v: int, enfants: [* n] }";
        accepts(tree, &["{\"v\": 1, \"enfants\": [{\"v\": 2, \"enfants\": []}]}"]);
        refuses("a = a", &["1"]);
        refuses("a = [* a]", &["[1]"]);
        refuses("a = { a }", &["{\"x\": 1}"]);
    }

    #[test]
    fn the_demo_schemas_describe_their_messages() {
        let order = Schema::parse(include_str!("../../../../demo/cddl/commande.cddl")).unwrap();
        let line = r#"{"code": "CA-102", "caisses": 3, "prix": {"devise": "EUR", "centimes": 420}}"#;
        let message = |lines: &str| {
            let id = "37(h'000102030405060708090a0b0c0d0e0f')";
            cbor::parse(&format!(
                "{{\"id\": {id}, \"date\": 0(\"2026-01-01T08:00:00Z\"), \"etat\": \"recue\", \"lignes\": [{lines}]}}"
            ))
            .unwrap()
        };
        assert_eq!(order.check("commande", &message(line)), Ok(()));
        let wrong = order.check("commande", &message(&line.replace("CA-102", "102"))).unwrap_err();
        assert_eq!(wrong.path, "lignes[0].code");
        let sensor = Schema::parse(include_str!("../../../../demo/cddl/capteur.cddl")).unwrap();
        let reading = cbor::parse(r#"{"nom": "chambre 1", "degres": 13.5, "humidite": 90}"#).unwrap();
        assert_eq!(sensor.check("capteur", &reading), Ok(()));
    }
}
