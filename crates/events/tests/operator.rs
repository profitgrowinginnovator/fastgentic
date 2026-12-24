use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use std::{fs, process::Command};
#[test]
fn operator_restart() {
    let root = tempfile::tempdir().unwrap();
    let write =
        |name: &str, value: Value| fs::write(root.path().join(name), value.to_string()).unwrap();
    let key = SigningKey::from_bytes(&[91; 32]);
    write(
        "profile",
        json!({"deployment":"deployment","tenant":"local","subscription":"journeys","database":"bus","identity":"operator","public_key":hex::encode(key.verifying_key().as_bytes())}),
    );
    write(
        "deployment",
        json!({"identities":{"operator":{"actor":"developer","tenant":"local","scopes":["events:emit:journeys"]}},"trust_roots":{},"routes":{}}),
    );
    let mut plan: Value = serde_json::from_str(include_str!("travel/subscription.json")).unwrap();
    plan["digest"] = json!("a".repeat(64));
    let body = plan.to_string();
    fs::write(root.path().join("plan"), &body).unwrap();
    fs::write(
        root.path().join("sig"),
        key.sign(&[b"fastgentic.subscription.v1\0".as_slice(), body.as_bytes()].concat())
            .to_bytes(),
    )
    .unwrap();
    write(
        "event",
        json!({"specversion":"1.0","tenant":"local","type":"travel.disruption","source":"urn:operator:rail","dataschema":"urn:travel:disruption:1","id":"x","subject":"x","correlation":"x","time":"2026-12-20T09:00:00Z","data":{"reference":"x","service":"test","request":"test","confirmed":true}}),
    );
    write(
        "batch",
        json!([{"op":"install","body":"plan","signature":"sig"},{"op":"emit","body":"event"},{"op":"transfer"}]),
    );
    for (expected, transferred) in [("Queued", "true"), ("Duplicate", "false")] {
        let output = Command::new(env!("CARGO_BIN_EXE_fastgentic-events"))
            .current_dir(root.path())
            .args(["profile", "batch"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output.stderr);
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains(expected));
        assert_eq!(stdout.lines().last(), Some(transferred));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    write(
        "batch",
        json!([{"op":"deliveries","from_ms":now-60000,"until_ms":now+1}]),
    );
    let inspect = || {
        Command::new(env!("CARGO_BIN_EXE_fastgentic-events"))
            .current_dir(root.path())
            .args(["profile", "batch"])
            .output()
            .unwrap()
    };
    assert!(!inspect().status.success());
    write(
        "deployment",
        json!({"identities":{"operator":{"actor":"auditor","tenant":"local","scopes":["events:inspect:journeys"]}},"trust_roots":{},"routes":{}}),
    );
    let result = inspect();
    assert!(result.status.success());
    let page: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(page.as_array().unwrap().len(), 1);
    assert_eq!(page[0]["state"], "ready");
    assert_eq!(page[0]["receipt"].as_str().unwrap().len(), 64);
    assert!(page[0].get("event").is_none());
    write(
        "batch",
        json!([{"op":"delivery_summary","from_ms":now-60000,"until_ms":now+1}]),
    );
    let result = inspect();
    assert!(result.status.success());
    let summary: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(summary["pending"], 1);
    assert_eq!(summary["dead"], 0);
    assert_eq!(
        summary["oldest_pending_age_ms"],
        summary["observed_ms"].as_i64().unwrap() - page[0]["created_ms"].as_i64().unwrap()
    );
}

#[tokio::test]
async fn offline_delivery_windows_reauthorize_and_redact() {
    use fastgentic_events::{Control, Error, Journal};
    use fastgentic_host::ResidentHost;
    let root = tempfile::tempdir().unwrap();
    let deployment = root.path().join("deployment");
    fs::write(&deployment,json!({"identities":{
        "operator":{"actor":"developer","tenant":"local","scopes":["events:emit:journeys","events:emit:other","events:inspect:journeys"]},
        "outsider":{"actor":"developer","tenant":"foreign","scopes":["events:inspect:journeys"]},
        "revoked":{"actor":"developer","tenant":"local","scopes":[]}
    },"trust_roots":{},"routes":{}}).to_string()).unwrap();
    let host = ResidentHost::load(&deployment).await.unwrap();
    let key = SigningKey::from_bytes(&[36; 32]);
    let path = root.path().join("bus");
    let open = |name| Journal::open(&path, "local", name, key.verifying_key()).unwrap();
    let start = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    for (name, n) in [("journeys", 35), ("other", 1)] {
        let mut bus = open(name);
        let mut plan: Value =
            serde_json::from_str(include_str!("travel/subscription.json")).unwrap();
        plan["digest"] = json!("a".repeat(64));
        plan["subscription"] = json!(name);
        let bytes = serde_json::to_vec(&plan).unwrap();
        bus.install(
            &bytes,
            &key.sign(&[b"fastgentic.subscription.v1\0".as_slice(), &bytes].concat())
                .to_bytes(),
        )
        .unwrap();
        for i in 0..n {
            let event = json!({"specversion":"1.0","tenant":"local","type":"travel.disruption","source":"urn:operator:rail","dataschema":"urn:travel:disruption:1","id":format!("e{i}"),"subject":"private","correlation":"private","time":"2026-12-20T09:00:00Z","data":{"reference":"private","service":"private","request":"secret-payload","confirmed":true}});
            bus.emit(&host, "operator", event.to_string().as_bytes(), None)
                .await
                .unwrap();
        }
    }
    let mut bus = open("journeys");
    let end = start + 60000;
    let first = bus
        .deliveries(&host, "operator", start, end, None)
        .await
        .unwrap();
    assert_eq!(first.len(), 32);
    let cursor = Some(first.last().unwrap().receipt.as_str());
    for identity in ["revoked", "outsider"] {
        assert!(matches!(
            bus.delivery_summary(&host, identity, start, end).await,
            Err(Error::Denied)
        ));
        assert!(matches!(
            bus.deliveries(&host, identity, start, end, cursor).await,
            Err(Error::Denied)
        ));
    }
    assert!(matches!(
        bus.control_schedule(&host, "revoked", 1, 1, Control::Pause)
            .await,
        Err(Error::Denied)
    ));
    assert!(matches!(
        bus.replay(&host, "revoked", "secret-payload").await,
        Err(Error::Denied)
    ));
    drop(bus);
    let bus = open("journeys");
    let second = bus
        .deliveries(&host, "operator", start, end, cursor)
        .await
        .unwrap();
    assert_eq!(second.len(), 3);
    let rows = first.iter().chain(&second);
    assert_eq!(
        rows.clone()
            .map(|r| &r.receipt)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        35
    );
    for row in rows {
        let rendered = serde_json::to_string(row).unwrap();
        assert!(!rendered.contains("private") && !rendered.contains("secret"));
        assert_eq!(row.state, "outbox");
    }
    assert!(
        bus.deliveries(&host, "operator", start - 1, start, None)
            .await
            .unwrap()
            .is_empty()
    );
    for (from, to, after) in [
        (start, end, Some("bad")),
        (start - 1, start, cursor),
        (0, end, None),
        (end, start, None),
    ] {
        assert!(matches!(
            bus.deliveries(&host, "operator", from, to, after).await,
            Err(Error::Invalid)
        ));
    }
    let db = rusqlite::Connection::open(path).unwrap();
    let denied:i64=db.query_row("SELECT count(*) FROM audit WHERE operation IN ('replay-denied','schedule-denied') AND length(id)=64 AND length(actor)=64",[],|r|r.get(0)).unwrap();
    assert_eq!(denied, 2);
    let empty = bus
        .delivery_summary(&host, "operator", start - 1, start)
        .await
        .unwrap();
    assert_eq!((empty.pending, empty.oldest_pending_age_ms), (0, None));
    assert!(matches!(
        bus.delivery_summary(&host, "operator", 0, end).await,
        Err(Error::Invalid)
    ));
    let summary = bus
        .delivery_summary(&host, "operator", start, end)
        .await
        .unwrap();
    assert_eq!(summary.pending, 35);
    assert_eq!(
        summary.oldest_pending_age_ms,
        Some(summary.observed_ms - first[0].created_ms)
    );
    // Simulate a mix of current worker states in this disposable journal.
    for (row, state) in first.iter().zip(["done", "dead", "ready"]) {
        db.execute(
            "UPDATE deliveries SET state=?1,failures=1 WHERE id=?2",
            rusqlite::params![state, row.receipt],
        )
        .unwrap();
    }
    let summary = bus
        .delivery_summary(&host, "operator", start, end)
        .await
        .unwrap();
    assert_eq!(
        (
            summary.pending,
            summary.retrying,
            summary.done,
            summary.dead
        ),
        (33, 1, 1, 1)
    );
    assert_eq!(
        summary.oldest_pending_age_ms,
        Some(summary.observed_ms - first[2].created_ms)
    );
    db.execute(
        "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<4061)
                INSERT INTO deliveries(id,name,pin,event,created,state,due)
                SELECT printf('%064x',i),'journeys',?1,'{}',?2,'done',?2 FROM n",
        rusqlite::params![first[0].subscription_pin, start],
    )
    .unwrap();
    let full = bus
        .delivery_summary(&host, "operator", start, end)
        .await
        .unwrap();
    assert_eq!(full.done + full.dead + full.pending, 4096);
    db.execute(
        "INSERT INTO deliveries(id,name,pin,event,created,state,due)
                VALUES(printf('%064x',4062),'journeys',?1,'{}',?2,'done',?2)",
        rusqlite::params![first[0].subscription_pin, start],
    )
    .unwrap();
    assert!(matches!(
        bus.delivery_summary(&host, "operator", start, end).await,
        Err(Error::WindowTooLarge)
    ));
}

#[tokio::test]
async fn signed_operational_subscriptions_retain_health_and_reject_untyped_data() {
    use fastgentic_events::{Admission, Journal};
    use fastgentic_host::ResidentHost;
    let root = tempfile::tempdir().unwrap();
    let config = root.path().join("deployment");
    let signals = [
        "release.health",
        "worker.health",
        "evaluation.result",
        "index.refresh",
        "sla.result",
    ];
    let scopes: Vec<_> = signals
        .iter()
        .flat_map(|name| {
            [
                format!("events:emit:{name}"),
                format!("events:inspect:{name}"),
            ]
        })
        .collect();
    fs::write(
        &config,
        json!({"trust_roots":{},"routes":{},"identities":{
            "operator":{"tenant":"local","actor":"producer","scopes":scopes},
            "foreign":{"tenant":"other","actor":"producer","scopes":scopes},
            "reader":{"tenant":"local","actor":"reader","scopes":["events:inspect:release.health"]}
        }})
        .to_string(),
    )
    .unwrap();
    let host = ResidentHost::load(&config).await.unwrap();
    let key = SigningKey::from_bytes(&[21; 32]);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let path = root.path().join("journal");
    let mut correlation = None;
    for name in signals {
        let open = || Journal::open(&path, "local", name, key.verifying_key()).unwrap();
        let mut journal = open();
        let mut plan = json!({"version":1,"tenant":"local","subscription":name,"revision":1,"source":"urn:operator:status","kind":name,"schema":"urn:fastgentic:observation:1","emitter":"producer","consumer":"sink","route":"record","capability":"record","contract":"status.record@1","policy":"local","fields":{"resource_sha256":"text","successful":"boolean","measured_ms":"integer"},"mapping":{"passed":"successful"},"filter":{},"attempts":2,"retry_ms":100,"dead_letter":"review","digest":"a".repeat(64)});
        let mut synthetic = plan.clone();
        let mut schedule: Value =
            serde_json::from_str(include_str!("schedules/flow.json")).unwrap();
        schedule["id"] = json!(name);
        schedule["reference"] = json!("record");
        schedule["input"] =
            json!({"resource_sha256":"b".repeat(64),"successful":true,"measured_ms":1});
        synthetic["schedule"] = schedule;
        let bytes = serde_json::to_vec(&synthetic).unwrap();
        assert!(matches!(
            journal.install(
                &bytes,
                &key.sign(&[b"fastgentic.subscription.v1\0".as_slice(), &bytes].concat())
                    .to_bytes()
            ),
            Err(fastgentic_events::Error::Invalid)
        ));
        let mut install = |plan: &Value| {
            let bytes = serde_json::to_vec(plan).unwrap();
            journal
                .install(
                    &bytes,
                    &key.sign(&[b"fastgentic.subscription.v1\0".as_slice(), &bytes].concat())
                        .to_bytes(),
                )
                .unwrap()
        };
        let pin = install(&plan);
        let mut event = json!({"specversion":"1.0","tenant":"local","type":name,"source":"urn:operator:status","dataschema":plan["schema"],"id":"e","subject":"confidential","correlation":"sensitive","time":"2026-12-20T09:00:00Z","data":{"resource_sha256":"private","successful":false,"measured_ms":now-86400000}});
        assert!(
            journal
                .emit(&host, "operator", event.to_string().as_bytes(), None)
                .await
                .is_err()
        );
        event["data"]["resource_sha256"] = json!("b".repeat(64));
        let Admission::Queued(receipt) = journal
            .emit(&host, "operator", event.to_string().as_bytes(), None)
            .await
            .unwrap()
        else {
            panic!()
        };
        plan["revision"] = json!(2);
        let bytes = serde_json::to_vec(&plan).unwrap();
        journal
            .install(
                &bytes,
                &key.sign(&[b"fastgentic.subscription.v1\0".as_slice(), &bytes].concat())
                    .to_bytes(),
            )
            .unwrap();
        drop(journal);
        let journal = open();
        let read = |who, after| journal.health(&host, who, now - 1000, now + 60000, after, 60000);
        assert!(read("foreign", None).await.is_err());
        assert_eq!(read("reader", None).await.is_ok(), name == "release.health");
        let page = read("operator", None).await.unwrap();
        let [sample] = page.as_slice() else { panic!() };
        assert!(sample.stale && !sample.successful);
        assert_eq!(sample.delivery.receipt, receipt);
        assert_eq!(sample.delivery.subscription_pin, pin);
        assert_eq!(sample.kind, name);
        assert_eq!(
            &sample.correlation_sha256,
            correlation.get_or_insert(sample.correlation_sha256.clone())
        );
        let raw = serde_json::to_string(&sample).unwrap();
        assert!(!raw.contains("confidential") && !raw.contains("sensitive"));
        assert!(read("operator", Some(&receipt)).await.unwrap().is_empty());
    }
}
