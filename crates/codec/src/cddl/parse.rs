//! Analyse du texte d'un schéma.

use std::collections::HashMap;

use super::{Base, Body, Choice, Entry, Group, Item, Key, Operator, Rule, Type};
use crate::cbor::{self, Value};

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Name(String),
    Literal(Value),
    /// `.taille`, `.regexp`…
    Control(String),
    Symbol(&'static str),
    /// `#6.37` : un type majeur, et le plus souvent un complément.
    Major(u8, Option<u64>),
    End,
}

struct Spot {
    token: Token,
    line: usize,
    /// Vrai si rien ne sépare ce jeton du précédent.
    glued: bool,
}

/// Les plus longs d'abord : `//=` avant `//`.
const SYMBOLS: [&str; 26] = [
    "...", "//=", "..", "//", "/=", "=>", "=", "/", ":", ",", "(", ")", "[", "]", "{", "}", "<", ">", "?",
    "*", "+", "^", "~", "&", "#", ".",
];

struct Lexed {
    spots: Vec<Spot>,
    /// Commentaires par ligne ; vrai si la ligne ne contient rien d'autre.
    comments: HashMap<usize, (String, bool)>,
}

fn lex(source: &str) -> Result<Lexed, String> {
    let (mut spots, mut comments) = (Vec::new(), HashMap::new());
    let (mut at, mut line, mut glued) = (0, 1, false);
    let is_start = |c: char| c.is_alphabetic() || "@_$".contains(c);
    while let Some(c) = source[at..].chars().next() {
        let rest = &source[at..];
        if c.is_whitespace() {
            line += usize::from(c == '\n');
            at += c.len_utf8();
            glued = false;
            continue;
        }
        if c == ';' {
            let end = rest.find('\n').unwrap_or(rest.len());
            let alone = spots.last().is_none_or(|spot: &Spot| spot.line != line);
            comments.insert(line, (rest[1..end].trim().to_owned(), alone));
            at += end;
            continue;
        }
        let (token, len) = if let Some((token, len)) = bytes_literal(rest) {
            (token.map_err(|error| format!("ligne {line} : {error}"))?, len)
        } else if is_start(c) {
            let len = name_len(rest);
            (Token::Name(rest[..len].to_owned()), len)
        } else if c == '"' {
            let end = rest[1..].char_indices().scan(false, |escaped, (i, c)| {
                let ends = c == '"' && !*escaped;
                *escaped = c == '\\' && !*escaped;
                Some((i, ends))
            });
            let Some(len) = end.into_iter().find(|(_, ends)| *ends).map(|(i, _)| i + 2) else {
                return Err(format!("ligne {line} : texte sans guillemet de fin"));
            };
            let text: String = serde_json::from_str(&rest[..len].replace('\n', "\\n"))
                // les expressions régulières contiennent souvent des « \d » non doublés
                .unwrap_or_else(|_| rest[1..len - 1].to_owned());
            (Token::Literal(Value::Text(text)), len)
        } else if let Some((token, len)) = major(rest) {
            (token, len)
        } else if let Some((value, len)) = number(rest) {
            (Token::Literal(value), len)
        } else if c == '.' && rest[1..].starts_with(is_start) {
            let len = 1 + name_len(&rest[1..]);
            (Token::Control(rest[1..len].to_owned()), len)
        } else if let Some(symbol) = SYMBOLS.iter().find(|symbol| rest.starts_with(**symbol)) {
            (Token::Symbol(symbol), symbol.len())
        } else {
            return Err(format!("ligne {line} : caractère inattendu « {c} »"));
        };
        spots.push(Spot { token, line, glued });
        line += rest[..len].matches('\n').count();
        at += len;
        glued = true;
    }
    spots.push(Spot { token: Token::End, line, glued: false });
    Ok(Lexed { spots, comments })
}

