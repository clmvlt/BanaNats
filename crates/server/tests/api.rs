//! L'API face à un vrai serveur NATS.

mod common;

use common::{Bench, base64, column};
use serde_json::{Value, json};

#[tokio::test]
async fn connections_keep_their_identity_and_subscriptions() {
    let bench = Bench::new().await;
    bench.ok("POST ~/messages/subscription", json!([{ "subject": "fruits.>" }])).await;
    let renamed =
        json!({ "id": "autre", "name": "renommée", "hosts": [format!("127.0.0.1:{}", bench.nats.port)] });
    let saved = bench.ok("POST ~", renamed).await;
    assert_eq!(saved["id"], bench.id.as_str());
    assert_eq!(bench.get("~/messages/subscription").await, json!([{ "subject": "fruits.>" }]));
    assert_eq!(bench.get("~").await["name"], "renommée");

    assert_eq!(bench.status("GET /api/connection/inconnue", Value::Null).await, 404);
    assert_eq!(bench.status("POST /api/connection/inconnue", json!({ "name": "x" })).await, 404);
    assert_eq!(bench.call("POST /api/connection", "{").await.0, 422);
    assert_eq!(bench.status("GET /api/connection/inconnue/stream", Value::Null).await, 422);
    assert_eq!(bench.status("DELETE ~", Value::Null).await, 200);
    assert_eq!(bench.get("/api/connection").await, json!([]));
}

#[tokio::test]
async fn a_connection_that_cannot_work_is_saved_and_reported() {
    let bench = Bench::new().await;
    let tls = json!({ "enabled": true, "cert_path": "absent.pem", "key_path": "absent.key" });
    let connection = json!({ "name": "tls", "hosts": ["127.0.0.1:1"], "tls_auth": tls });
    assert_eq!(bench.status("POST /api/connection", connection).await, 500);
    let all = bench.get("/api/connection").await;
    assert_eq!(all[1]["tls_auth"]["cert_path"], "absent.pem");
}

#[tokio::test]
async fn stream_life_cycle() {
    let bench = Bench::new().await;
    assert_eq!(bench.get("~/stream").await, json!([]));
    let config = json!({ "name": "S", "storage": "memory", "subjects": ["a", "b.>"] });
    assert_eq!(bench.ok("POST ~/stream", config).await["config"]["name"], "S");
    let config =
        json!({ "name": "S", "storage": "memory", "subjects": ["a", "b.>", "c"], "metadata": { "k": "v" } });
    assert_eq!(bench.ok("POST ~/stream/S", config).await["config"]["metadata"]["k"], "v");
    bench.store("a", "1").await;
    bench.store("b.x", "2").await;
    bench.store("b.x", "3").await;
    assert_eq!(bench.get("~/stream/S").await["state"]["subjects"], json!({ "a": 1, "b.x": 2 }));

    assert_eq!(bench.status("POST ~/stream", json!({ "name": "a.b" })).await, 422);
    assert_eq!(bench.status("GET ~/stream/absent", Value::Null).await, 422);
    assert_eq!(bench.status("DELETE ~/stream/S", Value::Null).await, 200);
    assert_eq!(bench.get("~/stream").await, json!([]));
}

async fn numbers(bench: &Bench, query: &str) -> Vec<u64> {
    let messages = bench.get(&format!("~/stream/S/messages?{query}")).await;
    column(&messages, "seq_num").iter().map(|seq| seq.as_u64().unwrap()).collect()
}

