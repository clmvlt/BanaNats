//! Un lien NATS partagé par connexion enregistrée, ouvert à la première demande.

use std::{collections::HashMap, fmt, sync::Arc};

use async_nats::Client;
use tokio::sync::{Mutex, watch};

use super::{NatsError, link::Link};
use crate::{model::Connection, store::Store};

pub struct Pool {
    store: Arc<Store>,
    slots: Mutex<HashMap<String, Slot>>,
}

/// L'emplacement survit au remplacement du lien : ceux qui l'observent suivent
/// une connexion dont les réglages viennent de changer.
type Slot = Arc<watch::Sender<Option<Arc<Link>>>>;

#[derive(Debug)]
pub enum PoolError {
    Unknown,
    Broken(String),
}

impl fmt::Display for PoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => f.write_str("connexion inconnue"),
            Self::Broken(reason) => f.write_str(reason),
        }
    }
}

impl Pool {
    pub fn new(store: Arc<Store>) -> Self {
        Self { store, slots: Mutex::default() }
    }

    /// Le client NATS de la connexion, ou la raison pour laquelle elle est coupée.
    pub async fn client(&self, id: &str) -> Result<Client, ClientError> {
        let link = self.link(id).await.map_err(|error| match error {
            PoolError::Unknown => ClientError::Unknown,
            PoolError::Broken(reason) => ClientError::Nats(NatsError::Other(reason)),
        })?;
        let state = link.settled().await;
        state.client.filter(|_| state.connected).ok_or_else(|| {
            ClientError::Nats(NatsError::Other(format!("serveur NATS injoignable : {}", state.error)))
        })
    }

    pub async fn link(&self, id: &str) -> Result<Arc<Link>, PoolError> {
        let connection = self.store.get(id).ok_or(PoolError::Unknown)?;
        let mut slots = self.slots.lock().await;
        let slot = slots.entry(id.to_owned()).or_insert_with(new_slot);
        if let Some(link) = slot.borrow().clone() {
            return Ok(link);
        }
        open(slot, &connection)
    }

    /// Suit le lien courant de la connexion, remplacements compris. Rien n'est
    /// émis quand la connexion est supprimée : le canal se ferme.
    pub async fn follow(&self, id: &str) -> Result<watch::Receiver<Option<Arc<Link>>>, PoolError> {
        self.link(id).await?;
        let slots = self.slots.lock().await;
        slots.get(id).map(|slot| slot.subscribe()).ok_or(PoolError::Unknown)
    }

    /// Reconnecte avec les réglages enregistrés.
    pub async fn refresh(&self, id: &str) -> Result<(), PoolError> {
        let connection = self.store.get(id).ok_or(PoolError::Unknown)?;
        let link = {
            let mut slots = self.slots.lock().await;
            let slot = slots.entry(id.to_owned()).or_insert_with(new_slot);
            slot.send_replace(None);
            open(slot, &connection)?
        };
        link.settled().await;
        Ok(())
    }

    /// Ferme les liens dont la connexion n'existe plus.
    pub async fn purge(&self) {
        self.slots.lock().await.retain(|id, _| self.store.get(id).is_some());
    }

    pub async fn close(&self) {
        self.slots.lock().await.clear();
    }
}

#[derive(Debug)]
pub enum ClientError {
    Unknown,
    Nats(NatsError),
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => f.write_str("connexion inconnue"),
            Self::Nats(error) => error.fmt(f),
        }
    }
}

fn new_slot() -> Slot {
    Arc::new(watch::channel(None).0)
}

fn open(slot: &Slot, connection: &Connection) -> Result<Arc<Link>, PoolError> {
    let link = Link::open(connection).map_err(|error| PoolError::Broken(format!("{error:#}")))?;
    let link = Arc::new(link);
    slot.send_replace(Some(link.clone()));
    Ok(link)
}
