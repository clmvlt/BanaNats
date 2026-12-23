//! Lecture et écriture binaire.

use super::{Error, Value, Width};

/// Un message mal formé ne doit pas épuiser la pile.
const MAX_DEPTH: usize = 256;

pub fn decode(bytes: &[u8]) -> Result<Value, Error> {
    let mut reader = Reader { bytes, at: 0 };
    let value = reader.value(0)?;
    if reader.at < bytes.len() {
        return Err(Error(format!("{} octets en trop après la valeur", bytes.len() - reader.at)));
    }
    Ok(value)
}

/// Une suite de valeurs mises bout à bout (RFC 8742).
pub fn decode_all(bytes: &[u8]) -> Result<Vec<Value>, Error> {
    let mut reader = Reader { bytes, at: 0 };
    let mut values = Vec::new();
    while reader.at < bytes.len() {
        values.push(reader.value(0)?);
    }
    Ok(values)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

enum Head {
    Size(u64),
    Indefinite,
}

impl<'a> Reader<'a> {
    fn fail<T>(&self, message: &str) -> Result<T, Error> {
        Err(Error(format!("{message} (octet {})", self.at)))
    }

    fn take(&mut self, count: u64) -> Result<&'a [u8], Error> {
        let end = usize::try_from(count).ok().and_then(|count| self.at.checked_add(count));
        match end.and_then(|end| self.bytes.get(self.at..end)) {
            Some(slice) => {
                self.at += slice.len();
                Ok(slice)
            }
            None => self.fail("fin inattendue"),
        }
    }

    fn number(&mut self, size: u64) -> Result<u64, Error> {
        Ok(self.take(size)?.iter().fold(0, |n, byte| n << 8 | u64::from(*byte)))
    }

    fn head(&mut self, info: u8) -> Result<Head, Error> {
        Ok(Head::Size(match info {
            0..=23 => u64::from(info),
            24..=27 => self.number(1 << (info - 24))?,
            31 => return Ok(Head::Indefinite),
            _ => return self.fail("longueur réservée"),
        }))
    }

    fn at_break(&mut self) -> bool {
        let found = self.bytes.get(self.at) == Some(&0xff);
        self.at += usize::from(found);
        found
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        if depth > MAX_DEPTH {
            return self.fail("imbrication trop profonde");
        }
        let first = self.take(1)?[0];
        let (major, info) = (first >> 5, first & 0x1f);
        if major == 7 {
            return self.simple(info);
        }
        let head = self.head(info)?;
        Ok(match (major, head) {
            (0, Head::Size(n)) => Value::Int(n.into()),
            (1, Head::Size(n)) => Value::Int(-1 - i128::from(n)),
            (2, Head::Size(n)) => Value::Bytes(self.take(n)?.to_vec()),
            (2, Head::Indefinite) => Value::Bytes(self.pieces(2)?),
            (3, Head::Size(n)) => {
                let bytes = self.take(n)?.to_vec();
                self.text(bytes)?
            }
            (3, Head::Indefinite) => {
                let bytes = self.pieces(3)?;
                self.text(bytes)?
            }
            (4, head) => {
                let mut items = Vec::new();
                while self.more(&head, items.len())? {
                    items.push(self.value(depth + 1)?);
                }
                Value::Array(items)
            }
            (5, head) => {
                let mut pairs = Vec::new();
                while self.more(&head, pairs.len())? {
                    pairs.push((self.value(depth + 1)?, self.value(depth + 1)?));
                }
                Value::Map(pairs)
            }
            (6, Head::Size(tag)) => Value::Tag(tag, Box::new(self.value(depth + 1)?)),
            _ => return self.fail("longueur indéfinie interdite ici"),
        })
    }

    fn more(&mut self, head: &Head, done: usize) -> Result<bool, Error> {
        match head {
            Head::Size(count) => Ok((done as u64) < *count),
            Head::Indefinite if self.at >= self.bytes.len() => self.fail("fin inattendue"),
            Head::Indefinite => Ok(!self.at_break()),
        }
    }

    fn pieces(&mut self, major: u8) -> Result<Vec<u8>, Error> {
        let mut all = Vec::new();
        while !self.at_break() {
            let first = self.take(1)?[0];
            match (first >> 5 == major, self.head(first & 0x1f)?) {
                (true, Head::Size(size)) => all.extend(self.take(size)?),
                _ => return self.fail("morceau de chaîne invalide"),
            }
        }
        Ok(all)
    }

    fn text(&self, bytes: Vec<u8>) -> Result<Value, Error> {
        match String::from_utf8(bytes) {
            Ok(text) => Ok(Value::Text(text)),
            Err(_) => self.fail("texte qui n'est pas de l'UTF-8"),
        }
    }

    fn simple(&mut self, info: u8) -> Result<Value, Error> {
        Ok(match info {
            20 => Value::Bool(false),
            21 => Value::Bool(true),
            22 => Value::Null,
            23 => Value::Undefined,
            0..=19 => Value::Simple(info),
            24 => match self.take(1)?[0] {
                n @ 32.. => Value::Simple(n),
                _ => return self.fail("valeur simple mal codée"),
            },
            25 => Value::Float(half_to_f64(self.number(2)? as u16), Width::Half),
            26 => Value::Float(f32::from_bits(self.number(4)? as u32).into(), Width::Single),
            27 => Value::Float(f64::from_bits(self.number(8)?), Width::Double),
            _ => return self.fail("marque de fin isolée"),
        })
    }
}

