//! Une connexion : ses réglages, l'état du serveur et ses clients.

use eframe::egui::{self, Align, Label, Layout, RichText, ScrollArea, Ui, vec2};
use serde_json::Value;

use super::{View, connections};
use crate::{
    backend::{Reply, Request, Task},
    format,
    live::Status,
    model::{Auth, AuthMode, Connection, number, text},
    services::{Act, Cx, Tab, TabKind, path},
    theme::{Palette, strong_font},
    widgets::{
        self, Look, button_if,
        dialog::{self, Pending},
        icon, icon_button, input,
        table::{self, Column, SortKey, Table, TableState},
    },
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Settings,
    Server,
    Clients,
}

pub struct ConnectionView {
    id: String,
    page: Page,
    form: Option<ConnectionForm>,
    saving: Option<Task<Reply<Connection>>>,
    removing: Option<Pending<Connection>>,
    clients: TableState<u64>,
    search: String,
}

impl ConnectionView {
    pub fn new(id: String) -> Self {
        Self {
            id,
            page: Page::default(),
            form: None,
            saving: None,
            removing: None,
            clients: TableState::default(),
            search: String::new(),
        }
    }
}

impl View for ConnectionView {
    fn ui(&mut self, ui: &mut Ui, cx: &Cx) {
        let connections = cx.cache.get::<Vec<Connection>>("/api/connection");
        let found = connections.data.as_deref().and_then(|all| all.iter().find(|one| one.id == self.id));
        let Some(connection) = found else { return widgets::loading(ui) };
        widgets::page(ui, |ui| {
            let status = cx.live.status(&self.id);
            widgets::header(
                ui,
                |ui| {
                    widgets::title(ui, &connection.name);
                    let palette = Palette::of(ui);
                    match &status {
                        Status::Connected => widgets::badge(ui, "connecté", palette.success),
                        Status::Connecting => widgets::badge(ui, "connexion en cours", palette.warning),
                        Status::Disconnected(_) => widgets::badge(ui, "déconnecté", palette.danger),
                    };
                },
                |ui| {
                    if icon_button(ui, icon::TRASH, "Supprimer la connexion").clicked() {
                        self.removing = Some(connections::confirm_removal(connection));
                    }
                },
            );
            if let Status::Disconnected(error) = &status
                && !error.is_empty()
            {
                widgets::notice(ui, Palette::of(ui).danger, icon::PLUGS, error);
            }
            let pages =
                [(Page::Settings, "Paramètres"), (Page::Server, "Serveur"), (Page::Clients, "Clients")];
            widgets::tabs(ui, &mut self.page, &pages);
            match self.page {
                Page::Settings => self.settings(ui, cx, connection),
                Page::Server => with_report(ui, cx, connection, server),
                Page::Clients => {
                    let (clients, search) = (&mut self.clients, &mut self.search);
                    with_report(ui, cx, connection, |ui, report| {
                        client_list(ui, cx, clients, search, report)
                    });
                }
            }
        });
        if let Some(connection) = dialog::ask(ui.ctx(), &mut self.removing) {
            connections::remove_request(cx, &connection);
            cx.close(Tab::new(TabKind::Connection, &self.id, ""));
        }
    }
}

impl ConnectionView {
    fn settings(&mut self, ui: &mut Ui, cx: &Cx, connection: &Connection) {
        let form = self.form.get_or_insert_with(|| ConnectionForm::new(connection.clone()));
        if let Some(reply) = self.saving.as_ref().and_then(Task::take) {
            self.saving = None;
            if let Ok(saved) = reply {
                *form = ConnectionForm::new(saved);
                cx.live.reset(&self.id);
            }
        }
        if self.saving.is_none() && form.original != *connection && !form.is_dirty() {
            *form = ConnectionForm::new(connection.clone());
        }
        if form.ui(ui, "Enregistrer", self.saving.is_some()) {
            let body = form.result();
            let act = Act {
                connection: body.name.clone(),
                done: "Connexion enregistrée".into(),
                failed: "Enregistrement impossible".into(),
                refresh: vec!["/api/connection".into()],
            };
            self.saving = Some(cx.request(act, Request::post(path(&self.id, &[]), &body)));
        }
    }
}

