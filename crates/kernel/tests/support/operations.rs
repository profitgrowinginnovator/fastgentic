//! Real signed agent, synthetic knowledge and model responses, human delivery and resume.
use super::*;
use fastgentic_kernel::contracts::StepResult;
use serde_json::{Value, json};
const HISTORY: &str = "local.execution-history@1";
const GRANTS: [&str; 5] = [
    "invoke:review",
    "delegate:assess",
    "invoke:assess",
    "invoke:model",
    "invoke:policy",
];
const READ: [&str; 5] = [
    "invoke:history",
    "fs:history",
    "execution:observe-own",
    "execution:inspect-tenant",
    "audit:read",
];
fn sign(bytes: &[u8], cap: &str, contract: &str, grants: &[&str]) -> Vec<u8> {
    let key = SigningKey::from_bytes(&[29; 32]);
    let manifest = serde_json::to_string(&Manifest {
        schema: 1,
        abi: ABI.into(),
        sha256: artifact::digest(bytes),
        tenant: "acme".into(),
        capability: cap.into(),
        contract: contract.into(),
        max_grants: grants.iter().map(|s| s.to_string()).collect(),
        valid_until_unix_ms: EXPIRY,
    })
    .unwrap();
    serde_json::to_vec(&SignedRelease {
        key_id: "store-test".into(),
        signature: hex::encode(key.sign(manifest.as_bytes()).to_bytes()),
        manifest,
    })
    .unwrap()
}
fn actor(name: &str, grants: &[&str]) -> Principal {
    Principal {
        tenant: "acme".into(),
        actor: name.into(),
        scopes: grants.iter().map(|s| s.to_string()).collect(),
    }
}
async fn register(kernel: &Kernel, name: &str, cap: &str, contract: &str, bytes: &[u8]) {
    kernel
        .register(
            name.into(),
            bytes.to_owned(),
            sign(bytes, cap, contract, &GRANTS),
        )
        .await
        .unwrap();
}
async fn drive(kernel: &Kernel, b: &ExecutionStoreBinding, id: &str) -> Execution {
    kernel
        .drive_step(
            b,
            actor("sensitive-user", &GRANTS),
            id.into(),
            "worker".into(),
            Default::default(),
        )
        .await
        .unwrap()
}
async fn query(kernel: &Kernel, p: Principal, request: Value) -> StepResult {
    kernel
        .invoke(
            p,
            "history".into(),
            HISTORY.into(),
            "read".into(),
            request.to_string().into_bytes(),
            Default::default(),
        )
        .await
}
fn completed(r: StepResult) -> Value {
    let StepResult::Completed(bytes) = r else {
        panic!("inspection failed {r:?}")
    };
    serde_json::from_slice(&bytes).unwrap()
}
#[tokio::test]
#[ignore = "requires signed PC-02 inputs and execution-history guest, see PC-02 evidence"]
async fn signed_operations() {
    assert!(std::env::var_os("FASTGENTIC_TEST_PG_BINDINGS").is_none());
    let dir = root().join("target/pc02");
    let agent = std::fs::read(dir.join("agent.wasm")).unwrap();
    assert_eq!(
        artifact::digest(&agent),
        "4b47b605adfbe105b9e639cae3a1c5eda0a62f04850f9d70f74fcdc98021860f"
    );
    let fixture = std::fs::read(dir.join("review.wasm")).unwrap();
    exercise_operations(dir, "operations", agent, fixture).await;
}

#[tokio::test]
#[ignore = "requires the rebuilt signed JSON assessment and delegation fixture from PC-08"]
async fn configured_assessment() {
    assert!(std::env::var_os("FASTGENTIC_TEST_PG_BINDINGS").is_none());
    let dir = root().join("target/worker-assessments/invoice");
    let agent = std::fs::read(dir.join("application.wasm")).unwrap();
    assert_eq!(
        artifact::digest(&agent),
        "378f701cb32c1b5076c7a23a382a2265625b2c47f3e25831f10f231601f143bd"
    );
    let fixture = std::fs::read(dir.join("review.wasm")).unwrap();
    exercise_operations(dir, "configured-assessment", agent, fixture).await;
}

