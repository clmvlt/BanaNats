//! Notation de diagnostic : le CBOR sous forme de texte, lisible et modifiable.

use std::fmt::Write;

use base64::{
    Engine, alphabet,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};

use super::{Error, Value, Width};

const MAX_DEPTH: usize = 256;
const INDENT: &str = "  ";

pub fn format(value: &Value) -> String {
    let mut out = String::new();
    print(value, 0, &mut out);
    out
}

fn print(value: &Value, level: usize, out: &mut String) {
    if let Some(digits) = value.bignum() {
        return out.push_str(&digits);
    }
    match value {
        Value::Int(n) => drop(write!(out, "{n}")),
        Value::Bytes(bytes) => drop(write!(out, "h'{}'", crate::hex::compact(bytes))),
        Value::Text(text) => out.push_str(&quoted(text)),
        Value::Array(items) => {
            let print = |item: &Value, out: &mut String| print(item, level + 1, out);
            block(items, ['[', ']'], level, out, print);
        }
        Value::Map(pairs) => {
            block(pairs, ['{', '}'], level, out, |(key, value), out| {
                print(key, level + 1, out);
                out.push_str(": ");
                print(value, level + 1, out);
            });
        }
        Value::Tag(tag, value) => {
            let _ = write!(out, "{tag}(");
            print(value, level, out);
            out.push(')');
        }
        Value::Bool(value) => drop(write!(out, "{value}")),
        Value::Null => out.push_str("null"),
        Value::Undefined => out.push_str("undefined"),
        Value::Simple(n) => drop(write!(out, "simple({n})")),
        Value::Float(n, width) => {
            out.push_str(&float_name(*n));
            // 64 bits est l'habitude : seules les tailles réduites sont signalées
            out.push_str(match width {
                Width::Half => "_1",
                Width::Single => "_2",
                Width::Double => "",
            });
        }
    }
}

fn block<T>(items: &[T], ends: [char; 2], level: usize, out: &mut String, print: impl Fn(&T, &mut String)) {
    out.push(ends[0]);
    for (i, item) in items.iter().enumerate() {
        out.push_str(if i == 0 { "\n" } else { ",\n" });
        out.push_str(&INDENT.repeat(level + 1));
        print(item, out);
    }
    if !items.is_empty() {
        out.push('\n');
        out.push_str(&INDENT.repeat(level));
    }
    out.push(ends[1]);
}

pub fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

pub fn float_name(n: f64) -> String {
    match n {
        _ if n.is_nan() => "NaN".into(),
        f64::INFINITY => "Infinity".into(),
        f64::NEG_INFINITY => "-Infinity".into(),
        // la partie décimale distingue 1.0 de l'entier 1
        _ => format!("{n:?}"),
    }
}

