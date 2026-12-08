use ed25519_dalek::{Signer, SigningKey};
use fastgentic_kernel::{
    FileGrant, Kernel, Limits, Principal,
    artifact::{self, LoadError, Manifest, SignedRelease, TrustRoot, TrustRoots},
    contracts::{ABI, StepResult},
};
use std::{
    collections::BTreeSet,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};
use tokio_util::sync::CancellationToken;
const EXPIRY: u64 = 4_102_444_800_000;
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}
fn key() -> SigningKey {
    SigningKey::from_bytes(&[25; 32])
}
fn roots() -> TrustRoots {
    [(
        "test-owner".into(),
        TrustRoot {
            key: key().verifying_key(),
            valid_until_unix_ms: EXPIRY,
            revoked: false,
        },
    )]
    .into()
}
fn files(path: PathBuf) -> Vec<FileGrant> {
    vec![FileGrant {
        scope: "fs:state".into(),
        path,
        guest_path: "/data".into(),
        read_only: false,
    }]
}
fn release(bytes: &[u8]) -> Vec<u8> {
    let manifest = serde_json::to_string(&Manifest {
        schema: 1,
        abi: ABI.into(),
        sha256: artifact::digest(bytes),
        tenant: "acme".into(),
        capability: "state".into(),
        contract: "fastgentic.execution-store@1".into(),
        max_grants: ["fs:state".into(), "execution-store.manage".into()].into(),
        valid_until_unix_ms: EXPIRY,
    })
    .unwrap();
    let signature = hex::encode(key().sign(manifest.as_bytes()).to_bytes());
    serde_json::to_vec(&SignedRelease {
        key_id: "test-owner".into(),
        manifest,
        signature,
    })
    .unwrap()
}
fn kernel() -> Kernel {
    Kernel::new(
        roots(),
        Limits {
            memory: 32 * 1024 * 1024,
            fuel: 200_000_000,
            timeout: Duration::from_secs(15),
            ..Limits::default()
        },
    )
    .unwrap()
}
#[tokio::test]
async fn real_sqlite_serializes_and_resource_owner_survives_process_kill() {
    let out = root().join("target/pr-04").join(format!(
        "ownership-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&out).unwrap();
    let bytes = std::fs::read(root().join("target/wasm32-wasip3/debug/sqlite-provider.wasm"))
        .expect("build real SQLite P3 component first");
    let signed = release(&bytes);
    let directory = out.join("state");
    std::fs::create_dir_all(directory.join("nested")).unwrap();
    let owner = kernel();
    owner
        .register_scoped(
            "state".into(),
            bytes.clone(),
            signed.clone(),
            files(directory.clone()),
        )
        .await
        .unwrap();
    let scopes: BTreeSet<String> = [
        "invoke:state".into(),
        "fs:state".into(),
        "execution-store.manage".into(),
    ]
    .into();
    let mut tasks = vec![];
    for i in 0..4 {
        let kernel = owner.clone();
        let scopes = scopes.clone();
        tasks.push(tokio::spawn(async move {
            kernel
                .invoke(
                    Principal {
                        tenant: "acme".into(),
                        actor: "store-service".into(),
                        scopes,
                    },
                    "state".into(),
                    "fastgentic.execution-store@1".into(),
                    format!("probe-{i}"),
                    br#"{"op":"health"}"#.to_vec(),
                    CancellationToken::new(),
                )
                .await
        }));
    }
    let mut values = vec![];
    for task in tasks {
        match task.await.unwrap() {
            StepResult::Completed(bytes) => values.push(
                serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["value"]["schema"]
                    .as_i64()
                    .unwrap(),
            ),
            other => panic!("SQLite execution failed: {other:?}"),
        }
    }
    values.sort();
    assert_eq!(values, vec![1, 1, 1, 1]);
    let denied = kernel();
    assert!(matches!(
        denied
            .register_scoped(
                "state".into(),
                bytes.clone(),
                signed.clone(),
                files(directory.clone())
            )
            .await,
        Err(LoadError::Resource)
    ));
    assert!(matches!(
        denied
            .register_scoped(
                "nested".into(),
                bytes.clone(),
                signed.clone(),
                files(directory.join("nested"))
            )
            .await,
        Err(LoadError::Resource)
    ));
    drop(owner);
    let restored = kernel();
    restored
        .register_scoped(
            "state".into(),
            bytes.clone(),
            signed.clone(),
            files(directory.clone()),
        )
        .await
        .unwrap();
    drop(restored);
    let artifact = out.join("provider.wasm");
    let envelope = out.join("provider.release.json");
    std::fs::write(&artifact, &bytes).unwrap();
    std::fs::write(&envelope, &signed).unwrap();
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let mut child = Command::new(
        root()
            .join("target")
            .join(profile)
            .join("examples/file-owner"),
    )
    .args([
        artifact.as_os_str(),
        envelope.as_os_str(),
        directory.as_os_str(),
    ])
    .stdout(Stdio::piped())
    .spawn()
    .expect("build file-owner example first");
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line.trim(), "OWNER_READY");
    let competing = kernel();
    assert!(matches!(
        competing
            .register_scoped(
                "state".into(),
                bytes.clone(),
                signed.clone(),
                files(directory.clone())
            )
            .await,
        Err(LoadError::Resource)
    ));
    child.kill().unwrap();
    child.wait().unwrap();
    competing
        .register_scoped("state".into(), bytes, signed, files(directory))
        .await
        .unwrap();
    drop(competing);
    std::fs::remove_dir_all(out).unwrap();
}
