//! Real signed P3 worker -> host dispatch -> signed scoped config provider.
use ed25519_dalek::{Signer, SigningKey};
use fastgentic_kernel::{
    ExecutionStoreBinding, FileGrant, Kernel, Limits, Principal,
    artifact::{self, Manifest, SignedRelease, TrustRoot},
    contracts::{ABI, ErrorCode, StepResult},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Duration,
};
const EXP: u64 = 4102444800000;
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn scopes() -> BTreeSet<String> {
    [
        "invoke:worker",
        "invoke:config",
        "fs:config",
        "config:runtime:get",
        "config:key:model.profile",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}
async fn register(
    kernel: &Kernel,
    key: &SigningKey,
    route: &str,
    contract: &str,
    bytes: Vec<u8>,
    files: Vec<FileGrant>,
    allowed: BTreeSet<String>,
) {
    let manifest = serde_json::to_string(&Manifest {
        schema: 1,
        abi: ABI.into(),
        sha256: artifact::digest(&bytes),
        tenant: "acme".into(),
        capability: route.into(),
        contract: contract.into(),
        max_grants: allowed,
        valid_until_unix_ms: EXP,
    })
    .unwrap();
    let envelope = SignedRelease {
        key_id: "fixture".into(),
        signature: hex::encode(key.sign(manifest.as_bytes()).to_bytes()),
        manifest,
    };
    kernel
        .register_scoped(
            route.into(),
            bytes,
            serde_json::to_vec(&envelope).unwrap(),
            files,
        )
        .await
        .unwrap();
}
async fn invoke(
    kernel: &Kernel,
    store: &ExecutionStoreBinding,
    actor: &str,
    tenant: &str,
    allowed: BTreeSet<String>,
    request: Value,
) -> StepResult {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = format!(
        "config-integration-{}",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    );
    let principal = Principal {
        actor: actor.into(),
        tenant: tenant.into(),
        scopes: allowed,
    };
    if let Err(code) = kernel
        .start_execution(
            store,
            &principal,
            id.clone(),
            "worker".into(),
            "fixture.worker@1".into(),
            json!({"test":"provider-contract","route":"config","request":request}).to_string(),
            "fixture-policy@1".into(),
        )
        .await
    {
        return StepResult::failed(code);
    }
    let row = match kernel
        .drive_step(
            store,
            principal,
            id,
            "fixture-driver".into(),
            Default::default(),
        )
        .await
    {
        Ok(row) => row,
        Err(code) => return StepResult::failed(code),
    };
    if let Some(output) = row.output_json {
        return StepResult::Completed(output.into_bytes());
    }
    if let Some(code) = row.failure {
        return StepResult::failed(serde_json::from_value(json!(code)).unwrap());
    }
    panic!(
        "unexpected durable config execution status {:?}",
        row.status
    )
}
fn value(result: StepResult) -> Value {
    match result {
        StepResult::Completed(bytes) => serde_json::from_slice(&bytes).unwrap(),
        other => panic!("unexpected signed result: {other:?}"),
    }
}

#[tokio::test]
#[ignore = "requires freshly built actual wasm32-wasip3 config provider and kernel fixture"]
async fn signed_worker_resolves_only_authorized_scoped_configuration() {
    let guests = std::env::var_os("FASTGENTIC_CONFIG_GUESTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target/wasm32-wasip3/debug"));
    let provider = std::fs::read(guests.join("fastgentic-config-provider.wasm"))
        .expect("build actual config provider first");
    let worker = std::fs::read(guests.join("kernel-fixture.wasm"))
        .expect("build actual signed worker fixture first");
    let key = SigningKey::from_bytes(&[42; 32]);
    let kernel = Kernel::new(
        [(
            "fixture".into(),
            TrustRoot {
                key: key.verifying_key(),
                valid_until_unix_ms: EXP,
                revoked: false,
            },
        )]
        .into(),
        Limits {
            timeout: Duration::from_secs(40),
            memory: 32 << 20,
            fuel: 200_000_000,
            ..Limits::default()
        },
    )
    .unwrap();
    let binding = tempfile::tempdir().unwrap();
    std::fs::write(binding.path().join("config.json"), serde_json::to_vec(&json!({
        "schema_version":1,"scope":{"project":"project","environment":"local","application":"house-buying","tenant":"acme"},
        "actor":"alice","allowed_keys":["model.profile"]})).unwrap()).unwrap();
    let record = |tenant: &str, state: Value, version: u64| {
        let mut record = json!({"schema_version":1,"key":"model.profile","scope":{"layer":"tenant-application","project":"project","environment":"local","application":"house-buying","tenant":tenant},"version":version});
        record["state"] = state;
        record
    };
    let records = binding.path().join("records.json");
    std::fs::write(
        &records,
        serde_json::to_vec(&json!([
            record(
                "acme",
                json!({"state":"value","value":"configured-model"}),
                1
            ),
            record(
                "other-firm",
                json!({"state":"value","value":"other-firm-only"}),
                7
            )
        ]))
        .unwrap(),
    )
    .unwrap();
    register(
        &kernel,
        &key,
        "config",
        "local.config@1",
        provider,
        vec![FileGrant {
            scope: "fs:config".into(),
            path: binding.path().into(),
            guest_path: "/binding".into(),
            read_only: true,
        }],
        scopes(),
    )
    .await;
    register(
        &kernel,
        &key,
        "worker",
        "fixture.worker@1",
        worker,
        vec![],
        scopes(),
    )
    .await;
    let state = tempfile::tempdir().unwrap();
    let store_scopes: BTreeSet<String> = [
        "invoke:execution-store",
        "fs:execution-store",
        "execution-store.manage",
        "execution.reconcile",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let store_wasm = std::env::var_os("FASTGENTIC_CONFIG_STORE_WASM").map(PathBuf::from)
        .expect("set FASTGENTIC_CONFIG_STORE_WASM to an actual qualified local infrastructure component");
    register(
        &kernel,
        &key,
        "execution-store",
        "local.execution-store@1",
        std::fs::read(store_wasm).unwrap(),
        vec![FileGrant {
            scope: "fs:execution-store".into(),
            path: state.path().into(),
            guest_path: "/data".into(),
            read_only: false,
        }],
        store_scopes.clone(),
    )
    .await;
    let store = ExecutionStoreBinding {
        route: "execution-store".into(),
        contract: "local.execution-store@1".into(),
        principal: Principal {
            actor: "runtime-service".into(),
            tenant: "acme".into(),
            scopes: store_scopes,
        },
    };
    let request = json!({"schema_version":1,"op":"get","key":"model.profile"});
    let resolved = value(invoke(&kernel, &store, "alice", "acme", scopes(), request.clone()).await);
    assert_eq!(resolved["status"], "resolved");
    assert_eq!(resolved["resolution"]["value"], "configured-model");
    assert_eq!(resolved["resolution"]["source"]["version"], 1);
    assert!(!resolved.to_string().contains("other-firm-only"));
    for (actor, tenant, allowed) in [
        ("mallory", "acme", scopes()),
        (
            "alice",
            "acme",
            scopes()
                .into_iter()
                .filter(|s| s != "config:key:model.profile")
                .collect(),
        ),
    ] {
        let rejected =
            value(invoke(&kernel, &store, actor, tenant, allowed, request.clone()).await);
        assert_eq!(rejected["status"], "rejected");
        assert_eq!(rejected["code"], "denied");
        assert!(rejected.get("resolution").is_none());
    }
    assert!(
        matches!(invoke(&kernel,&store,"alice","other-firm",scopes(),request.clone()).await,StepResult::Failed(failure) if failure.code==ErrorCode::Denied)
    );
    let invalid = value(
        invoke(
            &kernel,
            &store,
            "alice",
            "acme",
            scopes(),
            json!({"schema_version":1,"op":"get","key":"model.profile","tenant":"other-firm"}),
        )
        .await,
    );
    assert_eq!(invalid["status"], "rejected");
    assert_eq!(invalid["code"], "invalid-request");
    let unsupported = value(
        invoke(
            &kernel,
            &store,
            "alice",
            "acme",
            scopes(),
            json!({"schema_version":1,"op":"sign","key":"model.profile"}),
        )
        .await,
    );
    assert_eq!(unsupported["status"], "rejected");
    assert_eq!(unsupported["code"], "unsupported-operation");
    std::fs::write(
        &records,
        serde_json::to_vec(&json!([record("acme", json!({"state":"removed"}), 2)])).unwrap(),
    )
    .unwrap();
    let removed = value(invoke(&kernel, &store, "alice", "acme", scopes(), request).await);
    assert_eq!(removed["status"], "resolved");
    assert_eq!(removed["resolution"]["status"], "removed");
    assert_eq!(removed["resolution"]["source"]["version"], 2);
}
