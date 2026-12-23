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