/// Lit une seule valeur, commentaires compris.
pub fn parse(text: &str) -> Result<Value, Error> {
    let mut parser = Parser { text, at: 0 };
    let value = parser.value(0)?;
    parser.blank()?;
    if parser.at < text.len() {
        return parser.fail("une seule valeur est attendue");
    }
    Ok(value)
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Parser<'a> {
    fn fail<T>(&self, message: &str) -> Result<T, Error> {
        let before = &self.text[..self.at];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap_or_default().chars().count() + 1;
        Err(Error(format!("ligne {line}, colonne {column} : {message}")))
    }

    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn eat(&mut self, token: &str) -> bool {
        let found = self.rest().starts_with(token);
        self.at += if found { token.len() } else { 0 };
        found
    }

    fn until(&mut self, end: &str) -> Option<&'a str> {
        let inside = &self.rest()[..self.rest().find(end)?];
        self.at += inside.len() + end.len();
        Some(inside)
    }

    /// Passe espaces et commentaires : `/ … /`, `# …` et `// …`.
    fn blank(&mut self) -> Result<(), Error> {
        loop {
            self.at += self.rest().len() - self.rest().trim_start().len();
            if self.eat("//") || self.eat("#") {
                self.at += self.rest().find('\n').unwrap_or(self.rest().len());
            } else if self.eat("/") {
                if self.until("/").is_none() {
                    return self.fail("commentaire sans fin");
                }
            } else {
                return Ok(());
            }
        }
    }

    fn word(&mut self) -> &'a str {
        let end = self.rest().find(|c: char| !(c.is_ascii_alphanumeric() || "+-._".contains(c)));
        let word = &self.rest()[..end.unwrap_or(self.rest().len())];
        self.at += word.len();
        word
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        if depth > MAX_DEPTH {
            return self.fail("imbrication trop profonde");
        }
        self.blank()?;
        match self.peek() {
            Some('[') => {
                self.at += 1;
                self.items(']', |parser| parser.value(depth + 1)).map(Value::Array)
            }
            Some('{') => {
                self.at += 1;
                self.items('}', |parser| {
                    let key = parser.value(depth + 1)?;
                    parser.blank()?;
                    if !parser.eat(":") {
                        return parser.fail("« : » attendu après la clé");
                    }
                    Ok((key, parser.value(depth + 1)?))
                })
                .map(Value::Map)
            }
            Some('"') => self.string('"').map(Value::Text),
            Some('\'') => self.string('\'').map(|text| Value::Bytes(text.into_bytes())),
            Some(_) => self.atom(depth),
            None => self.fail("valeur attendue"),
        }
    }

    fn items<T>(&mut self, end: char, read: impl Fn(&mut Self) -> Result<T, Error>) -> Result<Vec<T>, Error> {
        let mut items = Vec::new();
        // « [_ » signale une longueur indéfinie, sans effet sur la valeur
        if self.rest().starts_with("_ ") {
            self.at += 1;
        }
        loop {
            self.blank()?;
            if self.eat(end.encode_utf8(&mut [0; 4])) {
                return Ok(items);
            }
            if !items.is_empty() {
                if !self.eat(",") {
                    return self.fail("« , » attendu entre deux éléments");
                }
                self.blank()?;
                if self.eat(end.encode_utf8(&mut [0; 4])) {
                    return Ok(items);
                }
            }
            items.push(read(self)?);
        }
    }

    fn string(&mut self, quote: char) -> Result<String, Error> {
        let start = self.at;
        self.at += 1;
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                self.at = start;
                return self.fail("texte sans guillemet de fin");
            };
            self.at += c.len_utf8();
            match c {
                _ if c == quote => return Ok(out),
                '\\' => {
                    let Some(escaped) = self.peek() else { continue };
                    self.at += escaped.len_utf8();
                    out.push(match escaped {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        'b' => '\u{8}',
                        'f' => '\u{c}',
                        '"' | '\'' | '\\' | '/' => escaped,
                        'u' => self.unicode()?,
                        _ => return self.fail("échappement inconnu"),
                    });
                }
                _ => out.push(c),
            }
        }
    }

    fn unicode(&mut self) -> Result<char, Error> {
        let unit = |parser: &mut Self| {
            let digits = parser.rest().get(..4)?;
            parser.at += 4;
            u32::from_str_radix(digits, 16).ok()
        };
        let mut code = unit(self);
        if let Some(high @ 0xd800..0xdc00) = code
            && self.eat("\\u")
        {
            code = unit(self)
                .filter(|low| (0xdc00..0xe000).contains(low))
                .map(|low| 0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00));
        }
        match code.and_then(char::from_u32) {
            Some(c) => Ok(c),
            None => self.fail("caractère unicode invalide"),
        }
    }

    fn atom(&mut self, depth: usize) -> Result<Value, Error> {
        let start = self.at;
        let word = self.word();
        if let Some(value) = match word {
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            "null" => Some(Value::Null),
            "undefined" => Some(Value::Undefined),
            _ => None,
        } {
            return Ok(value);
        }
        match (word, self.peek()) {
            ("h" | "b64", Some('\'')) => {
                let text: String = self.string('\'')?.split_whitespace().collect();
                let bytes = if word == "h" { crate::hex::parse(&text) } else { base64(&text) };
                if let Some(bytes) = bytes {
                    return Ok(Value::Bytes(bytes));
                }
                self.at = start;
                return self.fail("octets mal écrits");
            }
            ("simple", Some('(')) => {
                self.at += 1;
                let n = self.until(")").and_then(|n| n.trim().parse::<u8>().ok());
                match n {
                    Some(20) => return Ok(Value::Bool(false)),
                    Some(21) => return Ok(Value::Bool(true)),
                    Some(22) => return Ok(Value::Null),
                    Some(23) => return Ok(Value::Undefined),
                    Some(n) if !(24..32).contains(&n) => return Ok(Value::Simple(n)),
                    _ => return self.fail("valeur simple invalide"),
                }
            }
            (tag, Some('(')) if !tag.is_empty() => {
                let Ok(tag) = tag.split('_').next().unwrap_or_default().parse() else {
                    self.at = start;
                    return self.fail("numéro d'étiquette attendu");
                };
                self.at += 1;
                let value = self.value(depth + 1)?;
                self.blank()?;
                if !self.eat(")") {
                    return self.fail("« ) » attendu");
                }
                return Ok(Value::Tag(tag, Box::new(value)));
            }
            _ => {}
        }
        if let Some(number) = number(word) {
            return Ok(number);
        }
        self.at = start;
        self.fail("valeur non reconnue")
    }
}