/// La saisie des réglages d'une connexion.
pub struct ConnectionForm {
    pub original: Connection,
    draft: Connection,
    hosts: String,
    mode: AuthMode,
    metrics: MetricsSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MetricsSource {
    None,
    Http,
    Nats,
}

fn split_hosts(text: &str) -> Vec<String> {
    let hosts = text.split(|c: char| c.is_whitespace() || c == ',' || c == ';');
    hosts.filter(|host| !host.is_empty()).map(str::to_owned).collect()
}

impl ConnectionForm {
    pub fn new(connection: Connection) -> Self {
        let active = connection.auth.iter().find(|auth| auth.active);
        Self {
            hosts: connection.hosts.join("\n"),
            mode: active.map_or(AuthMode::None, |auth| auth.mode),
            metrics: match &connection.metrics {
                metrics if metrics.http_source.active => MetricsSource::Http,
                metrics if metrics.nats_source.active => MetricsSource::Nats,
                _ => MetricsSource::None,
            },
            draft: connection.clone(),
            original: connection,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.result() != Self::new(self.original.clone()).result()
    }

    pub fn result(&self) -> Connection {
        let mut connection = self.draft.clone();
        connection.name = connection.name.trim().to_owned();
        connection.hosts = split_hosts(&self.hosts);
        // les identifiants des autres méthodes sont gardés, au cas où l'on y reviendrait
        for auth in &mut connection.auth {
            auth.active = auth.mode == self.mode;
        }
        if !connection.auth.iter().any(|auth| auth.active) {
            connection.auth.push(Auth { active: true, mode: self.mode, ..Auth::default() });
        }
        connection.metrics.http_source.active = self.metrics == MetricsSource::Http;
        connection.metrics.nats_source.active = self.metrics == MetricsSource::Nats;
        connection
    }

    fn auth(auths: &mut Vec<Auth>, mode: AuthMode) -> &mut Auth {
        let index = auths.iter().position(|auth| auth.mode == mode).unwrap_or_else(|| {
            auths.push(Auth { mode, ..Auth::default() });
            auths.len() - 1
        });
        &mut auths[index]
    }

    /// Vrai quand on demande l'enregistrement.
    pub fn ui(&mut self, ui: &mut Ui, action: &str, busy: bool) -> bool {
        let room = (ui.available_height() - 46.0).max(80.0);
        ScrollArea::vertical().id_salt("réglages").auto_shrink(false).max_height(room).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(620.0));
            self.fields(ui);
        });
        ui.separator();
        let missing = if self.draft.name.trim().is_empty() {
            "Donnez un nom à la connexion"
        } else if split_hosts(&self.hosts).is_empty() {
            "Indiquez au moins un serveur"
        } else if busy {
            "Enregistrement en cours"
        } else if !self.original.id.is_empty() && !self.is_dirty() {
            "Rien n'a changé"
        } else {
            ""
        };
        button_if(ui, missing.is_empty(), Look::Primary, icon::CHECK, action)
            .on_disabled_hover_text(missing)
            .clicked()
    }

    fn fields(&mut self, ui: &mut Ui) {
        let draft = &mut self.draft;
        input::field(ui, "Nom", "", |ui| {
            input::add(ui, input::text(&mut draft.name, "Verger de production"))
        });
        input::field(
            ui,
            "Serveurs",
            "Un par ligne. Le port 4222 est utilisé si aucun n'est indiqué.",
            |ui| input::add(ui, input::mono(input::area(&mut self.hosts, "nats://localhost:4222", 2))),
        );
        input::field(ui, "Authentification", "", |ui| {
            input::select(ui, "Authentification", &mut self.mode, &AuthMode::ALL, f32::INFINITY)
        });
        if self.mode != AuthMode::None {
            auth_fields(ui, Self::auth(&mut draft.auth, self.mode));
        }
        ui.separator();
        input::switch(ui, &mut draft.tls_auth.enabled, "Chiffrer avec TLS");
        ui.add_space(6.0);
        if draft.tls_auth.enabled {
            let tls = &mut draft.tls_auth;
            let help = "Laissez vide pour utiliser les autorités reconnues par le système.";
            file_field(ui, "Autorité de certification", help, &mut tls.ca_path);
            file_field(ui, "Certificat client", "", &mut tls.cert_path);
            file_field(ui, "Clé du certificat client", "", &mut tls.key_path);
            input::switch(ui, &mut tls.handshake_first, "Négocier TLS dès l'ouverture");
            widgets::small(ui, "À activer si le serveur est réglé avec « handshake_first ».");
            ui.add_space(6.0);
        }
        ui.separator();
        let help = "Alimente les onglets Serveur et Clients.";
        let sources = [
            (MetricsSource::None, "Aucune"),
            (MetricsSource::Http, "Supervision HTTP du serveur"),
            (MetricsSource::Nats, "Compte système NATS"),
        ];
        input::field(ui, "Source des statistiques", help, |ui| {
            input::select(ui, "Source des statistiques", &mut self.metrics, &sources, f32::INFINITY)
        });
        match self.metrics {
            MetricsSource::None => {}
            MetricsSource::Http => {
                input::field(ui, "Adresse de supervision", "", |ui| {
                    input::add(ui, input::text(&mut draft.metrics.http_source.url, "http://localhost:8222"))
                });
            }
            MetricsSource::Nats => {
                let auth = &mut draft.metrics.nats_source.auth;
                let help = "Un utilisateur du compte système, seul autorisé à lire les statistiques.";
                input::field(ui, "Identification sur le compte système", help, |ui| {
                    input::select(ui, "Compte système", &mut auth.mode, &AuthMode::ALL, f32::INFINITY)
                });
                ui.push_id("compte système", |ui| auth_fields(ui, auth));
            }
        }
        ui.separator();
        let help = "À renseigner seulement si vos droits l'exigent. Par défaut _INBOX.";
        input::field(ui, "Préfixe des réponses", help, |ui| {
            input::add(ui, input::text(&mut draft.inbox_prefix, "_INBOX"))
        });
    }
}