fn half_to_f64(bits: u16) -> f64 {
    let exponent = i32::from(bits >> 10 & 0x1f);
    let mantissa = f64::from(bits & 0x3ff);
    let value = match exponent {
        0 => mantissa * 2_f64.powi(-24),
        31 if mantissa == 0.0 => f64::INFINITY,
        31 => f64::NAN,
        _ => (1.0 + mantissa / 1024.0) * 2_f64.powi(exponent - 15),
    };
    if bits >> 15 == 1 { -value } else { value }
}

/// `None` si la valeur ne tient pas exactement sur 16 bits.
fn f64_to_half(value: f64) -> Option<u16> {
    (0..=u16::MAX).step_by(0x400).find_map(|top| {
        let base = half_to_f64(top);
        let step = half_to_f64(top | 1) - base;
        let steps = (value - base) / step;
        let exact = (0.0..1024.0).contains(&steps) && steps.fract() == 0.0;
        let bits = if exact { top | steps as u16 } else { top };
        (half_to_f64(bits).to_bits() == value.to_bits()).then_some(bits)
    })
}

pub fn encode(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    write(value, &mut out);
    out
}

fn head(major: u8, n: u64, out: &mut Vec<u8>) {
    let major = major << 5;
    match n {
        0..=23 => out.push(major | n as u8),
        24..=0xff => out.extend([major | 24, n as u8]),
        0x100..=0xffff => {
            out.push(major | 25);
            out.extend((n as u16).to_be_bytes());
        }
        0x1_0000..=0xffff_ffff => {
            out.push(major | 26);
            out.extend((n as u32).to_be_bytes());
        }
        _ => {
            out.push(major | 27);
            out.extend(n.to_be_bytes());
        }
    }
}

