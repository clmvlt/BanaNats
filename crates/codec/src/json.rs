//! Mise en forme du JSON sans jamais relire les nombres : un identifiant de vingt
//! chiffres s'affiche avec ses vingt chiffres.

const INDENT: &str = "  ";

/// Le même document, indenté. `None` si ce n'est pas du JSON valide.
pub fn pretty(text: &str) -> Option<String> {
    layout(text, true)
}

/// Le même document sur une seule ligne.
pub fn compact(text: &str) -> Option<String> {
    layout(text, false)
}

fn layout(text: &str, indented: bool) -> Option<String> {
    serde_json::from_str::<serde::de::IgnoredAny>(text).ok()?;
    let mut out = String::with_capacity(text.len() * 2);
    let mut level = 0;
    let mut chars = text.chars().peekable();
    let newline = |out: &mut String, level: usize| {
        if indented {
            out.push('\n');
            out.extend(std::iter::repeat_n(INDENT, level));
        }
    };
    while let Some(c) = chars.next() {
        match c {
            _ if c.is_ascii_whitespace() => {}
            '{' | '[' => {
                out.push(c);
                while chars.next_if(char::is_ascii_whitespace).is_some() {}
                if let Some(end) = chars.next_if(|c| matches!(c, '}' | ']')) {
                    out.push(end);
                } else {
                    level += 1;
                    newline(&mut out, level);
                }
            }
            '}' | ']' => {
                level -= 1;
                newline(&mut out, level);
                out.push(c);
            }
            ',' => {
                out.push(c);
                newline(&mut out, level);
            }
            ':' => out.push_str(if indented { ": " } else { ":" }),
            '"' => {
                out.push(c);
                while let Some(c) = chars.next() {
                    out.push(c);
                    match c {
                        '\\' => out.extend(chars.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            _ => out.push(c),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_strings_are_kept_verbatim() {
        let text = r#"{"id":12345678901234567890123,"p":1.10,"s":"a\"{,}: b","v":[],"l":[1, {"x" : null}]}"#;
        let expected = "{\n  \"id\": 12345678901234567890123,\n  \"p\": 1.10,\n  \"s\": \"a\\\"{,}: b\",\n  \"v\": [],\n  \"l\": [\n    1,\n    {\n      \"x\": null\n    }\n  ]\n}";
        assert_eq!(pretty(text).unwrap(), expected);
        assert_eq!(compact(expected).unwrap(), text.replace(", {", ",{").replace(" : ", ":"));
        assert_eq!(pretty("[ ]").unwrap(), "[]");
    }

    #[test]
    fn invalid_json_is_not_touched() {
        for text in ["", "{", "{'a':1}", "[1,]", "bonjour", "1 2"] {
            assert!(pretty(text).is_none(), "{text:?}");
        }
    }
}
