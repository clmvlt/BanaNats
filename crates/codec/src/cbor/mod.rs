//! CBOR (RFC 8949) : valeurs, lecture, écriture et notation de diagnostic.

mod binary;
mod notation;

use std::fmt;

use serde_json::json;

pub use binary::{decode, decode_all, encode};
pub use notation::{format, parse};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// De -2⁶⁴ à 2⁶⁴-1 ; au-delà, un nombre est une étiquette 2 ou 3 autour d'octets.
    Int(i128),
    Bytes(Vec<u8>),
    Text(String),
    Array(Vec<Value>),
    Map(Vec<(Value, Value)>),
    Tag(u64, Box<Value>),
    Bool(bool),
    Null,
    Undefined,
    Simple(u8),
    Float(f64, Width),
}

/// Taille d'un nombre flottant dans le message, gardée pour le réécrire à l'identique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    Half,
    Single,
    Double,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

const POSITIVE_BIGNUM: u64 = 2;
const NEGATIVE_BIGNUM: u64 = 3;

impl Value {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    pub fn float(value: f64) -> Self {
        Self::Float(value, Width::Double)
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Int(_) => "entier",
            Self::Bytes(_) => "octets",
            Self::Text(_) => "texte",
            Self::Array(_) => "liste",
            Self::Map(_) => "objet",
            Self::Tag(..) => "valeur étiquetée",
            Self::Bool(_) => "booléen",
            Self::Null => "null",
            Self::Undefined => "undefined",
            Self::Simple(_) => "valeur simple",
            Self::Float(..) => "nombre décimal",
        }
    }

    /// Les chiffres d'un entier trop grand pour 64 bits.
    pub fn bignum(&self) -> Option<String> {
        let Self::Tag(tag @ (POSITIVE_BIGNUM | NEGATIVE_BIGNUM), inner) = self else { return None };
        let Self::Bytes(bytes) = &**inner else { return None };
        if *tag == POSITIVE_BIGNUM {
            return Some(decimal(bytes));
        }
        // une étiquette 3 porte -1 - n
        let mut bytes = bytes.clone();
        let carried = bytes.iter_mut().rev().any(|byte| {
            *byte = byte.wrapping_add(1);
            *byte != 0
        });
        if !carried {
            bytes.insert(0, 1);
        }
        Some(format!("-{}", decimal(&bytes)))
    }

    /// Lit un entier de taille quelconque.
    pub fn integer(digits: &str) -> Option<Self> {
        let (negative, digits) = match digits.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, digits.strip_prefix('+').unwrap_or(digits)),
        };
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let small = digits.parse::<i128>().ok().map(|n| if negative { -n } else { n });
        if let Some(n) = small.filter(|n| (-(1_i128 << 64)..(1 << 64)).contains(n)) {
            return Some(Self::Int(n));
        }
        let mut bytes: Vec<u8> = Vec::new();
        for digit in digits.bytes().map(|b| u32::from(b - b'0')) {
            let mut carry = digit;
            for byte in bytes.iter_mut().rev() {
                let next = u32::from(*byte) * 10 + carry;
                *byte = next as u8;
                carry = next >> 8;
            }
            if carry > 0 {
                bytes.insert(0, carry as u8);
            }
        }
        let mut tag = POSITIVE_BIGNUM;
        if negative {
            tag = NEGATIVE_BIGNUM;
            for byte in bytes.iter_mut().rev() {
                *byte = byte.wrapping_sub(1);
                if *byte != 0xff {
                    break;
                }
            }
            if bytes.first() == Some(&0) {
                bytes.remove(0);
            }
        }
        Some(Self::Tag(tag, Box::new(Self::Bytes(bytes))))
    }

    /// L'équivalent JSON le plus fidèle. Ce que JSON ne sait pas dire reste lisible :
    /// les octets en `h'…'`, les étiquettes en `{tag, value}`, les objets à clés non
    /// textuelles en liste de paires.
    pub fn to_json(&self) -> serde_json::Value {
        if let Some(digits) = self.bignum() {
            return digits.into();
        }
        match self {
            Self::Int(n) => match (i64::try_from(*n), u64::try_from(*n)) {
                (Ok(n), _) => n.into(),
                (_, Ok(n)) => n.into(),
                _ => n.to_string().into(),
            },
            Self::Bytes(bytes) => format!("h'{}'", crate::hex::compact(bytes)).into(),
            Self::Text(text) => text.as_str().into(),
            Self::Array(items) => items.iter().map(Self::to_json).collect(),
            Self::Map(pairs) if pairs.iter().all(|(key, _)| matches!(key, Self::Text(_))) => pairs
                .iter()
                .filter_map(|(key, value)| match key {
                    Self::Text(key) => Some((key.clone(), value.to_json())),
                    _ => None,
                })
                .collect::<serde_json::Map<_, _>>()
                .into(),
            Self::Map(pairs) => {
                pairs.iter().map(|(key, value)| json!([key.to_json(), value.to_json()])).collect()
            }
            Self::Tag(tag, value) => json!({ "tag": tag, "value": value.to_json() }),
            Self::Bool(value) => (*value).into(),
            Self::Null | Self::Undefined => serde_json::Value::Null,
            Self::Simple(n) => format!("simple({n})").into(),
            Self::Float(n, _) => match serde_json::Number::from_f64(*n) {
                Some(n) => n.into(),
                None => notation::float_name(*n).into(),
            },
        }
    }
}

fn decimal(bytes: &[u8]) -> String {
    let mut digits: Vec<u8> = vec![0];
    for byte in bytes {
        let mut carry = u32::from(*byte);
        for digit in &mut digits {
            let next = u32::from(*digit) * 256 + carry;
            *digit = (next % 10) as u8;
            carry = next / 10;
        }
        while carry > 0 {
            digits.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    digits.iter().rev().map(|digit| char::from(b'0' + digit)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json_of(notation: &str) -> serde_json::Value {
        parse(notation).unwrap().to_json()
    }

    #[test]
    fn values_json_cannot_hold_stay_readable() {
        assert_eq!(json_of("{\"a\": h'dead'}"), json!({ "a": "h'dead'" }));
        assert_eq!(json_of("18446744073709551616"), json!("18446744073709551616"));
        assert_eq!(json_of("18446744073709551615"), json!(18446744073709551615_u64));
        assert_eq!(json_of("999(\"x\")"), json!({ "tag": 999, "value": "x" }));
        assert_eq!(json_of("37(h'00')"), json!({ "tag": 37, "value": "h'00'" }));
        assert_eq!(json_of("{1: \"x\", 2: \"y\"}"), json!([[1, "x"], [2, "y"]]));
        assert_eq!(json_of("[undefined, simple(19), NaN]"), json!([null, "simple(19)", "NaN"]));
    }

    #[test]
    fn integers_of_any_size_round_trip() {
        for digits in [
            "0",
            "-1",
            "18446744073709551615",
            "18446744073709551616",
            "-18446744073709551616",
            "-18446744073709551617",
            "123456789012345678901234567890123456789012345678901234567890",
            "-340282366920938463463374607431768211456",
        ] {
            let value = Value::integer(digits).unwrap();
            let shown = value.bignum().unwrap_or_else(|| match value {
                Value::Int(n) => n.to_string(),
                _ => panic!(),
            });
            assert_eq!(shown, digits);
        }
        assert!(Value::integer("12a").is_none() && Value::integer("-").is_none());
    }
}
