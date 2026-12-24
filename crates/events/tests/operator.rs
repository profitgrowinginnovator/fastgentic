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
}
