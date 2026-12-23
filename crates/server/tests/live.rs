//! Suivi en direct, statistiques, TLS et exposition web.

mod common;

use std::time::Duration;

use bananats_server::{live, web};
use common::{Bench, base64, open_app, start_nats};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpListener;

async fn next(live: &mut live::Live, kind: &str) -> Value {
    let search = async {
        while let Some(event) = live.events.recv().await {
            if event["type"] == kind {
                return event["payload"].clone();
            }
        }
        panic!("suivi interrompu en attendant {kind}");
    };
    tokio::time::timeout(Duration::from_secs(10), search).await.expect(kind)
}

#[tokio::test]
async fn follows_status_and_subjects() {
    let bench = Bench::new().await;
    let mut live = live::follow(&bench.app, &bench.id).await.unwrap();
    assert_eq!(next(&mut live, "connection_status").await["status"], "connected");
    let listen =
        |subjects: Value| json!({ "type": "subscriptions_req", "payload": { "subjects": subjects } });
    live.requests.send(listen(json!(["fruits.>"]))).await.unwrap();
    live.requests.send(json!({ "type": "inconnu" })).await.unwrap();
    next(&mut live, "error").await;

    let body =
        json!({ "subject": "fruits.banane", "payload": base64("mûre"), "headers": { "n": ["1", "2"] } });
    bench.ok("POST ~/messages/publish", body).await;
    let message = next(&mut live, "nats_msg").await;
    assert_eq!((&message["subject"], &message["payload"]), (&json!("fruits.banane"), &json!(base64("mûre"))));
    assert_eq!(message["headers"]["n"], json!(["1", "2"]));

    // la nouvelle liste remplace l'ancienne
    live.requests.send(listen(json!(["autre"]))).await.unwrap();
    live.requests.send(json!({ "type": "inconnu" })).await.unwrap();
    next(&mut live, "error").await;
    bench.publish("fruits.banane", "ignorée").await;
    bench.publish("autre", "vue").await;
    assert_eq!(next(&mut live, "nats_msg").await["subject"], "autre");

    // modifier la connexion ne coupe pas l'écoute
    let host = format!("localhost:{}", bench.nats.port);
    bench.ok("POST ~", json!({ "name": "modifiée", "hosts": [host] })).await;
    assert_eq!(next(&mut live, "connection_status").await["status"], "connected");
    live.requests.send(json!({ "type": "inconnu" })).await.unwrap();
    next(&mut live, "error").await;
    bench.publish("autre", "toujours vue").await;
    assert_eq!(next(&mut live, "nats_msg").await["payload"], base64("toujours vue"));

    bench.ok("DELETE ~", Value::Null).await;
    let end = async { while live.events.recv().await.is_some() {} };
    tokio::time::timeout(Duration::from_secs(5), end).await.expect("le suivi doit s'arrêter");
}

#[tokio::test]
async fn a_server_that_stops_and_returns_is_followed() {
    let mut bench = Bench::new().await;
    let mut live = live::follow(&bench.app, &bench.id).await.unwrap();
    assert_eq!(next(&mut live, "connection_status").await["status"], "connected");
    let stopped = std::mem::replace(&mut bench.nats, start_nats(""));
    let port = stopped.port;
    drop(stopped);
    let lost = next(&mut live, "connection_status").await;
    assert_eq!(lost["status"], "disconnected");
    let (status, reply) = bench.call("GET ~/stream", "").await;
    assert_eq!(status, 500, "{reply}");

    let binary = std::env::var("NATS_SERVER").unwrap_or_else(|_| "nats-server".into());
    let mut again = std::process::Command::new(binary)
        .args(["-a", "127.0.0.1", "-p", &port.to_string()])
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    while next(&mut live, "connection_status").await["status"] != "connected" {}
    again.kill().unwrap();
    again.wait().unwrap();
}

async fn metrics(bench: &Bench, source: Value) -> Value {
    let host = format!("127.0.0.1:{}", bench.nats.port);
    bench.ok("POST ~", json!({ "name": "m", "hosts": [host], "metrics": source })).await;
    let mut live = live::follow(&bench.app, &bench.id).await.unwrap();
    live.requests.send(json!({ "type": "metrics_req", "payload": { "enabled": true } })).await.unwrap();
    let first = next(&mut live, "metrics_resp").await;
    if first["error"] != "" {
        return first;
    }
    next(&mut live, "metrics_resp").await
}