async fn exercise_operations(dir: PathBuf, store: &str, agent: Vec<u8>, fixture: Vec<u8>) {
    let (k, b) = setup(store, true).await;
    let mut stream = k.subscribe_diagnostics(256, 1).unwrap();
    register(&k, "review", "fixture-review", "test.flow@1", &fixture).await;
    register(
        &k,
        "policy",
        "fixture-retriever",
        "invoice.policy@1",
        &fixture,
    )
    .await;
    register(&k, "model", "fixture-model", "local.model@1", &fixture).await;
    register(&k, "assess", "assess", "invoice.assess@1", &agent).await;
    let id = "private-execution";
    k.start_execution(
        &b,
        &actor("sensitive-user", &GRANTS),
        id.into(),
        "review".into(),
        "test.flow@1".into(),
        "{}".into(),
        "policy-v1".into(),
    )
    .await
    .unwrap();
    let parent = drive(&k, &b, id).await;
    let child = parent
        .subscription
        .as_deref()
        .unwrap()
        .strip_prefix("child:")
        .unwrap();
    let mut result = drive(&k, &b, child).await;
    assert_eq!(result.status, Status::Runnable, "{:?}", result.failure);
    result = drive(&k, &b, child).await;
    assert_eq!(result.status, Status::Completed, "{:?}", result.failure);
    assert!(result.output_json.unwrap().contains("mandatory_review"));
    let pending = drive(&k, &b, id).await;
    assert_eq!(pending.subscription.as_deref(), Some("decision"));
    let mut logs = vec![];
    while let Ok(row) = stream.try_recv() {
        logs.push(row);
    }
    let with_incident = store == "configured-assessment";
    if with_incident {
        exercise_incident(&k, &b, &fixture).await;
    }
    drop(k);
    let (k, b) = setup(store, false).await;
    let mut stream = k.subscribe_diagnostics(128, 1).unwrap();
    register(&k, "review", "fixture-review", "test.flow@1", &fixture).await;
    let send = async |principal: &Principal| {
        k.deliver_event(
            &b,
            principal,
            id.into(),
            pending.revision,
            "decision".into(),
            "decision-1".into(),
            r#"{"approve":true}"#.into(),
        )
        .await
    };
    assert!(matches!(
        send(&actor("unassigned", &[])).await,
        Err(ErrorCode::Denied)
    ));
    let reviewer = actor("sensitive-reviewer", &["deliver:decision"]);
    let accepted = send(&reviewer).await.unwrap();
    assert_eq!(accepted, send(&reviewer).await.unwrap());
    let done = drive(&k, &b, id).await;
    while let Ok(row) = stream.try_recv() {
        logs.push(row);
    }
    drop(stream);
    let metrics = k.runtime_metrics().await;
    assert_eq!(metrics.dropped, 0);
    std::fs::write(
        dir.join("metrics.json"),
        serde_json::to_vec_pretty(&metrics).unwrap(),
    )
    .unwrap();
    assert_eq!(done.output_json.as_deref(), Some(r#"{"approved":true}"#));
    let trace = logs
        .iter()
        .find(|r| r.operation == "created")
        .unwrap()
        .trace
        .clone();
    logs.retain(|r| r.trace == trace);
    for op in [
        "created",
        "provider",
        "effect-receipt",
        "delegated",
        "event-delivered",
        "transition",
    ] {
        assert!(logs.iter().any(|r| r.operation == op), "{op}");
    }
    let parent = &logs
        .iter()
        .find(|row| row.operation == "created")
        .unwrap()
        .execution;
    let delivery = logs
        .iter()
        .rposition(|row| row.operation == "event-delivered")
        .unwrap();
    let last = logs[delivery + 1..]
        .iter()
        .filter(|row| &row.execution == parent)
        .collect::<Vec<_>>();
    assert!(
        last.iter()
            .any(|row| row.operation == "execution" && row.outcome == "completed")
    );
    assert_eq!(last.last().unwrap().operation, "transition");
    let logs = serde_json::to_string_pretty(&logs).unwrap();
    assert!(!logs.contains("sensitive-") && !logs.contains(id));
    std::fs::write(dir.join("diagnostics.json"), logs).unwrap();
    drop(k);
    let key = SigningKey::from_bytes(&[29; 32]);
    let wasm = root().join("target/wasm32-wasip3/debug/sqlite-provider.wasm");
    let bytes = std::fs::read(&wasm).unwrap();
    let mut grants = READ.to_vec();
    grants.push("audit:export");
    let signed = sign(&bytes, "execution-store", HISTORY, &grants);
    let files = vec![FileGrant {
        scope: "fs:history".into(),
        path: root().join("target/pr-04").join(store),
        guest_path: "/data".into(),
        read_only: true,
    }];
    let public = hex::encode(key.verifying_key().as_bytes());
    let deployment = json!({"trust_roots":{"store-test":{"public_key":public,"valid_until_unix_ms":EXPIRY,"revoked":false}},
        "identities":{"operator":{"tenant":"acme","actor":"operator","scopes":grants}},
        "routes":{"history":{"component":wasm,"release":"history.release.json","files":files,"infrastructure":true}},
        "execution_limits":{"fuel":600000000,"deadline_ms":40000,"dispatch_depth":8}});
    std::fs::write(dir.join("history.release.json"), &signed).unwrap();
    std::fs::write(dir.join("deployment.json"), deployment.to_string()).unwrap();
    let k = Kernel::new(
        [(
            "store-test".into(),
            TrustRoot::from_hex(&public, EXPIRY, false).unwrap(),
        )]
        .into(),
        Limits {
            memory: 32 << 20,
            fuel: 600_000_000,
            timeout: Duration::from_secs(40),
            ..Limits::default()
        },
    )
    .unwrap();
    k.register_scoped("history".into(), bytes, signed, files)
        .await
        .unwrap();
    let req = json!({"op":"inspect_operations"});
    let mut foreign = actor("operator", &grants);
    foreign.tenant = "foreign".into();
    for p in [foreign, actor("owner", &READ[..4])] {
        assert!(matches!(
            query(&k, p, req.clone()).await,
            StepResult::Failed(_)
        ));
    }
    let page = completed(query(&k, actor("operator", &READ), req).await);
    let records = page["records"].as_array().unwrap();
    assert_eq!(records.len(), 2 + usize::from(with_incident));
    assert_eq!(
        records.iter().filter(|r| r["pin"] == INCIDENT_PIN).count(),
        usize::from(with_incident)
    );
    let denied = query(
        &k,
        actor("operator", &grants),
        json!({"op":"purge_audit","execution":page["records"][0]["id"]}),
    )
    .await;
    assert!(matches!(denied, StepResult::Failed(_)));
    let mut decisions = 0;
    for item in page["records"].as_array().unwrap() {
        if item["pin"] == INCIDENT_PIN {
            assert_ne!(item["trace"], trace);
            assert_eq!(item["status"], "completed");
        } else {
            assert_eq!(item["trace"], trace);
        }
        let req = json!({"op":"export_audit","execution":item["id"]});
        assert!(matches!(
            query(&k, actor("operator", &READ), req.clone()).await,
            StepResult::Failed(_)
        ));
        let audit = completed(query(&k, actor("operator", &grants), req).await);
        assert!(!audit.to_string().contains("sensitive-"));
        assert_eq!(audit["cursor"], item["head"]);
        for row in audit["events"].as_array().unwrap() {
            let v = &row["entry"];
            if v["decision"] == "event-delivered" {
                decisions += 1;
                let expected = |name: &str| {
                    use sha2::{Digest, Sha256};
                    let mut hash = Sha256::new();
                    for value in ["acme", "actor", name] {
                        hash.update((value.len() as u64).to_be_bytes());
                        hash.update(value);
                    }
                    hex::encode(hash.finalize())
                };
                assert_eq!(v["actor"], expected("sensitive-reviewer"));
                assert_eq!(v["subject"], expected("sensitive-user"));
            }
        }
    }
    assert_eq!(decisions, 1);
    std::fs::write(dir.join("operations.json"), page.to_string()).unwrap();
}

const INCIDENT_PIN: &str = "b5d98ea93b8f9d7e8a836131ddc3f53245e35531defc07f72a48b469ca15f6a6";

async fn exercise_incident(k: &Kernel, b: &ExecutionStoreBinding, fixture: &[u8]) {
    let bytes =
        std::fs::read(root().join("target/worker-assessments/incident/application.wasm")).unwrap();
    assert_eq!(artifact::digest(&bytes), INCIDENT_PIN);
    let grants = ["invoke:incident", "invoke:incident-policy", "invoke:model"];

    register(
        k,
        "incident-policy",
        "fixture-retriever",
        "incident.policy@1",
        fixture,
    )
    .await;
    let contract = "incident.incident@1";
    let release = sign(&bytes, "incident", contract, &grants);
    k.register("incident".into(), bytes, release).await.unwrap();
    let principal = actor("operator", &grants);
    let id = "incident-review";
    k.start_execution(
        b,
        &principal,
        id.into(),
        "incident".into(),
        contract.into(),
        json!({"outage":true,"affected":11}).to_string(),
        "policy-v1".into(),
    )
    .await
    .unwrap();
    for expected in [Status::Runnable, Status::Completed] {
        let step = k
            .drive_step(
                b,
                principal.clone(),
                id.into(),
                "worker".into(),
                Default::default(),
            )
            .await
            .unwrap();
        assert_eq!(step.status, expected, "{:?}", step.failure);
        if expected == Status::Completed {
            let output: Value = serde_json::from_str(&step.output_json.unwrap()).unwrap();
            assert_eq!(output["mandatory_review"], true);
            assert_eq!(output["recommendation"], "review");
        }
    }
}
