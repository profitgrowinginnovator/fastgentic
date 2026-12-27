use ed25519_dalek::{Signer, SigningKey};
use fastgentic_host::{HostOperation, ResidentHost};
use fastgentic_kernel::artifact::digest;
use fastgentic_policy::*;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}
fn key() -> SigningKey {
    let mut b = [0; 32];
    getrandom::fill(&mut b).unwrap();
    SigningKey::from_bytes(&b)
}
fn public(key: &SigningKey) -> String {
    hex::encode(key.verifying_key().to_bytes())
}
fn signed(key: &SigningKey, doc: &Value) -> Value {
    let text = doc.to_string();
    json!({"signature":hex::encode(key.sign(&signing_message(&text)).to_bytes()),"document":text})
}
fn resource(op: &str, target: &str) -> Value {
    json!({"tenant":"local","owner":"developer","class":"private","operation":op,"target":target})
}
fn profile() -> Value {
    json!({"schema":1,"revision":1,"expires":now()+1200,
 "actors":[{"tenant":"local","id":"developer","kind":"human","roles":["reader"]},{"tenant":"local","id":"store","kind":"service","roles":["system"]},{"tenant":"local","id":"helper","kind":"agent","delegator":"developer","roles":["reader"]}],
 "resources":[resource("read","cases")],
 "policies":[r#"permit(principal, action, resource) when {principal.roles.contains("reader") && principal == Actor::"developer" && resource.owner == "developer" && resource.class == "private"};"#]})
}
fn check() -> Check {
    Check {
        tenant: "local".into(),
        actor: "developer".into(),
        action: "read".into(),
        resource: "cases".into(),
        application: digest(b"app"),
        execution: "case-id".into(),
        input_digest: digest(b"row"),
    }
}
fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}
#[test]
fn scoped_and_reversible() {
    let k = key();
    let mut d = profile();
    let audit = Arc::new(Mutex::new(Vec::new()));
    let sink = audit.clone();
    let make = |d: &Value| bytes(&signed(&k, d));
    let engine = Engine::new(&public(&k), 1, &make(&d), move |s| {
        sink.lock().unwrap().push(s.to_owned());
        true
    })
    .unwrap();
    let c = check();
    assert!(engine.permit(&c));
    assert!(engine.simulate(&c));
    for actor in ["helper", "store", "unknown"] {
        let mut q = c.clone();
        q.actor = actor.into();
        assert!(!engine.permit(&q));
    }
    let mut other = c.clone();
    other.tenant = "elsewhere".into();
    assert!(!engine.permit(&other));
    assert!(engine.activate(&make(&d)).is_err());
    d["revision"] = json!(2);
    d["policies"] = json!(["permit(principal,action,resource) when { principal.nonexistent };"]);
    assert!(engine.activate(&make(&d)).is_err());
    assert!(engine.permit(&c));
    d["policies"] = json!(["forbid(principal,action,resource);"]);
    let mut tampered = signed(&k, &d);
    tampered["document"] = json!("{}");
    assert!(engine.activate(&bytes(&tampered)).is_err());
    engine.activate(&make(&d)).unwrap();
    assert!(!engine.permit(&c));
    let mut rollback = profile();
    rollback["revision"] = json!(3);
    rollback["resources"][0]["inputs"] = json!([c.input_digest]);
    rollback["resources"][0]["application"] = json!(c.application);
    engine.activate(&make(&rollback)).unwrap();
    assert!(engine.permit(&c));
    let mut wrong = c.clone();
    wrong.input_digest = digest(b"wrong");
    assert!(!engine.permit(&wrong));
    wrong = c.clone();
    wrong.application = digest(b"different");
    assert!(!engine.permit(&wrong));
    let start = Instant::now();
    for _ in 0..200 {
        assert!(engine.permit(&c))
    }
    println!(
        "200 scoped decisions including memory audit in {:?}",
        start.elapsed()
    );
    let lines = audit.lock().unwrap().join("\n");
    assert!(
        !lines.contains("developer") && !lines.contains("case-id") && lines.contains("constraint")
    );
    assert!(
        !Engine::new(&public(&k), 1, &make(&d), |_| false)
            .unwrap()
            .permit(&c)
    );
    assert!(
        !Engine::new(&public(&k), 1, &make(&rollback), |_| false)
            .unwrap()
            .permit(&c)
    );
}
#[test]
fn approval_is_independent_and_pinned() {
    let root = key();
    let person = key();
    let mut d = profile();
    d["resources"][0]["operation"] = json!("dispatch");
    d["resources"][0]["approval"] = json!(true);
    d["actors"].as_array_mut().unwrap().push(json!({"tenant":"local","id":"reviewer","roles":["approver"],"kind":"human","approval_key":public(&person)}));
    let mut env = signed(&root, &d);
    let c = Check {
        action: "dispatch".into(),
        ..check()
    };
    let open = |v: &Value| Engine::new(&public(&root), 1, &bytes(v), |_| true);
    assert!(!open(&env).unwrap().permit(&c));
    let sign = |doc: &Value, name: &str| {
        let pin = digest(doc.to_string().as_bytes());
        let request = request_digest(&c);
        let expires = now() + 100;
        json!({"request":request,"tenant":"local","approver":name,"expires":expires,"signature":hex::encode(person.sign(&approval_message(&pin,"local",name,&request,expires)).to_bytes())})
    };
    env["approvals"] = json!([sign(&d, "reviewer")]);
    let engine = open(&env).unwrap();
    assert!(engine.permit(&c));
    let mut changed = c.clone();
    changed.input_digest = digest(b"new");
    assert!(!engine.permit(&changed));
    changed = c.clone();
    changed.execution.push('2');
    assert!(!engine.permit(&changed));
    d["revision"] = json!(2);
    let mut stale = signed(&root, &d);
    stale["approvals"] = env["approvals"].clone();
    assert!(open(&stale).is_err());
    d["actors"].as_array_mut().unwrap().pop();
    d["actors"][0]["roles"] = json!(["reader", "approver"]);
    d["actors"][0]["approval_key"] = json!(public(&person));
    let mut same = signed(&root, &d);
    same["approvals"] = json!([sign(&d, "developer")]);
    assert!(!open(&same).unwrap().permit(&c));
}
#[tokio::test]
async fn host_and_events() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deployment.json");
    let token = digest(dir.path().as_os_str().as_encoded_bytes());
    let d = json!({"authorization_required":true,"trust_roots":{},"routes":{},"identities":{
 "service":{"tenant":"local","actor":"store","scopes":["events:emit:cases","events:replay:cases"]},
 "caller":{"tenant":"local","actor":"developer","scopes":["platform:metrics"],"bearer_sha256":digest(token.as_bytes()),"expires_unix_ms":(now()+300)*1000}}});
    fs::write(&path, bytes(&d)).unwrap();
    assert!(ResidentHost::load(&path).await.is_err());
    let root = key();
    let mut policy = profile();
    policy["resources"] = json!([
        resource("metrics", "platform"),
        resource("event", "events:emit:cases")
    ]);
    policy["policies"] = json!(["permit(principal,action,resource);"]);
    let engine = Arc::new(
        Engine::new(&public(&root), 1, &bytes(&signed(&root, &policy)), |_| true).unwrap(),
    );
    let host = ResidentHost::load_governed(&path, None, engine.clone())
        .await
        .unwrap();
    host.metrics_bearer(&token, None, |_| Ok(())).await.unwrap();
    host.authorize_event("service", "local", "events:emit:cases")
        .await
        .unwrap();
    assert!(
        host.authorize_event("service", "local", "events:replay:cases")
            .await
            .is_err()
    );
    assert!(
        host.authorize_event("service", "other", "events:emit:cases")
            .await
            .is_err()
    );
    policy["revision"] = json!(2);
    policy["policies"] = json!(["forbid(principal,action,resource);"]);
    engine.activate(&bytes(&signed(&root, &policy))).unwrap();
    assert!(host.metrics_bearer(&token, None, |_| Ok(())).await.is_err());
    assert!(
        host.authorize_event("service", "local", "events:emit:cases")
            .await
            .is_err()
    );
}

fn prepare(dir: &Path) {
    let kit = PathBuf::from(env::var_os("REPLAY_KIT").unwrap());
    for line in include_str!("../../oidc/tests/signed.sha256").lines() {
        let (pin, relative) = line.split_once("  ").unwrap();
        let bytes = fs::read(kit.join(relative)).unwrap();
        assert_eq!(digest(&bytes), pin);
        let path = dir.join(relative.strip_prefix("seed/").unwrap_or(relative));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    fs::create_dir_all(dir.join("state/executions")).unwrap();
    fs::create_dir_all(dir.join("state/business")).unwrap();
    fs::rename(
        dir.join("business.sqlite"),
        dir.join("state/business/business.sqlite"),
    )
    .unwrap();
    let mut d: Value =
        serde_json::from_slice(&fs::read(dir.join("deployment.template.json")).unwrap()).unwrap();
    d["routes"]
        .as_object_mut()
        .unwrap()
        .retain(|route, _| matches!(route.as_str(), "open_case" | "sql" | "execution-store"));
    d["identities"]["caller"]["scopes"] = json!([
        "invoke:open_case",
        "invoke:sql",
        "fs:sql",
        "sql:confirm_open",
        "sql:open_case"
    ]);

    d["authorization_required"] = json!(true);
    fs::write(dir.join("deployment.json"), bytes(&d)).unwrap();
}
#[tokio::test]
#[ignore = "signed RD-3 replay fixture"]
async fn signed_effect() {
    let dir = tempfile::tempdir().unwrap();
    prepare(dir.path());
    let k = key();
    let mut d = profile();
    d["actors"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"@registry","tenant":"local","kind":"service","roles":[]}));
    let pairs = [
        ("deploy", "open_case"),
        ("deploy", "sql"),
        ("deploy", "execution-store"),
        ("invoke", "open_case"),
        ("discover", "open_case"),
        ("create", "open_case"),
        ("resume", "open_case"),
        ("read", "open_case"),
        ("export", "open_case"),
        ("gateway:invoke", "open_case"),
        ("gateway:resume", "execution"),
        ("invoke", "execution-store"),
        ("dispatch", "sql"),
        ("effect", "sql"),
    ];
    d["resources"] = Value::Array(pairs.iter().map(|(o, t)| resource(o, t)).collect());
    let activate = |d: &Value, revision: u64, deny: &str| {
        let mut doc = d.clone();
        doc["revision"] = json!(revision);
        doc["policies"] = json!([
            "permit(principal,action,resource);",
            format!("forbid(principal,action,resource) when {{ context.operation == {deny:?} }};")
        ]);
        bytes(&signed(&k, &doc))
    };
    let engine = Arc::new(
        Engine::new(&public(&k), 1, &activate(&d, 1, "effect"), |line| {
            if !line.contains("\"allow\":true") {
                println!("{line}")
            }
            true
        })
        .unwrap(),
    );
    let probe = Check {
        action: "effect".into(),
        resource: "sql".into(),
        ..check()
    };
    assert!(!engine.permit(&probe));
    let allowed = Engine::new(&public(&k), 1, &activate(&d, 2, "none"), |_| true).unwrap();
    assert!(allowed.permit(&probe));
    // Deterministic activation between journal admission and provider invocation.
    struct RevokeAfterAdmission {
        engine: Arc<Engine>,
        update: Mutex<Option<Vec<u8>>>,
        denied: std::sync::atomic::AtomicBool,
    }
    use std::sync::atomic::Ordering;
    impl AccessPolicy for RevokeAfterAdmission {
        fn permit(&self, c: &Check) -> bool {
            let result = self.engine.permit(c);
            if c.action == "dispatch" {
                if !result {
                    self.denied.store(true, Ordering::SeqCst);
                } else if let Some(profile) = self.update.lock().unwrap().take() {
                    self.engine.activate(&profile).unwrap();
                }
            }
            result
        }
    }
    let gate = Arc::new(RevokeAfterAdmission {
        engine: engine.clone(),
        update: Mutex::new(None),
        denied: false.into(),
    });
    let host = ResidentHost::load_governed(&dir.path().join("deployment.json"), None, gate.clone())
        .await
        .unwrap();
    let op = |id: &str| HostOperation::Run {
        route: "open_case".into(),
        contract: "travel.open_case@1".into(),
        input: bytes(&json!({"case_id":id,"original_flight":"FG101","preference":"Evening"})),
        idempotency_key: Some(id.into()),
    };
    let count = || {
        rusqlite::Connection::open(dir.path().join("state/business/business.sqlite"))
            .unwrap()
            .query_row(
                "SELECT count(*) FROM disruption WHERE case_id IN ('PC5A','PC5B','PC5C','PC5D')",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap()
    };
    assert_eq!(count(), 0);
    let denied = host.dispatch("caller", op("PC5A")).await;
    if let Ok(v) = denied {
        assert_ne!(
            serde_json::from_slice::<Value>(&v).unwrap()["status"],
            "completed"
        );
    }
    assert_eq!(count(), 0);
    engine.activate(&activate(&d, 2, "none")).unwrap();
    let receipt = host.dispatch("caller", op("PC5B")).await.unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&receipt).unwrap()["status"],
        "completed"
    );
    assert_eq!(count(), 1);
    engine.activate(&activate(&d, 3, "read")).unwrap();
    assert!(host.dispatch("caller", op("PC5B")).await.is_err());
    engine.activate(&activate(&d, 4, "none")).unwrap();
    assert_eq!(host.dispatch("caller", op("PC5B")).await.unwrap(), receipt);
    assert_eq!(count(), 1);
    println!("denied SQL rows 0, authorized rows 1, receipt revoked and restored without replay");
    engine.activate(&activate(&d, 5, "resume")).unwrap();
    assert!(
        host.dispatch("caller", op("PC5C"))
            .await
            .unwrap_err()
            .contains("Denied")
    );
    let saved = || async {
        serde_json::from_slice::<Value>(&host.dispatch("caller", op("PC5C")).await.unwrap())
            .unwrap()
    };
    let before = saved().await;
    let resume = HostOperation::Resume {
        execution: before["execution"].as_str().unwrap().to_string(),
        expected_revision: before["revision"].as_u64(),
    };
    assert!(
        host.dispatch("caller", resume)
            .await
            .unwrap_err()
            .contains("Denied")
    );
    assert_eq!(before, saved().await);
    assert_eq!(count(), 1);
    engine.activate(&activate(&d, 6, "none")).unwrap();
    *gate.update.lock().unwrap() = Some(activate(&d, 7, "dispatch"));
    let _ = host.dispatch("caller", op("PC5D")).await;
    assert!(gate.denied.load(Ordering::SeqCst));
    assert_eq!(count(), 1);
    println!("denied resume preserved revision and dispatch revocation prevented the queued write");
}