fn file_field(ui: &mut Ui, name: &str, help: &str, value: &mut String) {
    input::field(ui, name, help, |ui| input::add(ui, input::text(value, "/chemin/vers/le/fichier.pem")));
}

fn auth_fields(ui: &mut Ui, auth: &mut Auth) {
    match auth.mode {
        AuthMode::None => {}
        AuthMode::UserPassword => {
            input::field(ui, "Utilisateur", "", |ui| input::add(ui, input::text(&mut auth.username, "")));
            input::field(ui, "Mot de passe", "", |ui| input::secret(ui, &mut auth.password, ""));
        }
        AuthMode::Token => {
            input::field(ui, "Jeton", "", |ui| input::secret(ui, &mut auth.token, ""));
        }
        AuthMode::NKey => {
            input::field(ui, "Graine NKey", "", |ui| input::secret(ui, &mut auth.n_key_seed, "SU…"));
        }
        AuthMode::Jwt | AuthMode::JwtBearer => {
            input::field(ui, "JWT", "", |ui| input::secret(ui, &mut auth.jwt, "eyJ…"));
            if auth.mode == AuthMode::Jwt {
                input::field(ui, "Graine NKey", "", |ui| input::secret(ui, &mut auth.n_key_seed, "SU…"));
            }
        }
        AuthMode::CredsFile => {
            input::field(ui, "Fichier .creds", "Relu à chaque connexion.", |ui| {
                input::add(ui, input::text(&mut auth.creds, "/chemin/vers/utilisateur.creds"))
            });
        }
    }
}

/// Montre les statistiques, ou explique pourquoi il n'y en a pas.
fn with_report(ui: &mut Ui, cx: &Cx, connection: &Connection, show: impl FnOnce(&mut Ui, &Value)) {
    let metrics = &connection.metrics;
    if !metrics.http_source.active && !metrics.nats_source.active {
        let hint = "Choisissez une source de statistiques dans les paramètres de la connexion.";
        return widgets::empty(ui, icon::PULSE, "Pas de statistiques", hint);
    }
    let live = cx.live.metrics(&connection.id);
    if !live.error.is_empty() {
        widgets::notice(ui, Palette::of(ui).danger, icon::WARNING_CIRCLE, &live.error);
    }
    match &live.report {
        Some(report) => show(ui, report),
        None if live.error.is_empty() => widgets::loading(ui),
        None => {}
    }
}

