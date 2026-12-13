//! Disposable real Vault TLS qualification; no paid service or production token.
#![cfg(unix)]
use fastgentic_provider_contracts::{
    Scope,
    value_secrets::{Metadata, State},
};
use fastgentic_value_secrets::{Error, Grant, Operation, VaultTransit};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{Value, json};
use std::{
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;
#[path = "support/cache_process.rs"]
mod cache_process;
#[path = "support/envelope_route.rs"]
mod envelope_route;
#[path = "support/recovery.rs"]
mod recovery;

#[tokio::test]
#[ignore = "requires real TLS Vault and actual signed P3 internal envelope-key component"]
async fn signed_internal_envelope_key_route_preserves_scopes_and_ciphertext() {
    tokio::time::timeout(
        Duration::from_secs(180),
        exercise(None, Extension::KeyRoute),
    )
    .await
    .expect("signed envelope-key qualification deadline");
}
#[path = "support/identity.rs"]
mod signed_identity;
#[path = "support/signing.rs"]
mod signed_signing;
#[path = "support/workload.rs"]
mod workload;

#[tokio::test]
#[ignore = "requires disposable persistent TLS Vault and actual signed P3 SQLite provider"]
async fn sqlite_and_persistent_vault_restore_into_a_fresh_sealed_process() {
    tokio::time::timeout(Duration::from_secs(300), recovery::qualify(false))
        .await
        .expect("cold restore qualification deadline");
}

#[tokio::test]
#[ignore = "requires task-owned TLS PostgreSQL VM, persistent TLS Vault and actual signed P3 PostgreSQL provider"]
async fn postgresql_and_persistent_vault_restore_into_a_fresh_sealed_process() {
    tokio::time::timeout(Duration::from_secs(300), recovery::qualify(true))
        .await
        .expect("cold PostgreSQL restore qualification deadline");
}

#[tokio::test]
#[ignore = "private subprocess entrypoint for the real signed SQL cache fixture"]
async fn runtime_cache_process_child() {
    cache_process::child().await;
}
#[path = "support/sql.rs"]
mod signed_sql;
struct Vault(Child);
impl Drop for Vault {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
async fn admin(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    path: &str,
    body: Value,
) -> Value {
    let response = client
        .post(format!("{base}/v1/{path}"))
        .header("X-Vault-Token", token)
        .json(&body)
        .send()
        .await
        .unwrap();
    assert!(
        response.status().is_success(),
        "fixture setup HTTP {}",
        response.status()
    );
    let bytes = response.bytes().await.unwrap();
    if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    }
}
#[tokio::test]
#[ignore = "requires real local Vault binary; starts disposable TLS dev service"]
async fn real_vault_envelope_tamper_rewrap_retention_and_revocation() {
    exercise(None, Extension::None).await;
}
#[tokio::test]
#[ignore = "requires real Vault and actual signed P3 SQL/worker/SQLite journal components"]
async fn vault_envelopes_persist_only_ciphertext_through_real_signed_sql() {
    exercise(Some(false), Extension::None).await;
}

#[tokio::test]
#[ignore = "requires real Vault, task-owned PostgreSQL TLS VM and actual signed P3 components"]
async fn vault_envelopes_use_real_signed_postgresql_and_wal() {
    exercise(Some(true), Extension::None).await;
}

#[tokio::test]
#[ignore = "requires real Vault and the unchanged signed P3 Vault signing component"]
async fn envelope_operations_preserve_existing_signed_ed25519_provider() {
    exercise(None, Extension::Signing).await;
}
#[tokio::test]
#[ignore = "requires real Vault OIDC and actual unchanged signed identity/SQL components"]
async fn signed_oidc_identity_gates_cached_value_reads_expiry_refresh_and_revocation() {
    exercise(Some(false), Extension::Identity).await;
}
enum Extension {
    None,
    Signing,
    Identity,
    Workload,
    KeyRoute,
    WorkloadKeyRoute,
}
#[tokio::test]
#[ignore = "requires disposable real TLS Vault with its actual JWT auth plugin"]
async fn workload_assertions_bootstrap_expire_reauthenticate_and_revoke() {
    exercise(None, Extension::Workload).await;
}
#[tokio::test]
#[ignore = "requires real TLS Vault JWT/OIDC and actual signed P3 SQLite/identity components"]
async fn workload_identity_decrypts_real_signed_database_without_static_runtime_token() {
    exercise(Some(false), Extension::Workload).await;
}
#[tokio::test]
#[ignore = "requires task-owned TLS PostgreSQL, TLS Vault JWT/OIDC and actual signed P3 providers"]
async fn workload_identity_decrypts_real_signed_postgresql_without_static_runtime_token() {
    exercise(Some(true), Extension::Workload).await;
}
#[tokio::test]
#[ignore = "requires real TLS Vault JWT/OIDC and actual signed P3 SQLite, identity and envelope-key components"]
async fn signed_sqlite_identity_and_workload_credentials_use_signed_key_unwrap() {
    tokio::time::timeout(
        Duration::from_secs(360),
        exercise(Some(false), Extension::WorkloadKeyRoute),
    )
    .await
    .expect("signed SQLite/key/identity qualification deadline");
}
#[tokio::test]
#[ignore = "requires task-owned TLS PostgreSQL and actual signed P3 SQL, identity and envelope-key components"]
async fn signed_postgresql_identity_and_workload_credentials_use_signed_key_unwrap() {
    tokio::time::timeout(
        Duration::from_secs(360),
        exercise(Some(true), Extension::WorkloadKeyRoute),
    )
    .await
    .expect("signed PostgreSQL/key/identity qualification deadline");
}
async fn exercise(sql: Option<bool>, extension: Extension) {
    let directory = tempfile::tempdir().unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let mut random = [0; 32];
    SystemRandom::new().fill(&mut random).unwrap();
    let root = Zeroizing::new(hex::encode(random));
    let executable = std::env::var_os("FASTGENTIC_TEST_VAULT").unwrap_or_else(|| "vault".into());
    let child = Command::new(executable)
        .args(["server", "-dev", "-dev-tls", "-dev-no-store-token"])
        .arg(format!("-dev-listen-address={address}"))
        .arg(format!("-dev-tls-cert-dir={}", directory.path().display()))
        .env("VAULT_DEV_ROOT_TOKEN_ID", root.as_str())
        .current_dir(directory.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut vault = Vault(child);
    let base = format!("https://{address}");
    let started = Instant::now();
    let _ = rustls::ClientConfig::builder();
    let (client, ca) = loop {
        assert!(
            vault.0.try_wait().unwrap().is_none(),
            "disposable Vault exited before readiness"
        );
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "Vault readiness deadline"
        );
        if let Ok(ca) = std::fs::read(directory.path().join("vault-ca.pem")) {
            let client = reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .timeout(Duration::from_secs(5))
                .add_root_certificate(reqwest::Certificate::from_pem(&ca).unwrap())
                .build()
                .unwrap();
            if client
                .get(format!("{base}/v1/sys/health"))
                .send()
                .await
                .is_ok_and(|r| r.status().is_success())
            {
                break (client, ca);
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    admin(
        &client,
        &base,
        &root,
        "sys/mounts/transit",
        json!({"type":"transit"}),
    )
    .await;
    admin(
        &client,
        &base,
        &root,
        "transit/keys/envelope",
        json!({"type":"aes256-gcm96","derived":true,"exportable":false,"allow_plaintext_backup":false}),
    )
    .await;
    admin(&client,&base,&root,"sys/policies/acl/fixture-envelope",json!({"policy":"path \"transit/keys/envelope\" { capabilities = [\"read\"] }\npath \"transit/encrypt/envelope\" { capabilities = [\"update\"] }\npath \"transit/decrypt/envelope\" { capabilities = [\"update\"] }\npath \"transit/rewrap/envelope\" { capabilities = [\"update\"] }"})).await;
    let issued=admin(&client,&base,&root,"auth/token/create",json!({"policies":["fixture-envelope"],"no_default_policy":true,"ttl":"300s","renewable":false})).await;
    let token = Zeroizing::new(issued["auth"]["client_token"].as_str().unwrap().to_owned());
    let metadata = Metadata {
        schema_version: 1,
        scope: Scope {
            project: "fixture".into(),
            environment: "local".into(),
            application: "review".into(),
            tenant: "firm-a".into(),
        },
        name: "model-key".into(),
        version: 1,
        state: State::Present,
    };
    let grant = Grant {
        actor: "native-model".into(),
        scope: metadata.scope.clone(),
        names: ["model-key".into(), "second-key".into()].into(),
        operations: [Operation::Encrypt, Operation::Decrypt, Operation::Rewrap].into(),
    };
    let provider = VaultTransit::new(&base, "envelope", 1, Some(&ca), false).unwrap();
    let resolve = || Ok(Zeroizing::new(token.to_string()));
    let secret = "fictional-envelope-value-not-a-production-credential";
    let sealed = provider
        .seal(&grant, "native-model", metadata.clone(), secret, resolve)
        .await
        .unwrap();
    assert!(!serde_json::to_string(&sealed).unwrap().contains(secret));
    let workload = if matches!(extension, Extension::Workload | Extension::WorkloadKeyRoute) {
        Some(
            workload::qualify(
                &client,
                &base,
                &root,
                (&provider, &grant, &metadata, &sealed),
            )
            .await,
        )
    } else {
        None
    };
    assert_eq!(
        provider
            .open(&grant, "native-model", &metadata, &sealed, resolve)
            .await
            .unwrap()
            .as_slice(),
        secret.as_bytes()
    );
    assert!(matches!(
        provider
            .open(&grant, "foreign-worker", &metadata, &sealed, || panic!(
                "unauthorized call resolved a token"
            ))
            .await,
        Err(Error::Denied)
    ));
    let mut swapped = sealed.clone();
    swapped.metadata.name = "second-key".into();
    assert!(matches!(
        provider
            .open(&grant, "native-model", &swapped.metadata, &swapped, resolve)
            .await,
        Err(Error::Integrity)
    ));
    let mut tampered = sealed.clone();
    tampered.nonce_hex.replace_range(
        ..2,
        if &sealed.nonce_hex[..2] == "00" {
            "01"
        } else {
            "00"
        },
    );
    assert!(matches!(
        provider
            .open(&grant, "native-model", &metadata, &tampered, resolve)
            .await,
        Err(Error::Integrity)
    ));
    let mut changed_version = sealed.clone();
    changed_version.metadata.version = 2;
    assert!(matches!(
        provider
            .open(
                &grant,
                "native-model",
                &changed_version.metadata,
                &changed_version,
                resolve
            )
            .await,
        Err(Error::Integrity)
    ));
    admin(
        &client,
        &base,
        &root,
        "transit/keys/envelope/rotate",
        json!({}),
    )
    .await;
    let rotated = VaultTransit::new(&base, "envelope", 2, Some(&ca), false).unwrap();
    let rewrapped = rotated
        .rewrap(&grant, "native-model", &metadata, &sealed, resolve)
        .await
        .unwrap();
    assert_eq!(rewrapped.wrapped_key.key_version, 2);
    assert_eq!(rewrapped.ciphertext_base64, sealed.ciphertext_base64);
    assert_eq!(rewrapped.nonce_hex, sealed.nonce_hex);
    assert_eq!(
        rotated
            .open(&grant, "native-model", &metadata, &rewrapped, resolve)
            .await
            .unwrap()
            .as_slice(),
        secret.as_bytes()
    );
    // Keeping old KEKs permits required backups until migration is verified.
    assert_eq!(
        rotated
            .open(&grant, "native-model", &metadata, &sealed, resolve)
            .await
            .unwrap()
            .as_slice(),
        secret.as_bytes()
    );
    // This scoped value token cannot use the separate existing signing API.
    let denied = client
        .post(format!("{base}/v1/transit/sign/envelope"))
        .header("X-Vault-Token", token.as_str())
        .json(&json!({"input":"Zml4dHVyZQ=="}))
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status().as_u16(), 403);
    let mut next = metadata.clone();
    next.version = 2;
    let changed = rotated
        .seal(
            &grant,
            "native-model",
            next.clone(),
            "new fictional value",
            resolve,
        )
        .await
        .unwrap();
    if matches!(extension, Extension::Signing) {
        signed_signing::qualify(&client, &base, &root, &token, &ca, address).await;
    }
    assert_ne!(changed.ciphertext_base64, rewrapped.ciphertext_base64);
    assert_eq!(
        rotated
            .open(&grant, "native-model", &next, &changed, resolve)
            .await
            .unwrap()
            .as_slice(),
        b"new fictional value"
    );
    let rotated = if matches!(extension, Extension::KeyRoute | Extension::WorkloadKeyRoute) {
        let route = envelope_route::qualify(&client, &base, &root, &ca, address, &metadata).await;
        rotated.with_key_route(route)
    } else {
        rotated
    };
    if let Some(postgres) = sql {
        let identity = if matches!(
            extension,
            Extension::Identity | Extension::Workload | Extension::WorkloadKeyRoute
        ) {
            Some(
                signed_identity::Identity::new(&client, &base, &root, &ca, address, &metadata)
                    .await,
            )
        } else {
            None
        };
        signed_sql::qualify(
            &sealed,
            &rewrapped,
            &changed,
            &[secret, "new fictional value"],
            postgres,
            (&rotated, token.as_str(), &base, &ca),
            (identity.as_ref(), workload.as_ref()),
        )
        .await;
    }
    let untrusted = VaultTransit::new(&base, "envelope", 2, None, false).unwrap();
    assert!(matches!(
        untrusted
            .open(&grant, "native-model", &metadata, &rewrapped, resolve)
            .await,
        Err(Error::Unavailable)
    ));
    admin(
        &client,
        &base,
        &root,
        "transit/keys/wrong-type",
        json!({"type":"ed25519"}),
    )
    .await;
    let wrong_type = VaultTransit::new(&base, "wrong-type", 1, Some(&ca), false).unwrap();
    assert!(matches!(
        wrong_type
            .seal(&grant, "native-model", metadata.clone(), secret, || Ok(
                Zeroizing::new(root.to_string())
            ))
            .await,
        Err(Error::Integrity)
    ));
    admin(
        &client,
        &base,
        &root,
        "transit/keys/not-derived",
        json!({"type":"aes256-gcm96","derived":false}),
    )
    .await;
    let not_derived = VaultTransit::new(&base, "not-derived", 1, Some(&ca), false).unwrap();
    assert!(matches!(
        not_derived
            .seal(&grant, "native-model", metadata.clone(), secret, || Ok(
                Zeroizing::new(root.to_string())
            ))
            .await,
        Err(Error::Integrity)
    ));
    admin(
        &client,
        &base,
        &root,
        "auth/token/revoke",
        json!({"token":token.as_str()}),
    )
    .await;
    assert!(matches!(
        rotated
            .open(&grant, "native-model", &metadata, &rewrapped, resolve)
            .await,
        Err(Error::Denied)
    ));
    drop(vault);
    assert!(std::net::TcpStream::connect(address).is_err());
    println!(
        "real TLS Vault: AEAD roundtrip, swapped-name/version and nonce tampering, DEK rewrap, retained old-key restore, signing separation and revocation passed"
    );
}

#[test]
#[ignore = "requires explicitly selected task-owned PostgreSQL TLS VM"]
fn actual_postgres_schema_compiles_independently_of_signed_wasm() {
    signed_sql::check_postgres_schema();
}

#[tokio::test]
#[ignore = "requires task-owned PostgreSQL TLS VM and actual signed P3 PostgreSQL component"]
async fn actual_signed_postgres_read_only_transport_probe() {
    signed_sql::check_postgres_transport().await;
}
