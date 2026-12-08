mod signed_support;
use fastgentic_kernel::{Kernel, Limits, contracts::ErrorCode};
use fastgentic_kernel::{
    artifact::{self, SignedRelease, TrustRoots},
    contracts::StepResult,
};
use signed_support::*;
use std::{path::PathBuf, time::Duration};
use tokio_util::sync::CancellationToken;
async fn kernel(limits: Limits) -> Kernel {
    let kernel = Kernel::new(roots(), limits).unwrap();
    let bytes = fixture();
    kernel
        .register("echo".into(), bytes.clone(), release(&bytes, "acme"))
        .await
        .unwrap();
    kernel
        .register("foreign".into(), bytes.clone(), release(&bytes, "other"))
        .await
        .unwrap();
    kernel
}
#[test]
fn signatures_and_tampering_fail_closed() {
    let bytes = fixture();
    let signed = release(&bytes, "acme");
    assert!(artifact::verify(&bytes, &signed, &roots(), 1).is_ok());
    let mut corrupt = bytes.clone();
    corrupt[12] ^= 1;
    assert!(matches!(
        artifact::verify(&corrupt, &signed, &roots(), 1),
        Err(artifact::LoadError::Digest)
    ));
    let mut envelope: SignedRelease = serde_json::from_slice(&signed).unwrap();
    envelope.manifest.push(' ');
    assert!(matches!(
        artifact::verify(&bytes, &serde_json::to_vec(&envelope).unwrap(), &roots(), 1),
        Err(artifact::LoadError::Signature)
    ));
    assert!(artifact::verify(&bytes, &signed, &TrustRoots::new(), 1).is_err());
    let mut revoked = roots();
    revoked.values_mut().for_each(|key| key.revoked = true);
    assert!(artifact::verify(&bytes, &signed, &revoked, 1).is_err());
    assert!(artifact::verify(&bytes, &signed, &roots(), EXPIRY).is_err());
}
#[tokio::test]
async fn signed_component_identity_and_boundaries() {
    let kernel = kernel(Limits::default()).await;
    let empty = b"\0asm\x0d\0\x01\0";
    let bad = kernel
        .register("echo".into(), empty.to_vec(), release(empty, "acme"))
        .await;
    assert!(matches!(bad, Err(artifact::LoadError::Abi)));
    assert_eq!(
        completed(invoke(&kernel, r#"{"value":42}"#).await),
        serde_json::json!({"value":42})
    );
    assert_eq!(
        completed(invoke(&kernel, r#"{"test":"dispatch"}"#).await),
        serde_json::json!({"actor":"alice","tenant":"acme"})
    );
    failed(
        invoke(&kernel, r#"{"test":"cross-tenant"}"#).await,
        ErrorCode::Denied,
    );
    failed(
        invoke(&kernel, r#"{"test":"unknown"}"#).await,
        ErrorCode::Unavailable,
    );
    failed(
        kernel
            .invoke(
                principal("acme"),
                "echo".into(),
                "unknown.contract@1".into(),
                "x".into(),
                b"{}".to_vec(),
                CancellationToken::new(),
            )
            .await,
        ErrorCode::Incompatible,
    );
    failed(
        kernel
            .invoke(
                principal("other"),
                "echo".into(),
                "example.echo@1".into(),
                "x".into(),
                b"{}".to_vec(),
                CancellationToken::new(),
            )
            .await,
        ErrorCode::Denied,
    );
    let mut no_scope = principal("acme");
    no_scope.scopes.clear();
    failed(
        kernel
            .invoke(
                no_scope,
                "echo".into(),
                "example.echo@1".into(),
                "x".into(),
                b"{}".to_vec(),
                CancellationToken::new(),
            )
            .await,
        ErrorCode::Denied,
    );
    failed(invoke(&kernel, "not-json").await, ErrorCode::InvalidInput);
    assert_eq!(
        completed(invoke(&kernel, r#"{"test":"network"}"#).await),
        false
    );
    assert_eq!(
        completed(invoke(&kernel, r#"{"test":"filesystem"}"#).await),
        false
    );
    kernel.revoke_key("synthetic-test-only").await;
    failed(invoke(&kernel, "{}").await, ErrorCode::Denied);
}
#[tokio::test]
async fn bounded_reentrancy_fuel_memory_timeout_and_cancel() {
    let kernel = kernel(Limits {
        depth: 2,
        timeout: Duration::from_secs(2),
        ..Limits::default()
    })
    .await;
    failed(
        invoke(&kernel, r#"{"test":"recurse"}"#).await,
        ErrorCode::Denied,
    );
    failed(
        invoke(&kernel, r#"{"test":"fuel"}"#).await,
        ErrorCode::Exhausted,
    );
    // A fresh store is created after every trap, so the next test is meaningful.
    let memory = invoke(&kernel, r#"{"test":"memory"}"#).await;
    assert!(matches!(memory, StepResult::Failed(_)), "{memory:?}");
    assert_eq!(
        completed(invoke(&kernel, "{}").await),
        serde_json::json!({})
    );
    failed(
        invoke(&kernel, r#"{"test":"wait"}"#).await,
        ErrorCode::Timeout,
    );
    let cancel = CancellationToken::new();
    let request = cancel.clone();
    let caller = kernel.clone();
    let task = tokio::spawn(async move {
        caller
            .invoke(
                principal("acme"),
                "echo".into(),
                "example.echo@1".into(),
                "cancelled".into(),
                br#"{"test":"wait"}"#.to_vec(),
                request,
            )
            .await
    });
    tokio::time::sleep(Duration::from_millis(30)).await;
    cancel.cancel();
    failed(
        tokio::time::timeout(Duration::from_secs(1), task)
            .await
            .unwrap()
            .unwrap(),
        ErrorCode::Cancelled,
    );
    assert_eq!(
        completed(invoke(&kernel, "{}").await),
        serde_json::json!({})
    );
}
#[tokio::test]
async fn create_offline_cli_fixture_and_export_definition() {
    let kernel = kernel(Limits::default()).await;
    let definition = kernel
        .export_definition(principal("acme"), "echo".into())
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&definition).unwrap()["application_id"],
        "signed-fixture"
    );
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/pr-02");
    std::fs::create_dir_all(&out).unwrap();
    let bytes = fixture();
    std::fs::write(out.join("fixture.wasm"), &bytes).unwrap();
    std::fs::write(out.join("fixture.release.json"), release(&bytes, "acme")).unwrap();
    let config = serde_json::json!({"trust_roots":{"synthetic-test-only":{"public_key":hex::encode(key().verifying_key().to_bytes()),"valid_until_unix_ms":EXPIRY,"revoked":false}},"identities":{"local-test":{"tenant":"acme","actor":"alice","scopes":scopes()}},"routes":{"echo":{"component":"fixture.wasm","release":"fixture.release.json"}}});
    std::fs::write(
        out.join("deployment.json"),
        serde_json::to_vec_pretty(&config).unwrap(),
    )
    .unwrap();
    std::fs::write(out.join("input.json"), br#"{"test":"dispatch"}"#).unwrap();
}
