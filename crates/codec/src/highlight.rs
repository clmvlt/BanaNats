//! Découpage d'un texte en morceaux colorables. Aucun langage n'est réellement analysé :
//! le but est d'aider l'œil, même quand le document contient une erreur.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    Plain,
    Json,
    /// Notation de diagnostic CBOR.
    Notation,
    /// XML et HTML.
    Markup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Key,
    String,
    Number,
    Keyword,
    Punctuation,
    Comment,
}

pub type Span = (Range<usize>, Kind);

/// Les morceaux couvrent tout le texte, dans l'ordre et sans trou.
pub fn spans(text: &str, language: Language) -> Vec<Span> {
    let mut spans = match language {
        Language::Plain => Vec::new(),
        Language::Json | Language::Notation => data(text),
        Language::Markup => markup(text),
    };
    let end = spans.last().map_or(0, |(range, _)| range.end);
    if end < text.len() {
        spans.push((end..text.len(), Kind::Plain));
    }
    spans
}

fn data(text: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        let is_word = |c: char| c.is_alphanumeric() || "+-._".contains(c);
        let (len, kind) = match c {
            '"' | '\'' => {
                let len = string_len(rest, c);
                let key = c == '"' && rest[len..].trim_start().starts_with(':');
                (len, if key { Kind::Key } else { Kind::String })
            }
            '#' => (rest.find('\n').unwrap_or(rest.len()), Kind::Comment),
            '/' if rest.starts_with("//") => (rest.find('\n').unwrap_or(rest.len()), Kind::Comment),
            '/' => (rest[1..].find('/').map_or(rest.len(), |end| end + 2), Kind::Comment),
            _ if c.is_whitespace() => {
                (rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len()), Kind::Plain)
            }
            _ if is_word(c) => {
                let len = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
                let number = rest.starts_with(|c: char| c.is_ascii_digit() || c == '-');
                (len, if number { Kind::Number } else { Kind::Keyword })
            }
            _ => (c.len_utf8(), Kind::Punctuation),
        };
        push(&mut spans, at..at + len, kind);
        at += len;
    }
    spans
}

fn string_len(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (i, c) in text.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            _ if c == quote => return i + 1,
            '\n' => return i,
            _ => {}
        }
    }
    text.len()
}

fn markup(text: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        if rest.starts_with("<!--") {
            let len = rest.find("-->").map_or(rest.len(), |end| end + 3);
            push(&mut spans, at..at + len, Kind::Comment);
            at += len;
        } else if rest.starts_with('<') {
            at = tag(text, at, &mut spans);
        } else {
            let len = rest.find('<').unwrap_or(rest.len());
            push(&mut spans, at..at + len, Kind::Plain);
            at += len;
        }
    }
    spans
}

fn tag(text: &str, start: usize, spans: &mut Vec<Span>) -> usize {
    let mut at = start;
    let mut named = false;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        let is_name = |c: char| c.is_alphanumeric() || "-_:.".contains(c);
        let (len, kind) = match c {
            '"' | '\'' => (rest[1..].find(c).map_or(rest.len(), |end| end + 2), Kind::String),
            _ if is_name(c) => {
                let kind = if named { Kind::Key } else { Kind::Keyword };
                named = true;
                (rest.find(|c| !is_name(c)).unwrap_or(rest.len()), kind)
            }
            _ if c.is_whitespace() => (c.len_utf8(), Kind::Plain),
            _ => (c.len_utf8(), Kind::Punctuation),
        };
        push(spans, at..at + len, kind);
        at += len;
        if c == '>' {
            break;
        }
    }
    at
}

fn push(spans: &mut Vec<Span>, range: Range<usize>, kind: Kind) {
    match spans.last_mut() {
        Some((last, same)) if *same == kind && last.end == range.start => last.end = range.end,
        _ => spans.push((range, kind)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str, language: Language) -> Vec<(&str, Kind)> {
        let kinds = spans(text, language).into_iter().map(|(range, kind)| (&text[range], kind));
        kinds.filter(|(text, _)| !text.trim().is_empty()).collect()
    }

    #[test]
    fn json_tells_keys_from_strings() {
        assert_eq!(
            kinds(r#"{"a" : "b", "c": [-1.5, true]}"#, Language::Json),
            [
                ("{", Kind::Punctuation),
                ("\"a\"", Kind::Key),
                (":", Kind::Punctuation),
                ("\"b\"", Kind::String),
                (",", Kind::Punctuation),
                ("\"c\"", Kind::Key),
                (":", Kind::Punctuation),
                ("[", Kind::Punctuation),
                ("-1.5", Kind::Number),
                (",", Kind::Punctuation),
                ("true", Kind::Keyword),
                ("]}", Kind::Punctuation),
            ]
        );
    }

    #[test]
    fn markup_names_tags_and_attributes() {
        let found = kinds("<p class=\"x\">é</p><!-- n -->", Language::Markup);
        assert_eq!(found[1], ("p", Kind::Keyword));
        assert_eq!(found[2], ("class", Kind::Key));
        assert_eq!(found[4], ("\"x\"", Kind::String));
        assert_eq!(found.last(), Some(&("<!-- n -->", Kind::Comment)));
    }

    #[test]
    fn broken_documents_are_covered_entirely() {
        for text in ["\"é", "{\"a", "<a b='", "/ x", "<!-- ", "é<", "h'é\n'", ""] {
            for language in [Language::Plain, Language::Json, Language::Notation, Language::Markup] {
                let covered: String =
                    spans(text, language).into_iter().map(|(range, _)| &text[range]).collect();
                assert_eq!(covered, text);
            }
        }
    }
}
