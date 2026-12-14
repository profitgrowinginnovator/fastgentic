#[path = "postgres.rs"]
pub(super) mod postgres;
use ed25519_dalek::{Signer, SigningKey};
use fastgentic_kernel::{
    ExecutionStoreBinding, FileGrant, Kernel, Limits, Principal,
    artifact::{self, Manifest, SignedRelease, TrustRoot},
    contracts::{ABI, StepResult},
};
use fastgentic_provider_contracts::value_secrets::{
    AdminGrant, AdminOperation, RuntimeGrant, State,
};
use fastgentic_value_secrets::{Envelope, records::StoreBinding};
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::PathBuf, time::Duration};
const EXP: u64 = 4102444800000;
pub(super) async fn register(
    kernel: &Kernel,
    key: &SigningKey,
    tenant: &str,
    route: (&str, &str),
    bytes: Vec<u8>,
    files: Vec<FileGrant>,
    scopes: BTreeSet<String>,
) {
    let (route, contract) = route;
    let manifest = serde_json::to_string(&Manifest {
        schema: 1,
        abi: ABI.into(),
        sha256: artifact::digest(&bytes),
        tenant: tenant.into(),
        capability: route.into(),
        contract: contract.into(),
        max_grants: scopes,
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
fn value(result: StepResult) -> Value {
    match result {
        StepResult::Completed(bytes) => serde_json::from_slice(&bytes).unwrap(),
        other => panic!("signed SQL result: {other:?}"),
    }
}
async fn invoke(
    kernel: &Kernel,
    store: &ExecutionStoreBinding,
    tenant: &str,
    scopes: BTreeSet<String>,
    request: Value,
) -> StepResult {
    let stage = if request["migrate_to"].is_u64() {
        "migration"
    } else {
        request["statements"][0]["statement"]
            .as_str()
            .filter(|name| StoreBinding::statement_names().contains(name))
            .unwrap_or("invalid")
    };
    println!("encrypted SQL stage: {stage}");
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = format!(
        "encrypted-record-{}",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    );
    let principal = Principal {
        actor: "native-secret-service".into(),
        tenant: tenant.into(),
        scopes,
    };
    if let Err(code) = kernel
        .start_execution(
            store,
            &principal,
            id.clone(),
            "worker".into(),
            "fixture.worker@1".into(),
            json!({"test":"provider-contract","route":"sql","request":request}).to_string(),
            "fixture-policy@1".into(),
        )
        .await
    {
        return StepResult::failed(code);
    }
    let row = kernel
        .drive_step(
            store,
            principal,
            id,
            "fixture-driver".into(),
            Default::default(),
        )
        .await
        .unwrap();
    if let Some(output) = row.output_json {
        return StepResult::Completed(output.into_bytes());
    }
    if let Some(code) = row.failure {
        return StepResult::failed(serde_json::from_value(json!(code)).unwrap());
    }
    panic!("unexpected SQL execution status {:?}", row.status)
}
pub async fn qualify(
    first: &Envelope,
    rewrapped: &Envelope,
    next: &Envelope,
    plaintexts: &[&str],
    postgres: bool,
    vault: (&fastgentic_value_secrets::VaultTransit, &str, &str, &[u8]),
    identities: (
        Option<&super::signed_identity::Identity<'_>>,
        Option<&super::workload::Fixture>,
    ),
) {
    let (identity, workload) = identities;
    let tenant = &first.metadata.scope.tenant;
    let binding = StoreBinding::new(first.metadata.scope.clone()).unwrap();
    let configuration =
        fastgentic_value_secrets::configuration::StoreBinding::new(first.metadata.scope.clone())
            .unwrap();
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
            timeout: Duration::from_secs(if postgres { 60 } else { 40 }),
            memory: 32 << 20,
            fuel: if postgres { 600_000_000 } else { 200_000_000 },
            ..Limits::default()
        },
    )
    .unwrap();
    let statements = tempfile::tempdir().unwrap();
    let business = tempfile::tempdir().unwrap();
    let journal = tempfile::tempdir().unwrap();
    for (name, sql) in binding
        .sqlite_statements()
        .into_iter()
        .chain(configuration.sqlite_statements())
    {
        std::fs::write(statements.path().join(format!("{name}.sql")), sql).unwrap();
    }
    let mut scopes: BTreeSet<String> = ["invoke:worker", "invoke:sql", "fs:sql", "sql:migrate:1"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    scopes.extend(
        StoreBinding::statement_names()
            .iter()
            .map(|name| format!("sql:{name}")),
    );
    scopes.insert("sql:migrate:2".into());
    scopes.extend(
        fastgentic_value_secrets::configuration::StoreBinding::statement_names()
            .iter()
            .map(|name| format!("sql:{name}")),
    );
    if postgres {
        scopes.insert("tcp:connect:127.0.0.1:49370".into());
    }
    let pg = postgres
        .then(|| postgres::Postgres::with_configuration(&binding, Some(&configuration), tenant));
    let sql = PathBuf::from(
        std::env::var_os(if postgres {
            "FASTGENTIC_SQL_POSTGRES_WASM"
        } else {
            "FASTGENTIC_SQL_STORE_WASM"
        })
        .expect("actual signed SQLite SQL provider required"),
    );
    register(
        &kernel,
        &key,
        tenant,
        ("sql", "local.sql@1"),
        std::fs::read(sql).unwrap(),
        if let Some(pg) = pg.as_ref() {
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
                    path: business.path().into(),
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
    let guests = PathBuf::from(
        std::env::var_os("FASTGENTIC_MODEL_GUESTS").expect("actual P3 fixture directory required"),
    );
    register(
        &kernel,
        &key,
        tenant,
        ("worker", "fixture.worker@1"),
        std::fs::read(guests.join("kernel-fixture.wasm")).unwrap(),
        vec![],
        scopes.clone(),
    )
    .await;
    let store_scopes: BTreeSet<String> = [
        "invoke:execution-store",
        "fs:execution-store",
        "execution-store.manage",
        "execution.reconcile",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let infrastructure = std::env::var_os("FASTGENTIC_CONFIG_STORE_WASM")
        .expect("actual SQLite execution journal required");
    register(
        &kernel,
        &key,
        tenant,
        ("execution-store", "local.execution-store@1"),
        std::fs::read(infrastructure).unwrap(),
        vec![FileGrant {
            scope: "fs:execution-store".into(),
            path: journal.path().into(),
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
            tenant: tenant.into(),
            scopes: store_scopes,
        },
    };
    let actor = "native-secret-service";
    let name = &first.metadata.name;
    let admin = AdminGrant {
        actor: actor.into(),
        scope: first.metadata.scope.clone(),
        names: [name.clone()].into(),
        operations: [
            AdminOperation::Add,
            AdminOperation::Update,
            AdminOperation::Remove,
            AdminOperation::List,
        ]
        .into(),
    };
    let runtime = RuntimeGrant {
        actor: actor.into(),
        scope: first.metadata.scope.clone(),
        handles: [name.clone()].into(),
    };
    let decryption = fastgentic_value_secrets::Grant {
        actor: actor.into(),
        scope: first.metadata.scope.clone(),
        names: [name.clone()].into(),
        operations: [fastgentic_value_secrets::Operation::Decrypt].into(),
    };
    let result = value(
        invoke(
            &kernel,
            &store,
            tenant,
            scopes.clone(),
            StoreBinding::migration(),
        )
        .await,
    );
    assert_eq!(result["version"], 1);
    if let Some(identity) = identity {
        use fastgentic_value_secrets::records::admin::{Change, Outcome};
        let denied = binding
            .mutate_with_identity(
                (&admin, actor),
                (name, AdminOperation::Add),
                || async { panic!("runtime identity prepared an admin write") },
                |_| async { panic!("runtime identity dispatched an admin write") },
                |request| identity.authorize(request),
            )
            .await;
        assert_eq!(
            denied,
            Outcome::Rejected {
                code: fastgentic_value_secrets::Error::Denied
            }
        );
        let required = fastgentic_value_secrets::identity::admin_permission(
            &first.metadata.scope,
            name,
            AdminOperation::Add,
        )
        .unwrap();
        identity.permissions(&[required]).await;
        let applied = binding
            .mutate_with_identity(
                (&admin, actor),
                (name, AdminOperation::Add),
                || async {
                    Ok(Change::Add {
                        envelope: first.clone(),
                    })
                },
                |request| async {
                    Ok(value(
                        invoke(&kernel, &store, tenant, scopes.clone(), request).await,
                    ))
                },
                |request| identity.authorize(request),
            )
            .await;
        assert_eq!(
            applied,
            Outcome::Applied {
                record: fastgentic_value_secrets::records::RecordMetadata {
                    name: name.clone(),
                    record_revision: 1,
                    value_version: 1,
                    state: State::Present
                }
            }
        );
        identity.lifetime("300s").await;
    } else {
        let added = value(
            invoke(
                &kernel,
                &store,
                tenant,
                scopes.clone(),
                binding.add(&admin, actor, first).unwrap(),
            )
            .await,
        );
        assert_eq!(added["results"][0]["rows"], json!([[1, 1, "present"]]));
    }
    let listed = value(
        invoke(
            &kernel,
            &store,
            tenant,
            scopes.clone(),
            binding.list(&admin, actor, "").unwrap(),
        )
        .await,
    );
    let page = binding.listed(&admin, actor, "", &listed).unwrap();
    assert_eq!(page.records.len(), 1);
    assert_eq!(page.records[0].name, *name);
    assert_eq!(page.records[0].record_revision, 1);
    assert_eq!(page.records[0].value_version, 1);
    assert!(!serde_json::to_string(&page).unwrap().contains("ciphertext"));
    let duplicate = value(
        invoke(
            &kernel,
            &store,
            tenant,
            scopes.clone(),
            binding.add(&admin, actor, first).unwrap(),
        )
        .await,
    );
    assert_eq!(duplicate["results"][0]["rows"], json!([]));
    let stored = value(
        invoke(
            &kernel,
            &store,
            tenant,
            scopes.clone(),
            binding.get(&runtime, actor, name).unwrap(),
        )
        .await,
    );
    let restored = binding
        .runtime_envelope(&runtime, actor, name, &stored)
        .unwrap()
        .unwrap();
    assert_eq!(restored.ciphertext_base64, first.ciphertext_base64);
    let resolved = binding
        .resolve(
            actor,
            name,
            (&runtime, &decryption),
            vault.0,
            |request| async {
                Ok(value(
                    invoke(&kernel, &store, tenant, scopes.clone(), request).await,
                ))
            },
            || Ok(zeroize::Zeroizing::new(vault.1.to_owned())),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(resolved.as_slice(), plaintexts[0].as_bytes());
    if let Some(identity) = identity {
        assert!(matches!(
            binding
                .list_with_identity(
                    &admin,
                    actor,
                    "",
                    |_| async { panic!("runtime read authority reached admin enumeration SQL") },
                    |request| identity.authorize(request)
                )
                .await,
            Err(fastgentic_value_secrets::Error::Denied)
        ));
        let list_permission = fastgentic_value_secrets::identity::admin_permission(
            &first.metadata.scope,
            name,
            AdminOperation::List,
        )
        .unwrap();
        identity.permissions(&[list_permission]).await;
        let page = binding
            .list_with_identity(
                &admin,
                actor,
                "",
                |request| async {
                    Ok(value(
                        invoke(&kernel, &store, tenant, scopes.clone(), request).await,
                    ))
                },
                |request| identity.authorize(request),
            )
            .await
            .unwrap();
        assert_eq!(page.records.len(), 1);
        assert_eq!(page.records[0].name, *name);
        assert!(matches!(
            binding
                .resolve_with_identity(
                    actor,
                    name,
                    (&runtime, &decryption),
                    (vault.0, || panic!(
                        "metadata admin requested a value credential"
                    )),
                    |_| async { panic!("metadata admin reached runtime value SQL") },
                    |request| identity.authorize(request)
                )
                .await,
            Err(fastgentic_value_secrets::Error::Denied)
        ));
        identity.lifetime("300s").await;
        if let Some(workload) = workload {
            // The preceding static-token read warmed the ciphertext cache.
            // Both reads must still perform signed authorization and fresh JWT
            // login, with no static runtime Vault token supplied to this path.
            for _ in 0..2 {
                let opened = binding
                    .resolve_with_workload_identity(
                        actor,
                        name,
                        (&runtime, &decryption),
                        (vault.0, &workload.binding, || async {
                            Ok(workload.assertion())
                        }),
                        |request| async {
                            Ok(value(
                                invoke(&kernel, &store, tenant, scopes.clone(), request).await,
                            ))
                        },
                        |request| identity.authorize(request),
                    )
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!(opened.as_slice(), plaintexts[0].as_bytes());
            }
            assert!(matches!(
                binding
                    .resolve_with_workload_identity(
                        "foreign",
                        name,
                        (&runtime, &decryption),
                        (vault.0, &workload.binding, || async {
                            panic!("denied actor requested assertion")
                        }),
                        |_| async { panic!("denied actor reached SQL") },
                        |_| async { panic!("denied actor reached identity") },
                    )
                    .await,
                Err(fastgentic_value_secrets::Error::Denied)
            ));
            println!(
                "signed database + signed identity + fresh Vault JWT login: cached ciphertext still reauthorizes and obtains new decrypt authority; no static runtime Vault token"
            );
        }
        let checked = binding
            .resolve_with_identity(
                actor,
                name,
                (&runtime, &decryption),
                (vault.0, || Ok(zeroize::Zeroizing::new(vault.1.to_owned()))),
                |request| async {
                    Ok(value(
                        invoke(&kernel, &store, tenant, scopes.clone(), request).await,
                    ))
                },
                |request| identity.authorize(request),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(checked.as_slice(), plaintexts[0].as_bytes());
        identity.lifetime("1s").await;
        tokio::time::sleep(Duration::from_millis(1100)).await;
        assert!(matches!(
            binding
                .resolve_with_identity(
                    actor,
                    name,
                    (&runtime, &decryption),
                    (vault.0, || panic!("expired identity resolved Vault token")),
                    |_| async { panic!("expired identity reached SQL") },
                    |request| identity.authorize(request)
                )
                .await,
            Err(fastgentic_value_secrets::Error::Denied)
        ));
        if let Some(workload) = workload {
            assert!(matches!(
                binding
                    .resolve_with_workload_identity(
                        actor,
                        name,
                        (&runtime, &decryption),
                        (vault.0, &workload.binding, || async {
                            panic!("expired identity requested workload assertion")
                        }),
                        |_| async { panic!("expired workload identity reached SQL") },
                        |request| identity.authorize(request),
                    )
                    .await,
                Err(fastgentic_value_secrets::Error::Denied)
            ));
        }
        identity.lifetime("300s").await;
        let refreshed = binding
            .resolve_with_identity(
                actor,
                name,
                (&runtime, &decryption),
                (vault.0, || Ok(zeroize::Zeroizing::new(vault.1.to_owned()))),
                |request| async {
                    Ok(value(
                        invoke(&kernel, &store, tenant, scopes.clone(), request).await,
                    ))
                },
                |request| identity.authorize(request),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(refreshed.as_slice(), plaintexts[0].as_bytes());
    }
    let peer = StoreBinding::new(first.metadata.scope.clone()).unwrap();
    let peer_value = peer
        .resolve(
            actor,
            name,
            (&runtime, &decryption),
            vault.0,
            |request| async {
                Ok(value(
                    invoke(&kernel, &store, tenant, scopes.clone(), request).await,
                ))
            },
            || Ok(zeroize::Zeroizing::new(vault.1.to_owned())),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(peer_value.as_slice(), plaintexts[0].as_bytes());
    let mut processes: [super::cache_process::Runtime; 2] = std::array::from_fn(|_| {
        super::cache_process::Runtime::new(&first.metadata.scope, name, vault.2, vault.3, vault.1)
    });
    for process in &mut processes {
        let result = process
            .command("resolve", |request| async {
                value(invoke(&kernel, &store, tenant, scopes.clone(), request).await)
            })
            .await;
        assert_eq!(
            result,
            json!({"digest":artifact::digest(plaintexts[0].as_bytes())})
        );
    }
    assert!(
        binding
            .resolve(
                "foreign",
                name,
                (&runtime, &decryption),
                vault.0,
                |_| async { panic!("denied identity reached SQL") },
                || panic!("denied identity resolved Vault token")
            )
            .await
            .is_err()
    );
    assert!(
        binding
            .runtime_envelope(&runtime, "foreign", name, &stored)
            .is_err()
    );
    let mut swapped = stored.clone();
    swapped["results"][0]["rows"][0][1] = json!(2);
    assert!(
        binding
            .runtime_envelope(&runtime, actor, name, &swapped)
            .is_err()
    );
    let rewrap_grant = fastgentic_value_secrets::Grant {
        actor: actor.into(),
        scope: first.metadata.scope.clone(),
        names: [name.clone()].into(),
        operations: [fastgentic_value_secrets::Operation::Rewrap].into(),
    };
    let stored_rewrap = value(
        invoke(
            &kernel,
            &store,
            tenant,
            scopes.clone(),
            binding.rewrap(&rewrap_grant, actor, 1, rewrapped).unwrap(),
        )
        .await,
    );
    assert_eq!(
        stored_rewrap["results"][0]["rows"],
        json!([[2, 1, "present"]])
    );
    let mut tampered = rewrapped.clone();
    tampered.nonce_hex.replace_range(
        ..2,
        if &rewrapped.nonce_hex[..2] == "00" {
            "01"
        } else {
            "00"
        },
    );
    let denied = value(
        invoke(
            &kernel,
            &store,
            tenant,
            scopes.clone(),
            binding.rewrap(&rewrap_grant, actor, 2, &tampered).unwrap(),
        )
        .await,
    );
    assert_eq!(denied["results"][0]["rows"], json!([]));
    let request = binding
        .change(&admin, actor, 2, 1, &next.metadata, Some(next))
        .unwrap();
    let (a, b) = tokio::join!(
        invoke(&kernel, &store, tenant, scopes.clone(), request.clone()),
        invoke(&kernel, &store, tenant, scopes.clone(), request)
    );
    let results = [value(a), value(b)];
    assert_eq!(
        results
            .iter()
            .filter(|v| v["results"][0]["rows"] == json!([[3, 2, "present"]]))
            .count(),
        1
    );
    assert_eq!(
        results
            .iter()
            .filter(|v| v["results"][0]["rows"] == json!([]))
            .count(),
        1
    );
    // No change notification is delivered to either independent binding.
    for reader in [&binding, &peer] {
        let changed = reader
            .resolve(
                actor,
                name,
                (&runtime, &decryption),
                vault.0,
                |request| async {
                    Ok(value(
                        invoke(&kernel, &store, tenant, scopes.clone(), request).await,
                    ))
                },
                || Ok(zeroize::Zeroizing::new(vault.1.to_owned())),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(changed.as_slice(), plaintexts[1].as_bytes());
    }
    // Late/duplicate notifications evict only; they cannot restore old bytes.
    for process in &mut processes {
        // Observe the changed primary before any outage/eviction can clear this
        // process's cache: no notification is delivered for the mutation.
        assert_eq!(
            process
                .command("resolve", |request| async {
                    value(invoke(&kernel, &store, tenant, scopes.clone(), request).await)
                })
                .await,
            json!({"digest":artifact::digest(plaintexts[1].as_bytes())})
        );
        assert_eq!(
            process
                .command("outage", |_| async {
                    panic!("injected transport outage dispatched SQL")
                })
                .await,
            json!({"unavailable":true})
        );
        assert_eq!(
            process
                .command("resolve", |request| async {
                    value(invoke(&kernel, &store, tenant, scopes.clone(), request).await)
                })
                .await,
            json!({"digest":artifact::digest(plaintexts[1].as_bytes())})
        );
        for _ in 0..2 {
            assert_eq!(
                process
                    .command("invalidate", |_| async {
                        panic!("metadata invalidation dispatched SQL")
                    })
                    .await,
                json!({"invalidated":true})
            );
        }
        assert_eq!(
            process
                .command("resolve", |request| async {
                    value(invoke(&kernel, &store, tenant, scopes.clone(), request).await)
                })
                .await,
            json!({"digest":artifact::digest(plaintexts[1].as_bytes())})
        );
    }
    peer.invalidate(&runtime, actor, name).unwrap();
    peer.invalidate(&runtime, actor, name).unwrap();
    let mut removed = next.metadata.clone();
    removed.version = 3;
    removed.state = State::Removed;
    let removal = value(
        invoke(
            &kernel,
            &store,
            tenant,
            scopes.clone(),
            binding.change(&admin, actor, 3, 2, &removed, None).unwrap(),
        )
        .await,
    );
    assert_eq!(removal["results"][0]["rows"], json!([[4, 3, "removed"]]));
    let tombstone = value(
        invoke(
            &kernel,
            &store,
            tenant,
            scopes.clone(),
            binding.get(&runtime, actor, name).unwrap(),
        )
        .await,
    );
    assert_eq!(
        tombstone["results"][0]["rows"],
        json!([[4, 3, "removed", ""]])
    );
    assert!(
        binding
            .runtime_envelope(&runtime, actor, name, &tombstone)
            .unwrap()
            .is_none()
    );
    assert!(
        binding
            .resolve(
                actor,
                name,
                (&runtime, &decryption),
                vault.0,
                |request| async {
                    Ok(value(
                        invoke(&kernel, &store, tenant, scopes.clone(), request).await,
                    ))
                },
                || panic!("removed secret reached Vault")
            )
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        peer.resolve(
            actor,
            name,
            (&runtime, &decryption),
            vault.0,
            |request| async {
                Ok(value(
                    invoke(&kernel, &store, tenant, scopes.clone(), request).await,
                ))
            },
            || panic!("peer tombstone reached Vault")
        )
        .await
        .unwrap()
        .is_none()
    );
    for process in &mut processes {
        assert_eq!(
            process
                .command("resolve", |request| async {
                    value(invoke(&kernel, &store, tenant, scopes.clone(), request).await)
                })
                .await,
            json!({"missing":true})
        );
        assert_eq!(
            process
                .command("revoke", |_| async {
                    panic!("identity revocation dispatched SQL")
                })
                .await,
            json!({"revoked":true})
        );
        assert_eq!(
            process
                .command("resolve", |_| async {
                    panic!("revoked identity reached SQL")
                })
                .await,
            json!({"denied":true})
        );
    }
    for process in processes {
        process.finish().await;
    }
    println!(
        "two independent native credential processes: missed/duplicate invalidation, primary revision checks, changed/removed values, injected SQL transport outage and revoked caller denial passed"
    );
    let events = value(
        invoke(
            &kernel,
            &store,
            tenant,
            scopes.clone(),
            binding.events(&runtime, actor, name, 0).unwrap(),
        )
        .await,
    );
    assert_eq!(
        events["results"][0]["rows"],
        json!([
            [1, 1, 1, "present", "add"],
            [2, 2, 1, "present", "rewrap"],
            [3, 3, 2, "present", "update"],
            [4, 4, 3, "removed", "remove"]
        ])
    );
    qualify_configuration(
        &kernel,
        &store,
        &first.metadata.scope,
        &scopes,
        &configuration,
        actor,
        identity,
    )
    .await;
    if let Some(identity) = identity {
        identity.revoke().await;
        if let Some(workload) = workload {
            assert!(matches!(
                binding
                    .resolve_with_workload_identity(
                        actor,
                        name,
                        (&runtime, &decryption),
                        (vault.0, &workload.binding, || async {
                            panic!("revoked identity requested workload assertion")
                        }),
                        |_| async { panic!("revoked workload identity reached SQL") },
                        |request| identity.authorize(request),
                    )
                    .await,
                Err(fastgentic_value_secrets::Error::Denied)
            ));
        }
        assert!(matches!(
            binding
                .resolve_with_identity(
                    actor,
                    name,
                    (&runtime, &decryption),
                    (vault.0, || panic!("revoked session resolved Vault token")),
                    |_| async { panic!("revoked session reached SQL") },
                    |request| identity.authorize(request),
                )
                .await,
            Err(fastgentic_value_secrets::Error::Denied)
        ));
        let config_grant = fastgentic_provider_contracts::RuntimeConfigGrant {
            scope: first.metadata.scope.clone(),
            allowed_keys: ["model.review".into()].into(),
        };
        let model_grant = fastgentic_provider_contracts::model::Grant {
            actor: actor.into(),
            scope: first.metadata.scope.clone(),
            profiles: ["review".into()].into(),
            capabilities: [fastgentic_provider_contracts::model::Capability::Chat].into(),
            secret_handles: [name.to_owned()].into(),
        };
        assert!(matches!(
            fastgentic_value_secrets::model::resolve_with_identity(
                &configuration,
                (&config_grant, &model_grant, actor),
                (
                    "model.review",
                    "review",
                    fastgentic_provider_contracts::model::Capability::Chat
                ),
                |_| async { panic!("revoked identity reached model configuration SQL") },
                |request| identity.authorize(request),
            )
            .await,
            Err(fastgentic_provider_contracts::model::ModelError::Denied)
        ));
        println!(
            "unchanged signed OIDC provider: value/profile reads, expiry, refreshed-token recovery and revocation before SQL/Vault passed"
        );
    }
    let upgraded = StoreBinding::with_schema_version(
        first.metadata.scope.clone(),
        fastgentic_value_secrets::records::CachePolicy::default(),
        2,
    )
    .unwrap();
    let unchanged = value(
        invoke(
            &kernel,
            &store,
            tenant,
            scopes.clone(),
            upgraded.get(&runtime, actor, name).unwrap(),
        )
        .await,
    );
    assert!(
        upgraded
            .runtime_envelope(&runtime, actor, name, &unchanged)
            .unwrap()
            .is_none()
    );
    let retained_events = value(
        invoke(
            &kernel,
            &store,
            tenant,
            scopes.clone(),
            upgraded.events(&runtime, actor, name, 0).unwrap(),
        )
        .await,
    );
    assert_eq!(
        retained_events["results"][0]["rows"], events["results"][0]["rows"],
        "additive configuration migration changed existing encrypted-secret history"
    );
    println!(
        "explicit schema-2 encrypted binding retained original secret tombstone and all four audit events"
    );
    let mut denied = runtime;
    denied.handles.clear();
    assert!(binding.get(&denied, actor, name).is_err());
    if let Some(pg) = pg.as_ref() {
        pg.verify(4, plaintexts);
        pg.verify_configuration();
    } else {
        let database = rusqlite::Connection::open(business.path().join("business.sqlite")).unwrap();
        let count: i64 = database
            .query_row("SELECT COUNT(*) FROM scoped_value_events", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 4);
        assert_eq!(
            database
                .query_row("SELECT COUNT(*) FROM configuration_events", [], |row| row
                    .get::<_, i64>(
                    0
                ))
                .unwrap(),
            6
        );
        assert_eq!(
            database
                .query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            2
        );
        drop(database);
    }
    for directory in [business.path(), journal.path()] {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                let bytes = std::fs::read(path).unwrap();
                for plaintext in plaintexts {
                    assert!(
                        !bytes
                            .windows(plaintext.len())
                            .any(|part| part == plaintext.as_bytes()),
                        "plaintext entered database/journal/WAL"
                    );
                }
            }
        }
    }
    println!(
        "real signed SQL + SQLite execution journal: encrypted-only migration/add/rewrap/CAS concurrency/tombstone/audit passed; persisted files contain no fixture plaintext"
    );
}

pub fn check_postgres_schema() {
    let scope = fastgentic_provider_contracts::Scope {
        project: "fixture".into(),
        environment: "local".into(),
        application: "review".into(),
        tenant: "firm-a".into(),
    };
    let binding = StoreBinding::new(scope.clone()).unwrap();
    let postgres = postgres::Postgres::new(&binding, &scope.tenant);
    postgres.verify_schema(&binding);
}

pub async fn check_postgres_transport() {
    let scope = fastgentic_provider_contracts::Scope {
        project: "fixture".into(),
        environment: "local".into(),
        application: "review".into(),
        tenant: "firm-a".into(),
    };
    let binding = StoreBinding::new(scope.clone()).unwrap();
    let pg = postgres::Postgres::new(&binding, &scope.tenant);
    pg.allow_read_probe();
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
            timeout: Duration::from_secs(60),
            memory: 32 << 20,
            fuel: 600_000_000,
            ..Limits::default()
        },
    )
    .unwrap();
    let scopes: BTreeSet<String> = [
        "invoke:sql",
        "fs:sql",
        "sql:values_probe",
        "tcp:connect:127.0.0.1:49370",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let wasm = std::env::var_os("FASTGENTIC_SQL_POSTGRES_WASM")
        .expect("actual PostgreSQL provider required");
    register(
        &kernel,
        &key,
        &scope.tenant,
        ("sql", "local.sql@1"),
        std::fs::read(wasm).unwrap(),
        vec![FileGrant {
            scope: "fs:sql".into(),
            path: pg.path().into(),
            guest_path: "/binding".into(),
            read_only: true,
        }],
        scopes.clone(),
    )
    .await;
    let result=kernel.invoke(Principal {actor:"native-secret-service".into(),tenant:scope.tenant,scopes},"sql".into(),"local.sql@1".into(),"read-only-pg-probe".into(),serde_json::to_vec(&json!({"schema_version":0,"statements":[{"statement":"values_probe","parameters":[],"read_only":true,"columns":[["probe","integer"]]}]})).unwrap(),Default::default()).await;
    match result {
        StepResult::Completed(bytes) => {
            let result: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(result["results"][0]["rows"], json!([[1]]));
        }
        other => panic!("actual PostgreSQL read-only transport probe: {other:?}"),
    }
}

async fn qualify_configuration(
    kernel: &Kernel,
    store: &ExecutionStoreBinding,
    scope: &fastgentic_provider_contracts::Scope,
    scopes: &BTreeSet<String>,
    binding: &fastgentic_value_secrets::configuration::StoreBinding,
    actor: &str,
    identity: Option<&super::signed_identity::Identity<'_>>,
) {
    use fastgentic_provider_contracts::{
        ConfigScope, Resolution, RuntimeConfigGrant,
        config_admin::{Change, Grant, Mutation, Operation},
    };
    let tenant = scope.tenant.as_str();
    let runtime = RuntimeConfigGrant {
        scope: scope.clone(),
        allowed_keys: ["model.review".into()].into(),
    };
    let model_grant = fastgentic_provider_contracts::model::Grant {
        actor: actor.into(),
        scope: scope.clone(),
        profiles: ["review".into()].into(),
        capabilities: [fastgentic_provider_contracts::model::Capability::Chat].into(),
        secret_handles: ["model-key".into()].into(),
    };
    let model_value = |model: String| {
        json!({
            "schema_version":1,"name":"review","scope":scope,
            "provider":"openai-compatible","model":model,"endpoint_binding":"approved",
            "secret_reference":{"scope":scope,"name":"model-key"},
            "capabilities":["chat"],"max_output_tokens":128,"timeout_ms":1000
        })
    };
    let mut admin = Grant {
        actor: actor.into(),
        scope: ConfigScope::Platform {
            project: scope.project.clone(),
        },
        keys: runtime.allowed_keys.clone(),
        operations: [
            Operation::Add,
            Operation::Update,
            Operation::Remove,
            Operation::List,
        ]
        .into(),
    };
    value(
        invoke(
            kernel,
            store,
            tenant,
            scopes.clone(),
            fastgentic_value_secrets::configuration::StoreBinding::migration(1, 2).unwrap(),
        )
        .await,
    );
    let layers = [
        admin.scope.clone(),
        ConfigScope::Environment {
            project: scope.project.clone(),
            environment: scope.environment.clone(),
        },
        ConfigScope::Application {
            project: scope.project.clone(),
            environment: scope.environment.clone(),
            application: scope.application.clone(),
        },
        ConfigScope::TenantApplication {
            project: scope.project.clone(),
            environment: scope.environment.clone(),
            application: scope.application.clone(),
            tenant: scope.tenant.clone(),
        },
    ];
    let mut last = None;
    for (index, layer) in layers.into_iter().enumerate() {
        admin.scope = layer;
        let change = Mutation {
            schema_version: 1,
            scope: admin.scope.clone(),
            key: "model.review".into(),
            expected_version: None,
            change: Change::Add {
                value: model_value(format!("database-model-{index}")),
            },
        };
        let (record, request) = binding.change(&admin, actor, &change, None, 2).unwrap();
        let reply = value(invoke(kernel, store, tenant, scopes.clone(), request.clone()).await);
        fastgentic_value_secrets::configuration::StoreBinding::changed(&record, &reply).unwrap();
        let duplicate = value(invoke(kernel, store, tenant, scopes.clone(), request).await);
        assert!(
            fastgentic_value_secrets::configuration::StoreBinding::changed(&record, &duplicate)
                .is_err()
        );
        let reply = value(
            invoke(
                kernel,
                store,
                tenant,
                scopes.clone(),
                binding.get(&runtime, "model.review", 2).unwrap(),
            )
            .await,
        );
        assert!(
            matches!(binding.resolve(&runtime,"model.review",&reply).unwrap(),Resolution::Value {value,..} if value["model"]==format!("database-model-{index}"))
        );
        let (profile, source) = fastgentic_value_secrets::model::resolve(
            binding,
            (&runtime, &model_grant, actor),
            (
                "model.review",
                "review",
                fastgentic_provider_contracts::model::Capability::Chat,
            ),
            |request| async {
                Ok(value(
                    invoke(kernel, store, tenant, scopes.clone(), request).await,
                ))
            },
        )
        .await
        .unwrap();
        assert_eq!(profile.model, format!("database-model-{index}"));
        assert_eq!(source.scope, admin.scope);
        if let Some(identity) = identity {
            let (checked, checked_source) = fastgentic_value_secrets::model::resolve_with_identity(
                binding,
                (&runtime, &model_grant, actor),
                (
                    "model.review",
                    "review",
                    fastgentic_provider_contracts::model::Capability::Chat,
                ),
                |request| async {
                    Ok(value(
                        invoke(kernel, store, tenant, scopes.clone(), request).await,
                    ))
                },
                |request| identity.authorize(request),
            )
            .await
            .unwrap();
            assert_eq!(checked, profile);
            assert_eq!(checked_source, source);
        }
        last = Some(record);
    }
    let update = Mutation {
        schema_version: 1,
        scope: admin.scope.clone(),
        key: "model.review".into(),
        expected_version: Some(1),
        change: Change::Update {
            value: model_value("database-model-updated".into()),
        },
    };
    let (updated, request) = binding
        .change(&admin, actor, &update, last.as_ref(), 2)
        .unwrap();
    let (left, right) = tokio::join!(
        invoke(kernel, store, tenant, scopes.clone(), request.clone()),
        invoke(kernel, store, tenant, scopes.clone(), request)
    );
    let replies = [value(left), value(right)];
    assert_eq!(
        replies
            .iter()
            .filter(
                |reply| fastgentic_value_secrets::configuration::StoreBinding::changed(
                    &updated, reply
                )
                .is_ok()
            )
            .count(),
        1
    );
    assert_eq!(
        replies
            .iter()
            .filter(|reply| matches!(
                fastgentic_value_secrets::configuration::StoreBinding::changed(&updated, reply),
                Err(fastgentic_provider_contracts::config_admin::Error::Conflict)
            ))
            .count(),
        1
    );
    let reply = value(
        invoke(
            kernel,
            store,
            tenant,
            scopes.clone(),
            binding.get(&runtime, "model.review", 2).unwrap(),
        )
        .await,
    );
    assert!(
        matches!(binding.resolve(&runtime,"model.review",&reply).unwrap(),Resolution::Value {value,source} if source.version==2 && value["model"]=="database-model-updated")
    );
    let (profile, source) = fastgentic_value_secrets::model::resolve(
        binding,
        (&runtime, &model_grant, actor),
        (
            "model.review",
            "review",
            fastgentic_provider_contracts::model::Capability::Chat,
        ),
        |request| async {
            Ok(value(
                invoke(kernel, store, tenant, scopes.clone(), request).await,
            ))
        },
    )
    .await
    .unwrap();
    assert_eq!(profile.model, "database-model-updated");
    assert_eq!(source.version, 2);
    let change = Mutation {
        schema_version: 1,
        scope: admin.scope.clone(),
        key: "model.review".into(),
        expected_version: Some(2),
        change: Change::Remove,
    };

    let (record, request) = binding
        .change(&admin, actor, &change, Some(&updated), 2)
        .unwrap();
    let reply = value(invoke(kernel, store, tenant, scopes.clone(), request).await);
    fastgentic_value_secrets::configuration::StoreBinding::changed(&record, &reply).unwrap();
    let reply = value(
        invoke(
            kernel,
            store,
            tenant,
            scopes.clone(),
            binding.get(&runtime, "model.review", 2).unwrap(),
        )
        .await,
    );
    assert!(
        matches!(binding.resolve(&runtime,"model.review",&reply).unwrap(),Resolution::Removed {source} if source.version==3)
    );
    assert!(matches!(
        fastgentic_value_secrets::model::resolve(
            binding,
            (&runtime, &model_grant, actor),
            (
                "model.review",
                "review",
                fastgentic_provider_contracts::model::Capability::Chat
            ),
            |request| async {
                Ok(value(
                    invoke(kernel, store, tenant, scopes.clone(), request).await,
                ))
            },
        )
        .await,
        Err(fastgentic_provider_contracts::model::ModelError::InvalidProfile)
    ));
    let reply = value(
        invoke(
            kernel,
            store,
            tenant,
            scopes.clone(),
            binding.list(&admin, actor, "model.review", 2).unwrap(),
        )
        .await,
    );
    let metadata = binding
        .listed(&admin, actor, "model.review", &reply)
        .unwrap();
    assert_eq!(metadata[0]["state"], "removed");
    assert!(!metadata[0].to_string().contains("database-model"));
    let mut denied = runtime;
    denied.scope.tenant = "foreign".into();
    assert!(binding.get(&denied, "model.review", 2).is_err());
    assert!(binding.list(&admin, "foreign", "model.review", 2).is_err());
    println!(
        "real signed SQL configuration: schema-2 migration, four-layer precedence, atomic add and concurrent update CAS, tombstone, scoped denial and metadata-only enumeration passed"
    );
}