#[tokio::test]
async fn messages_are_read_around_deleted_ones() {
    let bench = Bench::new().await;
    bench.ok("POST ~/stream", json!({ "name": "S", "storage": "memory", "subjects": ["a", "b"] })).await;
    assert!(numbers(&bench, "").await.is_empty());
    for i in 1..=15 {
        bench.store(if i % 5 == 0 { "b" } else { "a" }, &i.to_string()).await;
    }
    for seq in [1, 2, 5, 7, 8, 9, 11, 12] {
        bench.ok(&format!("DELETE ~/stream/S/messages/{seq}"), Value::Null).await;
    }
    assert_eq!(numbers(&bench, "").await, [3, 4, 6, 10, 13, 14, 15]);
    assert_eq!(numbers(&bench, "interval=2").await, [3, 4]);
    assert_eq!(numbers(&bench, "seq_start=7&interval=2").await, [10, 13]);
    assert_eq!(numbers(&bench, "interval=-2").await, [14, 15]);
    assert_eq!(numbers(&bench, "seq_start=13&interval=-2").await, [10, 13]);
    assert_eq!(numbers(&bench, "seq_start=3&interval=-2").await, [3]);
    assert!(numbers(&bench, "seq_start=2&interval=-2").await.is_empty());
    assert_eq!(numbers(&bench, "interval=-20").await.len(), 7);
    assert_eq!(numbers(&bench, "subjects=b").await, [10, 15]);
    assert_eq!(numbers(&bench, "subjects=a,b&interval=-3").await, [13, 14, 15]);
    assert!(numbers(&bench, "interval=0").await.is_empty());
    assert_eq!(numbers(&bench, "start_time=2020-01-01T00:00:00Z&interval=1").await, [3]);
    assert!(numbers(&bench, "start_time=2100-01-01T00:00:00Z").await.is_empty());
    assert_eq!(bench.status("GET ~/stream/S/messages?start_time=hier", Value::Null).await, 422);
    // lire n'a créé aucun consumer
    assert_eq!(bench.get("~/stream/S/consumer").await, json!([]));
}

#[tokio::test]
async fn sparse_and_dense_streams_are_read_backwards() {
    let bench = Bench::new().await;
    bench.ok("POST ~/stream", json!({ "name": "S", "storage": "memory", "subjects": ["a", "rare"] })).await;
    let client = async_nats::connect(format!("127.0.0.1:{}", bench.nats.port)).await.unwrap();
    for i in 1..3000 {
        let subject = if [10, 1500, 1501].contains(&i) { "rare" } else { "a" };
        client.publish(subject, "x".into()).await.unwrap();
    }
    // l'accusé de réception du dernier vaut pour tous les précédents
    client.request("a", "x".into()).await.unwrap();
    assert_eq!(numbers(&bench, "subjects=rare&interval=-10").await, [10, 1500, 1501]);
    assert_eq!(numbers(&bench, "subjects=rare&interval=-1").await, [1501]);
    assert_eq!(numbers(&bench, "subjects=rare&interval=5").await, [10, 1500, 1501]);
    let latest = numbers(&bench, "interval=-100").await;
    assert_eq!((latest[0], latest[99]), (2901, 3000));
}

#[tokio::test]
async fn reading_leaves_a_work_queue_untouched() {
    let bench = Bench::new().await;
    let config = json!({ "name": "S", "subjects": ["job"], "retention": "workqueue" });
    bench.ok("POST ~/stream", config).await;
    bench.store("job", "1").await;
    assert_eq!(numbers(&bench, "").await, [1]);
    assert_eq!(bench.get("~/stream/S").await["state"]["messages"], 1);
}

#[tokio::test]
async fn deleting_messages_reports_each_failure() {
    let bench = Bench::new().await;
    bench.ok("POST ~/stream", json!({ "name": "S", "subjects": ["a"] })).await;
    for i in 0..4 {
        bench.store("a", &i.to_string()).await;
    }
    let result = bench.ok("POST ~/stream/S/messages/delete", json!({ "seqs": [1, 2, 99] })).await;
    assert_eq!(result["deleted"], json!([1, 2]));
    assert_eq!(column(&result["failed"], "seq"), [json!(99)]);
    let (status, reply) = bench.call("DELETE ~/stream/S/messages/1", "").await;
    assert_eq!(status, 404, "{reply}");
    assert_eq!(bench.status("DELETE ~/stream/S/messages/0", Value::Null).await, 422);
    assert_eq!(bench.status("POST ~/stream/S/messages/delete", json!({ "seqs": [] })).await, 422);
    let too_many: Vec<u64> = (1..=1001).collect();
    assert_eq!(bench.status("POST ~/stream/S/messages/delete", json!({ "seqs": too_many })).await, 422);
    assert_eq!(bench.status("POST ~/stream/absent/messages/delete", json!({ "seqs": [1] })).await, 404);
}

