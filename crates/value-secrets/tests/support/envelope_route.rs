//! Real signed P3 envelope provider, transient native dispatch, real TLS Vault.
#[cfg(feature = "signed-key-route")]
use ed25519_dalek::Signer;
use ed25519_dalek::SigningKey;
use fastgentic_kernel::{
    FileGrant, Kernel, Limits, Principal,
    artifact::TrustRoot,
    contracts::{ErrorCode, StepResult},
};
use fastgentic_provider_contracts::{
    key_provider::{CONTRACT, KeyAction, KeyReply, KeyRequest},
    value_secrets::Metadata,
};
use fastgentic_value_secrets::{Error, Grant, Operation, VaultTransit, key_route::KeyRoute};
use rustls::pki_types::{CertificateDer, pem::PemObject};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use zeroize::Zeroizing;

struct TokenFile(PathBuf);
impl Drop for TokenFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
struct Mounted {
    kernel: Kernel,
    directory: tempfile::TempDir,
    principal: Principal,
    serial: tokio::sync::Mutex<()>,
    calls: AtomicUsize,
}
fn write(path: &std::path::Path, bytes: &[u8]) {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
}
fn error(result: StepResult) -> Result<KeyReply, Error> {
    match result {
        StepResult::Completed(bytes) => {
            serde_json::from_slice(&Zeroizing::new(bytes)).map_err(|_| Error::Integrity)
        }
        StepResult::Failed(failure) => Err(match failure.code {
            ErrorCode::Denied => Error::Denied,
            ErrorCode::Incompatible | ErrorCode::InvalidInput => Error::Integrity,
            ErrorCode::Exhausted => Error::Exhausted,
            _ => Error::Unavailable,
        }),
        _ => Err(Error::Integrity),
    }
}
impl Mounted {
    async fn raw(
        &self,
        actor: &str,
        tenant: &str,
        scopes: BTreeSet<String>,
        request: Value,
    ) -> StepResult {
        self.kernel
            .invoke(
                Principal {
                    actor: actor.into(),
                    tenant: tenant.into(),
                    scopes,
                },
                "envelope-key".into(),
                CONTRACT.into(),
                "transient-key-denial".into(),
                request.to_string().into_bytes(),
                Default::default(),
            )
            .await
    }
    fn route(self: &Arc<Self>) -> KeyRoute {
        let mounted = self.clone();
        KeyRoute::new(move |request, token| {
            let mounted = mounted.clone();
            async move {
                let _serial = mounted.serial.lock().await;
                mounted.calls.fetch_add(1, Ordering::SeqCst);
                // One token file per serialized, ephemeral invocation. It is
                // removed before the next caller can acquire this private slot.
                let path = mounted.directory.path().join("token");
                let _token_file = TokenFile(path.clone());
                write(&path, token.as_bytes());
                let bytes = serde_json::to_vec(&request).map_err(|_| Error::InvalidInput)?;
                error(
                    mounted
                        .kernel
                        .invoke(
                            mounted.principal.clone(),
                            "envelope-key".into(),
                            CONTRACT.into(),
                            "transient-key-operation".into(),
                            bytes,
                            Default::default(),
                        )
                        .await,
                )
            }
        })
    }
}
fn take_secret(value: &mut Value) -> Zeroizing<String> {
    match value.take() {
        Value::String(secret) => Zeroizing::new(secret),
        _ => panic!("fixture token absent"),
    }
}
pub async fn qualify(
    client: &reqwest::Client,
    base: &str,
    root: &str,
    ca: &[u8],
    address: std::net::SocketAddr,
    metadata: &Metadata,
) -> KeyRoute {
    super::admin(
        client,
        base,
        root,
        "transit/keys/wrong-type",
        json!({"type":"ed25519"}),
    )
    .await;
    for (name, path) in [("envelope-wrap", "encrypt"), ("envelope-read", "decrypt")] {
        super::admin(client,base,root,&format!("sys/policies/acl/{name}"),json!({"policy":format!("path \"transit/keys/envelope\" {{ capabilities=[\"read\"] }}\npath \"transit/{path}/envelope\" {{ capabilities=[\"update\"] }}")})).await;
    }
    let mut issued=super::admin(client,base,root,"auth/token/create",json!({"policies":["envelope-wrap"],"no_default_policy":true,"ttl":"300s","renewable":false})).await;
    let wrap_token = take_secret(&mut issued["auth"]["client_token"]);
    let mut issued=super::admin(client,base,root,"auth/token/create",json!({"policies":["envelope-read"],"no_default_policy":true,"ttl":"300s","renewable":false})).await;
    let read_token = take_secret(&mut issued["auth"]["client_token"]);
    let directory = tempfile::tempdir().unwrap();
    std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    write(
        &directory.path().join("ca.der"),
        CertificateDer::from_pem_slice(ca).unwrap().as_ref(),
    );
    let binding = json!({"schema_version":1,"actor":"envelope-native","scope":metadata.scope,"endpoint":address,"server_name":"localhost","keys":{"envelope":{"transit_name":"envelope","max_version":2,"names":[metadata.name]}}});
    write(
        &directory.path().join("config.json"),
        binding.to_string().as_bytes(),
    );
    let key = SigningKey::from_bytes(&[82; 32]);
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
            memory: 64 << 20,
            ..Limits::default()
        },
    )
    .unwrap();
    let scopes: BTreeSet<String> = [
        "invoke:envelope-key".into(),
        "fs:envelope-key".into(),
        "envelope-key:inspect".into(),
        "envelope-key:wrap".into(),
        "envelope-key:unwrap".into(),
        "envelope-key:rewrap".into(),
        "envelope-key:key:envelope".into(),
        format!("envelope-key:record:{}", metadata.name),
        format!("tcp:connect:{address}"),
    ]
    .into();
    super::signed_sql::register(
        &kernel,
        &key,
        &metadata.scope.tenant,
        ("envelope-key", CONTRACT),
        std::fs::read(
            std::env::var_os("FASTGENTIC_ENVELOPE_KEY_WASM")
                .expect("real signed P3 envelope-key component required"),
        )
        .unwrap(),
        vec![FileGrant {
            scope: "fs:envelope-key".into(),
            path: directory.path().into(),
            guest_path: "/binding".into(),
            read_only: true,
        }],
        scopes.clone(),
    )
    .await;
    let mounted = Arc::new(Mounted {
        kernel,
        directory,
        principal: Principal {
            actor: "envelope-native".into(),
            tenant: metadata.scope.tenant.clone(),
            scopes: scopes.clone(),
        },
        serial: tokio::sync::Mutex::new(()),
        calls: AtomicUsize::new(0),
    });
    let inspect = serde_json::to_value(KeyRequest {
        schema_version: 1,
        key_id: "envelope".into(),
        action: KeyAction::DescribeKey,
    })
    .unwrap();
    for (actor, tenant, allowed) in [
        (
            "application-worker",
            metadata.scope.tenant.as_str(),
            scopes.clone(),
        ),
        ("envelope-native", "foreign-tenant", scopes.clone()),
        (
            "envelope-native",
            metadata.scope.tenant.as_str(),
            scopes
                .iter()
                .filter(|scope| scope.as_str() != "envelope-key:inspect")
                .cloned()
                .collect(),
        ),
    ] {
        assert!(
            matches!(mounted.raw(actor,tenant,allowed,inspect.clone()).await,StepResult::Failed(failure) if failure.code==ErrorCode::Denied)
        );
    }
    let mut injected = inspect.clone();
    injected["actor"] = json!("envelope-native");
    assert!(
        matches!(mounted.raw("envelope-native",&metadata.scope.tenant,scopes.clone(),injected).await,StepResult::Failed(failure) if failure.code==ErrorCode::InvalidInput)
    );
    let mut signing = inspect.clone();
    signing["action"]["operation"] = json!("sign");
    assert!(
        matches!(mounted.raw("envelope-native",&metadata.scope.tenant,scopes.clone(),signing).await,StepResult::Failed(failure) if failure.code==ErrorCode::InvalidInput)
    );
    assert!(
        !mounted.directory.path().join("token").exists(),
        "denied callers must not request a credential"
    );
    let trap = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let unused_endpoint = format!("https://{}/", trap.local_addr().unwrap());
    let first = VaultTransit::new(&unused_endpoint, "envelope", 1, Some(ca), false)
        .unwrap()
        .with_key_route(mounted.route());
    let second = VaultTransit::new(&unused_endpoint, "envelope", 2, Some(ca), false)
        .unwrap()
        .with_key_route(mounted.route());
    let grant = Grant {
        actor: "envelope-native".into(),
        scope: metadata.scope.clone(),
        names: [metadata.name.clone()].into(),
        operations: [Operation::Encrypt, Operation::Decrypt, Operation::Rewrap].into(),
    };
    let plaintext = "fictional-value-remains-native-before-and-after-wrapping";
    let sealed = first
        .seal(
            &grant,
            "envelope-native",
            metadata.clone(),
            plaintext,
            || Ok(Zeroizing::new(wrap_token.to_string())),
        )
        .await
        .unwrap();
    assert_eq!(sealed.wrapped_key.key_version, 1);
    {
        let path = mounted.directory.path().join("token");
        let _token_file = TokenFile(path.clone());
        write(&path, read_token.as_bytes());
        let reply = mounted
            .raw(
                "envelope-native",
                &metadata.scope.tenant,
                scopes.clone(),
                inspect.clone(),
            )
            .await;
        assert!(matches!(
            error(reply).unwrap().result,
            fastgentic_provider_contracts::key_provider::KeyResult::Description {
                aad_bound: true,
                non_exportable: true,
                randomized: true,
                ..
            }
        ));
    }
    for dimension in 0..5 {
        let mut foreign = metadata.clone();
        match dimension {
            0 => foreign.scope.project = "foreign".into(),
            1 => foreign.scope.environment = "foreign".into(),
            2 => foreign.scope.application = "foreign".into(),
            3 => foreign.scope.tenant = "foreign".into(),
            _ => foreign.name = "foreign".into(),
        }
        let request = KeyRequest {
            schema_version: 1,
            key_id: "envelope".into(),
            action: KeyAction::Unwrap {
                metadata: foreign,
                wrapped: sealed.wrapped_key.clone(),
            },
        };
        assert!(
            matches!(mounted.raw("envelope-native",&metadata.scope.tenant,scopes.clone(),serde_json::to_value(&request).unwrap()).await,StepResult::Failed(failure) if failure.code==ErrorCode::Denied)
        );
    }
    let opened = second
        .open(&grant, "envelope-native", metadata, &sealed, || {
            Ok(Zeroizing::new(read_token.to_string()))
        })
        .await
        .unwrap();
    assert_eq!(opened.as_slice(), plaintext.as_bytes());
    assert!(matches!(
        second
            .open(&grant, "envelope-native", metadata, &sealed, || Ok(
                Zeroizing::new(wrap_token.to_string())
            ))
            .await,
        Err(Error::Denied)
    ));
    let rewrapped = second
        .rewrap(&grant, "envelope-native", metadata, &sealed, || {
            Ok(Zeroizing::new(root.to_owned()))
        })
        .await
        .unwrap();
    assert_eq!(rewrapped.wrapped_key.key_version, 2);
    assert_eq!(rewrapped.ciphertext_base64, sealed.ciphertext_base64);
    assert_eq!(rewrapped.nonce_hex, sealed.nonce_hex);
    assert_eq!(
        second
            .open(&grant, "envelope-native", metadata, &rewrapped, || Ok(
                Zeroizing::new(read_token.to_string())
            ))
            .await
            .unwrap()
            .as_slice(),
        plaintext.as_bytes()
    );
    let before = mounted.calls.load(Ordering::SeqCst);
    let mut foreign = metadata.clone();
    foreign.scope.application = "foreign-app".into();
    assert!(matches!(
        second
            .open(&grant, "envelope-native", &foreign, &sealed, || panic!(
                "foreign scope requested a credential"
            ))
            .await,
        Err(Error::Denied)
    ));
    assert_eq!(mounted.calls.load(Ordering::SeqCst), before);
    let unavailable = VaultTransit::new(&unused_endpoint, "envelope", 2, Some(ca), false)
        .unwrap()
        .with_key_route(KeyRoute::new(|_, _| async { Err(Error::Unavailable) }));
    assert!(matches!(
        unavailable
            .open(&grant, "envelope-native", metadata, &sealed, || Ok(
                Zeroizing::new(read_token.to_string())
            ))
            .await,
        Err(Error::Unavailable)
    ));
    let mut wrong_type = binding.clone();
    wrong_type["keys"]["envelope"]["transit_name"] = json!("wrong-type");
    std::fs::write(
        mounted.directory.path().join("config.json"),
        wrong_type.to_string(),
    )
    .unwrap();
    assert!(
        matches!(
            second
                .open(&grant, "envelope-native", metadata, &sealed, || Ok(
                    Zeroizing::new(root.to_owned())
                ))
                .await,
            Err(Error::Integrity)
        ),
        "an Ed25519 signing key was accepted as an encryption key"
    );
    std::fs::write(
        mounted.directory.path().join("config.json"),
        binding.to_string(),
    )
    .unwrap();
    super::admin(
        client,
        base,
        root,
        "auth/token/revoke",
        json!({"token":read_token.as_str()}),
    )
    .await;
    assert!(matches!(
        second
            .open(&grant, "envelope-native", metadata, &rewrapped, || Ok(
                Zeroizing::new(read_token.to_string())
            ))
            .await,
        Err(Error::Denied)
    ));
    assert!(!mounted.directory.path().join("token").exists());
    #[cfg(feature = "signed-key-route")]
    let qualified_route = {
        use fastgentic_kernel::{
            artifact::{self, Manifest, SignedRelease},
            contracts::ABI,
        };
        let artifact =
            std::fs::read(std::env::var_os("FASTGENTIC_ENVELOPE_KEY_WASM").unwrap()).unwrap();
        let manifest = serde_json::to_string(&Manifest {
            schema: 1,
            abi: ABI.into(),
            sha256: artifact::digest(&artifact),
            tenant: metadata.scope.tenant.clone(),
            capability: "envelope-key".into(),
            contract: CONTRACT.into(),
            max_grants: scopes.clone(),
            valid_until_unix_ms: 4102444800000,
        })
        .unwrap();
        let release = SignedRelease {
            key_id: "fixture".into(),
            signature: hex::encode(key.sign(manifest.as_bytes()).to_bytes()),
            manifest,
        };
        let roots = [(
            "fixture".into(),
            TrustRoot {
                key: key.verifying_key(),
                valid_until_unix_ms: 4102444800000,
                revoked: false,
            },
        )]
        .into();
        let mut deployment = binding.clone();
        deployment["operations"] = json!(["inspect", "wrap", "unwrap", "rewrap"]);
        let route = KeyRoute::from_signed_provider(
            roots,
            artifact,
            serde_json::to_vec(&release).unwrap(),
            serde_json::from_value(deployment).unwrap(),
            CertificateDer::from_pem_slice(ca)
                .unwrap()
                .as_ref()
                .to_vec(),
        )
        .await
        .unwrap();
        let provider = VaultTransit::new(&unused_endpoint, "envelope", 2, Some(ca), false)
            .unwrap()
            .with_key_route(route.clone());
        let envelope = provider
            .seal(
                &grant,
                "envelope-native",
                metadata.clone(),
                plaintext,
                || Ok(Zeroizing::new(wrap_token.to_string())),
            )
            .await
            .unwrap();
        let opened = provider
            .open(&grant, "envelope-native", metadata, &envelope, || {
                Ok(Zeroizing::new(root.to_owned()))
            })
            .await
            .unwrap();
        assert_eq!(opened.as_slice(), plaintext.as_bytes());
        println!(
            "public native signed-key loader: isolated verified kernel, private per-operation credential slot and actual P3/Vault roundtrip passed"
        );
        route
    };
    #[cfg(not(feature = "signed-key-route"))]
    let qualified_route = mounted.route();
    assert!(
        tokio::time::timeout(Duration::from_millis(50), trap.accept())
            .await
            .is_err(),
        "routed operations or failures silently used native HTTP"
    );
    for entry in std::fs::read_dir(mounted.directory.path()).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        assert!(
            !bytes
                .windows(plaintext.len())
                .any(|part| part == plaintext.as_bytes())
        );
    }
    println!(
        "signed internal P3 key route: real Vault wrap/unwrap/rewrap, retained versions, ephemeral native-only authority, private token delivery, denial, rotation/revocation and no HTTP fallback passed"
    );
    qualified_route
}