const TILE: f32 = 178.0;

/// Des chiffres en cartes, sur autant de colonnes que la largeur le permet.
fn tiles(ui: &mut Ui, tiles: &[(&str, String, String)]) {
    const GAP: f32 = 10.0;
    let columns = (((ui.available_width() + GAP) / (TILE + GAP)) as usize).clamp(1, tiles.len());
    let width = ((ui.available_width() + GAP) / columns as f32 - GAP).min(1.5 * TILE);
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    for row in tiles.chunks(columns) {
        ui.horizontal_top(|ui| {
            for (name, value, detail) in row {
                let layout = Layout::top_down(Align::Min);
                ui.allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| tile(ui, name, value, detail));
            }
        });
    }
}

fn tile(ui: &mut Ui, name: &str, value: &str, detail: &str) {
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            widgets::small(ui, name);
            ui.add(Label::new(RichText::new(value).font(strong_font(18.0))).truncate());
            widgets::small(ui, detail);
        });
    });
}

fn server(ui: &mut Ui, report: &Value) {
    let varz = &report["varz"];
    let rate = |key: &str| varz[key].as_f64();
    let flow = |key: &str, unit: fn(f64) -> String| {
        rate(key).map_or_else(|| "—".into(), |rate| format!("{}/s", unit(rate)))
    };
    let size = |rate: f64| format::bytes(rate.max(0.0) as u64);
    ScrollArea::vertical().id_salt("serveur").auto_shrink(false).show(ui, |ui| {
        ui.add_space(4.0);
        widgets::fact(ui, "Serveur", text(varz, "server_name"));
        widgets::fact(ui, "Version", text(varz, "version"));
        widgets::fact(ui, "En marche depuis", text(varz, "uptime"));
        if let Some(cluster) = varz["cluster"]["name"].as_str().filter(|name| !name.is_empty()) {
            widgets::fact(ui, "Cluster", cluster);
        }
        ui.add_space(10.0);
        let messages = |key: &str| format!("{} au total", format::integer(number(varz, key)));
        let bytes = |key: &str| format!("{} au total", format::bytes(number(varz, key)));
        let cpu = format!("{:.1} %", varz["cpu"].as_f64().unwrap_or_default()).replace('.', ",");
        let count = |key: &str| format::integer(number(varz, key));
        let general = [
            ("Messages reçus", flow("rate_in_msgs_sec", format::rate), messages("in_msgs")),
            ("Messages envoyés", flow("rate_out_msgs_sec", format::rate), messages("out_msgs")),
            ("Données reçues", flow("rate_in_bytes_sec", size), bytes("in_bytes")),
            ("Données envoyées", flow("rate_out_bytes_sec", size), bytes("out_bytes")),
            ("Processeur", cpu, cores(varz)),
            ("Mémoire", format::bytes(number(varz, "mem")), "utilisée par le serveur".into()),
            ("Clients", count("connections"), format!("{} depuis le démarrage", count("total_connections"))),
            (
                "Abonnements",
                count("subscriptions"),
                format::count(number(varz, "slow_consumers"), "client trop lent", "clients trop lents"),
            ),
        ];
        tiles(ui, &general);
        let jetstream = &varz["jetstream"];
        let stats = &jetstream["stats"];
        if !stats.is_object() {
            return;
        }
        ui.add_space(14.0);
        widgets::subtitle(ui, "JetStream");
        let limit = |key: &str| match jetstream["config"][key].as_i64() {
            Some(limit) if limit > 0 => format!("sur {}", format::bytes(limit as u64)),
            _ => "sans limite".into(),
        };
        let api = |key: &str| format::integer(number(&stats["api"], key));
        let storage = [
            ("Sur disque", format::bytes(number(stats, "storage")), limit("max_storage")),
            ("En mémoire", format::bytes(number(stats, "memory")), limit("max_memory")),
            (
                "Appels à l'API",
                api("total"),
                format::count(number(&stats["api"], "errors"), "erreur", "erreurs"),
            ),
        ];
        tiles(ui, &storage);
    });
}

