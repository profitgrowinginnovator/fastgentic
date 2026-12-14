//! Real process checks: configuration errors must not echo private input.
#![cfg(all(feature = "http-tls", unix))]
use rig_core::serde_json::{Value, json};
use std::{os::unix::fs::PermissionsExt, time::Duration};

fn scope() -> Value {
    json!({"project":"p","environment":"production","application":"a","tenant":"t"})
}
fn profile() -> Value {
    json!({"schema_version":1,"name":"review","scope":scope(),"provider":"openai-compatible","model":"fixture","endpoint_binding":"approved","secret_reference":{"scope":scope(),"name":"model-key"},"capabilities":["chat"],"max_output_tokens":64,"timeout_ms":1000})
}
async fn run(value: Value) -> std::process::Output {
    let directory = tempfile::tempdir().unwrap();
    std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let path = directory.path().join("adapter.json");
    std::fs::write(&path, rig_core::serde_json::to_vec(&value).unwrap()).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    tokio::time::timeout(
        Duration::from_secs(10),
        tokio::process::Command::new(env!("CARGO_BIN_EXE_rig-adapter"))
            .arg(path)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .unwrap()
    .unwrap()
}
#[tokio::test]
async fn malformed_private_deployment_never_echoes_its_value() {
    let sentinel = "synthetic-private-configuration-value";
    let mut definition = profile();
    definition["provider"] = sentinel.into();
    let output=run(json!({"schema_version":1,"local_development":true,"profile":definition,"actor":"runtime","capabilities":["chat"],"secret_handles":["model-key"],"token_file":"token","listen":"127.0.0.1:0"})).await;
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains(sentinel));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!error.contains(sentinel));
    assert!(error.contains("invalid private adapter deployment"));
}

#[cfg(feature = "signed-database")]
#[tokio::test]
async fn database_deployment_refuses_legacy_credential_file_before_loading_providers() {
    let files = json!({"artifact":"missing.wasm","release":"missing.release.json","mounts":[{"path":"missing-binding","guest_path":"/binding","read_only":true}],"connect":["127.0.0.1:8200"]});
    let output=run(json!({"schema_version":3,"local_development":false,"profile":profile(),"actor":"runtime","capabilities":["chat"],"secret_handles":["model-key"],"token_file":"token","listen":"127.0.0.1:0","credential_file":"forbidden-legacy-file",
        "database_backend":{"reads":{"schema_version":1,"database_schema_version":2,"actor":"runtime","scope":scope(),"handles":["model-key"],"profiles":{"model.review":"review"},"timeout_ms":1000,"sql":files,"identity":files},
            "roots":{"fixture":{"public_key_hex":"00".repeat(32),"valid_until_unix_ms":4102444800000u64,"revoked":false}},"config_key":"model.review",
            "key":{"endpoint":"https://127.0.0.1:8200","key_id":"envelope","key_version":2,"ca_pem":"ca.pem","artifact":"key.wasm","release":"key.release.json","binding":{"schema_version":1,"actor":"key-service","scope":scope(),"endpoint":"127.0.0.1:8200","server_name":"localhost","keys":{"envelope":{"transit_name":"envelope","max_version":2,"names":["model-key"]}},"operations":["inspect","unwrap"]}},
            "workload":{"root":"assertions","relative":"token.jwt","mount":"workload","role":"model-runtime","max_lease_seconds":30}}})).await;
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("inline credential/local-development backends are forbidden"));
    assert!(!error.contains("forbidden-legacy-file"));
}