#[tokio::test]
async fn purges_remove_only_what_was_asked() {
    let bench = Bench::new().await;
    bench.ok("POST ~/stream", json!({ "name": "S", "subjects": ["a", "b"] })).await;
    for i in 1..=10 {
        bench.store(if i <= 8 { "a" } else { "b" }, "x").await;
    }
    bench.ok("POST ~/stream/S/purge", json!({ "subject": "b" })).await;
    assert_eq!(numbers(&bench, "").await.last(), Some(&8));
    bench.ok("POST ~/stream/S/purge", json!({ "seq": 3, "keep": null })).await;
    assert_eq!(numbers(&bench, "").await, [3, 4, 5, 6, 7, 8]);
    bench.ok("DELETE ~/stream/S/messages/7", Value::Null).await;
    bench.ok("POST ~/stream/S/purge", json!({ "last": 2 })).await;
    assert_eq!(numbers(&bench, "").await, [3, 4, 5]);
    bench.ok("POST ~/stream/S/purge", json!({ "keep": 2 })).await;
    assert_eq!(numbers(&bench, "").await, [4, 5]);
    assert_eq!(bench.status("POST ~/stream/S/purge", json!({ "sujet": "a" })).await, 422);
    assert_eq!(numbers(&bench, "").await, [4, 5]);
    bench.ok("POST ~/stream/S/purge", json!({ "last": 50 })).await;
    assert!(numbers(&bench, "").await.is_empty());
}

#[tokio::test]
async fn consumer_life_cycle() {
    let bench = Bench::new().await;
    bench.ok("POST ~/stream", json!({ "name": "S", "subjects": ["a", "b"] })).await;
    let config = json!({ "name": "C", "durable_name": "C", "ack_policy": "explicit" });
    assert_eq!(bench.ok("POST ~/stream/S/consumer", config).await["name"], "C");
    let changed = json!({ "name": "C", "ack_policy": "explicit", "description": "lent" });
    let updated = bench.ok("POST ~/stream/S/consumer/C", changed).await;
    assert_eq!(updated["config"]["description"], "lent");
    assert_eq!(updated["config"]["durable_name"], "C", "une modification garde le consumer durable");

    let push = json!({ "name": "P", "deliver_subject": "sortie", "filter_subject": "b" });
    bench.ok("POST ~/stream/S/consumer", push).await;
    assert_eq!(column(&bench.get("~/stream/S/consumer").await, "name").len(), 2);

    let pause = json!({ "action": "pause", "pause_until": "2123-10-01T00:00:00Z" });
    assert_eq!(bench.ok("POST ~/stream/S/consumer/C/pause_resume", pause).await["paused"], true);
    let resumed = bench.ok("POST ~/stream/S/consumer/C/pause_resume", json!({ "action": "resume" })).await;
    assert_ne!(resumed["paused"], true);
    for wrong in [json!({}), json!({ "action": "pause" }), json!({ "action": "pause", "pause_until": "x" })] {
        assert_eq!(bench.status("POST ~/stream/S/consumer/C/pause_resume", wrong).await, 422);
    }
    assert_eq!(bench.status("POST ~/stream/S/consumer/absent", json!({ "name": "absent" })).await, 422);
    assert_eq!(bench.status("DELETE ~/stream/S/consumer/C", Value::Null).await, 204);
    assert_eq!(bench.status("DELETE ~/stream/S/consumer/C", Value::Null).await, 422);
}

