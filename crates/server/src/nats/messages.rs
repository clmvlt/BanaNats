//! Lecture des messages d'un stream sans créer de consumer : cela fonctionne donc
//! aussi sur les streams `workqueue` et `interest`, dont le contenu reste intact.

use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, FixedOffset};
use futures_util::future::try_join_all;
use serde::Serialize;
use serde_json::json;

use super::{
    Headers, NatsError,
    jetstream::{JetStream, Stored},
};

/// Lectures menées de front, chacune sur sa tranche de numéros.
const PARALLEL_READS: u64 = 8;

#[derive(Serialize)]
pub struct MessageView {
    pub subject: String,
    pub payload: String,
    pub seq_num: u64,
    pub received_at: String,
    pub headers: Headers,
}

impl From<Stored> for MessageView {
    fn from(message: Stored) -> Self {
        Self {
            subject: message.subject,
            payload: STANDARD.encode(message.data),
            seq_num: message.seq,
            received_at: message.time,
            headers: message.headers,
        }
    }
}

pub struct Reader<'a> {
    pub js: &'a JetStream,
    pub stream: &'a str,
    /// Vide : tous les sujets.
    pub subjects: &'a [String],
}

impl Reader<'_> {
    /// Les `count` premiers messages à partir de `start`, sans dépasser `last`.
    pub async fn forward(&self, start: u64, last: u64, count: usize) -> Result<Vec<Stored>, NatsError> {
        let mut found: Vec<Stored> = Vec::new();
        let mut from = start.max(1);
        while found.len() < count && from <= last {
            let span = (count - found.len()) as u64;
            let to = last.min(from.saturating_add(span - 1));
            let (batch, next) = self.range(from, to).await?;
            found.extend(batch);
            // `next` saute d'un coup les numéros supprimés ou d'un autre sujet
            match next {
                Some(next) => from = next.max(to + 1),
                None => break,
            }
        }
        found.truncate(count);
        Ok(found)
    }

    /// Les `count` derniers messages jusqu'à `end` compris, dans l'ordre du stream.
    pub async fn backward(&self, end: u64, first: u64, count: usize) -> Result<Vec<Stored>, NatsError> {
        let mut found: Vec<Stored> = Vec::new();
        let mut high = end;
        let mut span = count as u64;
        while found.len() < count && high >= first.max(1) {
            let low = high.saturating_sub(span - 1).max(first).max(1);
            let missing = count - found.len();
            let mut batch = self.tail(low, high, missing).await?;
            // peu de résultats : on élargit la fenêtre pour traverser vite les trous
            span = if batch.len() * 2 < missing { span.saturating_mul(4) } else { span };
            batch.append(&mut found);
            found = batch;
            if low <= 1 {
                break;
            }
            high = low - 1;
        }
        Ok(found)
    }

    /// Les `count` derniers messages de `[low, high]`. Une tranche trop dense est coupée
    /// en deux plutôt que lue en entier.
    async fn tail(&self, low: u64, high: u64, count: usize) -> Result<Vec<Stored>, NatsError> {
        let budget = count * 2;
        let mut pending = vec![(low, high)];
        let mut found: Vec<Stored> = Vec::new();
        while let Some((low, high)) = pending.pop() {
            if found.len() >= count {
                break;
            }
            let dense = high - low + 1 > budget as u64;
            let batch = if dense {
                self.up_to(low, high, budget).await?
            } else {
                Some(self.range(low, high).await?.0)
            };
            match batch {
                Some(mut batch) => {
                    batch.append(&mut found);
                    found = batch;
                }
                None => {
                    let middle = low + (high - low) / 2;
                    pending.push((low, middle));
                    pending.push((middle + 1, high));
                }
            }
        }
        Ok(found.split_off(found.len().saturating_sub(count)))
    }

    /// Tout `[low, high]`, ou `None` s'il contient plus de `budget` messages.
    async fn up_to(&self, low: u64, high: u64, budget: usize) -> Result<Option<Vec<Stored>>, NatsError> {
        let mut found = Vec::new();
        let mut from = low;
        while from <= high {
            match self.next(from).await? {
                Some(message) if message.seq <= high => {
                    from = message.seq + 1;
                    found.push(message);
                    if found.len() > budget {
                        return Ok(None);
                    }
                }
                _ => break,
            }
        }
        Ok(Some(found))
    }

    /// Tout `[low, high]`, lu en parallèle, et le numéro du message suivant s'il est connu.
    async fn range(&self, low: u64, high: u64) -> Result<(Vec<Stored>, Option<u64>), NatsError> {
        let size = (high - low + 1).div_ceil(PARALLEL_READS);
        let slices = (0..PARALLEL_READS)
            .map(|i| low + i * size)
            .take_while(|start| *start <= high)
            .map(|start| (start, high.min(start + size - 1)));
        let slices = try_join_all(slices.map(|(start, end)| self.slice(start, end))).await?;
        let next = slices.last().and_then(|(_, next)| *next);
        Ok((slices.into_iter().flat_map(|(found, _)| found).collect(), next))
    }

    async fn slice(&self, start: u64, end: u64) -> Result<(Vec<Stored>, Option<u64>), NatsError> {
        let mut found = Vec::new();
        let mut from = start;
        while from <= end {
            match self.next(from).await? {
                Some(message) if message.seq <= end => {
                    from = message.seq + 1;
                    found.push(message);
                }
                beyond => return Ok((found, beyond.map(|message| message.seq))),
            }
        }
        Ok((found, Some(from)))
    }

    /// Le premier message de numéro `from` ou plus, tous sujets demandés confondus.
    async fn next(&self, from: u64) -> Result<Option<Stored>, NatsError> {
        if self.subjects.is_empty() {
            return self.js.message(self.stream, json!({ "seq": from, "next_by_subj": ">" })).await;
        }
        let search =
            |subject: &String| self.js.message(self.stream, json!({ "seq": from, "next_by_subj": subject }));
        let candidates = try_join_all(self.subjects.iter().map(search)).await?;
        Ok(candidates.into_iter().flatten().min_by_key(|message| message.seq))
    }

    /// Numéro du premier message reçu à `time` ou après, par dichotomie.
    pub async fn first_since(
        &self,
        time: DateTime<FixedOffset>,
        first: u64,
        last: u64,
    ) -> Result<Option<u64>, NatsError> {
        let (mut low, mut high, mut answer) = (first.max(1), last, None);
        while low <= high {
            let middle = low + (high - low) / 2;
            let probe = self.js.message(self.stream, json!({ "seq": middle, "next_by_subj": ">" })).await?;
            match probe.filter(|message| message.seq <= high) {
                Some(message) if received_before(&message, time) => low = message.seq + 1,
                Some(message) => {
                    answer = Some(message.seq);
                    high = middle - 1;
                }
                None => high = middle - 1,
            }
            if high == 0 {
                break;
            }
        }
        Ok(answer)
    }
}

fn received_before(message: &Stored, time: DateTime<FixedOffset>) -> bool {
    DateTime::parse_from_rfc3339(&message.time).is_ok_and(|received| received < time)
}
