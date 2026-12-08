use ed25519_dalek::{Signer, SigningKey};
use fastgentic_kernel::{
    Kernel, Principal,
    artifact::{self, Manifest, SignedRelease, TrustRoot, TrustRoots},
    contracts::{ABI, ErrorCode, StepResult},
};
use std::{collections::BTreeSet, path::PathBuf};
use tokio_util::sync::CancellationToken;

pub(super) const EXPIRY: u64 = 4_102_444_800_000;
pub(super) fn key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
} // Public synthetic test identity, never a deployment key.
pub(super) fn roots() -> TrustRoots {
    [(
        "synthetic-test-only".into(),
        TrustRoot {
            key: key().verifying_key(),
            valid_until_unix_ms: EXPIRY,
            revoked: false,
        },
    )]
    .into()
}
pub(super) fn scopes() -> BTreeSet<String> {
    ["invoke:echo", "invoke:foreign", "invoke:missing"]
        .into_iter()
        .map(String::from)
        .collect()
}
pub(super) fn principal(tenant: &str) -> Principal {
    Principal {
        tenant: tenant.into(),
        actor: "alice".into(),
        scopes: scopes(),
    }
}
pub(super) fn fixture() -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/wasm32-wasip3/debug/kernel-fixture.wasm"),
    )
    .expect("build real kernel-fixture for wasm32-wasip3 first")
}
pub(super) fn release(bytes: &[u8], tenant: &str) -> Vec<u8> {
    let manifest = serde_json::to_string(&Manifest {
        schema: 1,
        abi: ABI.into(),
        sha256: artifact::digest(bytes),
        tenant: tenant.into(),
        capability: "test".into(),
        contract: "example.echo@1".into(),
        max_grants: scopes(),
        valid_until_unix_ms: EXPIRY,
    })
    .unwrap();
    let signature = hex::encode(key().sign(manifest.as_bytes()).to_bytes());
    serde_json::to_vec(&SignedRelease {
        key_id: "synthetic-test-only".into(),
        manifest,
        signature,
    })
    .unwrap()
}
pub(super) async fn invoke(kernel: &Kernel, value: &str) -> StepResult {
    kernel
        .invoke(
            principal("acme"),
            "echo".into(),
            "example.echo@1".into(),
            "execution-1".into(),
            value.as_bytes().to_vec(),
            CancellationToken::new(),
        )
        .await
}
pub(super) fn failed(result: StepResult, expected: ErrorCode) {
    match result {
        StepResult::Failed(value) => assert_eq!(value.code, expected),
        other => panic!("expected {expected:?}, got {other:?}"),
    }
}
pub(super) fn completed(result: StepResult) -> serde_json::Value {
    match result {
        StepResult::Completed(value) => serde_json::from_slice(&value).unwrap(),
        other => panic!("expected completion, got {other:?}"),
    }
}
