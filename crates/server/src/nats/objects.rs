//! Object stores. Un store est un stream `OBJ_<nom>` qui garde d'un côté la fiche de
//! chaque fichier, de l'autre son contenu découpé en blocs.

use async_nats::{HeaderMap, jetstream};
use base64::{Engine, engine::general_purpose::URL_SAFE};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    task::JoinSet,
};
use uuid::Uuid;

use super::{
    NatsError,
    jetstream::{JetStream, Stored},
    kv::{bare_name, check_bucket, compact, is_compressed, number, or_unlimited},
};

pub const PREFIX: &str = "OBJ_";
const CHUNK_SIZE: usize = 128 * 1024;
const CHUNKS_IN_FLIGHT: usize = 16;

pub struct ObjectStore<'a> {
    js: &'a JetStream,
    name: String,
    stream: String,
    pub info: Value,
}

impl<'a> ObjectStore<'a> {
    pub async fn open(js: &'a JetStream, name: &str) -> Result<ObjectStore<'a>, NatsError> {
        let stream = format!("{PREFIX}{name}");
        let info = js.stream(&stream).await?;
        Ok(Self { js, name: name.to_owned(), stream, info })
    }

    fn sheet_subject(&self, object: &str) -> String {
        format!("$O.{}.M.{}", self.name, URL_SAFE.encode(object))
    }

    pub async fn list(&self, show_deleted: bool) -> Result<Vec<Value>, NatsError> {
        let sheets = self.js.last_per_subject(&self.stream, format!("$O.{}.M.>", self.name), false).await?;
        let mut objects: Vec<Value> = sheets.iter().filter_map(sheet).collect();
        objects.retain(|object| show_deleted || object["deleted"] != true);
        Ok(objects)
    }

    pub async fn object(&self, name: &str, show_deleted: bool) -> Result<Option<Value>, NatsError> {
        let query = json!({ "last_by_subj": self.sheet_subject(name) });
        let object = self.js.message(&self.stream, query).await?.as_ref().and_then(sheet);
        Ok(object.filter(|object| show_deleted || object["deleted"] != true))
    }

    /// Modifie la fiche (`name`, `description`, `headers`, `metadata`) sans toucher au contenu.
    pub async fn update(&self, name: &str, mut current: Value, changes: &Value) -> Result<Value, NatsError> {
        let new_name = changes["name"].as_str().filter(|new| !new.is_empty()).unwrap_or(name);
        if new_name != name && self.object(new_name, false).await?.is_some() {
            return Err(NatsError::Other(format!("un fichier « {new_name} » existe déjà")));
        }
        let fields = current.as_object_mut().ok_or_else(|| NatsError::other("fiche illisible"))?;
        fields.insert("name".into(), new_name.into());
        for key in ["description", "headers", "metadata"] {
            match changes.get(key).filter(|value| !value.is_null()) {
                Some(value) => fields.insert(key.into(), value.clone()),
                None => fields.shift_remove(key),
            };
        }
        self.write_sheet(new_name, &current).await?;
        if new_name != name {
            self.js.purge(&self.stream, json!({ "filter": self.sheet_subject(name) })).await?;
        }
        self.object(new_name, true).await?.ok_or_else(|| NatsError::other("fiche introuvable"))
    }

    pub async fn delete(&self, name: &str, mut current: Value) -> Result<(), NatsError> {
        let chunks = format!("$O.{}.C.{}", self.name, current["nuid"].as_str().unwrap_or_default());
        current["deleted"] = true.into();
        current["size"] = 0.into();
        current["chunks"] = 0.into();
        current["digest"] = "".into();
        self.write_sheet(name, &current).await?;
        self.js.purge(&self.stream, json!({ "filter": chunks })).await
    }

    async fn write_sheet(&self, name: &str, object: &Value) -> Result<(), NatsError> {
        let mut headers = HeaderMap::new();
        headers.insert("Nats-Rollup", "sub");
        self.js.store(self.sheet_subject(name), headers, object.to_string().into_bytes()).await.map(drop)
    }

    async fn content_store(&self) -> Result<jetstream::object_store::ObjectStore, NatsError> {
        jetstream::new(self.js.client.clone()).get_object_store(&self.name).await.map_err(NatsError::other)
    }

    /// Le contenu est vérifié à la lecture grâce à l'empreinte notée dans la fiche.
    pub async fn read(&self, name: &str) -> Result<jetstream::object_store::Object, NatsError> {
        self.content_store().await?.get(name).await.map_err(NatsError::other)
    }

    /// Remplace le contenu du fichier, ou le crée. L'ancien contenu n'est retiré
    /// qu'une fois le nouveau complet.
    pub async fn write(&self, name: &str, content: impl AsyncRead + Unpin) -> Result<(), NatsError> {
        if name.is_empty() {
            return Err(NatsError::other("le nom du fichier est vide"));
        }
        let previous = self.object(name, true).await?;
        let nuid = Uuid::new_v4().simple().to_string();
        let subject = format!("$O.{}.C.{nuid}", self.name);
        let (size, chunks, digest) = match self.write_chunks(&subject, content).await {
            Ok(written) => written,
            Err(error) => {
                let _ = self.js.purge(&self.stream, json!({ "filter": subject })).await;
                return Err(error);
            }
        };
        let sheet = json!({
            "name": name,
            "options": { "max_chunk_size": CHUNK_SIZE },
            "bucket": self.name,
            "nuid": nuid,
            "size": size,
            "mtime": "0001-01-01T00:00:00Z",
            "chunks": chunks,
            "digest": format!("SHA-256={digest}"),
        });
        self.write_sheet(name, &sheet).await?;
        if let Some(old) = previous.as_ref().and_then(|sheet| sheet["nuid"].as_str()) {
            let filter = format!("$O.{}.C.{old}", self.name);
            self.js.purge(&self.stream, json!({ "filter": filter })).await?;
        }
        Ok(())
    }

    /// Envoie des blocs pleins, plusieurs à la fois, sans charger le fichier en mémoire.
    async fn write_chunks(
        &self,
        subject: &str,
        mut content: impl AsyncRead + Unpin,
    ) -> Result<(usize, usize, String), NatsError> {
        let (mut size, mut chunks, mut digest) = (0, 0, Sha256::new());
        let mut in_flight: JoinSet<Result<(), NatsError>> = JoinSet::new();
        loop {
            let mut chunk = Vec::with_capacity(CHUNK_SIZE);
            (&mut content).take(CHUNK_SIZE as u64).read_to_end(&mut chunk).await.map_err(NatsError::other)?;
            if chunk.is_empty() {
                break;
            }
            size += chunk.len();
            chunks += 1;
            digest.update(&chunk);
            if in_flight.len() >= CHUNKS_IN_FLIGHT {
                in_flight.join_next().await.transpose().map_err(NatsError::other)?.transpose()?;
            }
            // un seul envoi à la fois garantit l'ordre ; seuls les accusés se chevauchent
            in_flight.spawn(self.js.send(subject.to_owned(), HeaderMap::new(), chunk).await?);
        }
        while let Some(stored) = in_flight.join_next().await {
            stored.map_err(NatsError::other)??;
        }
        Ok((size, chunks, URL_SAFE.encode(digest.finalize())))
    }
}

/// La date de modification n'est pas dans la fiche : c'est celle du message qui la porte.
fn sheet(message: &Stored) -> Option<Value> {
    let mut object: Value = serde_json::from_slice(&message.data).ok()?;
    object.as_object_mut()?.insert("mtime".into(), message.time.clone().into());
    Some(object)
}

pub fn state(info: &Value, config: Value) -> Value {
    let stream = &info["config"];
    json!({
        "bucket": bare_name(info, PREFIX),
        "description": stream["description"].as_str().unwrap_or_default(),
        "ttl": number(stream, "max_age"),
        "storage_type": stream["storage"],
        "replicas": stream["num_replicas"],
        "sealed": stream["sealed"] == true,
        "size": info["state"]["bytes"],
        "backing_store": "JetStream",
        "metadata": stream["metadata"],
        "compressed": is_compressed(stream),
        "config": config,
    })
}

pub fn config_of(info: &Value) -> Value {
    let stream = &info["config"];
    compact(json!({
        "bucket": bare_name(info, PREFIX),
        "description": stream["description"],
        "max_age": number(stream, "max_age"),
        "max_bytes": number(stream, "max_bytes"),
        "storage": stream["storage"],
        "num_replicas": stream["num_replicas"],
        "placement": stream["placement"],
        "compression": is_compressed(stream),
        "metadata": stream["metadata"],
    }))
}

pub fn stream_config(store: &Value) -> Result<Value, NatsError> {
    let name = store["bucket"].as_str().unwrap_or_default();
    check_bucket(name)?;
    Ok(compact(json!({
        "name": format!("{PREFIX}{name}"),
        "description": store["description"],
        "subjects": [format!("$O.{name}.C.>"), format!("$O.{name}.M.>")],
        "max_age": number(store, "max_age"),
        "max_bytes": or_unlimited(number(store, "max_bytes")),
        "max_msgs": -1,
        "max_consumers": -1,
        "storage": store["storage"].as_str().filter(|s| !s.is_empty()).unwrap_or("file"),
        "retention": "limits",
        "discard": "new",
        "num_replicas": number(store, "num_replicas").max(1),
        "placement": store["placement"],
        "allow_rollup_hdrs": true,
        "allow_direct": true,
        "compression": if store["compression"] == true { "s2" } else { "none" },
        "metadata": store["metadata"],
    })))
}
