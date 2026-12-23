//! Les messages d'un stream : lecture au fil de l'eau, détail, comparaison et envoi.

use std::sync::Arc;

use chrono::Local;
use eframe::egui::{Color32, Label, RichText, ScrollArea, Ui};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
use serde_json::{Value, json};
use similar::{ChangeTag, TextDiff};

use super::publish::{self, MessageForm};
use crate::{
    backend::{self, Backend, Failure, Reply, Request, Task},
    config::{DATE_FORMAT, read_date},
    format,
    model::{Headers, Message, list},
    payload::{Format, PayloadView, encode_base64, render},
    prefs::Start,
    services::{Act, Cx, Services, path},
    theme::Palette,
    widgets::{
        self, Look, button, button_if,
        dialog::{self, Confirm, Pending},
        icon, icon_button, input,
        split::split,
        table::{self, Column, Table, TableState, faded},
    },
};

const LIVE_SECONDS: f64 = 1.0;
/// Une rafale plus longue que cela est rechargée plutôt que rattrapée.
const LIVE_BURST: usize = 500;
const MAX_ROWS: usize = 2000;
const RETRY_SECONDS: f64 = 4.0;
/// Nombre de suppressions par demande.
const BATCH: usize = 1000;
const FILTER_DELAY: f64 = 0.4;

