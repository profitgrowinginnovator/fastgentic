//! Exercise the unchanged signed Ed25519 provider against the same real Vault.
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, SigningKey, VerifyingKey};
use fastgentic_kernel::{
    FileGrant, Kernel, Limits, Principal,
    artifact::TrustRoot,
    contracts::{ErrorCode, StepResult},
};
use rustls::pki_types::{CertificateDer, pem::PemObject};
use serde_json::{Value, json};
use std::{collections::BTreeSet, net::SocketAddr, time::Duration};
use zeroize::Zeroizing;

async fn call(
    kernel: &Kernel,
    scopes: BTreeSet<String>,
    tenant: &str,
    request: Value,
) -> StepResult {
    kernel
        .invoke(
            Principal {
                actor: "signing-fixture".into(),
                tenant: tenant.into(),
                scopes,
            },
            "secrets".into(),
            "enterprise.secrets@1".into(),
            "signing-regression".into(),
            request.to_string().into_bytes(),
            Default::default(),
        )
        .await
}
fn completed(result: StepResult) -> Value {
    match result {
        StepResult::Completed(bytes) => serde_json::from_slice(&bytes).unwrap(),
        other => panic!("signed Ed25519 regression: {other:?}"),
    }
}
pub async fn qualify(
    client: &reqwest::Client,
    base: &str,
    root: &str,
    value_token: &str,
    ca: &[u8],
    address: SocketAddr,
) {
    super::admin(
        client,
        base,
        root,
        "transit/keys/signing",
        json!({"type":"ed25519","exportable":false}),
    )
    .await;
    super::admin(client,base,root,"sys/policies/acl/fixture-signing",json!({"policy":"path \"transit/keys/signing\" { capabilities = [\"read\"] }\npath \"transit/sign/signing\" { capabilities = [\"update\"] }"})).await;
    let issued=super::admin(client,base,root,"auth/token/create",json!({"policies":["fixture-signing"],"no_default_policy":true,"ttl":"300s","renewable":false})).await;
    let token = Zeroizing::new(issued["auth"]["client_token"].as_str().unwrap().to_owned());
    let directory = tempfile::tempdir().unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let write = |name: &str, bytes: &[u8]| {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(directory.path().join(name))
            .unwrap();
        file.write_all(bytes).unwrap();
    };
    write("token", token.as_bytes());
    write(
        "ca.der",
        CertificateDer::from_pem_slice(ca).unwrap().as_ref(),
    );
    write("config.json",json!({"tenant":"firm-a","endpoint":address,"server_name":"localhost","keys":{"document":{"transit_name":"signing","version":1}}}).to_string().as_bytes());
    let key = SigningKey::from_bytes(&[83; 32]);
    let kernel = Kernel::new(
        [(
            "fixture".into(),
            TrustRoot {
                key: key.verifying_key(),
                valid_until_unix_ms: 4102444800000,
                revoked: false,
            },
        )]
        .into(),
        Limits {
            timeout: Duration::from_secs(40),
            fuel: 600_000_000,
            memory: 32 << 20,
            ..Limits::default()
        },
    )
    .unwrap();
    let scopes: BTreeSet<String> = [
        "invoke:secrets".into(),
        "fs:secrets".into(),
        "secret:document".into(),
        format!("tcp:connect:{address}"),
    ]
    .into();
    super::signed_sql::register(
        &kernel,
        &key,
        "firm-a",
        ("secrets", "enterprise.secrets@1"),
        std::fs::read(
            std::env::var_os("FASTGENTIC_SIGNING_WASM")
                .expect("actual unchanged P3 signing component required"),
        )
        .unwrap(),
        vec![FileGrant {
            scope: "fs:secrets".into(),
            path: directory.path().into(),
            guest_path: "/binding".into(),
            read_only: true,
        }],
        scopes.clone(),
    )
    .await;
    let resolved = completed(
        call(
            &kernel,
            scopes.clone(),
            "firm-a",
            json!({"op":"resolve","name":"document"}),
        )
        .await,
    );
    assert_eq!(resolved["handle"], "document");
    let public: [u8; 32] = hex::decode(resolved["public_key"].as_str().unwrap())
        .unwrap()
        .try_into()
        .unwrap();
    let data = b"synthetic document digest; no secret material";
    let sign = json!({"op":"sign","name":"document","data_hex":hex::encode(data)});
    let first = completed(call(&kernel, scopes.clone(), "firm-a", sign.clone()).await);
    let signature =
        Signature::from_slice(&hex::decode(first["signature"].as_str().unwrap()).unwrap()).unwrap();
    VerifyingKey::from_bytes(&public)
        .unwrap()
        .verify_strict(data, &signature)
        .unwrap();
    let mut missing = scopes.clone();
    missing.remove("secret:document");
    assert!(
        matches!(call(&kernel,missing,"firm-a",sign.clone()).await,StepResult::Failed(f) if f.code==ErrorCode::Denied)
    );
    assert!(
        matches!(call(&kernel,scopes.clone(),"foreign",sign.clone()).await,StepResult::Failed(f) if f.code==ErrorCode::Denied)
    );
    // Rotating the signing key preserves the binding's explicitly pinned v1.
    super::admin(client, base, root, "transit/keys/signing/rotate", json!({})).await;
    assert_eq!(
        completed(call(&kernel, scopes.clone(), "firm-a", sign.clone()).await),
        first
    );
    // Neither role may exercise the other key's operation.
    for (credential, path, body) in [
        (
            value_token,
            "transit/sign/signing",
            json!({"input":STANDARD.encode(data)}),
        ),
        (
            token.as_str(),
            "transit/decrypt/envelope",
            json!({"ciphertext":"vault:v1:fixture"}),
        ),
    ] {
        let response = client
            .post(format!("{base}/v1/{path}"))
            .header("X-Vault-Token", credential)
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), 403);
    }
    super::admin(
        client,
        base,
        root,
        "auth/token/revoke",
        json!({"token":token.as_str()}),
    )
    .await;
    assert!(
        matches!(call(&kernel,scopes,"firm-a",sign).await,StepResult::Failed(f) if f.code==ErrorCode::Denied)
    );
    println!(
        "signed unchanged P3 Ed25519: resolve, verified signature, pinned-version rotation, scope/tenant denial, separate value/signing roles and revoked token passed"
    );
}
