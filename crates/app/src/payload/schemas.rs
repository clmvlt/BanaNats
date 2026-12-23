//! Les schémas déposés par l'utilisateur, compilés une fois pour toutes.

use bananats_codec::{cbor::Value, cddl::Schema, proto::Library};
use serde::Deserialize;

use crate::{
    backend::{self, Backend, Reply, Request},
    cache::Query,
    services::Services,
};

const KEY: &str = "schémas";
/// Au-delà, essayer chaque schéma ralentirait l'affichage.
const MAX_TRIED: usize = 200;

pub struct Schemas {
    pub proto: Library,
    pub cddl: Vec<CddlFile>,
}

pub struct CddlFile {
    pub id: String,
    pub schema: Result<Schema, String>,
    /// Règles proposées, la plus probable en tête.
    pub messages: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    id: String,
    #[serde(default)]
    content: String,
}

pub fn get(cx: &Services) -> Query<Schemas> {
    cx.cache.load(KEY, |backend| async move {
        let proto = files(&backend, "/api/proto").await?;
        let cddl = files(&backend, "/api/cddl").await?;
        let proto: Vec<_> = proto.into_iter().map(|file| (file.id, file.content)).collect();
        Ok(Schemas { proto: Library::load(&proto), cddl: cddl.into_iter().map(CddlFile::new).collect() })
    })
}

pub fn reload(cx: &Services) {
    cx.cache.refresh(KEY);
}

async fn files(backend: &Backend, path: &str) -> Reply<Vec<File>> {
    backend::read(&backend.send(Request::get(path)).await?)
}

impl CddlFile {
    fn new(file: File) -> Self {
        let schema = Schema::parse(&file.content);
        let stem = file.id.rsplit('/').next().unwrap_or(&file.id);
        let messages = schema
            .as_ref()
            .map(|schema| schema.messages(stem).into_iter().map(str::to_owned).collect())
            .unwrap_or_default();
        Self { schema, messages, id: file.id }
    }
}

impl Schemas {
    /// `choice` : « fichier#règle ».
    pub fn rule<'a>(&'a self, choice: &'a str) -> Option<(&'a Schema, &'a str)> {
        let (id, rule) = choice.rsplit_once('#')?;
        let file = self.cddl.iter().find(|file| file.id == id)?;
        file.messages.iter().any(|name| name == rule).then_some(())?;
        Some((file.schema.as_ref().ok()?, rule))
    }

    /// La première règle que la valeur respecte. Une règle qui accepte tout n'apprend rien.
    pub fn detect(&self, value: &Value) -> Option<String> {
        let candidates =
            self.cddl.iter().take(MAX_TRIED).filter_map(|file| Some((file, file.schema.as_ref().ok()?)));
        for (file, schema) in candidates {
            for rule in &file.messages {
                let demanding = schema.check(rule, &Value::Undefined).is_err();
                if demanding && schema.check(rule, value).is_ok() {
                    return Some(format!("{}#{rule}", file.id));
                }
            }
        }
        None
    }

    pub fn choices(&self) -> Vec<(String, String)> {
        let of_file = |file: &CddlFile| {
            let id = file.id.clone();
            file.messages
                .iter()
                .map(move |rule| (format!("{id}#{rule}"), format!("{rule}  ({id})")))
                .collect::<Vec<_>>()
        };
        self.cddl.iter().flat_map(of_file).collect()
    }
}
