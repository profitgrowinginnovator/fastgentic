//! Test-only operator and webhook keys. The installed factory signs each isolated
//! deployment. No external event producer, supplier, or production grants are used.
use ed25519_dalek::{Signer, SigningKey};
use fastgentic_events::{Admission, Error, Journal};
use fastgentic_host::{HostOperation, ResidentHost};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

struct Service(std::process::Child);
impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn launch(dir: &Path, assets: &Path, name: &str, port: u16) -> Service {
    let cli = fs::canonicalize(env::var_os("FASTGENTIC_TEST_CLI").unwrap()).unwrap();
    let ready = dir.join(format!("{name}.ready"));
    let descriptor = dir.join(format!("{name}.json"));
    fs::write(
        &descriptor,
        json!({"schema_version":1,"session":dir,"assets":assets,
        "config":assets.join(format!("services/{name}.json")),"runtime":cli,"service":name,
        "ports":{"factory":1,"website":2,"peer":port},"ready_file":ready})
        .to_string(),
    )
    .unwrap();
    let mut child = Service(
        Command::new(cli)
            .env_clear()
            .arg("demo-service")
            .arg(descriptor)
            .current_dir(dir)
            .spawn()
            .unwrap(),
    );
    let start = Instant::now();
    while !ready.exists() && start.elapsed() < Duration::from_secs(180) {
        if let Some(status) = child.0.try_wait().unwrap() {
            panic!("{name} failed {status}");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(read(&ready)["ready"], true);
    child
}

#[tokio::test]
#[ignore = "requires FASTGENTIC_TEST_CLI and FASTGENTIC_WORKSPACE_PACKAGES containing freshly built network and travel packages"]
async fn signed_events_reach_one_pending_decision_per_case() {
    let packages = fs::canonicalize(env::var_os("FASTGENTIC_WORKSPACE_PACKAGES").unwrap()).unwrap();
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let signer = SigningKey::from_bytes(&[33; 32]);
    let sender = SigningKey::from_bytes(&[44; 32]);
    let sign = |key: &SigningKey, domain: &[u8], bytes: &[u8]| {
        key.sign(&[domain, bytes].concat()).to_bytes()
    };
    for (name, route, case, id, kind) in [
        ("network", "optical", "NOC42", "INC-1042", "network.alert"),
        (
            "travel",
            "journey",
            "FG101",
            "FG101-journey",
            "travel.disruption",
        ),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        let assets = packages.join(name);
        let socket = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        drop(launch(&dir, &assets, "factory", port));
        drop(socket);
        let _peer = launch(&dir, &assets, "peer", port);
        let project = dir.join("workspace/project");
        let deployment = project.join("deployment.json");
        let mut profile = read(&deployment);
        let subscription = format!("{name}-cases");
        let permission = format!("events:consume:{subscription}");
        let decisions = read(&examples.join(name).join("decisions.json"));
        let mut grants = decisions["capabilities"][route]["permissions"]
            .as_array()
            .unwrap()
            .clone();
        let connect = json!(format!("tcp:connect:127.0.0.1:{port}"));
        assert!(
            profile["identities"]["alex_morgan"]["scopes"]
                .as_array()
                .unwrap()
                .contains(&connect)
        );
        grants.push(connect);
        grants.push(json!(format!("invoke:{route}")));
        grants.push(json!(permission));
        profile["identities"]["consumer"] = json!({
            "actor":"case_ingress","tenant":"local","scopes":grants
        });
        let operator = project.join("event-test.json");
        fs::write(&operator, profile.to_string()).unwrap();
        let host = ResidentHost::load(&operator).await.unwrap();
        assert_eq!(
            host.authorize_event("consumer", "local", &permission)
                .await
                .unwrap(),
            "case_ingress"
        );
        for (identity, tenant, scope) in [
            ("alex_morgan", "local", permission.as_str()),
            ("consumer", "foreign", permission.as_str()),
            ("consumer", "local", "events:consume:other-cases"),
        ] {
            assert!(host.authorize_event(identity, tenant, scope).await.is_err());
        }
        let config = read(&examples.join(name).join("webchat.json"));
        for migration in config["deployment"]["record_migrations"]
            .as_array()
            .unwrap()
        {
            let input = serde_json::to_vec(&json!({"records":migration,"arguments":{}})).unwrap();
            host.dispatch_provider(
                "operator",
                HostOperation::Run {
                    route: "sql".into(),
                    contract: "local.sql@1".into(),
                    input,
                    idempotency_key: None,
                },
                "fs:sql",
            )
            .await
            .unwrap();
        }
        let digest = hex::encode(Sha256::digest(
            fs::read(project.join(format!("{name}.wasm"))).unwrap(),
        ));
        let source = format!("urn:synthetic:{name}");
        let schema = format!("{source}:1");
        let plan=json!({"version":1,"tenant":"local","subscription":subscription,"revision":1,
            "source":source,"kind":kind,"schema":schema,"emitter":"fixture","consumer":"consumer",
            "route":route,"capability":route,"contract":format!("{name}.{route}@1"),"policy":"local",
            "digest":digest,"fields":{"case_id":"text","event_id":"text","confirmed":"boolean"},
            "mapping":{"case_id":"case_id","event_id":"event_id"},"filter":{"confirmed":true},
            "order_by":"case_id","attempts":3,"retry_ms":100,"dead_letter":format!("{name}-failed"),
            "webhook_public_key":hex::encode(sender.verifying_key().as_bytes())}).to_string();
        let open = || {
            Journal::open(
                &dir.join("events.sqlite"),
                "local",
                &subscription,
                signer.verifying_key(),
            )
            .unwrap()
        };
        let mut journal = open();
        journal
            .install(
                plan.as_bytes(),
                &sign(&signer, b"fastgentic.subscription.v1\0", plan.as_bytes()),
            )
            .unwrap();
        let event = json!({"specversion":"1.0","tenant":"local","source":source,"type":kind,"dataschema":schema,
            "id":id,"subject":case,"correlation":case,"time":"2026-12-20T09:00:00Z",
            "data":{"case_id":case,"event_id":id,"confirmed":true}});
        let deliver = |j: &mut Journal, v: &Value| {
            let body = v.to_string();
            j.webhook(
                body.as_bytes(),
                &sign(&sender, b"fastgentic.webhook.v1\0", body.as_bytes()),
            )
        };
        assert!(matches!(
            journal.webhook(event.to_string().as_bytes(), &[0; 64]),
            Err(Error::Denied)
        ));
        let mut invalid = event.clone();
        invalid["tenant"] = json!("foreign");
        assert!(matches!(
            deliver(&mut journal, &invalid),
            Err(Error::Denied)
        ));
        let mut filtered = event.clone();
        filtered["data"]["confirmed"] = json!(false);
        assert!(matches!(
            deliver(&mut journal, &filtered),
            Err(Error::Filtered)
        ));
        let Admission::Queued(key) = deliver(&mut journal, &event).unwrap() else {
            panic!("expected new event")
        };
        drop(journal);
        let mut journal = open();
        assert_eq!(
            deliver(&mut journal, &event).unwrap(),
            Admission::Duplicate(key.clone())
        );
        let mut collision = event.clone();
        collision["subject"] = json!("unrelated");
        assert!(matches!(
            deliver(&mut journal, &collision),
            Err(Error::Conflict)
        ));
        assert!(journal.transfer_local().unwrap());
        assert!(!journal.transfer_local().unwrap());
        let start = Instant::now();
        let mut result = journal.step(&host).await.unwrap().unwrap();
        for _ in 0..16 {
            assert_eq!(result.failures, 0, "{result:?}");
            if result.state != "ready" {
                break;
            }
            result = journal.step(&host).await.unwrap().unwrap();
        }
        assert_eq!(result.state, "waiting", "{result:?}");
        assert_eq!(result.execution, Some(format!("evt-{key}")));
        drop(journal);
        let mut journal = open();
        assert_eq!(
            deliver(&mut journal, &event).unwrap(),
            Admission::Duplicate(key.clone())
        );
        assert!(!journal.transfer_local().unwrap());
        let db = rusqlite::Connection::open_with_flags(
            project.join("historystate/executions.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let rows: (i64, String, String) = db.query_row(
            "SELECT count(*),json_extract(record,'$.subscription'),json_extract(record,'$.actor') FROM executions WHERE status='Waiting'",
            [], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?))
        ).unwrap();
        assert_eq!(
            rows,
            (1, format!("decide_{route}"), "case_ingress".to_owned())
        );
        eprintln!("{name} {digest} waiting in {:?}", start.elapsed());
    }
}
