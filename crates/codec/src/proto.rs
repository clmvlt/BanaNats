//! Lecture de messages Protobuf avec les fichiers `.proto` de l'utilisateur, sans
//! compilation préalable.

use std::collections::BTreeMap;

use base64::{Engine, engine::general_purpose::STANDARD};
use prost_reflect::{DescriptorPool, DynamicMessage, Kind, MapKey, MessageDescriptor, ReflectMessage, Value};
use protox::{
    Compiler, Error,
    file::{ChainFileResolver, File, FileResolver, GoogleFileResolver},
};
use serde_json::{Map, Value as Json, json};

/// Octets montrés quand un message est illisible.
const PREVIEW: usize = 16;

pub struct Library {
    pool: DescriptorPool,
    files: Vec<LoadedFile>,
}

#[derive(Debug, Clone)]
pub struct LoadedFile {
    /// Chemin sans extension, relatif au dossier des schémas.
    pub id: String,
    /// Noms complets des messages que le fichier définit.
    pub messages: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    pub json: String,
    /// Champs du schéma retrouvés dans le message, et champs qu'il ne connaît pas.
    pub recognised: usize,
    pub unknown: usize,
}

struct Sources(BTreeMap<String, String>);

impl FileResolver for Sources {
    fn open_file(&self, name: &str) -> Result<File, Error> {
        match self.0.get(name) {
            Some(source) => File::from_source(name, source),
            None => Err(Error::file_not_found(name)),
        }
    }
}

impl Library {
    /// `files` : identifiant et texte de chaque schéma. Un fichier fautif n'empêche pas
    /// de se servir des autres.
    pub fn load(files: &[(String, String)]) -> Self {
        let sources = || {
            let files = files.iter().map(|(id, content)| (format!("{id}.proto"), content.clone()));
            let mut resolver = ChainFileResolver::new();
            resolver.add(Sources(files.collect()));
            resolver.add(GoogleFileResolver::new());
            resolver
        };
        let mut pool = DescriptorPool::new();
        let loaded = files.iter().map(|(id, _)| {
            let name = format!("{id}.proto");
            // chaque fichier est compilé seul, avec ce qu'il importe
            let result = Compiler::with_file_resolver(sources())
                .include_imports(true)
                .open_file(&name)
                .map_err(|error| explain(&error))
                .and_then(|compiler| {
                    pool.add_file_descriptor_set(compiler.file_descriptor_set())
                        .map_err(|error| error.to_string())
                });
            let messages = pool
                .all_messages()
                .filter(|message| message.parent_file().name() == name && !message.is_map_entry())
                .map(|message| message.full_name().to_owned())
                .collect();
            LoadedFile { id: id.clone(), messages, error: result.err() }
        });
        let files = loaded.collect();
        Self { pool, files }
    }

    pub fn files(&self) -> &[LoadedFile] {
        &self.files
    }

    pub fn messages(&self) -> impl Iterator<Item = &str> {
        self.files.iter().flat_map(|file| &file.messages).map(String::as_str)
    }

    pub fn decode(&self, message: &str, bytes: &[u8]) -> Result<Decoded, String> {
        let descriptor = self
            .pool
            .get_message_by_name(message)
            .ok_or_else(|| format!("le type « {message} » n'existe plus dans les schémas"))?;
        let decoded = DynamicMessage::decode(descriptor, bytes).map_err(|error| {
            let preview = &bytes[..bytes.len().min(PREVIEW)];
            let cut = if bytes.len() > PREVIEW { "…" } else { "" };
            let hex: Vec<String> = preview.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("{error}\n{} octets, qui commencent par {}{cut}", bytes.len(), hex.join(" "))
        })?;
        let mut count = Count::default();
        count.message(&decoded);
        let json = serde_json::to_string_pretty(&message_json(&decoded)).unwrap_or_default();
        Ok(Decoded { json, recognised: count.recognised, unknown: count.unknown })
    }

    /// Le type qui explique le mieux ces octets. Protobuf ne nomme pas ses messages :
    /// on compte ce que chaque type reconnaît, et ce qu'il laisse de côté.
    pub fn detect(&self, bytes: &[u8]) -> Option<String> {
        let mut best: Option<(f64, String)> = None;
        for message in self.pool.all_messages() {
            let known =
                self.files.iter().any(|file| file.messages.iter().any(|name| name == message.full_name()));
            if !known {
                continue;
            }
            let Some(score) = score(&message, bytes) else { continue };
            if best.as_ref().is_none_or(|(top, _)| score > *top) {
                best = Some((score, message.full_name().to_owned()));
            }
        }
        best.map(|(_, name)| name)
    }
}

