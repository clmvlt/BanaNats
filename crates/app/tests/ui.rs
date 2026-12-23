//! L'interface pilotée comme par un utilisateur, face à un vrai serveur NATS.

#[path = "../../server/tests/common/mod.rs"]
mod common;

use std::{path::Path, sync::Arc, time::Duration};

use bananats_app::{
    App,
    backend::Backend,
    prefs::Storage,
    services::{Tab, TabKind},
};
use bananats_server::AppState;
use common::{Bench, open_app, start_nats};
use eframe::egui::{DroppedFile, Key, Modifiers};
use egui_kittest::{
    Harness, Node,
    kittest::{NodeT, Queryable},
};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

type Screen = Harness<'static, Option<App>>;

/// L'application ouverte, sans fenêtre.
struct Desk {
    screen: Screen,
}

impl Desk {
    fn open(runtime: &Runtime, app: &AppState, storage: Storage) -> Self {
        let backend = Backend::new(app.clone(), runtime.handle().clone());
        let screen = Harness::builder().with_size([1300.0, 820.0]).with_step_dt(1.0 / 60.0).build_ui_state(
            move |ui, app: &mut Option<App>| {
                app.get_or_insert_with(|| App::new(ui.ctx(), backend.clone(), storage.clone())).show(ui);
            },
            None,
        );
        Self { screen }
    }