const COLUMNS: [Column; 6] = [
    Column::fixed("seq", "N°", 84.0),
    Column::flex("subject", "Sujet", 130.0, 1.2),
    Column::flex("preview", "Contenu", 140.0, 2.4).drop(1),
    Column::fixed("size", "Taille", 78.0).right().drop(3),
    Column::fixed("time", "Date", 168.0).right().drop(2),
    Column::fixed("actions", "", 40.0).right(),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StartKind {
    Latest,
    Sequence,
    Date,
}

enum Side {
    Message(Arc<Message>),
    Compare(Arc<Message>, Arc<Message>),
    Compose(Box<MessageForm>),
}

pub struct Messages {
    connection: String,
    stream: String,
    start: Option<Start>,
    /// Ce qui est écrit dans le champ de départ, pas forcément complet.
    start_kind: StartKind,
    start_text: String,
    filter: String,
    filter_applied: String,
    filter_changed: Option<f64>,
    rows: Vec<Arc<Message>>,
    stamp: u64,
    page: Option<Task<Reply<Vec<Message>>>>,
    live: Option<Task<Reply<Vec<Message>>>>,
    live_after: f64,
    /// Il n'y a plus rien à lire dans le sens du défilement.
    complete: bool,
    error: Option<Failure>,
    retry_after: f64,
    table: TableState<u64>,
    side: Option<Side>,
    view: PayloadView,
    removing: Option<Pending<Vec<u64>>>,
    deleting: Option<Task<Reply<()>>>,
    resending: Option<Pending<Arc<Message>>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Deletions {
    deleted: Vec<u64>,
    failed: Vec<DeletionFailure>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct DeletionFailure {
    seq: u64,
    error: String,
}

/// En-têtes que JetStream ajoute à la lecture : ils ne font pas partie du message.
const ADDED: [&str; 4] = ["Nats-Stream", "Nats-Subject", "Nats-Sequence", "Nats-Time-Stamp"];

fn own_headers(headers: &Headers) -> Headers {
    let added = |name: &str| ADDED.iter().any(|known| known.eq_ignore_ascii_case(name));
    headers
        .iter()
        .filter(|(name, _)| !added(name))
        .map(|(name, values)| (name.clone(), values.clone()))
        .collect()
}

/// Les en-têtes d'un message renvoyé tel quel, sans ceux qui le feraient refuser.
fn resent_headers(headers: &Headers) -> Headers {
    let mut headers = own_headers(headers);
    headers.retain(|name, _| {
        let name = name.to_ascii_lowercase();
        name != "nats-msg-id" && name != "nats-rollup" && !name.starts_with("nats-expected-")
    });
    headers
}

/// Le sujet proposé pour un envoi : celui du stream jusqu'à son premier joker.
fn suggested_subject(info: &Value) -> String {
    let subjects = list(&info["config"]["subjects"]);
    let first = subjects.first().copied().unwrap_or_default();
    first.find(['*', '>']).map_or(first, |end| &first[..end]).to_owned()
}

impl Messages {
    pub fn new(connection: &str, stream: &str) -> Self {
        Self {
            connection: connection.to_owned(),
            stream: stream.to_owned(),
            start: None,
            start_kind: StartKind::Latest,
            start_text: String::new(),
            filter: String::new(),
            filter_applied: String::new(),
            filter_changed: None,
            rows: Vec::new(),
            stamp: 0,
            page: None,
            live: None,
            live_after: 0.0,
            complete: false,
            error: None,
            retry_after: 0.0,
            table: TableState::default(),
            side: None,
            view: PayloadView::default(),
            removing: None,
            deleting: None,
            resending: None,
        }
    }

    /// Relit depuis le point de départ.
    pub fn reload(&mut self) {
        self.rows.clear();
        self.stamp += 1;
        self.page = None;
        self.live = None;
        self.complete = false;
        self.error = None;
        self.retry_after = 0.0;
        self.table.scroll_to_top();
    }

    fn newest_first(&self) -> bool {
        self.start == Some(Start::Latest)
    }

    fn fetch(&self, cx: &Services, query: String) -> Task<Reply<Vec<Message>>> {
        let subjects: Vec<&str> = self
            .filter_applied
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|subject| !subject.is_empty())
            .collect();
        let subjects = subjects.join(",");
        let filter = utf8_percent_encode(&subjects, NON_ALPHANUMERIC);
        let place = path(&self.connection, &["stream", &self.stream, "messages"]);
        let request = Request::get(format!("{place}?{query}&subjects={filter}"));
        let backend = cx.backend.clone();
        cx.quietly(async move { backend::read(&backend.send(request).await?) })
    }

    /// Demande la suite dans le sens du défilement.
    fn next_page(&self, cx: &Services) -> Task<Reply<Vec<Message>>> {
        let size = cx.prefs.borrow().page_size;
        let last = self.rows.last().map(|message| message.seq);
        let query = match (self.start.as_ref().unwrap_or(&Start::Latest), last) {
            (Start::Latest, None) => format!("interval=-{size}"),
            (Start::Latest, Some(last)) => {
                format!("interval=-{size}&seq_start={}", last.saturating_sub(1).max(1))
            }
            (_, Some(last)) => format!("interval={size}&seq_start={}", last + 1),
            (Start::Sequence(seq), None) => format!("interval={size}&seq_start={seq}"),
            (Start::Date(date), None) => {
                format!("interval={size}&start_time={}", utf8_percent_encode(date, NON_ALPHANUMERIC))
            }
        };
        self.fetch(cx, query)
    }

    fn collect(&mut self, cx: &Services) {
        let now = cx.now();
        if let Some(reply) = self.page.as_ref().and_then(Task::take) {
            self.page = None;
            match reply {
                Ok(found) => {
                    self.error = None;
                    self.live_after = now + LIVE_SECONDS;
                    self.append(found);
                }
                Err(error) => {
                    self.error = Some(error);
                    self.retry_after = now + RETRY_SECONDS;
                }
            }
        }
        if let Some(reply) = self.live.as_ref().and_then(Task::take) {
            self.live = None;
            self.live_after = now + if reply.is_ok() { LIVE_SECONDS } else { RETRY_SECONDS };
            if let Ok(found) = reply {
                self.arrivals(found);
            }
        }
    }

    /// Ajoute une page à la suite de ce qui est déjà lu. Le moteur rend toujours les
    /// messages dans l'ordre du stream.
    fn append(&mut self, mut found: Vec<Message>) {
        let newest_first = self.newest_first();
        if newest_first {
            found.reverse();
        }
        let last = self.rows.last().map(|message| message.seq);
        let ahead = |message: &Message| match last {
            Some(last) if newest_first => message.seq < last,
            Some(last) => message.seq > last,
            None => true,
        };
        let before = self.rows.len();
        self.rows.extend(found.into_iter().filter(ahead).map(Arc::new));
        let reached_first = newest_first && self.rows.last().is_some_and(|message| message.seq <= 1);
        self.complete = self.rows.len() == before || reached_first;
        self.stamp += 1;
    }

    /// Ajoute en haut les messages qui viennent d'arriver.
    fn arrivals(&mut self, found: Vec<Message>) {
        let newest = self.rows.first().map_or(0, |message| message.seq);
        if found.is_empty() {
            return;
        }
        if self.rows.is_empty() {
            return self.append(found);
        }
        if found.len() >= LIVE_BURST {
            return self.reload();
        }
        let mut fresh: Vec<_> =
            found.into_iter().filter(|message| message.seq > newest).map(Arc::new).collect();
        if fresh.is_empty() {
            return;
        }
        // ce que l'on est en train de lire ne doit pas bouger
        self.table.shift(fresh.len() as isize);
        fresh.reverse();
        self.rows.splice(0..0, fresh);
        if self.rows.len() > MAX_ROWS && self.table.at_top() {
            self.rows.truncate(MAX_ROWS);
            self.complete = false;
        }
        self.stamp += 1;
    }

    /// Va chercher les messages qui viennent d'arriver.
    fn follow(&mut self, cx: &Services) {
        let now = cx.now();
        cx.ctx.request_repaint_after(std::time::Duration::from_secs_f64(LIVE_SECONDS));
        if self.live.is_some() || self.page.is_some() || now < self.live_after {
            return;
        }
        if self.newest_first() {
            let query = match self.rows.first() {
                Some(newest) => format!("interval={LIVE_BURST}&seq_start={}", newest.seq + 1),
                None => format!("interval=-{}", cx.prefs.borrow().page_size),
            };
            self.live = Some(self.fetch(cx, query));
        } else if self.complete {
            // les nouveaux messages sont simplement la suite de la lecture
            self.page = Some(self.next_page(cx));
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, cx: &Cx, info: &Value) {
        if self.start.is_none() {
            let saved = cx.prefs.borrow().starts.get(&self.start_key()).cloned().unwrap_or_default();
            self.show_start(&saved);
            self.start = Some(saved);
        }
        self.collect(cx);
        if let Some(reply) = self.deleting.as_ref().and_then(Task::take) {
            self.deleting = None;
            self.table.checked.clear();
            if reply.is_err() {
                self.reload();
            }
        }
        let now = cx.now();
        if self.rows.is_empty() && !self.complete && self.page.is_none() && now >= self.retry_after {
            self.page = Some(self.next_page(cx));
        }
        self.follow(cx);

        let mut side = self.side.take();
        let mut keep = true;
        let open = side.is_some();
        // la liste et le détail modifient tous deux l'état : le détail passe après
        let id = ui.scope_id();
        let this = std::cell::RefCell::new(&mut *self);
        let mut next: Option<Side> = None;
        split(
            ui,
            "détail du message",
            open,
            |ui| ui.push_id((id, "liste"), |ui| next = this.borrow_mut().list(ui, cx, info)).inner,
            |ui| {
                if let Some(side) = &mut side {
                    keep = this.borrow_mut().detail(ui, cx, side);
                }
            },
        );
        self.side = next.or(side.filter(|_| keep)).or(self.side.take());
        self.table.opened = match &self.side {
            Some(Side::Message(message)) => Some(message.seq),
            _ => None,
        };
        if let Some(seqs) = dialog::ask(ui.ctx(), &mut self.removing) {
            self.delete(cx, seqs);
        }
        if let Some(message) = dialog::ask(ui.ctx(), &mut self.resending) {
            let body = json!({
                "subject": message.subject,
                "payload": encode_base64(&message.bytes),
                "headers": resent_headers(&message.headers),
            });
            publish::publish(cx, &self.connection, &message.subject, &body);
        }
    }

    fn start_key(&self) -> String {
        format!("{}/{}", self.connection, self.stream)
    }

    fn show_start(&mut self, start: &Start) {
        (self.start_kind, self.start_text) = match start {
            Start::Latest => (StartKind::Latest, String::new()),
            Start::Sequence(seq) => (StartKind::Sequence, seq.to_string()),
            Start::Date(date) => {
                let date = chrono::DateTime::parse_from_rfc3339(date).ok();
                let shown = date.map(|date| date.with_timezone(&Local).format(DATE_FORMAT).to_string());
                (StartKind::Date, shown.unwrap_or_default())
            }
        };
    }

    /// Le point de départ saisi, s'il est complet.
    fn typed_start(&self) -> Option<Start> {
        match self.start_kind {
            StartKind::Latest => Some(Start::Latest),
            StartKind::Sequence => {
                self.start_text.trim().parse().ok().filter(|seq| *seq > 0).map(Start::Sequence)
            }
            StartKind::Date => read_date(&self.start_text).map(|date| Start::Date(date.to_rfc3339())),
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, cx: &Cx, info: &Value) -> Option<Side> {
        let mut next = None;
        ui.horizontal_wrapped(|ui| {
            let filter = input::search(ui, &mut self.filter, "Filtrer par sujet", 220.0);
            if filter.changed() || self.filter != self.filter_applied {
                let since = *self.filter_changed.get_or_insert_with(|| cx.now());
                let since = if filter.changed() { cx.now() } else { since };
                self.filter_changed = Some(since);
                if cx.now() - since >= FILTER_DELAY || filter.lost_focus() {
                    self.filter_applied = self.filter.clone();
                    self.filter_changed = None;
                    self.reload();
                } else {
                    cx.ctx.request_repaint_after(std::time::Duration::from_secs_f64(FILTER_DELAY));
                }
            }
            let kinds = [
                (StartKind::Latest, "Les plus récents"),
                (StartKind::Sequence, "À partir du n°"),
                (StartKind::Date, "À partir du"),
            ];
            let mut changed = false;
            if input::select(ui, "Point de départ", &mut self.start_kind, &kinds, 134.0) {
                self.start_text = match self.start_kind {
                    StartKind::Latest => String::new(),
                    StartKind::Sequence => {
                        info["state"]["first_seq"].as_u64().unwrap_or(1).max(1).to_string()
                    }
                    StartKind::Date => {
                        (Local::now() - chrono::TimeDelta::hours(1)).format(DATE_FORMAT).to_string()
                    }
                };
                changed = true;
            }
            if self.start_kind != StartKind::Latest {
                let width = if self.start_kind == StartKind::Date { 140.0 } else { 90.0 };
                let typed = input::add(ui, input::text(&mut self.start_text, "").desired_width(width));
                changed |= typed.changed();
                if self.typed_start().is_none() {
                    let expected =
                        if self.start_kind == StartKind::Date { "31/01/2026 08:30" } else { "un nombre" };
                    ui.label(
                        RichText::new(format!("attendu : {expected}")).small().color(Palette::of(ui).danger),
                    );
                }
            }
            if let Some(start) =
                self.typed_start().filter(|start| changed && Some(start) != self.start.as_ref())
            {
                let mut prefs = cx.prefs.borrow_mut();
                match start {
                    Start::Latest => drop(prefs.starts.remove(&self.start_key())),
                    _ => drop(prefs.starts.insert(self.start_key(), start.clone())),
                }
                drop(prefs);
                self.start = Some(start);
                self.reload();
            }
            if icon_button(ui, icon::ARROW_CLOCKWISE, "Actualiser").clicked() {
                self.reload();
                cx.cache.refresh(&path(&self.connection, &["stream"]));
            }
            if button(ui, Look::Normal, icon::PAPER_PLANE_TILT, "Nouveau message").clicked() {
                let form = MessageForm::new(cx, &self.connection, suggested_subject(info));
                next = Some(Side::Compose(Box::new(form)));
            }
        });
        let checked = self.table.checked.len();
        if checked > 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label(format::count(checked as u64, "message sélectionné", "messages sélectionnés"));
                let busy = self.deleting.is_some();
                if button_if(ui, !busy, Look::Danger, icon::TRASH, "Supprimer").clicked() {
                    self.ask_removal(self.table.checked.iter().copied().collect());
                }
                if button_if(ui, checked == 2, Look::Normal, icon::GIT_DIFF, "Comparer")
                    .on_disabled_hover_text("Sélectionnez exactement deux messages")
                    .clicked()
                {
                    let mut pair: Vec<_> = self
                        .rows
                        .iter()
                        .filter(|message| self.table.checked.contains(&message.seq))
                        .cloned()
                        .collect();
                    pair.sort_by_key(|message| message.seq);
                    if let [older, newer] = pair.as_slice() {
                        next = Some(Side::Compare(older.clone(), newer.clone()));
                    }
                }
                if button(ui, Look::Quiet, "", "Tout désélectionner").clicked() {
                    self.table.checked.clear();
                }
                if busy {
                    ui.add(eframe::egui::Spinner::new().size(16.0));
                }
            });
        }
        next
    }

    fn list(&mut self, ui: &mut Ui, cx: &Cx, info: &Value) -> Option<Side> {
        let mut next = self.toolbar(ui, cx, info);
        if let Some(error) = &self.error {
            if self.rows.is_empty() {
                if widgets::failure(ui, "Messages illisibles", error) {
                    self.reload();
                }
                return next;
            }
            widgets::notice(ui, Palette::of(ui).danger, icon::WARNING_CIRCLE, &error.message);
        }
        if self.rows.is_empty() {
            if self.complete {
                let hint = match (self.filter_applied.is_empty(), self.newest_first()) {
                    (true, true) => "Les nouveaux messages s'afficheront ici dès leur arrivée.",
                    (true, false) => "Rien à partir de ce point de départ pour l'instant.",
                    (false, _) => "Aucun message ne correspond à ce filtre.",
                };
                widgets::empty(ui, icon::CHAT_CIRCLE_TEXT, "Aucun message", hint);
            } else {
                widgets::loading(ui);
            }
            return next;
        }
        let rows = &self.rows;
        let mut remove = None;
        let table = Table {
            name: "messages",
            columns: &COLUMNS,
            len: rows.len(),
            key: &|row| rows[row].seq,
            sort_key: None,
            filter: None,
            stamp: (self.stamp, String::new()),
            checkable: true,
        };
        let output = table.show(ui, cx, &mut self.table, |ui, row, column| {
            let message = &rows[row];
            match column {
                "seq" => faded(ui, message.seq.to_string()),
                "subject" => table::text(ui, &message.subject),
                "preview" => table::code(ui, &message.preview),
                "size" => faded(ui, format::bytes(message.bytes.len() as u64)),
                "time" => faded(ui, format::date(&message.time)),
                _ => {
                    if icon_button(ui, icon::TRASH, "Supprimer ce message").clicked() {
                        remove = Some(message.seq);
                    }
                }
            }
        });
        if let Some(row) = output.clicked {
            next = Some(Side::Message(rows[row].clone()));
        }
        if output.near_end && !self.complete && self.page.is_none() && cx.now() >= self.retry_after {
            self.page = Some(self.next_page(cx));
        }
        if let Some(seq) = remove {
            self.ask_removal(vec![seq]);
        } else if output.delete {
            let checked: Vec<u64> = self.table.checked.iter().copied().collect();
            let opened = self.table.opened.into_iter().collect();
            let seqs = if checked.is_empty() { opened } else { checked };
            if !seqs.is_empty() {
                self.ask_removal(seqs);
            }
        }
        next
    }

    fn ask_removal(&mut self, seqs: Vec<u64>) {
        let title = match seqs.as_slice() {
            [seq] => format!("Supprimer le message n° {seq} ?"),
            _ => format!("Supprimer {} ?", format::count(seqs.len() as u64, "message", "messages")),
        };
        let confirm = Confirm::new(title, "Cette suppression est définitive.", "Supprimer");
        self.removing = Some(Pending { target: seqs, confirm });
    }

    fn delete(&mut self, cx: &Cx, mut seqs: Vec<u64>) {
        seqs.sort_unstable();
        let total = seqs.len();
        self.rows.retain(|message| seqs.binary_search(&message.seq).is_err());
        self.stamp += 1;
        if let Some(Side::Message(message)) = &self.side
            && seqs.binary_search(&message.seq).is_ok()
        {
            self.side = None;
        }
        let act = Act {
            connection: self.connection.clone(),
            done: match seqs.as_slice() {
                [seq] => format!("Message n° {seq} supprimé de « {} »", self.stream),
                _ => format!(
                    "{} supprimés de « {} »",
                    format::count(total as u64, "message", "messages"),
                    self.stream
                ),
            },
            failed: format!("Suppression incomplète dans « {} »", self.stream),
            refresh: vec![path(&self.connection, &["stream"])],
        };
        let target = path(&self.connection, &["stream", &self.stream, "messages", "delete"]);
        self.deleting = Some(cx.act(act, delete_all(cx.backend.clone(), target, seqs)));
    }

    /// Faux quand le panneau doit se fermer.
    fn detail(&mut self, ui: &mut Ui, cx: &Cx, side: &mut Side) -> bool {
        let mut keep = true;
        match side {
            Side::Compose(form) => {
                widgets::header(
                    ui,
                    |ui| drop(widgets::title(ui, "Envoyer un message")),
                    |ui| keep = !icon_button(ui, icon::X, "Fermer").clicked(),
                );
                ScrollArea::vertical().id_salt("envoi").auto_shrink(false).show(ui, |ui| {
                    ui.add_space(2.0);
                    if form.ui(ui, cx, false) {
                        self.live_after = 0.0;
                    }
                });
            }
            Side::Compare(older, newer) => {
                widgets::header(
                    ui,
                    |ui| drop(widgets::title(ui, format!("N° {} comparé au n° {}", older.seq, newer.seq))),
                    |ui| keep = !icon_button(ui, icon::X, "Fermer").clicked(),
                );
                comparison(ui, cx, older, newer);
            }
            Side::Message(message) => {
                let message = message.clone();
                let mut edit = false;
                widgets::header(
                    ui,
                    |ui| drop(widgets::title(ui, format!("Message n° {}", message.seq))),
                    |ui| {
                        keep = !icon_button(ui, icon::X, "Fermer").clicked();
                        if icon_button(ui, icon::TRASH, "Supprimer ce message").clicked() {
                            self.ask_removal(vec![message.seq]);
                        }
                        if icon_button(ui, icon::ARROW_COUNTER_CLOCKWISE, "Renvoyer tel quel").clicked() {
                            let text =
                                format!("Une copie de ce message sera envoyée sur « {} ».", message.subject);
                            let confirm = Confirm::new("Renvoyer ce message ?", text, "Renvoyer").harmless();
                            self.resending = Some(Pending { target: message.clone(), confirm });
                        }
                        edit = icon_button(ui, icon::PENCIL_SIMPLE, "Modifier et renvoyer").clicked();
                    },
                );
                widgets::fact(ui, "Sujet", &message.subject);
                widgets::fact(ui, "Date", format::precise_date(&message.time));
                let headers = own_headers(&message.headers);
                for (name, values) in &headers {
                    widgets::fact(ui, name, values.join(", "));
                }
                ui.add_space(4.0);
                self.view.ui(ui, cx, &message.subject, &message.bytes);
                if edit {
                    let bytes = message.bytes.clone();
                    let form =
                        MessageForm::from(cx, &self.connection, message.subject.clone(), bytes, &headers);
                    *side = Side::Compose(Box::new(form));
                }
            }
        }
        keep
    }
}

/// Supprime par lots, et rend compte de tout ce qui n'a pas pu l'être.
async fn delete_all(backend: Backend, target: String, seqs: Vec<u64>) -> Reply<()> {
    let mut failed: Vec<DeletionFailure> = Vec::new();
    for batch in seqs.chunks(BATCH) {
        let reply = backend.send(Request::post(&target, &json!({ "seqs": batch }))).await?;
        let result: Deletions = backend::read(&reply)?;
        // un message déjà parti est bien ce que l'on voulait
        let real = |failure: &DeletionFailure| {
            !failure.error.contains("not found") && !failure.error.contains("no message")
        };
        failed.extend(result.failed.into_iter().filter(real));
    }
    let Some(first) = failed.first() else { return Ok(()) };
    let count = format::count(failed.len() as u64, "message", "messages");
    Err(Failure {
        status: 500,
        message: format!("{count} sur {} — n° {} : {}", seqs.len(), first.seq, first.error),
    })
}

fn comparison(ui: &mut Ui, cx: &Cx, older: &Message, newer: &Message) {
    let palette = Palette::of(ui);
    let text = |message: &Message| {
        let format = match cx.prefs.borrow().view_format {
            Format::Protobuf | Format::Cbor => {
                if std::str::from_utf8(&message.bytes).is_ok() {
                    Format::Json
                } else {
                    Format::Hex
                }
            }
            format => format,
        };
        render(&message.bytes, format).text
    };
    let id = ui.scope_id().with(("comparaison", older.seq, newer.seq, cx.prefs.borrow().view_format as u8));
    let known = ui.data(|data| data.get_temp::<Arc<Vec<(ChangeTag, String)>>>(id));
    let lines = known.unwrap_or_else(|| {
        let (before, after) = (text(older), text(newer));
        let diff =
            TextDiff::configure().timeout(std::time::Duration::from_secs(2)).diff_lines(&before, &after);
        let lines =
            diff.iter_all_changes().map(|change| (change.tag(), change.value().trim_end().to_owned()));
        let lines = Arc::new(lines.collect::<Vec<_>>());
        ui.data_mut(|data| data.insert_temp(id, lines.clone()));
        lines
    });
    if older.subject != newer.subject {
        widgets::fact(ui, "Sujets", format!("{} → {}", older.subject, newer.subject));
    }
    let differences = lines.iter().filter(|(tag, _)| *tag != ChangeTag::Equal).count();
    if differences == 0 {
        widgets::notice(ui, palette.success, icon::CHECK_CIRCLE, "Les deux contenus sont identiques.");
    }
    let height = 19.0;
    ui.spacing_mut().item_spacing.y = 0.0;
    ScrollArea::both().auto_shrink(false).show_rows(ui, height, lines.len(), |ui, visible| {
        for (tag, line) in &lines[visible] {
            let (sign, color) = match tag {
                ChangeTag::Equal => (" ", Color32::TRANSPARENT),
                ChangeTag::Delete => ("−", palette.danger),
                ChangeTag::Insert => ("+", palette.success),
            };
            let frame = eframe::egui::Frame::new().fill(color.gamma_multiply(0.16));
            frame.show(ui, |ui| {
                ui.set_height(height);
                ui.set_min_width(ui.available_width());
                let text = RichText::new(format!("{sign} {line}")).monospace();
                ui.add(Label::new(text).selectable(true).extend());
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(names: &[&str]) -> Headers {
        names.iter().map(|name| ((*name).to_owned(), vec!["x".to_owned()])).collect()
    }

    #[test]
    fn a_resent_message_is_a_new_message() {
        let all = headers(&["Nats-Msg-Id", "Nats-Rollup", "Nats-Expected-Stream", "Nats-Sequence", "Client"]);
        assert_eq!(resent_headers(&all).into_keys().collect::<Vec<_>>(), ["Client"]);
        assert_eq!(own_headers(&all).len(), 4);
    }

    #[test]
    fn the_suggested_subject_stops_at_the_first_wildcard() {
        let info = |subject: &str| json!({ "config": { "subjects": [subject] } });
        assert_eq!(suggested_subject(&info("recolte.*.lot")), "recolte.");
        assert_eq!(suggested_subject(&info("recolte.>")), "recolte.");
        assert_eq!(suggested_subject(&info("recolte")), "recolte");
        assert_eq!(suggested_subject(&json!({})), "");
    }

    fn message(seq: u64) -> Message {
        serde_json::from_value(json!({ "subject": "a", "seq_num": seq })).unwrap()
    }

    fn seqs(messages: &Messages) -> Vec<u64> {
        messages.rows.iter().map(|message| message.seq).collect()
    }

    #[test]
    fn reading_forward_follows_the_stream() {
        let mut messages = Messages::new("c", "s");
        messages.start = Some(Start::Sequence(4));
        messages.append(vec![message(4), message(5)]);
        messages.append(vec![message(5), message(6)]);
        assert_eq!(seqs(&messages), [4, 5, 6]);
        messages.append(Vec::new());
        assert!(messages.complete);
    }

    #[test]
    fn arrivals_go_on_top_without_doubles() {
        let mut messages = Messages::new("c", "s");
        messages.start = Some(Start::Latest);
        messages.append(vec![message(2), message(3)]);
        messages.arrivals(vec![message(3), message(4), message(5)]);
        assert!(!messages.complete);
        messages.append(vec![message(1), message(2)]);
        assert_eq!(seqs(&messages), [5, 4, 3, 2, 1]);
        assert!(messages.complete);
        messages.arrivals((6..6 + LIVE_BURST as u64).map(message).collect());
        assert!(messages.rows.is_empty(), "une longue rafale relance la lecture");
    }
}
