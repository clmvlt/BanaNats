//! Statistiques du serveur NATS, par son port de supervision ou par le compte système.

use std::{collections::HashMap, time::Duration};

use anyhow::{Context as _, bail};
use async_nats::Client;
use chrono::{DateTime, FixedOffset};
use serde_json::{Value, json};

use crate::{model::Connection, nats::link::Link};

pub const POLL_INTERVAL: Duration = Duration::from_secs(1);
const HTTP_TIMEOUT: Duration = Duration::from_secs(5);
const NATS_TIMEOUT: Duration = Duration::from_secs(3);
/// Assez pour lister tous les clients d'un serveur raisonnable en une page.
const MAX_CLIENTS: u32 = 10_000;
/// Deux relevés trop éloignés donneraient un débit moyen trompeur.
const MAX_GAP_SECONDS: f64 = 2.0;
const COUNTERS: [&str; 4] = ["in_msgs", "out_msgs", "in_bytes", "out_bytes"];

pub enum Source {
    Http { client: reqwest::Client, url: String },
    Nats(Link),
}

impl Source {
    pub fn open(connection: &Connection) -> anyhow::Result<Self> {
        let metrics = &connection.metrics;
        if metrics.http_source.active {
            let client = reqwest::Client::builder().timeout(HTTP_TIMEOUT).build()?;
            let url = metrics.http_source.url.trim().trim_end_matches('/').to_owned();
            return Ok(Self::Http { client, url });
        }
        if metrics.nats_source.active {
            let label = format!("metrics-{}", connection.name);
            return Link::open_as(connection, &metrics.nats_source.auth, label).map(Self::Nats);
        }
        bail!("aucune source de statistiques n'est configurée")
    }

    async fn fetch(&self) -> anyhow::Result<(Value, Value)> {
        match self {
            Self::Http { client, url } => {
                let read = async |path: String| -> anyhow::Result<Value> {
                    let response = client.get(format!("{url}/{path}")).send().await;
                    let response = response.and_then(|response| response.error_for_status());
                    let bytes = match response {
                        Ok(response) => response.bytes().await,
                        Err(error) => Err(error),
                    };
                    let bytes = bytes.with_context(|| format!("supervision {url} injoignable"))?;
                    serde_json::from_slice(&bytes).with_context(|| format!("{url} n'est pas un serveur NATS"))
                };
                let varz = read("varz".into()).await?;
                Ok((varz, read(format!("connz?limit={MAX_CLIENTS}&sort=last")).await?))
            }
            Self::Nats(link) => {
                let state = link.settled().await;
                let Some(client) = state.client.filter(|_| state.connected) else {
                    bail!("compte système injoignable : {}", state.error)
                };
                let varz = system_request(&client, "VARZ", json!({})).await?;
                let query = json!({ "limit": MAX_CLIENTS, "sort": "last" });
                Ok((varz, system_request(&client, "CONNZ", query).await?))
            }
        }
    }
}

async fn system_request(client: &Client, report: &str, query: Value) -> anyhow::Result<Value> {
    let subject = format!("$SYS.REQ.SERVER.{}.{report}", client.server_info().server_id);
    let request = async_nats::Request::new().payload(query.to_string().into()).timeout(Some(NATS_TIMEOUT));
    let reply = client
        .send_request(subject, request)
        .await
        .context("statistiques refusées : ce compte n'est pas le compte système")?;
    let mut reply: Value = serde_json::from_slice(&reply.payload)?;
    if let Some(error) = reply["error"]["description"].as_str() {
        bail!("{error}");
    }
    Ok(reply["data"].take())
}

/// Relève les statistiques et en déduit les débits d'un relevé à l'autre.
pub struct Collector {
    source: Source,
    server: Rates,
    clients: HashMap<u64, Rates>,
}

impl Collector {
    pub fn new(source: Source) -> Self {
        Self { source, server: Rates::default(), clients: HashMap::new() }
    }

    /// La charge utile d'un message `metrics_resp`.
    pub async fn collect(&mut self) -> Value {
        match self.source.fetch().await {
            Ok((varz, connz)) => {
                let (varz, connz) = self.add_rates(varz, connz);
                json!({ "nats": { "varz": varz, "connz": connz }, "error": "" })
            }
            Err(error) => json!({ "nats": {}, "error": format!("{error:#}") }),
        }
    }

    fn add_rates(&mut self, mut varz: Value, mut connz: Value) -> (Value, Value) {
        let now = varz["now"].clone();
        self.server.add(&mut varz, &now);
        let mut seen = HashMap::new();
        for client in connz["connections"].as_array_mut().into_iter().flatten() {
            client["now"] = now.clone();
            if let Some(id) = client["cid"].as_u64() {
                let mut rates = self.clients.remove(&id).unwrap_or_default();
                rates.add(client, &now);
                seen.insert(id, rates);
            }
        }
        self.clients = seen;
        (varz, connz)
    }
}

#[derive(Default)]
struct Rates {
    previous: Option<(DateTime<FixedOffset>, [Option<f64>; 4])>,
}

impl Rates {
    fn add(&mut self, report: &mut Value, now: &Value) {
        let Some(now) = now.as_str().and_then(|now| DateTime::parse_from_rfc3339(now).ok()) else {
            return;
        };
        let counters = COUNTERS.map(|counter| report[counter].as_f64());
        let previous = self.previous.replace((now, counters));
        for (i, counter) in COUNTERS.iter().enumerate() {
            let rate = previous.and_then(|(time, values)| {
                let elapsed = (now - time).as_seconds_f64();
                let (before, after) = (values[i]?, counters[i]?);
                if elapsed > MAX_GAP_SECONDS {
                    return None;
                }
                // un compteur qui recule signale un redémarrage du serveur
                Some(if elapsed > 0.0 && after >= before { (after - before) / elapsed } else { 0.0 })
            });
            report[format!("rate_{counter}_sec")] = rate.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(now: &str, count: u64) -> Value {
        json!({ "now": now, "in_msgs": count, "out_msgs": 0, "in_bytes": 0, "out_bytes": 0 })
    }

    fn rate_after(steps: &[(&str, u64)]) -> Value {
        let mut rates = Rates::default();
        let mut last = Value::Null;
        for (now, count) in steps {
            last = report(now, *count);
            let now = last["now"].clone();
            rates.add(&mut last, &now);
        }
        last["rate_in_msgs_sec"].clone()
    }

    #[test]
    fn rates_come_from_the_difference_between_two_reports() {
        assert_eq!(rate_after(&[("2026-01-01T00:00:00Z", 10)]), Value::Null);
        assert_eq!(rate_after(&[("2026-01-01T00:00:00Z", 10), ("2026-01-01T00:00:00.5Z", 20)]), json!(20.0));
    }

    #[test]
    fn a_restart_gives_zero_and_a_long_gap_gives_nothing() {
        assert_eq!(rate_after(&[("2026-01-01T00:00:00Z", 10), ("2026-01-01T00:00:01Z", 2)]), json!(0.0));
        assert_eq!(rate_after(&[("2026-01-01T00:00:00Z", 10), ("2026-01-01T00:00:09Z", 20)]), Value::Null);
    }
}