fn cores(varz: &Value) -> String {
    format::count(number(varz, "cores"), "cœur", "cœurs")
}

const CLIENTS: [Column; 6] = [
    Column::flex("name", "Nom", 120.0, 2.0),
    Column::flex("address", "Adresse", 130.0, 1.0).drop(2),
    Column::flex("client", "Client", 100.0, 1.0).drop(4),
    Column::fixed("subs", "Abonnements", 100.0).right().drop(3),
    Column::fixed("messages", "Reçus / envoyés", 160.0).right().drop(1),
    Column::fixed("idle", "Inactif depuis", 110.0).right().drop(5),
];

fn client_list(ui: &mut Ui, cx: &Cx, state: &mut TableState<u64>, search: &mut String, report: &Value) {
    let none = Vec::new();
    let clients = report["connz"]["connections"].as_array().unwrap_or(&none);
    let name = |client: &Value| match text(client, "name") {
        "" => format!("client {}", number(client, "cid")),
        name => name.to_owned(),
    };
    let address = |client: &Value| format!("{}:{}", text(client, "ip"), number(client, "port"));
    let library = |client: &Value| format!("{} {}", text(client, "lang"), text(client, "version"));
    ui.horizontal(|ui| {
        input::search(ui, search, "Rechercher un client", 240.0);
        let total = report["connz"]["total"].as_u64().unwrap_or(clients.len() as u64);
        widgets::muted(ui, format::count(total, "client", "clients"));
    });
    let search = search.trim();
    let table = Table {
        name: "clients",
        columns: &CLIENTS,
        len: clients.len(),
        key: &|row| number(&clients[row], "cid"),
        sort_key: Some(&|row, column| {
            let client = &clients[row];
            match column {
                "name" => SortKey::text(&name(client)),
                "address" => SortKey::text(&address(client)),
                "client" => SortKey::text(&library(client)),
                "subs" => SortKey::count(number(client, "subscriptions")),
                "messages" => SortKey::count(number(client, "in_msgs") + number(client, "out_msgs")),
                // la plus ancienne activité est la plus longue inactivité
                _ => SortKey::text(text(client, "last_activity")),
            }
        }),
        filter: Some(&|row| {
            let client = &clients[row];
            search.is_empty()
                || format::matches(
                    search,
                    &format!("{} {} {}", name(client), address(client), library(client)),
                )
        }),
        // les compteurs changent à chaque relevé
        stamp: (egui::util::hash(text(&report["varz"], "now")), search.to_owned()),
        checkable: false,
    };
    table.show(ui, cx, state, |ui, row, column| {
        let client = &clients[row];
        match column {
            "name" => table::text(ui, name(client)),
            "address" => table::faded(ui, address(client)),
            "client" => table::faded(ui, library(client)),
            "subs" => table::text(ui, format::integer(number(client, "subscriptions"))),
            "messages" => {
                let (sent, received) = (number(client, "out_msgs"), number(client, "in_msgs"));
                table::text(ui, format!("{} / {}", format::integer(received), format::integer(sent)));
            }
            _ => table::faded(ui, text(client, "idle")),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_credentials_are_kept_when_the_method_changes() {
        let token = Auth { active: true, mode: AuthMode::Token, token: "t".into(), ..Auth::default() };
        let mut form =
            ConnectionForm::new(Connection { name: "a".into(), auth: vec![token], ..Connection::default() });
        assert!(!form.is_dirty());
        form.mode = AuthMode::UserPassword;
        assert!(form.is_dirty());
        let saved = form.result();
        assert_eq!(saved.auth.iter().filter(|auth| auth.active).count(), 1);
        assert_eq!(saved.auth[0].token, "t");
        assert_eq!(saved.auth[1].mode, AuthMode::UserPassword);
    }

    #[test]
    fn hosts_are_split_whatever_the_separator() {
        assert_eq!(split_hosts(" a:1\nb , c;; d "), ["a:1", "b", "c", "d"]);
    }
}
