//! Actual cold SQLite + persistent Vault recovery; no production state/keys.
use ed25519_dalek::SigningKey;
use fastgentic_kernel::{
    FileGrant, Kernel, Limits, Principal, artifact::TrustRoot, contracts::StepResult,
};
use fastgentic_provider_contracts::{
    Scope,
    value_secrets::{AdminGrant, AdminOperation, Metadata, RuntimeGrant, State},
};
use fastgentic_value_secrets::{Grant, Operation, VaultTransit, records::StoreBinding};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs::Permissions,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn private_directory() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    std::fs::set_permissions(directory.path(), Permissions::from_mode(0o700)).unwrap();
    directory
}
fn write(path: &Path, bytes: &[u8]) {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
}
fn address() -> std::net::SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap()
}
fn vault() -> Command {
    let mut command =
        Command::new(std::env::var_os("FASTGENTIC_TEST_VAULT").unwrap_or_else(|| "vault".into()));
    command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .stdin(Stdio::null());
    command
}
fn client(ca: &[u8]) -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(5))
        .add_root_certificate(reqwest::Certificate::from_pem(ca).unwrap())
        .build()
        .unwrap()
}

struct Tls {
    directory: tempfile::TempDir,
    ca: Vec<u8>,
}
impl Tls {
    async fn generate() -> Self {
        let directory = private_directory();
        let address = address();
        let mut random = Zeroizing::new([0; 32]);
        use ring::rand::SecureRandom;
        ring::rand::SystemRandom::new().fill(&mut *random).unwrap();
        let root = Zeroizing::new(hex::encode(random.as_slice()));
        // The temporary dev instance only generates local test certificates.
        // The recovery server below uses initialized, sealed, persistent storage.
        let mut process = Process(
            vault()
                .args(["server", "-dev", "-dev-tls", "-dev-no-store-token"])
                .arg(format!("-dev-listen-address={address}"))
                .arg(format!("-dev-tls-cert-dir={}", directory.path().display()))
                .env("VAULT_DEV_ROOT_TOKEN_ID", root.as_str())
                .current_dir(directory.path())
                .spawn()
                .unwrap(),
        );
        let started = Instant::now();
        loop {
            assert!(
                started.elapsed() < Duration::from_secs(30),
                "test certificate readiness deadline"
            );
            assert!(
                process.0.try_wait().unwrap().is_none(),
                "certificate generator exited"
            );
            if let Ok(ca) = std::fs::read(directory.path().join("vault-ca.pem"))
                && client(&ca)
                    .get(format!("https://{address}/v1/sys/health"))
                    .send()
                    .await
                    .is_ok_and(|response| response.status().is_success())
            {
                return Self { directory, ca };
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

struct Server {
    _process: Process,
    base: String,
    client: reqwest::Client,
}
impl Server {
    async fn start(tls: &Tls, storage: &Path) -> Self {
        let address = address();
        let base = format!("https://{address}");
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let config = tls.directory.path().join(format!(
            "server-{}-{}.json",
            address.port(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        write(
            &config,
            json!({
                "disable_mlock":true,"api_addr":base,
                "storage":{"file":{"path":storage}},
                "listener":[{"tcp":{"address":address.to_string(),
                    "tls_cert_file":tls.directory.path().join("vault-cert.pem"),
                    "tls_key_file":tls.directory.path().join("vault-key.pem")}}],
            })
            .to_string()
            .as_bytes(),
        );
        let process = Process(
            vault()
                .args(["server", "-config"])
                .arg(config)
                .current_dir(tls.directory.path())
                .spawn()
                .unwrap(),
        );
        let mut server = Self {
            _process: process,
            base,
            client: client(&tls.ca),
        };
        let started = Instant::now();
        loop {
            assert!(
                started.elapsed() < Duration::from_secs(30),
                "persistent Vault readiness deadline"
            );
            assert!(
                server._process.0.try_wait().unwrap().is_none(),
                "persistent Vault exited"
            );
            if let Ok(response) = server
                .client
                .get(format!("{}/v1/sys/health", server.base))
                .send()
                .await
                && [200, 429, 501, 503].contains(&response.status().as_u16())
            {
                return server;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
    async fn admin(&self, token: &str, path: &str, body: Value) -> Value {
        super::admin(&self.client, &self.base, token, path, body).await
    }
    async fn unseal(&self, share: &str) {
        let reply = self.admin("", "sys/unseal", json!({"key":share})).await;
        assert_eq!(reply["sealed"], false);
    }
}
fn scrub(value: &mut Value) {
    match value {
        Value::String(text) => text.zeroize(),
        Value::Array(values) => values.iter_mut().for_each(scrub),
        Value::Object(fields) => fields.values_mut().for_each(scrub),
        _ => {}
    }
}
fn take_secret(value: &mut Value) -> Zeroizing<String> {
    match value.take() {
        Value::String(secret) => Zeroizing::new(secret),
        _ => panic!("fixture credential missing"),
    }
}

struct Database {
    kernel: Kernel,
    principal: Principal,
    _statements: tempfile::TempDir,
    postgres: Option<super::signed_sql::postgres::Postgres>,
}
impl Database {
    async fn open(directory: &Path, binding: &StoreBinding, tenant: &str, postgres: bool) -> Self {
        let key = SigningKey::from_bytes(&[58; 32]);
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
                timeout: Duration::from_secs(if postgres { 60 } else { 40 }),
                memory: 32 << 20,
                fuel: if postgres { 600_000_000 } else { 200_000_000 },
                ..Limits::default()
            },
        )
        .unwrap();
        let statements = private_directory();
        for (name, sql) in binding.sqlite_statements() {
            write(
                &statements.path().join(format!("{name}.sql")),
                sql.as_bytes(),
            );
        }
        let mut scopes: BTreeSet<String> = ["invoke:sql", "fs:sql", "sql:migrate:1"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        scopes.extend(
            StoreBinding::statement_names()
                .iter()
                .map(|name| format!("sql:{name}")),
        );
        if postgres {
            scopes.insert("tcp:connect:127.0.0.1:49370".into());
        }
        let postgres =
            postgres.then(|| super::signed_sql::postgres::Postgres::new(binding, tenant));
        super::signed_sql::register(
            &kernel,
            &key,
            tenant,
            ("sql", "local.sql@1"),
            std::fs::read(
                std::env::var_os(if postgres.is_some() {
                    "FASTGENTIC_SQL_POSTGRES_WASM"
                } else {
                    "FASTGENTIC_SQL_STORE_WASM"
                })
                .expect("real signed SQL provider required"),
            )
            .unwrap(),
            if let Some(pg) = postgres.as_ref() {
                vec![FileGrant {
                    scope: "fs:sql".into(),
                    path: pg.path().into(),
                    guest_path: "/binding".into(),
                    read_only: true,
                }]
            } else {
                vec![
                    FileGrant {
                        scope: "fs:sql".into(),
                        path: directory.into(),
                        guest_path: "/data".into(),
                        read_only: false,
                    },
                    FileGrant {
                        scope: "fs:sql".into(),
                        path: statements.path().into(),
                        guest_path: "/statements".into(),
                        read_only: true,
                    },
                ]
            },
            scopes.clone(),
        )
        .await;
        Self {
            kernel,
            principal: Principal {
                actor: "recovery-runtime".into(),
                tenant: tenant.into(),
                scopes,
            },
            _statements: statements,
            postgres,
        }
    }
    async fn query(&self, request: Value) -> Value {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = format!(
            "cold-recovery-{}",
            NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        );
        match self
            .kernel
            .invoke(
                self.principal.clone(),
                "sql".into(),
                "local.sql@1".into(),
                id,
                request.to_string().into_bytes(),
                Default::default(),
            )
            .await
        {
            StepResult::Completed(bytes) => serde_json::from_slice(&bytes).unwrap(),
            _ => panic!("signed recovery SQL operation did not complete"),
        }
    }
}

fn copy_tree(source: &Path, destination: &Path) {
    fn copy(source: &Path, destination: &Path, count: &mut usize, total: &mut u64) {
        std::fs::create_dir(destination).unwrap();
        std::fs::set_permissions(destination, Permissions::from_mode(0o700)).unwrap();
        for entry in std::fs::read_dir(source).unwrap() {
            let entry = entry.unwrap();
            let metadata = entry.file_type().unwrap();
            assert!(!metadata.is_symlink(), "fixture backup cannot follow links");
            *count += 1;
            assert!(*count <= 10000, "fixture backup file bound");
            let path = destination.join(entry.file_name());
            if metadata.is_dir() {
                copy(&entry.path(), &path, count, total);
            } else {
                assert!(metadata.is_file());
                *total += entry.metadata().unwrap().len();
                assert!(*total <= 64 * 1024 * 1024, "fixture backup byte bound");
                write(&path, &std::fs::read(entry.path()).unwrap());
            }
        }
    }
    copy(source, destination, &mut 0, &mut 0);
}
fn assert_no_plaintext(directory: &Path, plaintexts: &[&str]) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            assert_no_plaintext(&entry.path(), plaintexts);
        } else {
            let bytes = std::fs::read(entry.path()).unwrap();
            for plaintext in plaintexts {
                assert!(
                    !bytes
                        .windows(plaintext.len())
                        .any(|part| part == plaintext.as_bytes()),
                    "fixture plaintext in persisted recovery files"
                );
            }
        }
    }
}

pub async fn qualify(postgres: bool) {
    let _ = rustls::ClientConfig::builder();
    let tls = Tls::generate().await;
    let original = private_directory();
    let vault_storage = original.path().join("vault");
    let server = Server::start(&tls, &vault_storage).await;
    let mut initialized = server
        .admin(
            "",
            "sys/init",
            json!({"secret_shares":1,"secret_threshold":1}),
        )
        .await;
    let root = take_secret(&mut initialized["root_token"]);
    let share = take_secret(&mut initialized["keys"][0]);
    scrub(&mut initialized);
    server.unseal(&share).await;
    println!("cold recovery: persistent TLS Vault initialized and unsealed");
    server
        .admin(&root, "sys/mounts/transit", json!({"type":"transit"}))
        .await;
    server.admin(&root,"transit/keys/envelope",json!({"type":"aes256-gcm96","derived":true,"exportable":false,"allow_plaintext_backup":false})).await;
    server.admin(&root,"sys/policies/acl/restore-decrypt",json!({"policy":"path \"transit/keys/envelope\" { capabilities=[\"read\"] }\npath \"transit/decrypt/envelope\" { capabilities=[\"update\"] }"})).await;
    let mut issued=server.admin(&root,"auth/token/create",json!({"policies":["restore-decrypt"],"no_default_policy":true,"ttl":"600s","renewable":false})).await;
    let runtime_token = take_secret(&mut issued["auth"]["client_token"]);
    scrub(&mut issued);
    let scope = Scope {
        project: "restore".into(),
        environment: "test".into(),
        application: "review".into(),
        tenant: "firm".into(),
    };
    let names: BTreeSet<String> = ["old-key", "new-key", "removed-key"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let grant = Grant {
        actor: "recovery-runtime".into(),
        scope: scope.clone(),
        names: names.clone(),
        operations: [Operation::Encrypt, Operation::Decrypt].into(),
    };
    let metadata = |name: &str| Metadata {
        schema_version: 1,
        scope: scope.clone(),
        name: name.into(),
        version: 1,
        state: State::Present,
    };
    let plaintexts = [
        "fixture-cold-recovery-old-value",
        "fixture-cold-recovery-new-value",
        "fixture-cold-recovery-removed-value",
    ];
    let key1 = VaultTransit::new(&server.base, "envelope", 1, Some(&tls.ca), false).unwrap();
    let old = key1
        .seal(
            &grant,
            "recovery-runtime",
            metadata("old-key"),
            plaintexts[0],
            || Ok(Zeroizing::new(root.to_string())),
        )
        .await
        .unwrap();
    let removed = key1
        .seal(
            &grant,
            "recovery-runtime",
            metadata("removed-key"),
            plaintexts[2],
            || Ok(Zeroizing::new(root.to_string())),
        )
        .await
        .unwrap();
    server
        .admin(&root, "transit/keys/envelope/rotate", json!({}))
        .await;
    let key2 = VaultTransit::new(&server.base, "envelope", 2, Some(&tls.ca), false).unwrap();
    let current = key2
        .seal(
            &grant,
            "recovery-runtime",
            metadata("new-key"),
            plaintexts[1],
            || Ok(Zeroizing::new(root.to_string())),
        )
        .await
        .unwrap();
    let binding = StoreBinding::new(scope.clone()).unwrap();
    let source = private_directory();
    let database = Database::open(source.path(), &binding, &scope.tenant, postgres).await;
    assert_eq!(
        database.query(StoreBinding::migration()).await["version"],
        1
    );
    let admin = AdminGrant {
        actor: "recovery-runtime".into(),
        scope: scope.clone(),
        names: names.clone(),
        operations: [AdminOperation::Add, AdminOperation::Remove].into(),
    };
    for envelope in [&old, &current, &removed] {
        assert_eq!(
            database
                .query(binding.add(&admin, "recovery-runtime", envelope).unwrap())
                .await["results"][0]["rows"],
            json!([[1, 1, "present"]])
        );
    }
    let mut tombstone = metadata("removed-key");
    tombstone.version = 2;
    tombstone.state = State::Removed;
    assert_eq!(
        database
            .query(
                binding
                    .change(&admin, "recovery-runtime", 1, 1, &tombstone, None)
                    .unwrap()
            )
            .await["results"][0]["rows"],
        json!([[2, 2, "removed"]])
    );
    let backup = private_directory();
    if let Some(pg) = database.postgres.as_ref() {
        write(&backup.path().join("business.sql"), &pg.snapshot());
    } else {
        // SQLite's own consistent online snapshot includes committed WAL contents.
        let sql = rusqlite::Connection::open(source.path().join("business.sqlite")).unwrap();
        sql.execute(
            "VACUUM INTO ?1",
            [backup.path().join("business.sqlite").to_str().unwrap()],
        )
        .unwrap();
        std::fs::set_permissions(
            backup.path().join("business.sqlite"),
            Permissions::from_mode(0o600),
        )
        .unwrap();
        drop(sql);
    }
    drop(database);
    drop(key1);
    drop(key2);
    // Stop before the physical file-backend backup. No live-directory snapshot
    // or Transit plaintext export is used. TLS material/unseal share stay apart.
    drop(server);
    copy_tree(&vault_storage, &backup.path().join("vault"));
    assert_no_plaintext(backup.path(), &plaintexts);
    println!("cold recovery: consistent SQL and stopped Vault backups scanned");
    let restored = private_directory();
    copy_tree(&backup.path().join("vault"), &restored.path().join("vault"));
    if !postgres {
        write(
            &restored.path().join("business.sqlite"),
            &std::fs::read(backup.path().join("business.sqlite")).unwrap(),
        );
    }
    let server = Server::start(&tls, &restored.path().join("vault")).await;
    let health: Value = server
        .client
        .get(format!("{}/v1/sys/health", server.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["initialized"], true);
    assert_eq!(health["sealed"], true);
    println!("cold recovery: fresh Vault process recovered initialized sealed state");
    server.unseal(&share).await;
    let restored_key =
        VaultTransit::new(&server.base, "envelope", 2, Some(&tls.ca), false).unwrap();
    let binding = StoreBinding::new(scope.clone()).unwrap();
    let database = Database::open(restored.path(), &binding, &scope.tenant, postgres).await;
    if let Some(pg) = database.postgres.as_ref() {
        pg.restore_snapshot(&std::fs::read(backup.path().join("business.sql")).unwrap());
    }
    let runtime = RuntimeGrant {
        actor: "recovery-runtime".into(),
        scope: scope.clone(),
        handles: names,
    };
    let decrypt = Grant {
        actor: "recovery-runtime".into(),
        scope: scope.clone(),
        names: grant.names.clone(),
        operations: [Operation::Decrypt].into(),
    };
    for (name, expected) in [("old-key", plaintexts[0]), ("new-key", plaintexts[1])] {
        let reply = database
            .query(binding.get(&runtime, "recovery-runtime", name).unwrap())
            .await;
        let envelope = binding
            .runtime_envelope(&runtime, "recovery-runtime", name, &reply)
            .unwrap()
            .unwrap();
        assert_eq!(
            envelope.wrapped_key.key_version,
            if name == "old-key" { 1 } else { 2 }
        );
        let value = restored_key
            .open(
                &decrypt,
                "recovery-runtime",
                &metadata(name),
                &envelope,
                || Ok(Zeroizing::new(runtime_token.to_string())),
            )
            .await
            .unwrap();
        assert_eq!(value.as_slice(), expected.as_bytes());
        let mut foreign = metadata(name);
        foreign.scope.tenant = "foreign".into();
        assert!(
            restored_key
                .open(
                    &decrypt,
                    "recovery-runtime",
                    &foreign,
                    &envelope,
                    || panic!("foreign restore requested credentials")
                )
                .await
                .is_err()
        );
    }
    let reply = database
        .query(
            binding
                .get(&runtime, "recovery-runtime", "removed-key")
                .unwrap(),
        )
        .await;
    assert!(
        binding
            .runtime_envelope(&runtime, "recovery-runtime", "removed-key", &reply)
            .unwrap()
            .is_none()
    );
    let events = database
        .query(
            binding
                .events(&runtime, "recovery-runtime", "removed-key", 0)
                .unwrap(),
        )
        .await;
    assert_eq!(events["results"][0]["rows"].as_array().unwrap().len(), 2);
    let stale = database
        .query(
            binding
                .change(&admin, "recovery-runtime", 1, 1, &tombstone, None)
                .unwrap(),
        )
        .await;
    assert_eq!(
        stale["results"][0]["rows"],
        json!([]),
        "restored revisions must reject a stale pre-backup writer"
    );
    assert!(
        restored_key
            .seal(
                &grant,
                "recovery-runtime",
                metadata("new-key"),
                plaintexts[1],
                || Ok(Zeroizing::new(runtime_token.to_string()))
            )
            .await
            .is_err(),
        "restored decrypt-only Vault policy must not acquire encrypt authority"
    );
    if let Some(pg) = database.postgres.as_ref() {
        pg.verify_restored_snapshot(&plaintexts);
    } else {
        let inspect = rusqlite::Connection::open(restored.path().join("business.sqlite")).unwrap();
        assert_eq!(
            inspect
                .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        assert_eq!(
            inspect
                .query_row("SELECT COUNT(*) FROM scoped_value_events", [], |row| row
                    .get::<_, u64>(0))
                .unwrap(),
            4
        );
        assert_eq!(
            inspect
                .query_row("PRAGMA user_version", [], |row| row.get::<_, u64>(0))
                .unwrap(),
            1
        );
        drop(inspect);
    }
    server
        .admin(
            &root,
            "auth/token/revoke",
            json!({"token":runtime_token.as_str()}),
        )
        .await;
    assert!(
        restored_key
            .open(&decrypt, "recovery-runtime", &old.metadata, &old, || Ok(
                Zeroizing::new(runtime_token.to_string())
            ))
            .await
            .is_err()
    );
    assert_no_plaintext(restored.path(), &plaintexts);
    println!(
        "cold SQL + initialized persistent Vault restore: sealed fresh process, retained KEK versions 1/2, decrypt-only authority, tombstone/revisions/audit, scope denial, token revocation and plaintext scans passed"
    );
}
