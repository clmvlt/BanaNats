//! La création d'une ressource à partir de sa configuration.

use eframe::egui::Ui;
use serde_json::Value;

use crate::{
    backend::{Reply, Request, Task},
    config::{ConfigForm, Outcome, Spec},
    services::{Act, Cx},
    widgets::{self, icon, icon_button},
};

pub struct Creation {
    form: ConfigForm,
    task: Option<(String, Task<Reply<Value>>)>,
}

/// Ce que l'on crée et comment on en parle.
pub struct Creating<'a> {
    pub connection: &'a str,
    pub title: &'a str,
    /// Chemin de la collection, où la configuration est envoyée.
    pub path: String,
    /// Champ de la configuration qui porte le nom.
    pub name_key: &'a str,
    /// « Stream », « Bucket »…
    pub what: &'a str,
}

pub enum Step {
    Editing,
    Closed,
    Created(String),
}

impl Creation {
    pub fn new(spec: &'static Spec) -> Self {
        Self { form: ConfigForm::create(spec), task: None }
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &Cx, what: Creating<'_>) -> Step {
        if let Some((name, reply)) =
            self.task.as_ref().and_then(|(name, task)| Some((name.clone(), task.take()?)))
        {
            self.task = None;
            if reply.is_ok() {
                return Step::Created(name);
            }
        }
        let mut close = false;
        widgets::header(
            ui,
            |ui| drop(widgets::title(ui, what.title)),
            |ui| close = icon_button(ui, icon::X, "Fermer").clicked(),
        );
        match self.form.ui(ui, "Créer", self.task.is_some(), true) {
            Some(Outcome::Cancel) => return Step::Closed,
            Some(Outcome::Save) => {
                if let Ok(config) = self.form.result() {
                    let name = config[what.name_key].as_str().unwrap_or_default().to_owned();
                    let act = Act {
                        connection: what.connection.to_owned(),
                        done: format!("{} « {name} » créé", what.what),
                        failed: format!("Création de « {name} » impossible"),
                        refresh: vec![what.path.clone()],
                    };
                    self.task = Some((name, cx.request(act, Request::post(&what.path, &config))));
                }
            }
            None => {}
        }
        if close { Step::Closed } else { Step::Editing }
    }
}

/// La modification d'une ressource existante.
#[derive(Default)]
pub struct Edition {
    form: Option<ConfigForm>,
    task: Option<Task<Reply<Value>>>,
}

pub struct Editing<'a> {
    pub connection: &'a str,
    pub spec: &'static Spec,
    pub path: String,
    pub name: &'a str,
    pub refresh: Vec<String>,
}

impl Edition {
    pub fn is_dirty(&self) -> bool {
        self.form.as_ref().is_some_and(ConfigForm::is_dirty)
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &Cx, what: Editing<'_>, config: &Value) {
        let form = self.form.get_or_insert_with(|| ConfigForm::edit(what.spec, config.clone()));
        match self.task.as_ref().and_then(Task::take) {
            Some(reply) => {
                self.task = None;
                if reply.is_ok() {
                    form.saved();
                }
            }
            None if self.task.is_none() => form.follow(config),
            None => {}
        }
        if form.ui(ui, "Enregistrer", self.task.is_some(), false) == Some(Outcome::Save)
            && let Ok(config) = form.result()
        {
            let act = Act {
                connection: what.connection.to_owned(),
                done: format!("« {} » modifié", what.name),
                failed: format!("Modification de « {} » impossible", what.name),
                refresh: what.refresh,
            };
            self.task = Some(cx.request(act, Request::post(what.path, &config)));
        }
    }
}