fn number(word: &str) -> Option<Value> {
    let (digits, width) = match word.rsplit_once('_') {
        Some((digits, "1")) => (digits, Width::Half),
        Some((digits, "2")) => (digits, Width::Single),
        Some((digits, "0" | "3" | "i")) => (digits, Width::Double),
        _ => (word, Width::Double),
    };
    let named = match digits {
        "NaN" => Some(f64::NAN),
        "Infinity" | "+Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        _ => None,
    };
    if let Some(n) = named {
        return Some(Value::Float(n, width));
    }
    let (sign, unsigned) = digits.strip_prefix('-').map_or((1, digits), |rest| (-1, rest));
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(digits) = unsigned.strip_prefix(prefix) {
            let n = i128::from(u64::from_str_radix(digits, radix).ok()?);
            return Some(Value::Int(sign * n));
        }
    }
    if let Some(integer) = Value::integer(digits) {
        return Some(integer);
    }
    let decimal =
        unsigned.starts_with(|c: char| c.is_ascii_digit() || c == '.') && digits.contains(['.', 'e', 'E']);
    decimal.then(|| digits.parse().ok()).flatten().map(|n| Value::Float(n, width))
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let config = GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
    let standard = text.replace('-', "+").replace('_', "/");
    GeneralPurpose::new(&alphabet::STANDARD, config).decode(standard).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printed_text_reads_back_to_the_same_value() {
        let source = r#"{
  "nom": "bana\"ne\n",
  1: [
    -5,
    1.0,
    1.5_1,
    h'00ff',
    18446744073709551616
  ],
  "vide": [],
  "id": 37(h'000102'),
  "rien": null
}"#;
        let value = parse(source).unwrap();
        assert_eq!(format(&value), source);
        assert_eq!(parse(&format(&value)).unwrap(), value);
    }

    #[test]
    fn common_variants_are_accepted() {
        for (text, same) in [
            ("[1, 2, ]", "[1,2]"),
            ("[_ 1, 2]", "[1,2]"),
            ("/ note / 0x10 # fin", "16"),
            ("'abc'", "h'616263'"),
            ("b64'AAH_'", "h'0001ff'"),
            ("h'00 01'", "h'0001'"),
            ("\"\\u00e9\\ud83c\\udf4c\"", "\"é🍌\""),
            ("-1e3", "-1000.0"),
            ("simple(21)", "true"),
            ("// ligne\n5", "5"),
        ] {
            assert_eq!(parse(text).unwrap(), parse(same).unwrap(), "{text}");
        }
    }

    #[test]
    fn mistakes_are_located() {
        let error = parse("{\n  \"a\" 1\n}").unwrap_err().to_string();
        assert!(error.starts_with("ligne 2, colonne 7"), "{error}");
        for text in [
            "",
            "[1",
            "{1}",
            "1 2",
            "h'0'",
            "h'zz'",
            "abc",
            "\"a",
            "x(1)",
            "1(2",
            "- 1",
            "simple(24)",
            ".",
            "\"\\q\"",
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
    }
}
