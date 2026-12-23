//! Nombres, tailles, durées et dates à la française.

use chrono::{DateTime, Local, Utc};

const SPACE: char = '\u{a0}';

/// `1234567` devient `1 234 567`.
pub fn integer(n: u64) -> String {
    let digits = n.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(SPACE);
        }
        text.push(digit);
    }
    text
}

fn decimal(n: f64) -> String {
    let text = if n >= 100.0 || n.fract() == 0.0 { format!("{n:.0}") } else { format!("{n:.1}") };
    text.trim_end_matches(".0").replace('.', ",")
}

pub fn bytes(n: u64) -> String {
    let units = ["o", "Kio", "Mio", "Gio", "Tio", "Pio"];
    let mut size = n as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < units.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    format!("{}{SPACE}{}", decimal(size), units[unit])
}

/// Un débit, abrégé au-delà du millier.
pub fn rate(n: f64) -> String {
    match n {
        n if n >= 1e6 => format!("{}{SPACE}M", decimal(n / 1e6)),
        n if n >= 1e4 => format!("{}{SPACE}k", decimal(n / 1e3)),
        n if n < 10.0 => decimal((n * 10.0).round() / 10.0),
        n => integer(n.round() as u64),
    }
}

pub fn duration(nanos: i64) -> String {
    let units: [(i64, &str); 5] = [
        (86_400_000_000_000, "j"),
        (3_600_000_000_000, "h"),
        (60_000_000_000, "min"),
        (1_000_000_000, "s"),
        (1_000_000, "ms"),
    ];
    if nanos == 0 {
        return format!("0{SPACE}s");
    }
    let mut left = nanos.abs();
    let mut parts = Vec::new();
    for (size, name) in units {
        if left >= size && parts.len() < 2 {
            parts.push(format!("{}{SPACE}{name}", left / size));
            left %= size;
        }
    }
    if parts.is_empty() { format!("{nanos}{SPACE}ns") } else { parts.join(" ") }
}

fn parse(date: &str) -> Option<DateTime<Utc>> {
    let date = DateTime::parse_from_rfc3339(date).ok()?.to_utc();
    // NATS note l'an 1 pour dire « jamais »
    (date.timestamp() > 0).then_some(date)
}

pub fn date(text: &str) -> String {
    parse(text)
        .map_or_else(|| "—".into(), |date| date.with_timezone(&Local).format("%d/%m/%Y %H:%M:%S").to_string())
}

pub fn precise_date(text: &str) -> String {
    let show = |date: DateTime<Utc>| {
        let precision = if date.timestamp_subsec_nanos() == 0 { "" } else { "%.3f" };
        date.with_timezone(&Local).format(&format!("%d/%m/%Y %H:%M:%S{precision}")).to_string()
    };
    parse(text).map_or_else(|| "—".into(), show)
}

/// « il y a 5 min »
pub fn ago(text: &str) -> String {
    let Some(date) = parse(text) else { return "—".into() };
    let seconds = (Utc::now() - date).num_seconds();
    if seconds < 5 {
        return "à l'instant".into();
    }
    let (n, unit) = match seconds {
        0..60 => (seconds, "s"),
        60..3600 => (seconds / 60, "min"),
        3600..86_400 => (seconds / 3600, "h"),
        _ => (seconds / 86_400, "j"),
    };
    format!("il y a {n}{SPACE}{unit}")
}

pub fn clock(time: DateTime<Utc>) -> String {
    time.with_timezone(&Local).format("%H:%M:%S").to_string()
}

/// `1 message`, `2 messages`
pub fn count(n: u64, one: &str, many: &str) -> String {
    format!("{}{SPACE}{}", integer(n), if n < 2 { one } else { many })
}

/// Trie comme on lit : sans tenir compte des accents ni de la casse, et `a2` avant `a10`.
pub fn natural_key(text: &str) -> Vec<(u8, u64, String)> {
    let mut parts: Vec<(u8, u64, String)> = Vec::new();
    for c in text.chars().flat_map(char::to_lowercase).map(unaccent) {
        match (c.to_digit(10), parts.last_mut()) {
            (Some(digit), Some((0, n, _))) => *n = n.saturating_mul(10).saturating_add(digit.into()),
            (Some(digit), _) => parts.push((0, digit.into(), String::new())),
            (None, Some((1, _, word))) => word.push(c),
            (None, _) => parts.push((1, 0, c.into())),
        }
    }
    parts
}

fn unaccent(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' | 'õ' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

/// Recherche tolérante : casse et accents ne comptent pas, chaque mot doit être présent.
pub fn matches(search: &str, text: &str) -> bool {
    let flat = |text: &str| text.chars().flat_map(char::to_lowercase).map(unaccent).collect::<String>();
    let text = flat(text);
    flat(search).split_whitespace().all(|word| text.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_the_french_way() {
        assert_eq!(integer(1_234_567), "1\u{a0}234\u{a0}567");
        assert_eq!(integer(12), "12");
        assert_eq!(bytes(0), "0\u{a0}o");
        assert_eq!(bytes(1536), "1,5\u{a0}Kio");
        assert_eq!(bytes(1024 * 1024), "1\u{a0}Mio");
        assert_eq!(rate(0.04), "0");
        assert_eq!(rate(12_500.0), "12,5\u{a0}k");
        assert_eq!(count(1, "message", "messages"), "1\u{a0}message");
    }

    #[test]
    fn durations_keep_two_units() {
        assert_eq!(duration(0), "0\u{a0}s");
        assert_eq!(duration(90_000_000_000), "1\u{a0}min 30\u{a0}s");
        assert_eq!(duration(86_400_000_000_000), "1\u{a0}j");
        assert_eq!(duration(1_500_000), "1\u{a0}ms");
        assert_eq!(duration(500), "500\u{a0}ns");
    }

    #[test]
    fn text_sorts_as_people_read() {
        let mut names = vec!["b", "a10", "É", "a2", "e"];
        names.sort_by_key(|name| natural_key(name));
        assert_eq!(names, ["a2", "a10", "b", "É", "e"]);
        assert!(matches("ete RECOLTE", "récolte d'été"));
        assert!(!matches("hiver", "récolte d'été"));
    }

    #[test]
    fn never_is_not_a_date() {
        assert_eq!(date("0001-01-01T00:00:00Z"), "—");
        assert_eq!(ago(""), "—");
    }
}