fn explain(error: &Error) -> String {
    let mut text = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        if !text.contains(&cause.to_string()) {
            text = format!("{text} : {cause}");
        }
        source = cause.source();
    }
    text
}

fn score(message: &MessageDescriptor, bytes: &[u8]) -> Option<f64> {
    let decoded = DynamicMessage::decode(message.clone(), bytes).ok()?;
    let mut count = Count::default();
    count.message(&decoded);
    if count.recognised == 0 {
        return None;
    }
    // à égalité, le type dont le plus de champs sont remplis est le plus probable
    let filled = decoded.fields().count() as f64 / message.fields().len().max(1) as f64;
    Some(count.recognised as f64 - 3.0 * count.unknown as f64 - 2.0 * count.odd as f64 + filled)
}

#[derive(Default)]
struct Count {
    recognised: usize,
    unknown: usize,
    /// Valeurs permises mais invraisemblables : énumération hors liste, texte binaire.
    odd: usize,
}

impl Count {
    fn message(&mut self, message: &DynamicMessage) {
        self.unknown += message.unknown_fields().count();
        for (field, value) in message.fields() {
            self.recognised += 1;
            self.value(&field.kind(), value);
        }
    }

    fn value(&mut self, kind: &Kind, value: &Value) {
        match (value, kind) {
            (Value::Message(message), _) => self.message(message),
            (Value::List(items), _) => items.iter().for_each(|item| self.value(kind, item)),
            (Value::Map(entries), Kind::Message(entry)) => {
                let kind = entry.map_entry_value_field().kind();
                entries.values().for_each(|value| self.value(&kind, value));
            }
            (Value::EnumNumber(n), Kind::Enum(options)) if options.get_value(*n).is_none() => self.odd += 1,
            (Value::String(text), _) => {
                let binary = |c: char| c.is_control() && !c.is_whitespace();
                self.odd += usize::from(text.contains(binary));
            }
            _ => {}
        }
    }
}

/// Les noms de champs restent ceux du fichier `.proto`.
fn message_json(message: &DynamicMessage) -> Json {
    let mut object = Map::new();
    for field in message.descriptor().fields() {
        let shown = message.has_field(&field) || field.is_list() || field.is_map();
        if shown {
            let value = value_json(&field.kind(), &message.get_field(&field));
            object.insert(field.name().to_owned(), value);
        }
    }
    object.into()
}

fn value_json(kind: &Kind, value: &Value) -> Json {
    match value {
        Value::Bool(value) => (*value).into(),
        Value::I32(n) => (*n).into(),
        Value::U32(n) => (*n).into(),
        // en texte, comme dans le JSON officiel de Protobuf : 64 bits dépassent ce que
        // beaucoup de lecteurs JSON savent garder
        Value::I64(n) => n.to_string().into(),
        Value::U64(n) => n.to_string().into(),
        Value::F32(n) => n.to_string().parse::<f64>().map_or_else(|_| n.to_string().into(), Json::from),
        Value::F64(n) if n.is_finite() => (*n).into(),
        Value::F64(n) => n.to_string().into(),
        Value::String(text) => text.as_str().into(),
        Value::Bytes(bytes) => STANDARD.encode(bytes).into(),
        Value::EnumNumber(n) => match kind {
            Kind::Enum(options) => {
                options.get_value(*n).map_or_else(|| json!(n), |value| value.name().into())
            }
            _ => json!(n),
        },
        Value::Message(message) => message_json(message),
        Value::List(items) => items.iter().map(|item| value_json(kind, item)).collect(),
        Value::Map(entries) => {
            let Kind::Message(entry) = kind else { return Json::Null };
            let kind = entry.map_entry_value_field().kind();
            let mut entries: Vec<_> = entries.iter().collect();
            entries.sort_by_key(|(key, _)| (*key).clone());
            let entry = |(key, value)| (key_text(key), value_json(&kind, value));
            entries.into_iter().map(entry).collect::<Map<_, _>>().into()
        }
    }
}

