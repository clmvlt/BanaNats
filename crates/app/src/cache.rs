//! Les données lues auprès du moteur. Une vue demande à chaque image ce dont elle a
//! besoin ; le cache décide s'il faut aller le chercher.

use std::{
    any::{Any, TypeId},
    cell::RefCell,
    collections::HashMap,
    marker::PhantomData,
    sync::Arc,
    time::Duration,
};

use eframe::egui;
use serde::de::DeserializeOwned;

use crate::backend::{self, Backend, Failure, MaybeSend, Reply, Request, Task};

/// Au-delà, une vue qui redevient visible relit ses données.
const FRESH_SECONDS: f64 = 5.0;
/// Une donnée que plus aucune vue ne demande finit par être oubliée.
const FORGET_SECONDS: f64 = 300.0;
const RETRIES: u32 = 2;

type AnyData = Arc<dyn Any + Send + Sync>;

struct Slot {
    data: Option<AnyData>,
    error: Option<Failure>,
    task: Option<Task<Reply<AnyData>>>,
    fetched: f64,
    asked: f64,
    asked_pass: u64,
    stale: bool,
    stamp: u64,
}

pub struct Query<T> {
    pub data: Option<Arc<T>>,
    pub error: Option<Failure>,
    pub loading: bool,
    /// Change chaque fois que les données changent.
    pub stamp: u64,
    kind: PhantomData<T>,
}

pub struct Cache {
    ctx: egui::Context,
    backend: Backend,
    slots: RefCell<HashMap<(String, TypeId), Slot>>,
}

impl Cache {
    pub fn new(ctx: egui::Context, backend: Backend) -> Self {
        Self { ctx, backend, slots: RefCell::default() }
    }

    /// Une ressource de l'API, lue en arrière-plan.
    pub fn get<T: DeserializeOwned + Send + Sync + 'static>(&self, path: &str) -> Query<T> {
        self.load(path, |backend| {
            let path = path.to_owned();
            async move {
                let mut tries = 0;
                loop {
                    match backend.send(Request::get(&path)).await {
                        Ok(body) => return backend::read::<T>(&body),
                        // seul un moteur injoignable mérite un nouvel essai
                        Err(failure) if failure.status == 0 && tries < RETRIES => {
                            tries += 1;
                            Backend::sleep(Duration::from_millis(300 * u64::from(tries))).await;
                        }
                        Err(failure) => return Err(failure),
                    }
                }
            }
        })
    }

    /// Une donnée calculée par `work`, gardée sous le nom `key`.
    pub fn load<T, F>(&self, key: &str, work: impl FnOnce(Backend) -> F) -> Query<T>
    where
        T: Send + Sync + 'static,
        F: Future<Output = Reply<T>> + MaybeSend + 'static,
    {
        let now = self.ctx.input(|input| input.time);
        let pass = self.ctx.cumulative_pass_nr();
        let mut slots = self.slots.borrow_mut();
        let slot = slots.entry((key.to_owned(), TypeId::of::<T>())).or_insert_with(|| Slot {
            data: None,
            error: None,
            task: None,
            fetched: f64::NEG_INFINITY,
            asked: now,
            asked_pass: pass,
            stale: true,
            stamp: 0,
        });
        slot.collect(now);
        // la vue vient de redevenir visible
        if slot.asked_pass + 2 < pass && now - slot.asked > 0.3 && now - slot.fetched > FRESH_SECONDS {
            slot.stale = true;
        }
        slot.asked = now;
        slot.asked_pass = pass;
        if slot.stale && slot.task.is_none() {
            slot.stale = false;
            let task = Task::new();
            slot.task = Some(task.clone());
            let (work, ctx) = (work(self.backend.clone()), self.ctx.clone());
            self.backend.spawn(async move {
                task.finish(work.await.map(|data| Arc::new(data) as AnyData));
                ctx.request_repaint();
            });
        }
        Query {
            data: slot.data.clone().and_then(|data| data.downcast().ok()),
            error: slot.error.clone(),
            loading: slot.task.is_some(),
            stamp: slot.stamp,
            kind: PhantomData,
        }
    }

    /// Relit tout ce dont le nom commence par `prefix`.
    pub fn refresh(&self, prefix: &str) {
        for ((key, _), slot) in self.slots.borrow_mut().iter_mut() {
            if key.starts_with(prefix) {
                slot.stale = true;
                // une lecture déjà partie peut rapporter l'état d'avant la modification
                slot.task = None;
            }
        }
        self.ctx.request_repaint();
    }

    pub fn forget_unused(&self) {
        let now = self.ctx.input(|input| input.time);
        self.slots.borrow_mut().retain(|_, slot| now - slot.asked < FORGET_SECONDS);
    }
}

impl Slot {
    fn collect(&mut self, now: f64) {
        let Some(result) = self.task.as_ref().and_then(Task::take) else { return };
        self.task = None;
        self.fetched = now;
        self.stamp += 1;
        match result {
            Ok(data) => {
                self.data = Some(data);
                self.error = None;
            }
            Err(failure) => self.error = Some(failure),
        }
    }
}

impl<T> Query<T> {
    /// Vrai tant qu'il n'y a rien à montrer.
    pub fn waiting(&self) -> bool {
        self.data.is_none() && self.error.is_none()
    }
}