/// Lu à part : « #6.10 » n'est pas le nombre 6,1.
fn major(text: &str) -> Option<(Token, usize)> {
    let digits = |text: &str| text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    let text = text.strip_prefix('#')?;
    let len = digits(text);
    let major = text[..len].parse().ok().filter(|major| *major < 8)?;
    let info =
        text[len..].strip_prefix('.').map(|info| &info[..digits(info)]).filter(|info| !info.is_empty());
    let end = 1 + len + info.map_or(0, |info| 1 + info.len());
    Some((Token::Major(major, info.and_then(|info| info.parse().ok())), end))
}

/// Un nom peut contenir des points et des tirets, mais pas finir par eux.
fn name_len(text: &str) -> usize {
    let is_part = |c: char| c.is_alphanumeric() || "@_$".contains(c);
    let mut len = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let joins = "-.".contains(c) && {
            let after = text[i..].trim_start_matches(['-', '.']);
            // « a..b » est un intervalle, pas un nom
            !text[i..].starts_with("..") && after.starts_with(is_part)
        };
        if !is_part(c) && !joins {
            break;
        }
        len = i + c.len_utf8();
        while !is_part(c) && chars.next_if(|(_, c)| !is_part(*c)).is_some() {}
    }
    len
}

fn bytes_literal(text: &str) -> Option<(Result<Token, String>, usize)> {
    let prefix = ["'", "h'", "b64'"].into_iter().find(|prefix| text.starts_with(prefix))?;
    let len = prefix.len() + text[prefix.len()..].find('\'')? + 1;
    let token = cbor::parse(&text[..len]).map(Token::Literal).map_err(|error| error.to_string());
    Some((token, len))
}

fn number(text: &str) -> Option<(Value, usize)> {
    let sign = usize::from(text.starts_with('-'));
    let digits = &text[sign..];
    if !digits.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    if digits.starts_with("0x") || digits.starts_with("0b") {
        let len = sign + 2 + digits[2..].find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(digits.len() - 2);
        return cbor::parse(&text[..len]).ok().map(|value| (value, len));
    }
    let run = |text: &str| text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    let mut len = sign + run(digits);
    if let Some(fraction) = text[len..].strip_prefix('.').map(run).filter(|len| *len > 0) {
        len += 1 + fraction;
    }
    if let Some(exponent) = text[len..].strip_prefix(['e', 'E']) {
        let sign = usize::from(exponent.starts_with(['+', '-']));
        let digits = run(&exponent[sign..]);
        len += if digits > 0 { 1 + sign + digits } else { 0 };
    }
    cbor::parse(&text[..len]).ok().map(|value| (value, len))
}

type Rules = (HashMap<String, Rule>, Vec<String>);

pub(super) fn parse(source: &str) -> Result<Rules, String> {
    let lexed = lex(source)?;
    let mut parser = Parser { lexed: &lexed, at: 0 };
    let (mut rules, mut names) = (HashMap::<String, Rule>::new(), Vec::new());
    while *parser.peek() != Token::End {
        let first_line = parser.line();
        let name = parser.name()?;
        let params = parser.params()?;
        let extends = parser.eat("/=") || parser.eat("//=");
        if !extends {
            parser.expect("=")?;
        }
        let body = parser.body()?;
        let hint = parser.rule_hint(first_line);
        if let (true, Some(existing)) = (extends, rules.get_mut(&name)) {
            match (&mut existing.body, body) {
                (Body::Type(old), Body::Type(new)) => old.0.extend(new.0),
                (Body::Group(old), Body::Group(new)) => old.0.extend(new.0),
                _ => return Err(format!("« {name} » est complétée par une règle d'une autre nature")),
            }
            continue;
        }
        if rules.insert(name.clone(), Rule { params, body, hint }).is_some() {
            return Err(format!("la règle « {name} » est définie deux fois"));
        }
        names.push(name);
    }
    Ok((rules, names))
}

struct Parser<'a> {
    lexed: &'a Lexed,
    at: usize,
}

