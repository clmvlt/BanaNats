//! Tout ce qui parle au serveur NATS.

pub mod jetstream;
pub mod kv;
pub mod link;
pub mod messages;
pub mod objects;
pub mod pool;

use std::{collections::BTreeMap, fmt};

use async_nats::HeaderMap;

/// En-têtes tels qu'échangés en JSON : un nom peut porter plusieurs valeurs.
pub type Headers = BTreeMap<String, Vec<String>>;

#[derive(Debug, Clone, PartialEq)]
pub enum NatsError {
    /// Refus explicite de JetStream.
    Api {
        code: u64,
        err_code: u64,
        description: String,
    },
    Timeout,
    /// Personne n'écoute le sujet : JetStream absent, ou service éteint.
    NoResponders,
    Other(String),
}

impl NatsError {
    pub fn other(error: impl ToString) -> Self {
        Self::Other(error.to_string())
    }

    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::Api { code: 404, .. })
    }
}

impl fmt::Display for NatsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { err_code, description, .. } => write!(f, "{description} (NATS {err_code})"),
            Self::Timeout => f.write_str("le serveur NATS n'a pas répondu à temps"),
            Self::NoResponders => {
                f.write_str("aucune réponse : JetStream est peut-être désactivé pour ce compte")
            }
            Self::Other(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for NatsError {}

pub fn headers_from_nats(headers: Option<&HeaderMap>) -> Headers {
    headers
        .into_iter()
        .flat_map(HeaderMap::iter)
        .map(|(name, values)| {
            (name.to_string(), values.iter().map(|value| value.as_str().to_owned()).collect())
        })
        .collect()
}

pub fn headers_to_nats(headers: &Headers) -> Result<HeaderMap, NatsError> {
    let mut map = HeaderMap::new();
    for (name, values) in headers {
        let name: async_nats::HeaderName =
            name.parse().map_err(|_| NatsError::Other(format!("nom d'en-tête refusé : {name}")))?;
        for value in values {
            let value: async_nats::HeaderValue = value
                .parse()
                .map_err(|_| NatsError::Other(format!("valeur refusée pour l'en-tête {name}")))?;
            map.append(name.clone(), value);
        }
    }
    Ok(map)
}

/// Lit le bloc d'en-têtes brut (`NATS/1.0`, une ligne par valeur) d'un message stocké.
pub fn parse_header_block(block: &[u8]) -> Headers {
    let mut headers = Headers::new();
    for line in String::from_utf8_lossy(block).split("\r\n").skip(1) {
        if let Some((name, value)) = line.split_once(':') {
            headers.entry(name.to_owned()).or_default().push(value.trim().to_owned());
        }
    }
    headers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_block_keeps_repeated_values() {
        let headers = parse_header_block(b"NATS/1.0\r\ncolor: yellow\r\ncolor: green\r\nX: a:b\r\n\r\n");
        assert_eq!(headers["color"], ["yellow", "green"]);
        assert_eq!(headers["X"], ["a:b"]);
    }

    #[test]
    fn headers_round_trip() {
        let headers = Headers::from([("Ripe".into(), vec!["yes".into(), "très".into()])]);
        let map = headers_to_nats(&headers).unwrap();
        assert_eq!(headers_from_nats(Some(&map)), headers);
    }
}