    #[track_caller]
    fn until(&mut self, what: &str, mut ready: impl FnMut(&Screen) -> bool) {
        for _ in 0..1200 {
            self.screen.step();
            if ready(&self.screen) {
                return;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        panic!("attendu : {what}\nà l'écran : {:?}", texts(&self.screen));
    }

    #[track_caller]
    fn see(&mut self, text: &str) {
        self.until(text, |screen| shows(screen, text));
    }

    #[track_caller]
    fn no_longer_see(&mut self, text: &str) {
        self.until(&format!("plus de « {text} »"), |screen| !shows(screen, text));
    }

    /// Le dernier élément de ce nom : celui du panneau ou de la fenêtre ouverts par-dessus.
    fn last<'a>(screen: &'a Screen, name: &'a str) -> Option<Node<'a>> {
        screen.query_all_by_label(name).next_back()
    }

    #[track_caller]
    fn click(&mut self, name: &str) {
        self.until(name, |screen| {
            Self::last(screen, name).is_some_and(|node| !node.accesskit_node().is_disabled())
        });
        // la mise en page peut encore bouger d'une image à l'autre
        self.screen.run_steps(2);
        Self::last(&self.screen, name).unwrap().click();
        self.screen.run_steps(3);
    }

    #[track_caller]
    fn fill(&mut self, field: &str, text: &str) {
        self.click_input(field);
        self.screen.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.screen.step();
        Self::input(&self.screen, field).unwrap().type_text(text);
        self.screen.run_steps(2);
    }

    /// La saisie qui porte ce nom, et non le texte de ce nom.
    fn input<'a>(screen: &'a Screen, field: &'a str) -> Option<Node<'a>> {
        screen.query_all_by_label(field).rfind(|node| node.accesskit_node().is_text_input())
    }

    #[track_caller]
    fn click_input(&mut self, field: &str) {
        self.until(&format!("champ {field}"), |screen| Self::input(screen, field).is_some());
        self.screen.run_steps(2);
        Self::input(&self.screen, field).unwrap().click();
        self.screen.run_steps(2);
    }

    fn go(&mut self, kind: TabKind, connection: &str, name: &str) {
        self.screen.state().as_ref().unwrap().services().open(Tab::new(kind, connection, name));
        self.screen.run_steps(3);
    }
}

/// Tous les textes à l'écran, avec des espaces ordinaires.
fn texts(screen: &Screen) -> Vec<String> {
    let nodes = screen.root().children_recursive().map(|node| node.accesskit_node());
    let texts = nodes.flat_map(|node| [node.label(), node.value()]).flatten();
    texts.map(|text| text.replace(['\u{a0}', '\u{202f}'], " ")).collect()
}

fn shows(screen: &Screen, text: &str) -> bool {
    texts(screen).iter().any(|shown| shown.contains(text))
}

fn runtime() -> Runtime {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap()
}

/// Un serveur, une connexion « test » et l'application ouverte dessus.
fn ready() -> (Runtime, Bench, Desk) {
    let runtime = runtime();
    let bench = runtime.block_on(Bench::new());
    let mut desk = Desk::open(&runtime, &bench.app, Storage::Nowhere);
    desk.see("test");
    (runtime, bench, desk)
}

fn stream(name: &str, subject: &str) -> Value {
    json!({ "name": name, "subjects": [subject], "storage": "memory" })
}

fn message(subject: &str, text: &str) -> Value {
    let payload = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, text);
    json!({ "subject": subject, "payload": payload })
}

#[test]
fn from_the_first_connection_to_the_first_message() {
    let runtime = runtime();
    let nats = start_nats("");
    let mut desk = Desk::open(&runtime, &open_app(), Storage::Nowhere);
    desk.see("Bienvenue dans BanaNats");

    desk.click("Nouvelle connexion");
    desk.fill("Nom", "Verger");
    desk.fill("Serveurs", &format!("127.0.0.1:{}", nats.port));
    desk.click("Ajouter");
    desk.see("Aucun stream");

    desk.click("Nouveau stream");
    desk.fill("Nom", "RECOLTES");
    desk.fill("Sujets enregistrés", "recolte.>");
    desk.click("Créer");
    desk.see("Aucun message");

    desk.click("Nouveau message");
    desk.fill("Sujet", "recolte.nord");
    desk.fill("Contenu", r#"{"poids": 12}"#);
    desk.click("Envoyer");
    desk.see("Message envoyé sur recolte.nord");
    desk.see(r#"{"poids": 12}"#);

    desk.click("Fermer");
    desk.click("Ouvrir 1");
    desk.see("Message n° 1");
    desk.click("Supprimer ce message");
    desk.click("Supprimer");
    desk.see("Message n° 1 supprimé");
    desk.see("Aucun message");
}

#[test]
fn the_newest_messages_come_first_and_new_ones_arrive_by_themselves() {
    let (runtime, bench, mut desk) = ready();
    runtime.block_on(async {
        bench.ok("POST ~/stream", stream("S", "s.*")).await;
        for i in 1..=230 {
            bench.ok("POST ~/messages/publish", message(&format!("s.m{i}"), &format!("contenu {i}"))).await;
        }
    });
    desk.go(TabKind::Stream, &bench.id, "S");
    desk.see("contenu 230");
    let top = |desk: &Desk| {
        let rows = desk.screen.query_all_by_label_contains("contenu ");
        let mut rows: Vec<(i32, String)> = rows
            .map(|node| (node.rect().top() as i32, node.value().unwrap()))
            .filter(|(_, text)| text.starts_with("contenu "))
            .collect();
        rows.sort();
        rows.into_iter().map(|(_, text)| text).collect::<Vec<_>>()
    };
    assert_eq!(top(&desk)[..3], ["contenu 230", "contenu 229", "contenu 228"]);

    runtime.block_on(bench.ok("POST ~/messages/publish", message("s.m231", "contenu 231")));
    desk.see("contenu 231");
    assert_eq!(top(&desk)[..2], ["contenu 231", "contenu 230"]);

    // la fin de la liste s'obtient en la parcourant, sans trou ni doublon
    desk.click("Ouvrir 231");
    for _ in 0..4 {
        desk.screen.key_press(Key::End);
        desk.screen.run_steps(3);
        std::thread::sleep(Duration::from_millis(150));
    }
    desk.see("contenu 1");
    let last = top(&desk);
    let expected: Vec<String> = (1..=last.len()).rev().map(|i| format!("contenu {i}")).collect();
    assert_eq!(last, expected);
}

#[test]
fn two_messages_are_compared_and_deleted_together() {
    let (runtime, bench, mut desk) = ready();
    runtime.block_on(async {
        bench.ok("POST ~/stream", stream("S", "s")).await;
        for text in [r#"{"a":1,"b":2}"#, r#"{"a":1,"b":3}"#, "gardé"] {
            bench.ok("POST ~/messages/publish", message("s", text)).await;
        }
    });
    desk.go(TabKind::Stream, &bench.id, "S");
    desk.see("gardé");
    for seq in ["1", "2"] {
        desk.click(&format!("Sélectionner {seq}"));
    }
    desk.click("Comparer");
    desk.see("N° 1 comparé au n° 2");
    desk.see("+   \"b\": 3");
    desk.click("Fermer");
    desk.click("Supprimer");
    desk.see("Supprimer 2 messages ?");
    desk.click("Supprimer");
    desk.see("2 messages supprimés");
    desk.see("gardé");
    let left = runtime.block_on(bench.ok("GET ~/stream/S", Value::Null));
    assert_eq!(left["state"]["messages"], 1);
}

#[test]
fn a_stream_is_only_deleted_once_its_name_is_typed() {
    let (runtime, bench, mut desk) = ready();
    runtime.block_on(bench.ok("POST ~/stream", stream("PRECIEUX", "p.>")));
    desk.go(TabKind::Stream, &bench.id, "PRECIEUX");
    desk.click("Supprimer le stream");
    desk.see("Supprimer le stream « PRECIEUX » ?");
    let refused = |screen: &Screen| {
        Desk::last(screen, "Supprimer").is_some_and(|node| node.accesskit_node().is_disabled())
    };
    desk.until("bouton inactif", refused);
    let field = "Pour confirmer, écrivez « PRECIEUX » :";
    desk.fill(field, "PRECIEU");
    desk.until("bouton inactif", refused);
    desk.fill(field, "PRECIEUX");
    desk.click("Supprimer");
    desk.see("Stream « PRECIEUX » supprimé");
    // l'onglet se ferme avec la ressource
    desk.no_longer_see("Configuration");
    assert_eq!(runtime.block_on(bench.ok("GET ~/stream", Value::Null)), json!([]));
}

#[test]
fn a_partial_purge_only_removes_the_last_messages() {
    let (runtime, bench, mut desk) = ready();
    runtime.block_on(async {
        bench.ok("POST ~/stream", stream("S", "s")).await;
        for i in 1..=5 {
            bench.ok("POST ~/messages/publish", message("s", &format!("contenu {i}"))).await;
        }
    });
    desk.go(TabKind::Stream, &bench.id, "S");
    desk.see("contenu 5");
    desk.click("Purger le stream");
    desk.click("Seulement les derniers");
    desk.see("Indiquez combien de messages effacer.");
    desk.fill("Nombre de messages à effacer, en partant du plus récent", "2");
    desk.see("2 sur 5 messages seront effacés.");
    desk.click("Purger");
    desk.see("Stream « S » purgé");
    desk.no_longer_see("contenu 5");
    desk.see("contenu 3");
    assert!(desk.screen.query_by_label("contenu 4").is_none());
}

#[test]
fn a_consumer_is_created_paused_and_resumed() {
    let (runtime, bench, mut desk) = ready();
    runtime.block_on(bench.ok("POST ~/stream", stream("S", "s.>")));
    desk.go(TabKind::Stream, &bench.id, "S");
    desk.click("Consommateurs");
    desk.click("Nouveau consommateur");
    desk.fill("Nom", "facturation");
    desk.click("Créer");
    desk.see("Consommateur « facturation » créé");
    desk.click("Mettre facturation en pause");
    desk.fill("Reprise automatique le", "01/01/2020 08:00");
    desk.see("Cette date est déjà passée.");
    desk.fill("Reprise automatique le", "01/01/2099 08:00");
    desk.click("Mettre en pause");
    desk.see("en pause");
    desk.click("Reprendre facturation");
    desk.see("« facturation » a repris");
    desk.click("Supprimer facturation");
    desk.click("Supprimer");
    desk.see("Aucun consommateur");
}

#[test]
fn a_key_keeps_its_history() {
    let (runtime, bench, mut desk) = ready();
    desk.go(TabKind::Buckets, &bench.id, "");
    desk.click("Nouveau bucket");
    desk.fill("Nom", "stocks");
    desk.fill("Versions gardées par clé", "5");
    desk.click("Créer");
    desk.see("Aucune clé");
    desk.click("Nouvelle clé");
    desk.fill("Clé", "nord..");
    desk.see("Une clé ne commence ni ne finit par un point.");
    desk.fill("Clé", "nord");
    desk.fill("Valeur", "12");
    desk.click("Enregistrer");
    desk.see("Clé « nord » enregistrée");
    desk.click("Modifier la valeur");
    desk.fill("Valeur", "15");
    desk.click("Enregistrer");
    desk.see("n° 2");
    let entry = runtime.block_on(bench.ok("GET ~/kv/stocks/key/nord", Value::Null));
    assert_eq!(entry["history"].as_array().unwrap().len(), 2);
    assert_eq!(entry["payload"], "MTU=");

    desk.click("Supprimer la clé");
    desk.click("Supprimer");
    desk.see("Aucune clé");
    desk.click("Clés supprimées");
    desk.see("supprimée");
    desk.click("Nettoyer les clés supprimées");
    desk.click("Nettoyer");
    desk.see("nettoyées");
    desk.no_longer_see("Ouvrir nord");
}

#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|error| error.to_string())
    }
}

#[test]
fn a_dropped_file_joins_the_store() {
    let (runtime, bench, mut desk) = ready();
    runtime.block_on(bench.ok("POST ~/obj", json!({ "bucket": "documents", "storage": "memory" })));
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("plan.txt");
    std::fs::write(&file, "x".repeat(300_000)).unwrap();

    desk.go(TabKind::Store, &bench.id, "documents");
    desk.see("Aucun fichier");
    desk.screen.input_mut().dropped_files.push(Arc::new(Dropped(file.clone())));
    desk.see("Fichier « plan.txt » envoyé");
    desk.see("293 Kio");

    // un second dépôt du même nom demande confirmation
    std::fs::write(&file, "y").unwrap();
    desk.screen.input_mut().dropped_files.push(Arc::new(Dropped(file)));
    desk.see("Remplacer « plan.txt » ?");
    desk.click("Remplacer");
    desk.see("1 o");

    desk.click("Ouvrir plan.txt");
    desk.click("Modifier la fiche");
    desk.fill("Nom", "plan-2026.txt");
    desk.fill("Métadonnées", "auteur: Léa");
    desk.click("Enregistrer");
    desk.see("Fiche de « plan.txt » modifiée");
    desk.see("auteur: Léa");
    let object = runtime.block_on(bench.ok("GET ~/obj/documents/object/plan-2026.txt", Value::Null));
    assert_eq!(object["metadata"]["auteur"], "Léa");
}

#[test]
fn tabs_and_choices_survive_a_restart() {
    let runtime = runtime();
    let bench = runtime.block_on(Bench::new());
    runtime.block_on(bench.ok("POST ~/stream", stream("S", "s")));
    let folder = tempfile::tempdir().unwrap();
    let storage = Storage::File(folder.path().join("interface.json"));

    let mut desk = Desk::open(&runtime, &bench.app, storage.clone());
    desk.see("test");
    desk.go(TabKind::Streams, &bench.id, "");
    desk.go(TabKind::Stream, &bench.id, "S");
    desk.go(TabKind::Settings, "", "");
    desk.click("Partager vers la droite");
    desk.see("Fermer Réglages");
    desk.screen.state().as_ref().unwrap().services().save_now();
    drop(desk);

    let mut desk = Desk::open(&runtime, &bench.app, storage);
    desk.see("Fermer Réglages");
    desk.see("Fermer S");
    // une connexion supprimée emporte ses onglets
    desk.go(TabKind::Home, "", "");
    desk.click("Supprimer test");
    desk.click("Supprimer");
    desk.see("Bienvenue dans BanaNats");
    desk.no_longer_see("Fermer S");
    desk.see("Fermer Réglages");
}

#[test]
fn schemas_help_to_read_binary_messages() {
    let (runtime, bench, mut desk) = ready();
    // {"id": 7} en CBOR
    let payload = "oWJpZAc=";
    runtime.block_on(async {
        bench.ok("POST ~/stream", stream("S", "s")).await;
        bench.ok("POST ~/messages/publish", json!({ "subject": "s", "payload": payload })).await;
    });
    desk.go(TabKind::Stream, &bench.id, "S");
    desk.click("Ouvrir 1");
    desk.see("Message n° 1");
    desk.go(TabKind::Settings, "", "");
    desk.see("Protobuf");
}