#[tokio::test]
async fn statistics_come_from_either_source() {
    let bench = Bench::new().await;
    let none = metrics(&bench, json!({})).await;
    assert_ne!(none["error"], "");

    let url = format!("http://127.0.0.1:{}/", bench.nats.monitoring);
    let admin =
        |password: &str| json!({ "mode": "auth_user_password", "username": "admin", "password": password });
    for source in [
        json!({ "http_source": { "active": true, "url": url } }),
        json!({ "nats_source": { "active": true, "auth": admin("admin") } }),
    ] {
        let report = metrics(&bench, source.clone()).await;
        assert_eq!(report["error"], "", "{source}");
        assert!(report["nats"]["varz"]["server_id"].is_string(), "{source}");
        assert!(report["nats"]["varz"]["rate_in_msgs_sec"].is_number(), "{source}");
        let clients = report["nats"]["connz"]["connections"].as_array().unwrap();
        assert!(clients.iter().any(|client| client["name"] == "bananats-m"), "{source}");
        assert!(clients[0].get("rate_in_bytes_sec").is_some());
    }
    let refused = metrics(&bench, json!({ "nats_source": { "active": true, "auth": admin("faux") } })).await;
    assert_ne!(refused["error"], "");
}

#[tokio::test]
async fn connects_over_mutual_tls() {
    let certs = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/certs").replace('\\', "/");
    let tls = |first: bool| {
        format!(
            "tls {{ cert_file: \"{certs}/server.pem\", key_file: \"{certs}/server.key\", \
             ca_file: \"{certs}/ca.pem\", verify: true, handshake_first: {first} }}"
        )
    };
    for first in [false, true] {
        let mut bench = Bench::new().await;
        bench.nats = start_nats(&tls(first));
        let host = format!("127.0.0.1:{}", bench.nats.port);
        let files = json!({
            "enabled": true, "ca_path": format!("{certs}/ca.pem"), "handshake_first": first,
            "cert_path": format!("{certs}/client.pem"), "key_path": format!("{certs}/client.key"),
        });
        bench.ok("POST ~", json!({ "name": "tls", "hosts": [host.as_str()], "tls_auth": files })).await;
        assert_eq!(bench.get("~/stream").await, json!([]), "handshake_first = {first}");
        // sans certificat client, le serveur refuse
        bench.ok("POST ~", json!({ "name": "nu", "hosts": [host.as_str()] })).await;
        assert_eq!(bench.call("GET ~/stream", "").await.0, 500);
    }
}

#[tokio::test]
async fn the_web_server_exposes_the_same_follow_up() {
    let bench = Bench::new().await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(web::serve(bench.app.clone(), listener, None));

    let url = format!("ws://{address}/ws/sub?id={}", bench.id);
    let (mut socket, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    let first = socket.next().await.unwrap().unwrap();
    let first: Value = serde_json::from_str(first.to_text().unwrap()).unwrap();
    assert_eq!(first["type"], "connection_status");
    let listen = json!({ "type": "subscriptions_req", "payload": { "subjects": ["a"] } });
    socket.send(listen.to_string().into()).await.unwrap();
    socket.send("pas du json".into()).await.unwrap();
    let error = socket.next().await.unwrap().unwrap();
    assert!(error.to_text().unwrap().contains("\"error\""));
    bench.publish("a", "b").await;
    assert!(socket.next().await.unwrap().unwrap().to_text().unwrap().contains("nats_msg"));

    for (query, code) in [("", 4422), ("?id=inconnue", 4404)] {
        let url = format!("ws://{address}/ws/sub{query}");
        let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        match socket.next().await.unwrap().unwrap() {
            tokio_tungstenite::tungstenite::Message::Close(Some(frame)) => {
                assert_eq!(u16::from(frame.code), code);
            }
            other => panic!("{other:?}"),
        }
    }
}

#[tokio::test]
async fn other_web_pages_are_kept_out() {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;
    let service = web::service(open_app(false), None);
    let call = async |origin: &str| {
        let request = Request::get("/api/connection")
            .header("host", "127.0.0.1:31411")
            .header("origin", origin)
            .body(Body::empty())
            .unwrap();
        service.clone().oneshot(request).await.unwrap().status().as_u16()
    };
    assert_eq!(call("http://127.0.0.1:31411").await, 200);
    assert_eq!(call("https://exemple.com").await, 403);
}