fn key_text(key: &MapKey) -> String {
    match key {
        MapKey::Bool(value) => value.to_string(),
        MapKey::I32(n) => n.to_string(),
        MapKey::I64(n) => n.to_string(),
        MapKey::U32(n) => n.to_string(),
        MapKey::U64(n) => n.to_string(),
        MapKey::String(text) => text.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEMO: &str = include_str!("../../../demo/proto/produit.proto");

    fn library(files: &[(&str, &str)]) -> Library {
        let files: Vec<_> = files.iter().map(|(id, text)| ((*id).into(), (*text).into())).collect();
        Library::load(&files)
    }

    fn encoded(library: &Library, message: &str, json: &str) -> Vec<u8> {
        use prost_reflect::prost::Message;
        let descriptor = library.pool.get_message_by_name(message).unwrap();
        let json: Json = serde_json::from_str(json).unwrap();
        let mut message = DynamicMessage::new(descriptor);
        for (name, value) in json.as_object().unwrap() {
            let value = match value {
                Json::Number(n) if n.is_i64() => Value::I64(n.as_i64().unwrap()),
                Json::Number(n) => Value::F64(n.as_f64().unwrap()),
                Json::Array(items) => Value::List(
                    items.iter().map(|item| Value::String(item.as_str().unwrap().into())).collect(),
                ),
                other => Value::String(other.as_str().unwrap().into()),
            };
            message.set_field_by_name(name, value);
        }
        message.encode_to_vec()
    }

    #[test]
    fn decodes_and_detects_the_demo_messages() {
        let library = library(&[("produit", DEMO)]);
        assert_eq!(library.files()[0].error, None);
        assert_eq!(library.messages().count(), 3);
        let bytes = encoded(
            &library,
            "verger.Produit",
            r#"{"id": 9007199254740993, "nom": "Cavendish", "prix_kilo": 1.99, "etiquettes": ["bio"]}"#,
        );
        assert_eq!(library.detect(&bytes).as_deref(), Some("verger.Produit"));
        let decoded = library.decode("verger.Produit", &bytes).unwrap();
        let json: Json = serde_json::from_str(&decoded.json).unwrap();
        assert_eq!(
            json,
            json!({ "id": "9007199254740993", "nom": "Cavendish", "prix_kilo": 1.99, "etiquettes": ["bio"] })
        );
        assert_eq!((decoded.recognised, decoded.unknown), (4, 0));
    }

    #[test]
    fn enums_maps_and_nested_messages_are_named() {
        let library = library(&[("produit", DEMO)]);
        // lot = "L1", etape = 3, produit.nom = "x", mesures["t"] = "13"
        let bytes = crate::hex::parse("0a024c3110031a0312017822000a").unwrap();
        assert!(library.decode("verger.EvenementLot", &bytes).is_err(), "message tronqué");
        let bytes =
            crate::hex::parse("0a024c3110031a0312017822002a070a01741202 3133".replace(' ', "").as_str())
                .unwrap();
        let json: Json =
            serde_json::from_str(&library.decode("verger.EvenementLot", &bytes).unwrap().json).unwrap();
        assert_eq!(json["etape"], "ETAPE_MURISSERIE");
        assert_eq!(json["mesures"], json!({ "t": "13" }));
        assert_eq!(json["produit"], json!({ "nom": "x", "etiquettes": [] }));
        assert_eq!(json["date"], json!({}));
    }

    #[test]
    fn a_broken_file_does_not_hide_the_others() {
        let library = library(&[
            ("casse", "syntax = \"proto3\"; message {"),
            ("sous/a", "syntax = \"proto3\"; package p; import \"sous/b.proto\"; message A { B b = 1; }"),
            ("sous/b", "syntax = \"proto3\"; package p; message B { string t = 1; }"),
            ("orphelin", "syntax = \"proto3\"; import \"absent.proto\"; message O {}"),
        ]);
        let errors: Vec<bool> = library.files().iter().map(|file| file.error.is_some()).collect();
        assert_eq!(errors, [true, false, false, true]);
        assert_eq!(library.files()[1].messages, ["p.A"]);
        assert_eq!(library.files()[2].messages, ["p.B"]);
    }

    #[test]
    fn unreadable_content_shows_its_first_bytes() {
        let library = library(&[("produit", DEMO)]);
        let error = library.decode("verger.Produit", &[0xff; 20]).unwrap_err();
        assert!(error.contains("20 octets") && error.contains("ff ff") && error.ends_with('…'), "{error}");
        assert_eq!(library.detect(&[0xff; 20]), None);
        assert!(library.decode("verger.Absent", &[]).is_err());
    }
}