impl Parser<'_> {
    fn spot(&self, ahead: usize) -> &Spot {
        let last = self.lexed.spots.len() - 1;
        &self.lexed.spots[(self.at + ahead).min(last)]
    }

    fn peek(&self) -> &Token {
        &self.spot(0).token
    }

    fn line(&self) -> usize {
        self.spot(0).line
    }

    fn fail<T>(&self, expected: &str) -> Result<T, String> {
        let found = match self.peek() {
            Token::Name(name) => format!("« {name} »"),
            Token::Symbol(symbol) => format!("« {symbol} »"),
            Token::Control(name) => format!("« .{name} »"),
            Token::Literal(value) => cbor::format(value),
            Token::Major(major, _) => format!("« #{major} »"),
            Token::End => "la fin du schéma".into(),
        };
        Err(format!("ligne {} : {expected} attendu, {found} trouvé", self.line()))
    }

    fn is(&self, symbol: &str) -> bool {
        matches!(self.peek(), Token::Symbol(found) if *found == symbol)
    }

    fn eat(&mut self, symbol: &str) -> bool {
        let found = self.is(symbol);
        self.at += usize::from(found);
        found
    }

    fn expect(&mut self, symbol: &str) -> Result<(), String> {
        if self.eat(symbol) { Ok(()) } else { self.fail(&format!("« {symbol} »")) }
    }

    fn name(&mut self) -> Result<String, String> {
        match self.peek().clone() {
            Token::Name(name) => {
                self.at += 1;
                Ok(name)
            }
            _ => self.fail("un nom de règle"),
        }
    }

    fn params(&mut self) -> Result<Vec<String>, String> {
        let mut params = Vec::new();
        if self.eat("<") {
            loop {
                params.push(self.name()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(">")?;
        }
        Ok(params)
    }

    fn args(&mut self) -> Result<Vec<Type>, String> {
        let mut args = Vec::new();
        if self.is("<") && self.spot(0).glued {
            self.at += 1;
            loop {
                args.push(Type(vec![self.choice()?]));
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(">")?;
        }
        Ok(args)
    }

    /// Vrai si la suite est le début d'une autre règle, ou la fin du schéma.
    fn at_rule_end(&self) -> bool {
        let defines = |spot: &Spot| matches!(spot.token, Token::Symbol("=" | "/=" | "//="));
        match self.peek() {
            Token::End => true,
            Token::Name(_) if defines(self.spot(1)) => true,
            Token::Name(_) if matches!(self.spot(1).token, Token::Symbol("<")) => {
                let rest = &self.lexed.spots[self.at..];
                let close = rest.iter().position(|spot| spot.token == Token::Symbol(">"));
                close.and_then(|close| rest.get(close + 1)).is_some_and(defines)
            }
            _ => false,
        }
    }

    /// `( … )` peut être un type entre parenthèses ou un groupe : on essaie les deux.
    fn body(&mut self) -> Result<Body, String> {
        let start = self.at;
        let as_type = self.types();
        if let Ok(body) = as_type
            && self.at_rule_end()
        {
            return Ok(Body::Type(body));
        }
        let reached = self.at;
        self.at = start;
        let as_group = self.entry();
        match as_group {
            Ok(entry) if self.at_rule_end() => Ok(Body::Group(Group(vec![vec![entry]]))),
            Ok(_) if self.at >= reached => self.fail("une nouvelle règle"),
            Err(error) if self.at > reached => Err(error),
            _ => {
                self.at = start;
                self.types()?;
                self.fail("une nouvelle règle")
            }
        }
    }

    fn types(&mut self) -> Result<Type, String> {
        let mut choices = vec![self.choice()?];
        while self.eat("/") {
            choices.push(self.choice()?);
        }
        Ok(Type(choices))
    }

    fn choice(&mut self) -> Result<Choice, String> {
        let base = self.base()?;
        let operator = match self.peek().clone() {
            Token::Symbol("..") => Operator::Range { inclusive: true },
            Token::Symbol("...") => Operator::Range { inclusive: false },
            Token::Control(name) => Operator::Control(name),
            _ => return Ok(Choice { base, operator: None }),
        };
        self.at += 1;
        Ok(Choice { base, operator: Some((operator, self.base()?)) })
    }

    fn base(&mut self) -> Result<Base, String> {
        let token = self.peek().clone();
        self.at += 1;
        Ok(match token {
            Token::Literal(value) => Base::Literal(value),
            Token::Name(name) => Base::Name(name, self.args()?),
            Token::Symbol("(") => {
                let inner = self.types()?;
                self.expect(")")?;
                Base::Parens(inner)
            }
            Token::Symbol("{") => {
                let group = self.group("}")?;
                Base::Map(group)
            }
            Token::Symbol("[") => {
                let group = self.group("]")?;
                Base::Array(group)
            }
            Token::Symbol("~") => {
                let name = self.name()?;
                Base::Unwrap(name, self.args()?)
            }
            Token::Symbol("&") => {
                let inner = if self.eat("(") {
                    Base::Map(self.group(")")?)
                } else {
                    let name = self.name()?;
                    Base::Name(name, self.args()?)
                };
                Base::Values(Box::new(inner))
            }
            Token::Symbol("#") => Base::Any,
            Token::Major(6, tag) => {
                let inner = if self.eat("(") {
                    let inner = self.types()?;
                    self.expect(")")?;
                    inner
                } else {
                    Type(vec![Choice { base: Base::Any, operator: None }])
                };
                Base::Tag(tag, Box::new(inner))
            }
            Token::Major(major, info) => Base::Major(major, info),
            _ => {
                self.at -= 1;
                return self.fail("un type");
            }
        })
    }

    fn group(&mut self, end: &str) -> Result<Group, String> {
        let mut choices = vec![Vec::new()];
        loop {
            if self.eat(end) {
                return Ok(Group(choices));
            }
            if self.eat("//") {
                choices.push(Vec::new());
                continue;
            }
            let mut entry = self.entry()?;
            self.eat(",");
            let line = self.lexed.spots[self.at - 1].line;
            // le commentaire appartient au dernier élément de la ligne
            if self.line() != line || self.is(end) {
                entry.hint = self.lexed.comments.get(&line).map(|(text, _)| text.clone()).unwrap_or_default();
            }
            choices.last_mut().expect("au moins une possibilité").push(entry);
        }
    }

    fn rule_hint(&self, first_line: usize) -> String {
        let last_line = self.lexed.spots[self.at - 1].line;
        let comments = &self.lexed.comments;
        if first_line == last_line
            && let Some((text, false)) = comments.get(&last_line)
        {
            return text.clone();
        }
        let above = (1..first_line).rev().map_while(|line| comments.get(&line).filter(|(_, alone)| *alone));
        let mut lines: Vec<&str> = above.map(|(text, _)| text.as_str()).collect();
        lines.reverse();
        lines.join(" ")
    }

    fn occurrence(&mut self) -> (usize, usize) {
        if self.eat("?") {
            return (0, 1);
        }
        if self.eat("+") {
            return (1, usize::MAX);
        }
        let count = |spot: &Spot| match &spot.token {
            Token::Literal(Value::Int(n)) => usize::try_from(*n).ok(),
            _ => None,
        };
        let star = |spot: &Spot| spot.token == Token::Symbol("*");
        let mut min = 0;
        if let Some(low) = count(self.spot(0)).filter(|_| star(self.spot(1)) && self.spot(1).glued) {
            min = low;
            self.at += 1;
        }
        if !self.eat("*") {
            return (1, 1);
        }
        let mut max = usize::MAX;
        // « *5 int » borne la répétition ; « * 5 => int » décrit la clé 5
        if let Some(high) = count(self.spot(0)).filter(|_| self.spot(0).glued) {
            max = high;
            self.at += 1;
        }
        (min, max)
    }

    fn entry(&mut self) -> Result<Entry, String> {
        let (min, max) = self.occurrence();
        let entry = |item| Entry { min, max, item, hint: String::new() };
        // « nom: type » : une clé textuelle, toujours obligatoire si elle est présente
        if matches!(self.spot(1).token, Token::Symbol(":")) {
            let key = match self.peek().clone() {
                Token::Name(name) => Value::Text(name),
                Token::Literal(value) => value,
                _ => return self.fail("une clé"),
            };
            self.at += 2;
            let value = self.types()?;
            return Ok(entry(Item::Member { key: Key::Literal(key), cut: true, value }));
        }
        if self.is("(") {
            // un groupe entre parenthèses, sauf s'il s'avère être un type
            let start = self.at;
            let as_type = self.member_or_type();
            let follows = [",", "}", "]", ")", "//"].iter().any(|end| self.is(end));
            if let Ok(item) = as_type
                && (follows || self.starts_entry())
            {
                return Ok(entry(item));
            }
            self.at = start + 1;
            return Ok(entry(Item::Group(self.group(")")?)));
        }
        Ok(entry(self.member_or_type()?))
    }

    /// Les virgules sont facultatives : une entrée peut suivre directement.
    fn starts_entry(&self) -> bool {
        match self.peek() {
            Token::Name(_) | Token::Literal(_) | Token::Major(..) => true,
            Token::Symbol(symbol) => ["?", "*", "+", "(", "{", "[", "&", "~", "#"].contains(symbol),
            _ => false,
        }
    }

    fn member_or_type(&mut self) -> Result<Item, String> {
        let first = self.choice()?;
        let cut = self.is("^");
        if cut {
            self.at += 1;
            if !self.is("=>") {
                return self.fail("« => »");
            }
        }
        if self.eat("=>") {
            let key = match first {
                Choice { base: Base::Literal(value), operator: None } => Key::Literal(value),
                other => Key::Type(Box::new(other)),
            };
            return Ok(Item::Member { key, cut, value: self.types()? });
        }
        let mut choices = vec![first];
        while self.eat("/") {
            choices.push(self.choice()?);
        }
        Ok(Item::Type(Type(choices)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Schema;

    #[test]
    fn mistakes_are_located() {
        for (source, line) in [
            ("a = int\nb = {", "ligne 2"),
            ("a = {\n  x int }\n)", "ligne 3"),
            ("a = \"oups", "ligne 1"),
            ("a = !", "ligne 1"),
            ("a int", "ligne 1"),
        ] {
            let error = Schema::parse(source).unwrap_err();
            assert!(error.starts_with(line), "{source:?} : {error}");
        }
        assert!(Schema::parse("a = inconnu").unwrap_err().contains("inconnu"));
        assert!(Schema::parse("a = int\na = text").unwrap_err().contains("deux fois"));
        assert!(Schema::parse("; rien").is_err());
    }

    #[test]
    fn messages_put_the_file_rule_first() {
        let source = "ligne = { x: int }\npaire = (a: int, b: int)\nboite<t> = [t]\ncommande = { paire, l: boite<ligne> }";
        let schema = Schema::parse(source).unwrap();
        assert_eq!(schema.messages("commande"), ["commande", "ligne"]);
        assert_eq!(schema.messages("autre"), ["ligne", "commande"]);
    }

    #[test]
    fn comments_become_hints() {
        let source = "; un fruit\n; mûr\nfruit = {\n  nom: tstr,  ; son nom\n  poids: uint ; en grammes\n}\ncode = int ; court";
        let schema = Schema::parse(source).unwrap();
        assert_eq!(schema.rule("fruit").unwrap().hint, "un fruit mûr");
        assert_eq!(schema.rule("code").unwrap().hint, "court");
        let super::Body::Type(fruit) = &schema.rule("fruit").unwrap().body else { panic!() };
        let super::Base::Map(group) = &fruit.0[0].base else { panic!() };
        let hints: Vec<&str> = group.0[0].iter().map(|entry| entry.hint.as_str()).collect();
        assert_eq!(hints, ["son nom", "en grammes"]);
    }
}