#[tokio::test]
async fn gateway_operations_must_reach_policy_before_execution() {
    use HostOperation::*;
    use fastgentic_host::{
        ConversationMessageQuery, ConversationQuery, ConversationTurnInput, PresentationActionQuery,
    };
    let operations = [
        Run {
            route: "work".into(),
            contract: "v1".into(),
            input: b"{}".to_vec(),
            idempotency_key: None,
        },
        RecordPage {
            route: "work".into(),
            contract: "v1".into(),
            digest: digest(b"work"),
            after: 0,
        },
        Resume {
            execution: "id".into(),
            expected_revision: None,
        },
        Status {
            execution: "id".into(),
        },
        Presentation {
            execution: "id".into(),
        },
        PresentationAction(PresentationActionQuery {
            execution: "id".into(),
            reference: digest(b"ref"),
            text: None,
        }),
        PresentationActions {
            execution: "id".into(),
        },
        Conversation(ConversationQuery {
            conversation: "id".into(),
            after: None,
        }),
        ConversationMessage(ConversationMessageQuery {
            conversation: "id".into(),
            reference: "ref".into(),
        }),
        ConversationTurn {
            query: ConversationTurnInput {
                conversation: "id".into(),
                alias: "alias".into(),
                key: "key".into(),
                input: json!({}),
            },
            route: "work".into(),
            contract: "v1".into(),
        },
        ExecutionState {
            execution: "id".into(),
            after: None,
        },
        ExecutionTransitions {
            execution: "id".into(),
            after: None,
            include_presentation: false,
        },
        Deliver {
            execution: "id".into(),
            revision: 1,
            subscription: "decision".into(),
            event_id: "event".into(),
            payload: "{}".into(),
        },
        Cancel {
            execution: "id".into(),
            revision: 1,
        },
    ];
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deployment.json");
    let token = "pc05-matrix-test";
    fs::write(&path,bytes(&json!({"authorization_required":true,"trust_roots":{},"routes":{},"identities":{"caller":{"actor":"developer","tenant":"local","scopes":["invoke:work"],"bearer_sha256":digest(token.as_bytes()),"expires_unix_ms":(now()+300)*1000}}}))).unwrap();
    let k = key();
    let mut d = profile();
    d["resources"] = Value::Array(
        operations
            .iter()
            .map(|op| {
                let (name, target) = fastgentic_host::gateway_access(op);
                resource(&format!("gateway:{name}"), target)
            })
            .collect(),
    );
    d["policies"] = json!(["forbid(principal,action,resource);"]);
    let audit = Arc::new(Mutex::new(Vec::new()));
    let sink = audit.clone();
    let engine = Engine::new(&public(&k), 1, &bytes(&signed(&k, &d)), move |line| {
        sink.lock().unwrap().push(line.to_owned());
        true
    })
    .unwrap();
    let host = ResidentHost::load_governed(&path, None, Arc::new(engine))
        .await
        .unwrap();
    for operation in operations {
        assert_eq!(
            host.dispatch_bearer(token, None, operation, |_| Ok(()))
                .await
                .unwrap_err(),
            "operation denied"
        );
    }
    let records = audit.lock().unwrap();
    assert_eq!(records.len(), 14);
    assert!(records.iter().all(|s| s.contains("\"reason\":\"deny\"")));
}