fn write(value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::Int(n) if *n >= 0 => head(0, *n as u64, out),
        Value::Int(n) => head(1, (-1 - n) as u64, out),
        Value::Bytes(bytes) => {
            head(2, bytes.len() as u64, out);
            out.extend(bytes);
        }
        Value::Text(text) => {
            head(3, text.len() as u64, out);
            out.extend(text.as_bytes());
        }
        Value::Array(items) => {
            head(4, items.len() as u64, out);
            items.iter().for_each(|item| write(item, out));
        }
        Value::Map(pairs) => {
            head(5, pairs.len() as u64, out);
            for (key, value) in pairs {
                write(key, out);
                write(value, out);
            }
        }
        Value::Tag(tag, value) => {
            head(6, *tag, out);
            write(value, out);
        }
        Value::Bool(value) => out.push(0xf4 + u8::from(*value)),
        Value::Null => out.push(0xf6),
        Value::Undefined => out.push(0xf7),
        Value::Simple(n) => head(7, (*n).into(), out),
        Value::Float(n, width) => {
            let half = if n.is_nan() { Some(0x7e00) } else { f64_to_half(*n) };
            let single = *n as f32;
            match (width, half) {
                (Width::Half, Some(bits)) => {
                    out.push(0xf9);
                    out.extend(bits.to_be_bytes());
                }
                // une valeur modifiée peut ne plus tenir dans sa taille d'origine
                (Width::Half | Width::Single, _) if n.is_nan() || f64::from(single) == *n => {
                    out.push(0xfa);
                    out.extend(single.to_be_bytes());
                }
                _ => {
                    out.push(0xfb);
                    out.extend(n.to_be_bytes());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(hex: &str) -> Vec<u8> {
        crate::hex::parse(hex).unwrap()
    }

    /// Exemples de l'annexe A de la RFC 8949.
    #[test]
    fn rfc_examples_round_trip() {
        for hex in [
            "00",
            "17",
            "1818",
            "1903e8",
            "1b000000e8d4a51000",
            "1bffffffffffffffff",
            "20",
            "3863",
            "3bffffffffffffffff",
            "f90000",
            "f98000",
            "f93c00",
            "fb3ff199999999999a",
            "f97bff",
            "fa47c35000",
            "f90001",
            "f90400",
            "fbc010666666666666",
            "f97c00",
            "f97e00",
            "f9fc00",
            "f4",
            "f5",
            "f6",
            "f7",
            "f0",
            "f8ff",
            "c11a514b67b0",
            "c249010000000000000000",
            "4401020304",
            "6449455446",
            "64f0908591",
            "83010203",
            "8301820203820405",
            "a201020304",
            "a26161016162820203",
            "80",
            "a0",
            "40",
            "60",
        ] {
            let value = decode(&bytes(hex)).unwrap();
            assert_eq!(crate::hex::compact(&encode(&value)), hex);
        }
    }

    #[test]
    fn indefinite_lengths_are_read() {
        assert_eq!(decode(&bytes("9f0102ff")).unwrap(), Value::Array(vec![Value::Int(1), Value::Int(2)]));
        assert_eq!(decode(&bytes("7f657374726561646d696e67ff")).unwrap(), Value::text("streaming"));
        assert_eq!(
            decode(&bytes("bf6161f5ff")).unwrap(),
            Value::Map(vec![(Value::text("a"), Value::Bool(true))])
        );
    }

    #[test]
    fn malformed_input_is_refused() {
        for hex in ["", "18", "61", "61ff", "ff", "1c", "9f01", "5f6161ff", "f818", "a1", "0000", "bf01ff"] {
            assert!(decode(&bytes(hex)).is_err(), "{hex}");
        }
        assert!(decode(&[0x81; 100_000]).is_err(), "une imbrication sans fin est refusée");
        assert!(decode(&bytes("9bffffffffffffffff")).is_err(), "une taille mensongère est refusée");
    }

    #[test]
    fn sequences_hold_several_values() {
        assert_eq!(decode_all(&bytes("0102")).unwrap(), vec![Value::Int(1), Value::Int(2)]);
        assert_eq!(decode_all(&[]).unwrap(), vec![]);
    }

    #[test]
    fn an_edited_float_grows_when_it_must() {
        assert_eq!(encode(&Value::Float(1.1, Width::Half))[0], 0xfb);
        assert_eq!(encode(&Value::Float(100_000.0, Width::Half))[0], 0xfa);
        assert_eq!(encode(&Value::Float(1.5, Width::Double))[0], 0xfb);
    }
}