#[tokio::test]
async fn key_value_life_cycle() {
    let bench = Bench::new().await;
    assert_eq!(bench.get("~/kv").await, json!([]));
    let config = json!({ "bucket": "KV_fruits", "history": 3, "compression": true });
    let created = bench.ok("POST ~/kv", config).await;
    assert_eq!((&created["bucket"], &created["compressed"]), (&json!("KV_fruits"), &json!(true)));
    let bucket = "~/kv/KV_fruits";

    for value in ["vert", "jaune"] {
        bench.ok(&format!("POST {bucket}/key/banane%2Fbio"), json!({ "payload": base64(value) })).await;
    }
    let entry = bench.get(&format!("{bucket}/key/banane%2Fbio")).await;
    assert_eq!(entry["payload"], base64("jaune"));
    assert_eq!(column(&entry["history"], "payload"), [json!(base64("vert")), json!(base64("jaune"))]);

    assert_eq!(bench.status(&format!("DELETE {bucket}/key/banane%2Fbio"), Value::Null).await, 204);
    let keys = bench.get(&format!("{bucket}/key")).await;
    assert_eq!(keys[0]["key"], "banane/bio");
    assert_eq!((&keys[0]["is_deleted"], &keys[0]["payload"]), (&json!(true), &Value::Null));
    // une clé supprimée peut être recréée
    bench.ok(&format!("POST {bucket}/key/banane%2Fbio"), json!({ "payload": base64("mûre") })).await;
    assert_eq!(bench.get(&format!("{bucket}/key")).await[0]["is_deleted"], false);

    assert_eq!(bench.status(&format!("POST {bucket}/key/banane%2Fbio/purge"), Value::Null).await, 204);
    let purged = bench.get(&format!("{bucket}/key/banane%2Fbio")).await;
    assert_eq!(purged["operation"], "KeyValuePurgeOp");
    assert_eq!(purged["history"].as_array().unwrap().len(), 1);
    assert_eq!(bench.status(&format!("POST {bucket}/purge_deleted"), Value::Null).await, 204);
    assert_eq!(bench.get(&format!("{bucket}/key")).await, json!([]));
    assert_eq!(bench.status(&format!("GET {bucket}/key/absente"), Value::Null).await, 404);

    let updated = bench.ok(&format!("POST {bucket}"), json!({ "bucket": "autre", "history": 5 })).await;
    assert_eq!((&updated["bucket"], &updated["history"]), (&json!("KV_fruits"), &json!(5)));
    assert_eq!(bench.status("GET ~/kv/absent", Value::Null).await, 404);
    assert_eq!(bench.status(&format!("DELETE {bucket}"), Value::Null).await, 200);
    assert_eq!(bench.status(&format!("DELETE {bucket}"), Value::Null).await, 404);
}

#[tokio::test]
async fn a_key_can_expire_on_its_own() {
    let bench = Bench::new().await;
    bench.ok("POST ~/kv", json!({ "bucket": "b", "limit_marker_ttl": 1_000_000_000_i64 })).await;
    bench.ok("POST ~/kv/b/key/k", json!({ "payload": base64("v"), "ttl": 1_000_000_000_i64 })).await;
    assert_eq!(bench.get("~/kv/b/key/k").await["operation"], "KeyValuePutOp");
    for _ in 0..50 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let (status, entry) = bench.call("GET ~/kv/b/key/k", "").await;
        if status == 404 || entry["is_deleted"] == true {
            return;
        }
    }
    panic!("la clé n'a pas expiré");
}

fn form(content: &[u8]) -> axum::http::Request<axum::body::Body> {
    let mut body =
        b"--limite\r\nContent-Disposition: form-data; name=\"payload\"; filename=\"f\"\r\n\r\n".to_vec();
    body.extend(content);
    body.extend(b"\r\n--limite--\r\n");
    axum::http::Request::post("/")
        .header("content-type", "multipart/form-data; boundary=limite")
        .body(body.into())
        .unwrap()
}

async fn upload(bench: &Bench, object: &str, content: &[u8]) -> u16 {
    use tower::ServiceExt;
    let mut request = form(content);
    *request.uri_mut() =
        format!("/api/connection/{}/obj/O/object/{object}/content", bench.id).parse().unwrap();
    bench.router.clone().oneshot(request).await.unwrap().status().as_u16()
}