#[allow(dead_code)]
#[path = "../../kernel/tests/profile_support/mod.rs"]
mod fixtures;

#[tokio::test]
#[ignore = "retained invoice app from PC-01"]
async fn signed_invoice_direct_invocation() {
    use fastgentic_kernel::contracts::{ErrorCode, StepResult};
    let app = fs::read(fixtures::root().join("target/pr-06/application/application.wasm")).unwrap();
    assert_eq!(
        digest(&app),
        "d0fc37bd40e2339f0595d90560311999605c9e29de68b0aa60c9875d3366e3d4"
    );
    let root = key();
    let input = bytes(&json!({"approved":true}));
    let mut doc = json!({"revision":1,"expires":now()+300,"schema":1,
 "actors":[{"id":"@registry","kind":"service","tenant":"acme","roles":["deploy"]},{"id":"alice","kind":"human","tenant":"acme","roles":["finance"]}],
 "resources":[{"tenant":"acme","owner":"alice","target":"validate","operation":"deploy","class":"deploy","application":digest(&app)},{"tenant":"acme","owner":"alice","target":"validate","operation":"invoke","class":"finance","application":digest(&app),"inputs":[digest(&input)]}],
 "policies":[r#"permit(principal,action,resource) when {principal.roles.contains(resource.class)};"#]});
    let engine =
        Arc::new(Engine::new(&public(&root), 1, &bytes(&signed(&root, &doc)), |_| true).unwrap());
    let kernel = fixtures::kernel().governed(engine.clone());
    fixtures::register_contract(
        &kernel,
        "validate",
        "invoice.validate@1".into(),
        &app,
        &[],
        None,
    )
    .await;
    let baseline = fastgentic_kernel::artifact::Manifest {
        schema: 1,
        abi: fastgentic_kernel::contracts::ABI.into(),
        sha256: digest(&app),
        tenant: "acme".into(),
        capability: "validate".into(),
        contract: "invoice.validate@1".into(),
        max_grants: Default::default(),
        valid_until_unix_ms: fixtures::EXP,
    };
    let changes = [("validate".into(), baseline, digest(&app))];
    kernel
        .activate_applications(&changes, vec![])
        .await
        .unwrap();
    let invoke = |v| {
        kernel.invoke(
            fixtures::actor("validate", &[]),
            "validate".into(),
            "invoice.validate@1".into(),
            "case".into(),
            v,
            Default::default(),
        )
    };
    assert!(matches!(
        invoke(input.clone()).await,
        StepResult::Completed(_)
    ));
    assert!(
        matches!(invoke(bytes(&json!({"approved":false}))).await,StepResult::Failed(f) if f.code==ErrorCode::Denied)
    );
    doc["revision"] = json!(2);
    doc["policies"] = json!(["forbid(principal,action,resource);"]);
    engine.activate(&bytes(&signed(&root, &doc))).unwrap();
    assert!(matches!(invoke(input).await,StepResult::Failed(f) if f.code==ErrorCode::Denied));
    assert!(
        kernel
            .activate_applications(&changes, vec![])
            .await
            .is_err()
    );
}

#[test]
fn delegated_and_human_surfaces() {
    let root = key();
    let mut d = profile();
    let operations = [
        "authenticate",
        "effect",
        "dispatch",
        "delegate",
        "deliver",
        "gateway:presentation-action",
        "gateway:conversation-turn",
        "resume",
        "export",
        "consume",
        "deploy",
    ];
    d["resources"] = Value::Array(
        operations
            .into_iter()
            .map(|op| {
                resource(
                    op,
                    if op == "authenticate" {
                        "human"
                    } else {
                        "work"
                    },
                )
            })
            .collect(),
    );
    d["policies"] = json!(["permit(principal,action,resource);"]);
    let engine = Engine::new(&public(&root), 1, &bytes(&signed(&root, &d)), |_| true).unwrap();
    let request = |op: &str, actor: &str| Check {
        actor: actor.into(),
        action: op.into(),
        resource: if op == "authenticate" {
            "human"
        } else {
            "work"
        }
        .into(),
        ..check()
    };
    for op in [
        "deliver",
        "gateway:presentation-action",
        "gateway:conversation-turn",
        "authenticate",
    ] {
        assert!(engine.permit(&request(op, "developer")));
        assert!(!engine.permit(&request(op, "helper")));
        assert!(!engine.permit(&request(op, "store")));
    }
    for op in [
        "effect", "dispatch", "delegate", "resume", "export", "consume",
    ] {
        assert!(engine.permit(&request(op, "helper")));
    }
    d["revision"] = json!(2);
    d["policies"] =
        json!([r#"permit(principal,action,resource) when {principal.kind == "agent"};"#]);
    engine.activate(&bytes(&signed(&root, &d))).unwrap();
    for op in [
        "effect", "dispatch", "delegate", "resume", "export", "consume",
    ] {
        assert!(!engine.permit(&request(op, "helper")));
    }
    d["revision"] = json!(3);
    d["actors"][2]["delegator"] = json!("store");
    assert!(engine.activate(&bytes(&signed(&root, &d))).is_err());
}

#[test]
fn simulate_cli_validates_trust_and_never_dispatches() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("policy.json");
    let root = key();
    let mut config = json!({"public_key":public(&root),"minimum_revision":1,"envelope":signed(&root,&profile())});
    let run = |config: &Value| {
        fs::write(&path, bytes(config)).unwrap();
        let mut proc = Command::new(env!("CARGO_BIN_EXE_fastgentic-policy"))
            .arg("simulate")
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        proc.stdin
            .take()
            .unwrap()
            .write_all(&serde_json::to_vec(&check()).unwrap())
            .unwrap();
        proc.wait_with_output().unwrap()
    };
    let result = run(&config);
    assert!(result.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap(),
        json!({"allow":true,"simulation":true,"request":request_digest(&check())})
    );
    config["minimum_revision"] = json!(2);
    assert!(!run(&config).status.success());
    config["public_key"] = json!(public(&key()));
    config["minimum_revision"] = json!(1);
    assert!(!run(&config).status.success());
}

#[test]
fn installed_operator_floor_survives_restarts_and_rejects_replacement() {
    let owner = key();
    let directory = tempfile::tempdir().unwrap();
    let dir = directory.path();
    let first = profile();
    let mut next = first.clone();
    next["revision"] = json!(2);
    let config = |k: &SigningKey, d: &Value| json!({"public_key":public(k),"minimum_revision":1,"envelope":signed(k,d)});
    let load = |k: &SigningKey, d: &Value| serde_json::from_value::<Profile>(config(k, d)).unwrap();
    assert!(load(&owner, &first).open_pinned(dir).is_err());
    let source = dir.join("candidate.json");
    fs::write(&source, bytes(&config(&owner, &first))).unwrap();
    let install = std::process::Command::new(env!("CARGO_BIN_EXE_fastgentic-policy"))
        .arg("install-floor")
        .arg(&source)
        .arg(dir)
        .arg("0")
        .output()
        .unwrap();
    assert!(install.status.success());
    assert!(load(&owner, &first).open_pinned(dir).is_ok());
    assert!(load(&owner, &next).open_pinned(dir).is_err());
    assert!(load(&key(), &next).install_floor(dir, 1).is_err());
    assert!(load(&owner, &next).install_floor(dir, 0).is_err());
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("install.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    assert!(load(&owner, &next).install_floor(dir, 1).is_err());
    drop(lock);
    fs::write(dir.join("install.partial"), b"interrupted").unwrap();
    assert!(load(&owner, &first).open_pinned(dir).is_ok());
    assert_eq!(load(&owner, &next).install_floor(dir, 1).unwrap(), 2);
    assert!(load(&owner, &first).open_pinned(dir).is_err());
    assert!(load(&owner, &first).install_floor(dir, 2).is_err());
    assert!(load(&owner, &next).open_pinned(dir).is_ok());
    next["expires"] = json!(now() + 7200);
    assert!(load(&owner, &next).open_pinned(dir).is_err());
    fs::write(dir.join("current.json"), b"corrupt").unwrap();
    assert!(load(&owner, &first).install_floor(dir, 0).is_err());
    assert!(load(&owner, &next).open_pinned(dir).is_err());
}

#[test]
fn signed_evidence_requires_current_bytes_and_exact_delegation() {
    let k = key();
    let base = tempfile::tempdir().unwrap();
    let dir = base.path().join(digest(b"local"));
    fs::create_dir(&dir).unwrap();
    let load = |d: &Value| {
        serde_json::from_value::<Profile>(json!({
        "minimum_revision":1,"public_key":public(&k),"envelope":signed(&k,d),"evidence_root":base.path()
    })).unwrap().engine()
    };
    for (target, source, summary) in [
        ("title", include_bytes!("../../../examples/house-buying/buyerlegal/documents/original.docx").as_slice(),
         b"Fictional draft contract FG-CONV-001. 18 Willow Avenue. Inspection period: ten working days.".as_slice()),
        ("completion", include_bytes!("../../../examples/house-buying/signing/documents/original.pmd"),
         include_bytes!("../../../examples/house-buying/signing/documents/original.md")),
        ("fare", include_bytes!("../../../examples/travel/approval/travel-fares.txt"), b"TRAVEL-4.2"),
    ] {
        let mut d = profile();
        let c = Check {
            actor: "helper".into(),
            action: "dispatch".into(),
            resource: target.into(),
            ..check()
        };
        let owner = Check {
            actor: "developer".into(),
            ..c.clone()
        };
        let binding = |q: &Check| json!({"request":request_digest(q),"original":digest(source),"extraction":digest(summary)});
        d["policies"] = json!(["permit(principal,action,resource);"]);
        d["resources"][0] = resource("dispatch", target);
        d["resources"][0]["application"] = json!(c.application);
        d["resources"][0]["inputs"] = json!([c.input_digest]);
        d["resources"][0]["evidence"] = json!([binding(&owner), binding(&c)]);
        let original = dir.join(digest(source));
        let extraction = dir.join(digest(summary));
        assert!(Engine::new(&public(&k), 1, &bytes(&signed(&k, &d)), |_| true).is_err());
        let engine = load(&d).unwrap();
        assert!(!engine.simulate(&c));
        let floor = tempfile::tempdir().unwrap();
        let input = tempfile::tempdir().unwrap();
        let src = input.path().join("original");
        let txt = input.path().join("extraction");
        let candidate = |doc: &Value| {
            serde_json::from_value::<Profile>(json!({
            "minimum_revision":1,"public_key":public(&k),"envelope":signed(&k,doc),"evidence_root":base.path()
        })).unwrap()
        };
        let stage = |q: &Check| candidate(&d).stage_evidence(floor.path(), q, &src, &txt);
        fs::write(&src, source).unwrap();
        fs::write(&txt, summary).unwrap();
        assert!(stage(&c).is_err());
        candidate(&d).install_floor(floor.path(), 0).unwrap();
        assert!(
            stage(&Check {
                tenant: "other".into(),
                ..c.clone()
            })
            .is_err()
        );
        fs::write(&txt, b"altered").unwrap();
        assert!(stage(&c).is_err());
        assert!(!original.exists() && !extraction.exists());
        fs::write(&txt, summary).unwrap();
        fs::write(&original, b"partial").unwrap();
        assert!(stage(&c).is_err());
        assert_eq!(fs::read(&original).unwrap(), b"partial");
        assert!(!extraction.exists());
        fs::remove_file(&original).unwrap();
        let profile_path=input.path().join("selected.json");
        fs::write(&profile_path,bytes(&json!({"minimum_revision":1,"public_key":public(&k),"envelope":signed(&k,&d),"evidence_root":base.path()}))).unwrap();
        let request_file=input.path().join("request.json");
        fs::write(&request_file,serde_json::to_vec(&c).unwrap()).unwrap();
        let result=std::process::Command::new(env!("CARGO_BIN_EXE_fastgentic-policy"))
            .arg("stage-evidence").args([profile_path.as_path(),floor.path(),src.as_path(),txt.as_path()])
            .stdin(fs::File::open(request_file).unwrap()).output().unwrap();
        assert!(result.status.success());
        assert_eq!(serde_json::from_slice::<Value>(&result.stdout).unwrap(),json!({"staged":true,"request":request_digest(&c)}));

        assert_eq!(fs::read(&original).unwrap(), source);
        fs::remove_file(&extraction).unwrap();
        assert!(!engine.permit(&c));
        stage(&c).unwrap();
        stage(&c).unwrap();
        let mut revoked = d.clone();
        revoked["revision"] = json!(2);
        revoked["policies"] = json!(["forbid(principal,action,resource);"]);
        candidate(&revoked).install_floor(floor.path(), 1).unwrap();
        assert!(stage(&c).is_err());
        assert!(
            candidate(&revoked)
                .stage_evidence(floor.path(), &c, &src, &txt)
                .is_err()
        );
        assert!(engine.permit(&c) && engine.simulate(&c));
        for invalid in [
            Check {
                application: digest(b"other"),
                ..c.clone()
            },
            Check {
                execution: "other".into(),
                ..c.clone()
            },
            Check {
                input_digest: digest(b"other"),
                ..c.clone()
            },
            Check {
                actor: "store".into(),
                ..c.clone()
            },
            Check {
                tenant: "other".into(),
                ..c.clone()
            },
        ] {
            assert!(!engine.permit(&invalid));
        }
        for (file, contents) in [(&original, source), (&extraction, summary)] {
            fs::write(file, vec![0; contents.len()]).unwrap();
            assert!(!engine.permit(&c) && !engine.simulate(&c));
            fs::write(file, contents).unwrap();
        }
        let mut wrong = d.clone();
        wrong["resources"][0]["evidence"][0]["extraction"] = json!(digest(source));
        assert!(!load(&wrong).unwrap().permit(&c));
        wrong["resources"][0]["evidence"] = json!([binding(&c)]);
        assert!(!load(&wrong).unwrap().permit(&c));
        for bad in [
            Value::Null,
            json!([]),
            json!([binding(&c), binding(&c)]),
            json!([{"request":"../escape"}]),
        ] {
            wrong["resources"][0]["evidence"] = bad;
            assert!(load(&wrong).is_err());
        }
        for field in ["inputs", "application"] {
            let mut wrong = d.clone();
            wrong["resources"][0][field] = Value::Null;
            assert!(load(&wrong).is_err());
        }
        #[cfg(unix)]
        {
            let saved = dir.join("saved");
            fs::rename(&original, &saved).unwrap();
            std::os::unix::fs::symlink(&saved, &original).unwrap();
            assert!(!engine.permit(&c));
            fs::remove_file(&original).unwrap();
            fs::rename(&saved, &original).unwrap();
        }
        assert!(engine.permit(&c));
        d["revision"] = json!(2);
        d["policies"] = json!(["forbid(principal,action,resource);"]);
        engine.activate(&bytes(&signed(&k, &d))).unwrap();
        assert!(!engine.permit(&c));
    }
}

use fixtures as support;
#[path = "../../../tests/support/advice.rs"]
mod advice;

#[tokio::test]
#[ignore = "requires WORK_BUILD with the WASI P3 workforce component"]
async fn evidence_on_signed_reservation() {
    use fastgentic_kernel::contracts::{ErrorCode, StepResult};
    let guest = fs::read(
        PathBuf::from(env::var_os("WORK_BUILD").unwrap())
            .join("wasm32-wasip3/release/sqlite-provider.wasm"),
    )
    .unwrap();
    assert_eq!(
        digest(&guest),
        "5905714ac9da4323ccde36abf46db9373dae5489a9c23bf343f0361f4dd08a00"
    );
    let signer = key();
    for case in advice::CASES {
        let (store, instruction, ticket, grants) = advice::admission(&guest, case).await;
        let assignment: fastgentic_policy::advice::Assignment = serde_json::from_value(json!({
            "tenant":"acme","actor":"analyst",
            "instruction_pin":digest(&serde_json::to_vec(&json!(["acme",instruction])).unwrap()),
            "generation":1,"task":ticket["task"],"revision":ticket["revision"],"request":"first"
        }))
        .unwrap();
        let prepared = serde_json::from_value(ticket.clone()).unwrap();
        let computed = assignment.scopes(Some(&prepared)).unwrap();
        assert_eq!(computed.as_slice(), grants.as_slice());
        let grants = computed.to_vec();
        let mut payload = json!({"work":"advice","instruction":instruction,"ticket":ticket,"action":{"op":"reserve"}});
        payload.sort_all_objects();
        let request = bytes(&payload);
        let check = Check {
            tenant: "acme".into(),
            actor: "analyst".into(),
            action: "invoke".into(),
            resource: "workforce".into(),
            application: digest(&guest),
            execution: "first".into(),
            input_digest: digest(&request),
        };
        let evidence = tempfile::tempdir().unwrap();
        let dir = evidence.path().join(digest(b"acme"));
        fs::create_dir(&dir).unwrap();
        let original = dir.join(ticket["original"].as_str().unwrap());
        let incoming = tempfile::tempdir().unwrap();
        let src = incoming.path().join("source");
        let txt = incoming.path().join("text");
        fs::write(&src, b"fixture original").unwrap();
        fs::write(&txt, b"fixture extraction").unwrap();
        let mut d = json!({"schema":1,"revision":1,"expires":now()+1800,
          "actors":[{"id":"analyst","tenant":"acme","kind":"service","roles":["analyst"]}],
          "resources":[{"tenant":"acme","owner":"analyst","class":"advice","target":"workforce","operation":"invoke",
            "application":check.application,"inputs":[check.input_digest],"evidence":[{"request":request_digest(&check),"original":ticket["original"],"extraction":ticket["extraction"]}]}],
          "policies":[r#"permit(principal,action,resource) when {principal.roles.contains("analyst")};"#]});
        let floor = tempfile::tempdir().unwrap();
        let candidate = || {
            serde_json::from_value::<Profile>(json!({"public_key":public(&signer),"minimum_revision":1,"envelope":signed(&signer,&d),"evidence_root":evidence.path()})).unwrap()
        };
        candidate().install_floor(floor.path(), 0).unwrap();
        candidate()
            .stage_evidence(floor.path(), &check, &src, &txt)
            .unwrap();
        let reservation = json!({"assignment":{"tenant":"acme","actor":"analyst","instruction_pin":digest(&serde_json::to_vec(&json!(["acme",instruction])).unwrap()),"generation":1,"task":ticket["task"],"revision":ticket["revision"],"request":"first"},"instruction":instruction,"ticket":ticket,"execution":"first"});
        let plan = |value: Value| {
            serde_json::from_value::<fastgentic_policy::advice::Reservation>(value)
                .unwrap()
                .plan(candidate(), floor.path())
        };
        let verified = plan(reservation.clone()).unwrap();
        assert_eq!(verified["permissions"], json!(grants));
        assert_eq!(verified["check"], json!(check));
        assert_eq!(verified["input_json"].as_str().unwrap().as_bytes(), request);
        for field in [
            "/assignment/actor",
            "/ticket/original",
            "/execution",
            "/instruction/subject",
        ] {
            let mut changed = reservation.clone();
            *changed.pointer_mut(field).unwrap() = json!(digest(b"changed"));
            assert!(plan(changed).is_err());
        }
        let policy = Arc::new(candidate().engine().unwrap());
        let k = fixtures::kernel();
        fixtures::register(&k, "workforce", &guest, &grants, Some(store.path())).await;
        let k = k.governed(policy.clone());
        let submit = |payload: Vec<u8>| {
            let mut principal = fixtures::actor("workforce", &grants);
            principal.actor = "analyst".into();
            k.invoke(
                principal,
                "workforce".into(),
                fixtures::contract("workforce"),
                "first".into(),
                payload,
                Default::default(),
            )
        };
        fs::write(&original, b"wrong original").unwrap();
        assert!(plan(reservation.clone()).is_err());
        assert!(
            matches!(submit(request.clone()).await,StepResult::Failed(e) if e.code==ErrorCode::Denied)
        );
        fs::write(&original, b"fixture original").unwrap();
        let first = fixtures::value(submit(request.clone()).await);
        assert_eq!(first["status"], "reserved");
        fs::remove_file(&original).unwrap();
        assert!(
            matches!(submit(request.clone()).await,StepResult::Failed(e) if e.code==ErrorCode::Denied)
        );
        fs::write(&original, b"fixture original").unwrap();
        let replay = fixtures::value(submit(request.clone()).await);
        assert_eq!(replay["status"], "pending");
        assert_eq!(replay["reservation"], first["reservation"]);

        // Simulate the separate issuer verifying the candidate after reservation.
        // No change to the worker's static grants, task, or execution.
        let propose = |result: &[u8]| {
            bytes(&json!({
                "work":"advice","instruction":instruction,"ticket":ticket,
                "action":{"op":"propose","digest":digest(result)}
            }))
        };
        let approved = propose(b"synthetic advice");
        let denied = |result| matches!(result,StepResult::Failed(e) if e.code==ErrorCode::Denied);
        assert!(denied(submit(approved.clone()).await));
        let proposal = Check {
            input_digest: digest(&approved),
            ..check.clone()
        };
        d["revision"] = json!(2);
        let resource = &mut d["resources"][0];
        resource["inputs"] = json!([check.input_digest, proposal.input_digest]);
        let mut binding = resource["evidence"][0].clone();
        binding["request"] = json!(request_digest(&proposal));
        resource["evidence"].as_array_mut().unwrap().push(binding);
        policy.activate(&bytes(&signed(&signer, &d))).unwrap();
        assert!(denied(submit(propose(b"substituted advice")).await));
        let extraction = dir.join(ticket["extraction"].as_str().unwrap());
        fs::write(&extraction, b"changed extraction").unwrap();
        assert!(denied(submit(approved.clone()).await));
        fs::write(&extraction, b"fixture extraction").unwrap();
        assert_eq!(fixtures::value(submit(request.clone()).await), replay);
        let closed = fixtures::value(submit(approved.clone()).await);
        assert_eq!(closed["status"], "closed");
        assert_eq!(closed["reservation"], first["reservation"]);
        assert_eq!(fixtures::value(submit(approved.clone()).await), closed);
        assert_eq!(fixtures::value(submit(request.clone()).await), closed);
        d["revision"] = json!(3);
        d["resources"][0]["inputs"] = json!([check.input_digest]);
        d["resources"][0]["evidence"]
            .as_array_mut()
            .unwrap()
            .truncate(1);
        policy.activate(&bytes(&signed(&signer, &d))).unwrap();
        assert!(denied(submit(approved).await));
        assert_eq!(fixtures::value(submit(request).await), closed);
    }
}

#[test]
fn operator_selection_rejects_relocated_evidence() {
    let signer = key();
    let selection = tempfile::tempdir().unwrap();
    let first = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let c = Check {
        action: "invoke".into(),
        ..check()
    };
    let pin = digest(b"retained");
    let mut d = profile();
    d["resources"][0]["operation"] = json!("invoke");
    d["resources"][0]["application"] = json!(c.application);
    d["resources"][0]["inputs"] = json!([c.input_digest]);
    d["resources"][0]["evidence"] =
        json!([{"request":request_digest(&c),"original":pin,"extraction":pin}]);
    let envelope = signed(&signer, &d);
    let load = |dir: &Path| {
        serde_json::from_value::<Profile>(json!({
        "public_key":public(&signer),"minimum_revision":1,"envelope":envelope,"evidence_root":dir
    })).unwrap()
    };
    for root in [&first, &other] {
        let dir = root.path().join(digest(c.tenant.as_bytes()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(&pin), b"retained").unwrap();
    }
    load(first.path())
        .install_floor(selection.path(), 0)
        .unwrap();
    let open = |dir: &Path| load(dir).open_pinned(selection.path());
    assert!(open(first.path()).unwrap().permit(&c));
    fs::remove_file(first.path().join(digest(c.tenant.as_bytes())).join(&pin)).unwrap();
    assert!(!open(first.path()).unwrap().permit(&c));
    assert!(open(other.path()).is_err());
}

#[path = "access/dispatch.rs"]
mod dispatch;

#[test]
fn reservation_requires_the_selected_ticket_evidence_even_when_cedar_permits() {
    let signer = key();
    let evidence = tempfile::tempdir().unwrap();
    let dir = evidence.path().join(digest(b"acme"));
    fs::create_dir(&dir).unwrap();
    for content in [b"original".as_slice(), b"extraction", b"unrelated"] {
        fs::write(dir.join(digest(content)), content).unwrap();
    }
    let app = digest(b"release");
    let mut instruction = json!({"controller":"operator","subject":"one","release":app,"expires_ms":(now()+600)*1000,"workers":[{"actor":"analyst","firm":"office","policy":digest(b"policy")}]});
    instruction.sort_all_objects();
    let ticket = json!({"request":"first","task":"review","generation":1,"revision":1,"binding":digest(b"binding"),"original":digest(b"original"),"extraction":digest(b"extraction")});
    let reservation = json!({"assignment":{"tenant":"acme","actor":"analyst","instruction_pin":digest(&bytes(&json!(["acme",instruction]))),"generation":1,"task":"review","revision":1,"request":"first"},"instruction":instruction,"ticket":ticket,"execution":"first"});
    let mut payload = json!({"work":"advice","action":{"op":"reserve"},"ticket":ticket,"instruction":instruction});
    payload.sort_all_objects();
    let check = Check {
        tenant: "acme".into(),
        actor: "analyst".into(),
        action: "invoke".into(),
        resource: "workforce".into(),
        application: app,
        execution: "first".into(),
        input_digest: digest(&bytes(&payload)),
    };
    let mut doc = json!({"schema":1,"revision":1,"expires":now()+600,
        "actors":[{"id":"analyst","tenant":"acme","kind":"service","roles":["analyst"]}],
        "resources":[{"tenant":"acme","owner":"analyst","class":"advice","target":"workforce","operation":"invoke","application":check.application,"inputs":[check.input_digest]}],
        "policies":[r#"permit(principal,action,resource) when {principal.roles.contains("analyst")};"#]});
    let floor = tempfile::tempdir().unwrap();
    let load = |d: &Value| {
        serde_json::from_value::<Profile>(json!({"public_key":public(&signer),"minimum_revision":1,"envelope":signed(&signer,d),"evidence_root":evidence.path()})).unwrap()
    };
    let plan = |d: &Value| {
        serde_json::from_value::<fastgentic_policy::advice::Reservation>(reservation.clone())
            .unwrap()
            .plan(load(d), floor.path())
    };
    load(&doc).install_floor(floor.path(), 0).unwrap();
    assert!(plan(&doc).is_err());
    doc["revision"] = json!(2);
    doc["resources"][0]["evidence"] = json!([{"request":request_digest(&check),"original":ticket["original"],"extraction":digest(b"unrelated")}]);
    load(&doc).install_floor(floor.path(), 1).unwrap();
    assert!(load(&doc).engine().unwrap().permit(&check));
    assert!(plan(&doc).is_err());
    doc["revision"] = json!(3);
    doc["resources"][0]["evidence"][0]["extraction"] = ticket["extraction"].clone();
    assert!(plan(&doc).is_err());
    load(&doc).install_floor(floor.path(), 2).unwrap();
    let selected = plan(&doc).unwrap();
    assert_eq!(selected["check"], json!(check));
    assert_eq!(
        selected["input_json"].as_str().unwrap().as_bytes(),
        bytes(&payload)
    );
    let private = tempfile::tempdir().unwrap();
    let profile_file = private.path().join("profile.json");
    let request_file = private.path().join("request.json");
    fs::write(&profile_file,bytes(&json!({"public_key":public(&signer),"minimum_revision":1,"envelope":signed(&signer,&doc),"evidence_root":evidence.path()}))).unwrap();
    fs::write(&request_file, bytes(&reservation)).unwrap();
    let run = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_fastgentic-policy"))
            .arg("plan-reservation")
            .args([profile_file.as_path(), floor.path()])
            .stdin(fs::File::open(&request_file).unwrap())
            .output()
            .unwrap()
    };
    let result = run();
    assert!(result.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap(),
        selected
    );
    doc["revision"] = json!(4);
    doc["policies"] = json!(["forbid(principal,action,resource);"]);
    load(&doc).install_floor(floor.path(), 3).unwrap();
    let revoked = run();
    assert!(!revoked.status.success());
    assert!(revoked.stdout.is_empty());
}

#[test]
fn pickup_binds_the_selected_policy_to_one_discovered_revision() {
    let signer = key();
    let mut instruction = json!({"controller":"operator","subject":"record","release":digest(b"workforce"),"expires_ms":(now()+600)*1000,"workers":[{"actor":"analyst","firm":"office","policy":digest(b"policy")}]});
    instruction.sort_all_objects();
    let pin = digest(&bytes(&json!(["acme", instruction])));
    let request = digest(&bytes(&json!([
        "pickup-v1",
        "acme",
        "analyst",
        pin,
        1,
        "item",
        0
    ])));
    let mut expected = json!({"work":"prepare_advice","instruction":instruction,"generation":1,"request":request,"task":"item","revision":0});
    expected.sort_all_objects();
    let payload = bytes(&expected);
    let d = json!({"schema":1,"revision":1,"expires":now()+1800,
          "actors":[{"id":"analyst","tenant":"acme","kind":"service","roles":["analyst"]}],
          "resources":[{"tenant":"acme","owner":"analyst","class":"advice","target":"workforce","operation":"invoke","application":instruction["release"],"inputs":[digest(&payload)]}],
          "policies":[r#"permit(principal,action,resource) when {principal.roles.contains("analyst")};"#]});
    let profile = || {
        serde_json::from_value::<Profile>(json!({"public_key":public(&signer),"minimum_revision":1,"envelope":signed(&signer,&d)})).unwrap()
    };
    let floor = tempfile::tempdir().unwrap();
    profile().install_floor(floor.path(), 0).unwrap();
    let input = json!({"discovery":{"actor":"analyst","tenant":"acme","instruction_pin":pin,"generation":1},"candidate":{"available":true,"task":"item","revision":0},"instruction":instruction});
    let plan = |v| {
        serde_json::from_value::<fastgentic_policy::advice::Preparation>(v)
            .unwrap()
            .plan(profile(), floor.path())
    };
    let result = plan(input.clone()).unwrap();
    let preview = serde_json::from_value::<fastgentic_policy::advice::Preparation>(input.clone())
        .unwrap()
        .preview()
        .unwrap();
    assert_eq!(json!(preview), result["check"]);
    for field in ["application", "inputs", "kind"] {
        let mut loose = d.clone();
        if field == "kind" {
            loose["actors"][0]["kind"] = json!("human");
        } else {
            loose["resources"][0].as_object_mut().unwrap().remove(field);
        }
        let weaker = || {
            serde_json::from_value::<Profile>(json!({"public_key":public(&signer),"minimum_revision":1,"envelope":signed(&signer,&loose)})).unwrap()
        };
        let alternate = tempfile::tempdir().unwrap();
        weaker().install_floor(alternate.path(), 0).unwrap();
        assert!(
            serde_json::from_value::<fastgentic_policy::advice::Preparation>(input.clone())
                .unwrap()
                .plan(weaker(), alternate.path())
                .is_err()
        );
    }
    assert_eq!(result, plan(input.clone()).unwrap());
    assert_eq!(result["input_json"].as_str().unwrap().as_bytes(), payload);
    assert_eq!(result["assignment"]["request"], request);
    assert_eq!(
        result["permissions"],
        json!(
            serde_json::from_value::<fastgentic_policy::advice::Assignment>(
                result["assignment"].clone()
            )
            .unwrap()
            .scopes(None)
            .unwrap()
        )
    );
    for (path, value) in [
        ("/discovery/actor", json!("other")),
        ("/discovery/tenant", json!("other")),
        ("/candidate/available", json!(false)),
        ("/candidate/revision", json!(1)),
        ("/candidate/task", json!("other")),
        ("/discovery/generation", json!(2)),
        ("/instruction/subject", json!("other")),
    ] {
        let mut changed = input.clone();
        *changed.pointer_mut(path).unwrap() = value;
        assert!(plan(changed).is_err(), "{path}");
    }
}

#[test]
fn queue_reads_bind_service_enrollment_and_current_policy() {
    use fastgentic_policy::advice::QueueRead;
    for ((source, policy_hash, _), encoded) in advice::CASES.into_iter().zip([
        include_str!("sale-policy.json"),
        include_str!("discount-policy.json"),
    ]) {
        let encoded = encoded.trim_end();
        assert_eq!(digest(encoded.as_bytes()), policy_hash);
        let policy = &serde_json::from_str::<Value>(source).unwrap()["capabilities"]["review"]["config"]
            ["steps"][0]["policy"];
        assert_eq!(&serde_json::from_str::<Value>(encoded).unwrap(), policy);
        let signer = key();
        let mut instruction = json!({"controller":"operator","subject":"record","release":digest(b"workforce"),"expires_ms":(now()+600)*1000,"workers":[{"actor":"analyst","firm":"office","policy":policy_hash}]});
        instruction.sort_all_objects();
        let pin = digest(&bytes(&json!(["acme", instruction])));
        let input = json!({"discovery":{"actor":"analyst","tenant":"acme","instruction_pin":pin,"generation":1},"instruction":instruction,"policy_json":encoded,"execution":"poll-1"});
        let parse = |v| serde_json::from_value::<QueueRead>(v).unwrap();
        let preview = parse(input.clone()).preview().unwrap();
        let mut payload =
            json!({"work":"next_advice","generation":1,"instruction":instruction,"policy":policy});
        payload.sort_all_objects();
        assert_eq!(preview.input_digest, digest(&bytes(&payload)));
        let mut doc = json!({"schema":1,"revision":1,"expires":now()+1800,
            "actors":[{"id":"analyst","tenant":"acme","kind":"service","roles":["analyst"]}],
            "resources":[{"tenant":"acme","owner":"analyst","class":"advice","target":"workforce","operation":"invoke","application":instruction["release"],"inputs":[preview.input_digest]}],
            "policies":[r#"permit(principal,action,resource) when {principal.roles.contains("analyst")};"#]});
        let profile = |d: &Value| {
            serde_json::from_value::<Profile>(json!({"public_key":public(&signer),"minimum_revision":1,"envelope":signed(&signer,d)})).unwrap()
        };
        let floor = tempfile::tempdir().unwrap();
        profile(&doc).install_floor(floor.path(), 0).unwrap();
        let plan = parse(input.clone())
            .plan(profile(&doc), floor.path())
            .unwrap();
        assert_eq!(plan["check"], json!(preview));
        assert_eq!(plan["input_json"], serde_json::to_string(&payload).unwrap());
        assert_eq!(plan["permissions"].as_array().unwrap().len(), 3);
        for (path, value) in [
            ("/discovery/actor", json!("operator")),
            ("/discovery/tenant", json!("other")),
            ("/discovery/generation", json!(2)),
            ("/instruction/subject", json!("other")),
            (
                "/policy_json",
                json!(encoded.replace(policy["queue"].as_str().unwrap(), "other")),
            ),
            ("/policy_json", json!(format!("{encoded} "))),
            ("/policy_json", json!(encoded.replace("office", "other"))),
        ] {
            let mut changed = input.clone();
            *changed.pointer_mut(path).unwrap() = value;
            assert!(
                parse(changed).plan(profile(&doc), floor.path()).is_err(),
                "{path}"
            );
        }
        doc["revision"] = json!(2);
        doc["policies"] = json!(["forbid(principal,action,resource);"]);
        profile(&doc).install_floor(floor.path(), 1).unwrap();
        assert!(parse(input).plan(profile(&doc), floor.path()).is_err());
    }
}
