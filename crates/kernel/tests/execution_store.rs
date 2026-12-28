use ed25519_dalek::{Signer, SigningKey};
use fastgentic_contracts::execution::*;
use fastgentic_kernel::{
    ExecutionStoreBinding, FileGrant, Kernel, Limits, Principal,
    artifact::{self, Manifest, SignedRelease, TrustRoot, TrustRoots},
    contracts::{ABI, ErrorCode},
};
use std::{path::PathBuf, time::Duration};
const EXPIRY: u64 = 4_102_444_800_000;
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}
fn spec(id: &str, parent: Option<&str>) -> NewExecution {
    NewExecution {
        state_schema_version: 1,
        trace_id: id.into(),
        id: id.into(),
        application_digest: "ab".repeat(32),
        route: "app".into(),
        contract: "test.flow@1".into(),
        capability: "test".into(),
        actor: "alice".into(),
        policy_ref: "test-policy@1".into(),
        input_json: r#"{"value":1}"#.into(),
        parent: parent.map(String::from),
        conversation: None,
        delegated_scopes: parent.map(|_| ["invoke:app".to_owned()].into()),
        deadline: None,
        max_attempts: 3,
        retry_delay_ms: 10,
    }
}
fn record(response: Response) -> Execution {
    match response {
        Response::Execution(value) => *value,
        other => panic!("{other:?}"),
    }
}
async fn setup(name: &str, fresh: bool) -> (Kernel, ExecutionStoreBinding) {
    let pg = std::env::var_os("FASTGENTIC_TEST_PG_BINDINGS").map(PathBuf::from);
    let (path, wasm, scope, guest_path) = if let Some(folder) = &pg {
        (
            folder.join(name),
            root().join("target/pr-10/durable-profile/infrastructure.wasm"),
            "fs:execution-store",
            "/binding",
        )
    } else {
        let path = root().join("target/pr-04").join(name);
        if fresh && path.exists() {
            std::fs::remove_dir_all(&path).unwrap();
        }
        std::fs::create_dir_all(&path).unwrap();
        (
            path,
            root().join("target/wasm32-wasip3/debug/sqlite-provider.wasm"),
            "fs:state",
            "/data",
        )
    };
    let bytes = std::fs::read(wasm).unwrap();
    let key = SigningKey::from_bytes(&[29; 32]);
    let roots: TrustRoots = [(
        "store-test".into(),
        TrustRoot {
            key: key.verifying_key(),
            valid_until_unix_ms: EXPIRY,
            revoked: false,
        },
    )]
    .into();
    let limits = Limits {
        memory: 32 << 20,
        fuel: 600_000_000,
        timeout: Duration::from_secs(40),
        ..Limits::default()
    };
    let mut policy =
        fastgentic_kernel::resources::ResourcePolicy::local(limits.memory, limits.calls);
    policy.infrastructure_routes.insert("state".into());
    let kernel = Kernel::with_policy(roots, limits, policy).unwrap();
    let mut scopes: std::collections::BTreeSet<String> = [
        scope.into(),
        "execution-store.manage".into(),
        "execution.reconcile".into(),
    ]
    .into();
    let transport = pg.as_ref().map(|_| {
        let endpoint = "127.0.0.1:49370".parse().unwrap();
        scopes.insert(format!("tcp:connect:{endpoint}"));
        fastgentic_kernel::ProviderTransport {
            endpoint,
            sha256: artifact::digest(&bytes),
            capability: "execution-store".into(),
            tenant: "acme".into(),
            route: "state".into(),
            contract: "fastgentic.execution-store@1".into(),
            required_scopes: [scope.into()].into(),
        }
    });
    let manifest = serde_json::to_string(&Manifest {
        schema: 1,
        abi: ABI.into(),
        sha256: artifact::digest(&bytes),
        tenant: "acme".into(),
        capability: "execution-store".into(),
        contract: "fastgentic.execution-store@1".into(),
        max_grants: scopes,
        valid_until_unix_ms: EXPIRY,
    })
    .unwrap();
    let signature = hex::encode(key.sign(manifest.as_bytes()).to_bytes());
    let signed = serde_json::to_vec(&SignedRelease {
        key_id: "store-test".into(),
        manifest,
        signature,
    })
    .unwrap();
    kernel
        .register_with_transport(
            "state".into(),
            bytes,
            signed,
            vec![FileGrant {
                scope: scope.into(),
                path,
                guest_path: guest_path.into(),
                read_only: pg.is_some(),
            }],
            transport,
        )
        .await
        .unwrap();
    let binding = ExecutionStoreBinding {
        route: "state".into(),
        contract: "fastgentic.execution-store@1".into(),
        principal: Principal {
            tenant: "acme".into(),
            actor: "runtime-service".into(),
            scopes: [
                "invoke:state".into(),
                scope.into(),
                "execution-store.manage".into(),
                "execution.reconcile".into(),
            ]
            .into(),
        },
    };
    (kernel, binding)
}
#[tokio::test]
async fn actual_execution_store_contract() {
    let (kernel, binding) = setup("state-contract", true).await;
    let mut stream = kernel.subscribe_diagnostics(8, 1).unwrap();
    let request = Request::Create {
        execution: spec("parent", None),
    };
    let created = record(
        kernel
            .observe_gateway("invoke", kernel.store_request(&binding, &request))
            .await
            .unwrap(),
    );
    assert_eq!(created.status, Status::Runnable);
    let mut observations = vec![];
    while let Ok(row) = stream.try_recv() {
        observations.push(row);
    }
    let invocation = observations
        .iter()
        .find(|row| row.operation == "invoke")
        .unwrap();
    let transition = observations
        .iter()
        .find(|row| row.operation == "created")
        .unwrap();
    assert_eq!(invocation.trace.len(), 64);
    assert_eq!(invocation.trace, transition.trace);
    assert_eq!(invocation.execution, transition.execution);
    assert_eq!(kernel.runtime_metrics().await.dropped, 0);
    // A disconnected exporter must not affect writes or recovery.
    drop(stream);
    // Independent clients must contend at the database even if one host would
    // serialize guest invocations sharing an exclusive credential directory.
    let other = if std::env::var_os("FASTGENTIC_TEST_PG_BINDINGS").is_some() {
        setup("second-client", false).await.0
    } else {
        kernel.clone()
    };
    let mut claims = vec![];
    for i in 0..4 {
        let kernel = if i % 2 == 0 { &kernel } else { &other }.clone();
        let binding = binding.clone();
        claims.push(tokio::spawn(async move {
            kernel
                .store_request(
                    &binding,
                    &Request::Claim {
                        id: "parent".into(),
                        revision: 0,
                        owner: format!("worker-{i}"),
                        now: 100,
                        lease_ms: 100,
                    },
                )
                .await
        }));
    }
    let mut winners = vec![];
    for claim in claims {
        match claim.await.unwrap() {
            Ok(value) => winners.push(record(value)),
            Err(code) => assert_eq!(code, ErrorCode::Conflict),
        }
    }
    assert_eq!(winners.len(), 1);
    assert!(kernel.runtime_metrics().await.dropped > 0);
    let old = winners.pop().unwrap();
    assert!(
        matches!(kernel.store_request(&binding,&Request::Ready{now:201,limit:16}).await.unwrap(),Response::Ids(ids) if ids==["parent"])
    );
    let reclaimed = record(
        kernel
            .store_request(
                &binding,
                &Request::Claim {
                    id: "parent".into(),
                    revision: old.revision,
                    owner: "new-worker".into(),
                    now: 201,
                    lease_ms: 100,
                },
            )
            .await
            .unwrap(),
    );
    assert!(reclaimed.fence > old.fence);
    assert_eq!(
        kernel
            .store_request(
                &binding,
                &Request::Commit {
                    id: "parent".into(),
                    revision: old.revision,
                    fence: old.fence,
                    owner: old.lease_owner.unwrap(),
                    now: 202,
                    outcome: Outcome::Completed {
                        output_json: "null".into()
                    }
                }
            )
            .await
            .unwrap_err(),
        ErrorCode::Conflict
    );
    let waiting = record(
        kernel
            .store_request(
                &binding,
                &Request::Commit {
                    id: "parent".into(),
                    revision: reclaimed.revision,
                    fence: reclaimed.fence,
                    owner: "new-worker".into(),
                    now: 202,
                    outcome: Outcome::Waiting {
                        checkpoint_hex: Some("7b7d".into()),
                        subscription: "approved".into(),
                        deadline: Some(500),
                    },
                },
            )
            .await
            .unwrap(),
    );
    let event = Event {
        event_id: "event-1".into(),
        execution: "parent".into(),
        expected_revision: waiting.revision,
        subscription: "approved".into(),
        payload_json: r#"{"approved":true}"#.into(),
        producer: "alice".into(),
    };
    let mut producer = Principal {
        tenant: "acme".into(),
        actor: event.producer.clone(),
        scopes: Default::default(),
    };
    let deliver = |producer: Principal| {
        let event = event.clone();
        let kernel = &kernel;
        let binding = &binding;
        async move {
            kernel
                .deliver_event(
                    binding,
                    &producer,
                    event.execution,
                    event.expected_revision,
                    event.subscription,
                    event.event_id,
                    event.payload_json,
                )
                .await
        }
    };
    assert_eq!(
        deliver(producer.clone()).await.unwrap_err(),
        ErrorCode::Denied
    );
    producer
        .scopes
        .insert(format!("deliver:{}", event.subscription));
    let resumed = deliver(producer).await.unwrap();
    let duplicate = record(
        kernel
            .store_request(
                &binding,
                &Request::Deliver {
                    event: event.clone(),
                },
            )
            .await
            .unwrap(),
    );
    assert_eq!(resumed, duplicate);
    assert_eq!(resumed.event_cursor, 1);
    let mut stale = event;
    stale.event_id = "event-stale".into();
    assert_eq!(
        kernel
            .store_request(&binding, &Request::Deliver { event: stale })
            .await
            .unwrap_err(),
        ErrorCode::Conflict
    );
    assert!(
        matches!(kernel.store_request(&binding,&Request::WakeTimers{now:600}).await.unwrap(),Response::Ids(ids) if ids.is_empty())
    );
    let claimed = record(
        kernel
            .store_request(
                &binding,
                &Request::Claim {
                    id: "parent".into(),
                    revision: resumed.revision,
                    owner: "w".into(),
                    now: 601,
                    lease_ms: 1000,
                },
            )
            .await
            .unwrap(),
    );
    let intent = Request::EffectIntent {
        id: "parent".into(),
        fence: claimed.fence,
        owner: "w".into(),
        now: 602,
        effect_id: "side-effect".into(),
        target: "counter".into(),
        input_digest: "12".repeat(32),
    };
    assert!(matches!(
        kernel.store_request(&binding, &intent).await.unwrap(),
        Response::Effect(Effect::New)
    ));
    assert!(matches!(
        kernel.store_request(&binding, &intent).await.unwrap(),
        Response::Effect(Effect::Unknown)
    ));
    let mut no_reconcile = binding.clone();
    no_reconcile.principal.scopes.remove("execution.reconcile");
    let reconcile = Request::Reconcile {
        id: "parent".into(),
        effect_id: "side-effect".into(),
        input_digest: "12".repeat(32),
        result_json: r#"{"completed":[49]}"#.into(),
        attestation: "synthetic operator verified counter".into(),
    };
    assert_eq!(
        kernel
            .store_request(&no_reconcile, &reconcile)
            .await
            .unwrap_err(),
        ErrorCode::Denied
    );
    kernel.store_request(&binding, &reconcile).await.unwrap();
    assert!(matches!(
        kernel.store_request(&binding, &intent).await.unwrap(),
        Response::Effect(Effect::Receipt { .. })
    ));
    let embedding = serde_json::json!({ "vectors": [vec![0.012345678901234_f64; 384]] });
    let receipt_json =
        serde_json::json!({ "completed": embedding.to_string().as_bytes() }).to_string();
    assert!(receipt_json.len() > 12_000);
    let embedding_intent = Request::EffectIntent {
        id: "parent".into(),
        fence: claimed.fence,
        owner: "w".into(),
        now: 602,
        effect_id: "embedding".into(),
        target: "model".into(),
        input_digest: "34".repeat(32),
    };
    assert!(matches!(
        kernel
            .store_request(&binding, &embedding_intent)
            .await
            .unwrap(),
        Response::Effect(Effect::New)
    ));
    let receipt = |result_json| Request::EffectReceipt {
        id: "parent".into(),
        fence: claimed.fence,
        owner: "w".into(),
        now: 602,
        effect_id: "embedding".into(),
        result_json,
    };
    for oversized in ["x".repeat(48_000), "\\".repeat(20_000)] {
        let json = serde_json::json!(oversized).to_string();
        assert_eq!(
            kernel
                .store_request(&binding, &receipt(json))
                .await
                .unwrap_err(),
            ErrorCode::InvalidInput
        );
    }
    assert!(matches!(
        kernel
            .store_request(&binding, &receipt(receipt_json.clone()))
            .await
            .unwrap(),
        Response::Ack
    ));
    assert!(matches!(
        kernel.store_request(&binding, &embedding_intent).await.unwrap(),
        Response::Effect(Effect::Receipt { result_json }) if result_json == receipt_json
    ));
    // Transaction rollback: a wait on a non-child must not commit a state/outbox update.
    let bad = kernel
        .store_request(
            &binding,
            &Request::Commit {
                id: "parent".into(),
                revision: claimed.revision,
                fence: claimed.fence,
                owner: "w".into(),
                now: 603,
                outcome: Outcome::Waiting {
                    checkpoint_hex: None,
                    subscription: "child:missing".into(),
                    deadline: None,
                },
            },
        )
        .await;
    assert!(bad.is_err());
    let unchanged = record(
        kernel
            .store_request(
                &binding,
                &Request::Get {
                    id: "parent".into(),
                },
            )
            .await
            .unwrap(),
    );
    assert_eq!(unchanged.revision, claimed.revision);
    let child_component =
        std::fs::read(root().join("target/wasm32-wasip3/debug/kernel-fixture.wasm")).unwrap();
    let mut child_spec = spec("child", Some("parent"));
    child_spec.application_digest = install_app(&kernel, child_component).await;
    child_spec.input_json = "42".into();
    kernel
        .store_request(
            &binding,
            &Request::Create {
                execution: child_spec,
            },
        )
        .await
        .unwrap();
    let parent = record(
        kernel
            .store_request(
                &binding,
                &Request::Commit {
                    id: "parent".into(),
                    revision: claimed.revision,
                    fence: claimed.fence,
                    owner: "w".into(),
                    now: 604,
                    outcome: Outcome::Waiting {
                        checkpoint_hex: Some("7b7d".into()),
                        subscription: "child:child".into(),
                        deadline: None,
                    },
                },
            )
            .await
            .unwrap(),
    );
    assert_eq!(parent.status, Status::Waiting);
    let actor = Principal {
        tenant: "acme".into(),
        actor: "alice".into(),
        scopes: ["invoke:app".into()].into(),
    };
    let child = kernel
        .drive_step(
            &binding,
            actor,
            "child".into(),
            "child-worker".into(),
            Default::default(),
        )
        .await
        .unwrap();
    assert_eq!(child.status, Status::Completed);
    assert_eq!(child.output_json.as_deref(), Some("42"));
    let ready_parent = record(
        kernel
            .store_request(
                &binding,
                &Request::Get {
                    id: "parent".into(),
                },
            )
            .await
            .unwrap(),
    );
    assert_eq!(ready_parent.status, Status::Runnable);
    assert_eq!(ready_parent.checkpoint_hex, Some("7b7d".into()));
    assert_eq!(ready_parent.application_digest, created.application_digest);
    for timer_first in [false, true] {
        let parent_id = format!("timed-parent-{timer_first}");
        let child_id = format!("timed-child-{timer_first}");
        let sibling_id = format!("timed-sibling-{timer_first}");
        let mut claimed = Vec::new();
        for (id, parent) in [
            (&parent_id, None),
            (&child_id, Some(parent_id.as_str())),
            (&sibling_id, Some(parent_id.as_str())),
        ] {
            kernel
                .store_request(
                    &binding,
                    &Request::Create {
                        execution: spec(id, parent),
                    },
                )
                .await
                .unwrap();
            claimed.push(record(
                kernel
                    .store_request(
                        &binding,
                        &Request::Claim {
                            id: id.clone(),
                            revision: 0,
                            owner: "timer-worker".into(),
                            now: 610,
                            lease_ms: 100,
                        },
                    )
                    .await
                    .unwrap(),
            ));
        }
        let [parent, child, sibling] = claimed.as_slice() else {
            unreachable!();
        };
        let commit = |execution: &Execution, now, outcome| Request::Commit {
            id: execution.id.clone(),
            revision: execution.revision,
            fence: execution.fence,
            owner: "timer-worker".into(),
            now,
            outcome,
        };
        kernel
            .store_request(
                &binding,
                &commit(
                    parent,
                    611,
                    Outcome::Waiting {
                        checkpoint_hex: None,
                        subscription: format!("child:{child_id}"),
                        deadline: Some(630),
                    },
                ),
            )
            .await
            .unwrap();
        let complete = commit(
            child,
            if timer_first { 631 } else { 629 },
            Outcome::Completed {
                output_json: "42".into(),
            },
        );
        kernel
            .store_request(
                &binding,
                &Request::EffectIntent {
                    id: sibling_id.clone(),
                    fence: sibling.fence,
                    owner: "timer-worker".into(),
                    now: 612,
                    effect_id: "pending".into(),
                    target: "counter".into(),
                    input_digest: "12".repeat(32),
                },
            )
            .await
            .unwrap();
        if !timer_first {
            kernel.store_request(&binding, &complete).await.unwrap();
        }
        let Response::Ids(woken) = kernel
            .store_request(&binding, &Request::WakeTimers { now: 630 })
            .await
            .unwrap()
        else {
            panic!("expected timer wake IDs");
        };
        let get = async |id: &str| {
            record(
                kernel
                    .store_request(&binding, &Request::Get { id: id.into() })
                    .await
                    .unwrap(),
            )
        };
        let ready = get(&parent_id).await;
        assert_eq!(ready.status, Status::Runnable);
        let event: serde_json::Value = serde_json::from_str(&ready.next_input_json).unwrap();
        if timer_first {
            assert_eq!(woken, vec![parent_id]);
            assert_eq!(event["type"], "timer");
            assert_eq!(get(&child_id).await.status, Status::Cancelled);
            let cancelled = get(&sibling_id).await;
            assert_eq!(cancelled.status, Status::Cancelled);
            assert!(cancelled.fence > sibling.fence);
            assert_eq!(
                kernel.store_request(&binding, &complete).await.unwrap_err(),
                ErrorCode::Conflict
            );
            assert!(matches!(
                kernel.store_request(&binding, &Request::PendingEffects { id: sibling_id }).await.unwrap(),
                Response::PendingEffects(effects) if effects.len() == 1 && effects[0].state == "unknown"
            ));
        } else {
            assert!(woken.is_empty());
            assert_eq!(event["type"], "child-completed");
            assert_eq!(event["output_json"], "42");
            assert_eq!(get(&sibling_id).await.status, Status::Running);
            let resumed = record(
                kernel
                    .store_request(
                        &binding,
                        &Request::Claim {
                            id: parent_id,
                            revision: ready.revision,
                            owner: "timer-worker".into(),
                            now: 631,
                            lease_ms: 100,
                        },
                    )
                    .await
                    .unwrap(),
            );
            let failed = record(
                kernel
                    .store_request(
                        &binding,
                        &commit(
                            &resumed,
                            632,
                            Outcome::Failed {
                                code: "unavailable".into(),
                            },
                        ),
                    )
                    .await
                    .unwrap(),
            );
            assert_eq!(failed.status, Status::Failed);
            assert_eq!(get(&sibling_id).await.status, Status::Cancelled);
            assert!(matches!(
                kernel.store_request(&binding, &Request::PendingEffects { id: sibling_id }).await.unwrap(),
                Response::PendingEffects(effects) if effects.len() == 1 && effects[0].state == "unknown"
            ));
        }
    }
    kernel
        .store_request(
            &binding,
            &Request::Create {
                execution: spec("timer", None),
            },
        )
        .await
        .unwrap();
    let timer = record(
        kernel
            .store_request(
                &binding,
                &Request::Claim {
                    id: "timer".into(),
                    revision: 0,
                    owner: "timer-worker".into(),
                    now: 700,
                    lease_ms: 100,
                },
            )
            .await
            .unwrap(),
    );
    kernel
        .store_request(
            &binding,
            &Request::Commit {
                id: "timer".into(),
                revision: timer.revision,
                fence: timer.fence,
                owner: "timer-worker".into(),
                now: 701,
                outcome: Outcome::Waiting {
                    checkpoint_hex: None,
                    subscription: "deadline".into(),
                    deadline: Some(750),
                },
            },
        )
        .await
        .unwrap();
    assert!(
        matches!(kernel.store_request(&binding,&Request::WakeTimers{now:749}).await.unwrap(),Response::Ids(ids) if ids.is_empty())
    );
    assert!(
        matches!(kernel.store_request(&binding,&Request::WakeTimers{now:750}).await.unwrap(),Response::Ids(ids) if ids==vec!["timer"])
    );
    assert!(
        matches!(kernel.store_request(&binding,&Request::WakeTimers{now:751}).await.unwrap(),Response::Ids(ids) if ids.is_empty())
    );
    kernel
        .store_request(
            &binding,
            &Request::Create {
                execution: spec("retry", None),
            },
        )
        .await
        .unwrap();
    let mut revision = 0;
    for attempt in 1..=3 {
        let row = record(
            kernel
                .store_request(
                    &binding,
                    &Request::Claim {
                        id: "retry".into(),
                        revision,
                        owner: "retry-worker".into(),
                        now: 800 + attempt * 20,
                        lease_ms: 100,
                    },
                )
                .await
                .unwrap(),
        );
        assert_eq!(row.attempt, attempt as u32);
        let result = kernel
            .store_request(
                &binding,
                &Request::Commit {
                    id: "retry".into(),
                    revision: row.revision,
                    fence: row.fence,
                    owner: "retry-worker".into(),
                    now: 801 + attempt * 20,
                    outcome: Outcome::Retry {
                        checkpoint_hex: None,
                        due: 810 + attempt * 20,
                    },
                },
            )
            .await;
        if attempt == 3 {
            assert_eq!(result.unwrap_err(), ErrorCode::Conflict);
            break;
        }
        result.unwrap();
        kernel
            .store_request(
                &binding,
                &Request::WakeTimers {
                    now: 810 + attempt * 20,
                },
            )
            .await
            .unwrap();
        revision = record(
            kernel
                .store_request(&binding, &Request::Get { id: "retry".into() })
                .await
                .unwrap(),
        )
        .revision;
    }
    kernel
        .store_request(
            &binding,
            &Request::Create {
                execution: spec("cancel-parent", None),
            },
        )
        .await
        .unwrap();
    kernel
        .store_request(
            &binding,
            &Request::Create {
                execution: spec("cancel-child", Some("cancel-parent")),
            },
        )
        .await
        .unwrap();
    let child = record(
        kernel
            .store_request(
                &binding,
                &Request::Claim {
                    id: "cancel-child".into(),
                    revision: 0,
                    owner: "stale-worker".into(),
                    now: 1000,
                    lease_ms: 100,
                },
            )
            .await
            .unwrap(),
    );
    kernel
        .store_request(
            &binding,
            &Request::Cancel {
                id: "cancel-parent".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        record(
            kernel
                .store_request(
                    &binding,
                    &Request::Get {
                        id: "cancel-child".into()
                    }
                )
                .await
                .unwrap()
        )
        .status,
        Status::Cancelled
    );
    assert_eq!(
        kernel
            .store_request(
                &binding,
                &Request::Commit {
                    id: "cancel-child".into(),
                    revision: child.revision,
                    fence: child.fence,
                    owner: "stale-worker".into(),
                    now: 1001,
                    outcome: Outcome::Completed {
                        output_json: "null".into()
                    }
                }
            )
            .await
            .unwrap_err(),
        ErrorCode::Conflict
    );
    let messages = match kernel
        .store_request(&binding, &Request::Outbox { limit: 16 })
        .await
        .unwrap()
    {
        Response::Outbox(values) => values,
        other => panic!("{other:?}"),
    };
    assert!(!messages.is_empty());
    kernel
        .store_request(
            &binding,
            &Request::Ack {
                event_id: messages[0].event_id.clone(),
            },
        )
        .await
        .unwrap();
    let repeated = match kernel
        .store_request(&binding, &Request::Outbox { limit: 16 })
        .await
        .unwrap()
    {
        Response::Outbox(values) => values,
        other => panic!("{other:?}"),
    };
    assert!(!repeated.iter().any(|e| e.event_id == messages[0].event_id));
    let mut foreign = binding.clone();
    foreign.principal.tenant = "other".into();
    assert_eq!(
        kernel
            .store_request(
                &foreign,
                &Request::Get {
                    id: "parent".into()
                }
            )
            .await
            .unwrap_err(),
        ErrorCode::Denied
    );
}

async fn install_app(kernel: &Kernel, bytes: Vec<u8>) -> String {
    install_with_grants(kernel, bytes, &[]).await
}
async fn install_with_grants(kernel: &Kernel, bytes: Vec<u8>, grants: &[&str]) -> String {
    let key = SigningKey::from_bytes(&[29; 32]);
    let manifest = serde_json::to_string(&Manifest {
        schema: 1,
        abi: ABI.into(),
        sha256: artifact::digest(&bytes),
        tenant: "acme".into(),
        capability: "test".into(),
        contract: "test.flow@1".into(),
        max_grants: grants.iter().map(|s| s.to_string()).collect(),
        valid_until_unix_ms: EXPIRY,
    })
    .unwrap();
    let signed = SignedRelease {
        key_id: "store-test".into(),
        signature: hex::encode(key.sign(manifest.as_bytes()).to_bytes()),
        manifest,
    };
    kernel
        .register("app".into(), bytes, serde_json::to_vec(&signed).unwrap())
        .await
        .unwrap()
}
#[tokio::test]
async fn reopened_store_drives_the_pinned_checkpoint() {
    let (first, binding) = setup("version-resume", true).await;
    let app = std::fs::read(root().join("target/wasm32-wasip3/debug/kernel-fixture.wasm")).unwrap();
    let actor = Principal {
        tenant: "acme".into(),
        actor: "alice".into(),
        scopes: ["invoke:app".into()].into(),
    };
    let mut spec = spec("versioned", None);
    spec.input_json = r#"{"test":"checkpoint"}"#.into();
    spec.application_digest = install_app(&first, app.clone()).await;
    let created = first
        .start_execution(
            &binding,
            &actor,
            spec.id.clone(),
            spec.route.clone(),
            spec.contract.clone(),
            spec.input_json.clone(),
            spec.policy_ref.clone(),
        )
        .await
        .unwrap();
    assert_eq!(created.application_digest, spec.application_digest);
    let step = first
        .drive_step(
            &binding,
            actor.clone(),
            spec.id.clone(),
            "first".into(),
            Default::default(),
        )
        .await
        .unwrap();
    assert_eq!(step.checkpoint_hex.as_deref(), Some("00ff11"));
    assert_eq!(step.status, Status::Runnable);
    drop(first);
    let (second, binding) = setup("version-resume", false).await;
    install_app(&second, app).await;
    let replacement =
        std::fs::read(root().join("target/wasm32-wasip3/debug/lowering-fixture.wasm")).unwrap();
    assert_ne!(
        install_app(&second, replacement).await,
        spec.application_digest
    );
    let step = second
        .drive_step(
            &binding,
            actor,
            spec.id,
            "second".into(),
            Default::default(),
        )
        .await
        .unwrap();
    assert_eq!(step.status, Status::Completed);
    assert_eq!(step.output_json.as_deref(), Some("42"));
}

#[tokio::test]
async fn delegated_children_reauthorize_after_restart() {
    let wasm = std::fs::read(root().join("target/pr-09/child-fixture.wasm"))
        .expect("build the delegating P3 fixture");
    let grants = ["invoke:app", "delegate:app", "read:case", "read:research"];
    let mut actor = Principal {
        tenant: "acme".into(),
        actor: "reviewer".into(),
        scopes: grants.map(String::from).into(),
    };
    let (first, binding) = setup("delegation", true).await;
    install_with_grants(&first, wasm.clone(), &grants).await;
    let mut children = Vec::new();
    for (id, scope) in [("a", "read:case"), ("b", "read:research")] {
        first
            .start_execution(
                &binding,
                &actor,
                id.into(),
                "app".into(),
                "test.flow@1".into(),
                serde_json::json!({"test":"spawn","grants":[scope]}).to_string(),
                "policy".into(),
            )
            .await
            .unwrap();
        let parent = first
            .drive_step(
                &binding,
                actor.clone(),
                id.into(),
                "worker".into(),
                Default::default(),
            )
            .await
            .unwrap();
        assert_eq!(parent.status, Status::Waiting, "{parent:?}");
        children.push(
            parent
                .subscription
                .unwrap()
                .strip_prefix("child:")
                .unwrap()
                .to_string(),
        );
    }
    let mut legacy = spec("legacy-review", Some("a"));
    legacy.actor = actor.actor.clone();
    legacy.delegated_scopes = None;
    first
        .store_request(&binding, &Request::Create { execution: legacy })
        .await
        .unwrap();
    assert_eq!(
        first
            .drive_step(
                &binding,
                actor.clone(),
                "legacy-review".into(),
                "worker".into(),
                Default::default()
            )
            .await
            .unwrap_err(),
        ErrorCode::Incompatible
    );
    let unchanged = record(
        first
            .store_request(
                &binding,
                &Request::Get {
                    id: "legacy-review".into(),
                },
            )
            .await
            .unwrap(),
    );
    assert_eq!(
        (unchanged.status, unchanged.revision),
        (Status::Runnable, 0)
    );
    drop(first);
    let (second, binding) = setup("delegation", false).await;
    install_with_grants(&second, wasm, &grants).await;
    actor.scopes.remove("read:case");
    for (index, child) in children.into_iter().enumerate() {
        if index == 1 {
            actor.scopes.insert("read:case".into());
        }
        let record = second
            .drive_step(
                &binding,
                actor.clone(),
                child,
                "worker2".into(),
                Default::default(),
            )
            .await
            .unwrap();
        assert_eq!(record.status, Status::Completed, "{record:?}");
        let scopes: Vec<String> =
            serde_json::from_str(record.output_json.as_deref().unwrap()).unwrap();
        assert_eq!(
            scopes,
            if index == 0 {
                vec!["invoke:app"]
            } else {
                vec!["invoke:app", "read:research"]
            }
        );
        let parent = second
            .drive_step(
                &binding,
                actor.clone(),
                record.parent.unwrap(),
                "worker2".into(),
                Default::default(),
            )
            .await
            .unwrap();
        assert_eq!(parent.status, Status::Completed);
    }
}

#[path = "support/operations.rs"]
mod operations;

#[tokio::test]
async fn denied_store_is_not_an_empty_offer_list() {
    let (kernel, mut binding) = setup("second-client", false).await;
    let principal = Principal {
        tenant: binding.principal.tenant.clone(),
        actor: "reviewer".into(),
        scopes: ["deliver:review".into()].into(),
    };
    assert!(
        kernel
            .find_delivery_definition(&binding, &principal, "pending")
            .await
            .unwrap()
            .is_none()
    );
    assert!(binding.principal.scopes.remove("invoke:state"));
    assert!(matches!(
        kernel
            .find_delivery_definition(&binding, &principal, "pending")
            .await,
        Err(ErrorCode::Denied)
    ));
}