#[tokio::test]
async fn object_store_life_cycle() {
    let bench = Bench::new().await;
    bench.ok("POST ~/obj", json!({ "bucket": "O", "description": "photos" })).await;
    assert_eq!(bench.get("~/obj/O/object").await, json!([]));
    let content: Vec<u8> = (0..300_000_u32).map(|i| b'a' + (i % 23) as u8).collect();
    assert_eq!(upload(&bench, "dossier%2Fgros.txt", &content).await, 200);
    let sheet = bench.get("~/obj/O/object/dossier%2Fgros.txt").await;
    assert_eq!((&sheet["size"], &sheet["chunks"]), (&json!(300_000), &json!(3)));
    let read = bench.get("~/obj/O/object/dossier%2Fgros.txt/content").await;
    assert_eq!(read.as_str().unwrap().as_bytes(), content);

    // un remplacement ne laisse pas l'ancien contenu derrière lui
    assert_eq!(upload(&bench, "dossier%2Fgros.txt", b"petit").await, 200);
    assert_eq!(bench.get("~/stream/OBJ_O").await["state"]["messages"], 2);

    let changes = json!({ "name": "renomme.txt", "description": "d", "headers": { "h": ["1"] }, "metadata": { "m": "1" } });
    let renamed = bench.ok("POST ~/obj/O/object/dossier%2Fgros.txt", changes).await;
    assert_eq!((&renamed["name"], &renamed["metadata"]["m"]), (&json!("renomme.txt"), &json!("1")));
    assert_eq!(bench.get("~/obj/O/object/renomme.txt/content").await, "petit");
    assert_eq!(bench.status("GET ~/obj/O/object/dossier%2Fgros.txt", Value::Null).await, 404);
    assert_eq!(upload(&bench, "autre", b"x").await, 200);
    assert_eq!(bench.status("POST ~/obj/O/object/autre", json!({ "name": "renomme.txt" })).await, 500);

    assert_eq!(bench.status("DELETE ~/obj/O/object/renomme.txt", Value::Null).await, 200);
    assert_eq!(column(&bench.get("~/obj/O/object").await, "name"), [json!("autre")]);
    assert_eq!(bench.get("~/obj/O/object?show_deleted=true").await.as_array().unwrap().len(), 2);
    assert_eq!(bench.status("DELETE ~/obj/O", Value::Null).await, 200);
    assert_eq!(bench.status("GET ~/obj/O", Value::Null).await, 404);
}

#[tokio::test]
async fn requests_wait_for_a_reply() {
    use futures_util::StreamExt;
    let bench = Bench::new().await;
    let client = async_nats::connect(format!("127.0.0.1:{}", bench.nats.port)).await.unwrap();
    let mut echo = client.subscribe("echo").await.unwrap();
    let _silent = client.subscribe("muet").await.unwrap();
    // le serveur traite dans l'ordre : ce message reçu, il connaît les deux abonnements
    let mut ready = client.subscribe("prêt").await.unwrap();
    client.publish("prêt", "".into()).await.unwrap();
    ready.next().await.unwrap();
    let responder = client.clone();
    tokio::spawn(async move {
        while let Some(message) = echo.next().await {
            let headers = message.headers.unwrap_or_default();
            let reply = message.reply.unwrap();
            responder.publish_with_headers(reply, headers, message.payload).await.unwrap();
        }
    });
    let body = json!({ "subject": "echo", "payload": base64("allô"), "headers": { "X": ["1", "2"] } });
    let reply = bench.ok("POST ~/request", body).await;
    assert_eq!((&reply["payload"], &reply["headers"]["X"]), (&json!(base64("allô")), &json!(["1", "2"])));
    assert_eq!(bench.status("POST ~/request", json!({ "subject": "muet", "timeout_ms": 100 })).await, 408);
    assert_eq!(bench.status("POST ~/request", json!({ "subject": "personne" })).await, 500);
    assert_eq!(bench.status("POST /api/connection/x/request", json!({ "subject": "echo" })).await, 404);
}

#[tokio::test]
async fn schemas_are_served() {
    let bench = Bench::new().await;
    for (kind, id) in [("proto", "produit"), ("cddl", "commande")] {
        let ids = column(&bench.get(&format!("/api/{kind}")).await, "id");
        assert!(ids.contains(&json!(id)), "{kind} : {ids:?}");
        assert_eq!(bench.get(&format!("/api/{kind}/{id}")).await["id"], id);
        assert!(bench.get(&format!("/api/{kind}/{id}/content")).await.is_string());
        assert_eq!(bench.status(&format!("GET /api/{kind}/absent"), Value::Null).await, 404);
        assert_eq!(bench.status(&format!("GET /api/{kind}/..%2F..%2FCargo"), Value::Null).await, 404);
    }
}
