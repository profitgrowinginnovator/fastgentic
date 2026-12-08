use ed25519_dalek::{Signer, SigningKey};
use fastgentic_kernel::{
    FileGrant, Kernel, Limits, Principal,
    artifact::{self, Manifest, SignedRelease, TrustRoot},
    contracts::{ABI, StepResult},
};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Duration,
};
pub(super) const EXP: u64 = 4102444800000;
pub(super) fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
pub(super) fn key() -> SigningKey {
    SigningKey::from_bytes(&[42; 32])
}
pub(super) fn kernel() -> Kernel {
    Kernel::new(
        [(
            "fixture".into(),
            TrustRoot {
                key: key().verifying_key(),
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
    .unwrap()
}
pub(super) fn actor(route: &str, scopes: &[String]) -> Principal {
    let mut grants: BTreeSet<_> = scopes.iter().cloned().collect();
    grants.insert(format!("invoke:{route}"));
    Principal {
        actor: "alice".into(),
        tenant: "acme".into(),
        scopes: grants,
    }
}
pub(super) fn contract(route: &str) -> String {
    format!("local.{route}@1")
}
pub(super) async fn register(
    k: &Kernel,
    route: &str,
    bytes: &[u8],
    scopes: &[String],
    dir: Option<&Path>,
) {
    register_contract(k, route, contract(route), bytes, scopes, dir).await;
}
pub(super) async fn register_contract(
    k: &Kernel,
    route: &str,
    interface: String,
    bytes: &[u8],
    scopes: &[String],
    dir: Option<&Path>,
) {
    let manifest = serde_json::to_string(&Manifest {
        schema: 1,
        abi: ABI.into(),
        sha256: artifact::digest(bytes),
        tenant: "acme".into(),
        capability: route.into(),
        contract: interface,
        max_grants: scopes.iter().cloned().collect(),
        valid_until_unix_ms: EXP,
    })
    .unwrap();
    let release = SignedRelease {
        key_id: "fixture".into(),
        signature: hex::encode(key().sign(manifest.as_bytes()).to_bytes()),
        manifest,
    };
    let mut files = dir
        .map(|path| {
            vec![FileGrant {
                scope: format!("fs:{route}"),
                path: path.into(),
                guest_path: "/data".into(),
                read_only: route == "secrets",
            }]
        })
        .unwrap_or_default();
    if route == "sql" {
        files.push(FileGrant {
            scope: "fs:sql".into(),
            path: dir.unwrap().with_file_name("statements"),
            guest_path: "/statements".into(),
            read_only: true,
        });
    }
    k.register_scoped(
        route.into(),
        bytes.to_vec(),
        serde_json::to_vec(&release).unwrap(),
        files,
    )
    .await
    .unwrap();
}
pub(super) async fn call(k: &Kernel, route: &str, scopes: &[String], input: Value) -> StepResult {
    k.invoke(
        actor(route, scopes),
        route.into(),
        contract(route),
        "probe".into(),
        serde_json::to_vec(&input).unwrap(),
        Default::default(),
    )
    .await
}
pub(super) fn value(result: StepResult) -> Value {
    match result {
        StepResult::Completed(bytes) => serde_json::from_slice(&bytes).unwrap(),
        other => panic!("{other:?}"),
    }
}
