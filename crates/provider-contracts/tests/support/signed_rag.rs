//! Real signed P3 knowledge -> signed model carrier -> native Rig protocol.
use super::{EXP, OwnedAdapter, register, root, value};
use ed25519_dalek::SigningKey;
use fastgentic_kernel::{
    ExecutionStoreBinding, FileGrant, Kernel, Limits, Principal,
    artifact::TrustRoot,
    contracts::{ErrorCode, StepResult},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{BufRead, Read, Write},
    path::PathBuf,
    time::Duration,
};
struct Harness {
    kernel: Kernel,
    store: ExecutionStoreBinding,
    allowed: BTreeSet<String>,
}
impl Harness {
    async fn call(&self, id: &str, allowed: BTreeSet<String>, request: Value) -> StepResult {
        self.call_to(id, allowed, "policy-index", request).await
    }
    async fn call_to(
        &self,
        id: &str,
        allowed: BTreeSet<String>,
        route: &str,
        request: Value,
    ) -> StepResult {
        let principal = Principal {
            actor: "alice".into(),
            tenant: "acme".into(),
            scopes: allowed,
        };
        if let Err(code) = self
            .kernel
            .start_execution(
                &self.store,
                &principal,
                id.into(),
                "worker".into(),
                "fixture.worker@1".into(),
                json!({"test":"provider-contract","route":route,"request":request}).to_string(),
                "fixture-policy@1".into(),
            )
            .await
        {
            return StepResult::failed(code);
        }
        match self
            .kernel
            .drive_step(
                &self.store,
                principal,
                id.into(),
                "fixture-driver".into(),
                Default::default(),
            )
            .await
        {
            Ok(row) => row
                .output_json
                .map(|output| StepResult::Completed(output.into_bytes()))
                .unwrap_or_else(|| {
                    StepResult::failed(
                        row.failure
                            .map(|code| serde_json::from_value(json!(code)).unwrap())
                            .unwrap_or(ErrorCode::Internal),
                    )
                }),
            Err(code) => StepResult::failed(code),
        }
    }
}
#[tokio::test]
#[ignore = "requires actual P3 policy-index/model carrier/worker, qualified SQLite and native Rig executable"]
async fn signed_rag_uses_real_rig_vectors_and_explicit_authorized_reindex() {
    use std::os::unix::fs::PermissionsExt;
    let guests = std::env::var_os("FASTGENTIC_MODEL_GUESTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target/wasm32-wasip3/debug"));
    let private = tempfile::tempdir().unwrap();
    std::fs::set_permissions(private.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let write_private = |name: &str, bytes: &[u8]| {
        let path = private.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        path
    };
    let model = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    model.set_nonblocking(true).unwrap();
    let address = model.local_addr().unwrap();
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let observed = calls.clone();
    let expected_calls = if std::env::var_os("FASTGENTIC_COLLECTION_REGISTRY").is_some() {
        15
    } else {
        4
    };
    let model_task = std::thread::spawn(move || {
        for _ in 0..expected_calls {
            let start = std::time::Instant::now();
            let mut socket = loop {
                match model.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(start.elapsed() < Duration::from_secs(240));
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("{error}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut headers = Vec::new();
            while !headers.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                socket.read_exact(&mut byte).unwrap();
                headers.push(byte[0]);
                assert!(headers.len() < 8192);
            }
            let headers = std::str::from_utf8(&headers).unwrap().to_ascii_lowercase();
            assert!(headers.starts_with("post /v1/embeddings "));
            let length = headers
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap()
                .parse::<usize>()
                .unwrap();
            assert!(length < 8192);
            let mut bytes = vec![0; length];
            socket.read_exact(&mut bytes).unwrap();
            let request: Value = serde_json::from_slice(&bytes).unwrap();
            let dimensions = request["dimensions"].as_u64().unwrap() as usize;
            assert!([3, 4].contains(&dimensions));
            assert_eq!(request["input"].as_array().unwrap().len(), 1);
            let mut vector = vec![0.; dimensions];
            vector[0] = 1.;
            let body=json!({"model":"embedding-fixture","data":[{"index":0,"embedding":vector}],"usage":{"prompt_tokens":2,"total_tokens":2}}).to_string();
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
            observed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        std::thread::sleep(Duration::from_millis(150));
        assert!(matches!(model.accept(),Err(error)if error.kind()==std::io::ErrorKind::WouldBlock));
    });
    let scope =
        json!({"project":"project","environment":"local","application":"rag","tenant":"acme"});
    let identity = json!({"schema_version":1,"provider":"openai-compatible","model":"embedding-fixture","settings":{"revision":"r1","dimensions":3,"preprocessing":"utf8-l2-v1"}});
    let old_digest = serde_json::from_value::<
        fastgentic_provider_contracts::model::EmbeddingIdentity,
    >(identity.clone())
    .unwrap()
    .digest()
    .unwrap();
    let token = write_private("service.token", &[b'a'; 64]);
    let mut deployment = json!({"schema_version":1,"local_development":true,"profile":{"schema_version":1,"name":"policy","scope":scope,"provider":"openai-compatible","model":"embedding-fixture","endpoint_binding":"fixture","secret_reference":null,"embedding":identity["settings"],"capabilities":["embeddings"],"max_output_tokens":128,"timeout_ms":10000},"actor":"alice","capabilities":["embeddings"],"secret_handles":[],"endpoint_url":format!("http://{address}/v1"),"allowed_authorities":[format!("http://{address}")],"token_file":token,"listen":"127.0.0.1:0"});
    // A private configuration file supplies a fresh profile on every call.
    let project = private.path().join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::set_permissions(&project, std::fs::Permissions::from_mode(0o700)).unwrap();
    let cli = std::env::var_os("FASTGENTIC_TEST_CLI").expect("compile actual CLI");
    let set_profile = |operation: &str, profile: &Value| {
        let output = std::process::Command::new(&cli)
            .args([
                "--json",
                "--environment",
                "local",
                "config",
                "--project-root",
            ])
            .arg(&project)
            .args([
                "--project",
                "project",
                "--application",
                "rag",
                "--tenant",
                "acme",
                "--local-development",
                operation,
                "model.policy",
                "--value-json",
                &profile.to_string(),
            ])
            .args(if operation == "update" {
                vec!["--expected-version", "1"]
            } else {
                vec![]
            })
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    set_profile("add", &deployment["profile"]);
    let initial_profile = deployment
        .as_object_mut()
        .unwrap()
        .remove("profile")
        .unwrap();
    deployment["profile_config"] =
        json!({"project_root":project,"scope":scope,"key":"model.policy"});
    let deployment_path = write_private("adapter.json", &serde_json::to_vec(&deployment).unwrap());
    let child = std::process::Command::new(std::env::var_os("FASTGENTIC_RIG_ADAPTER").unwrap())
        .arg(deployment_path)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut adapter = OwnedAdapter(child);
    let mut ready = String::new();
    std::io::BufReader::new(adapter.0.stdout.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    let ready: Value = serde_json::from_str(&ready).expect("adapter readiness");
    let endpoint: std::net::SocketAddr = ready["address"].as_str().unwrap().parse().unwrap();
    let model_binding = tempfile::tempdir().unwrap();
    std::fs::write(model_binding.path().join("config.json"),json!({"schema_version":1,"actor":"alice","scope":scope,"profiles":["policy"],"endpoint":endpoint}).to_string()).unwrap();
    std::fs::write(model_binding.path().join("token"), [b'a'; 64]).unwrap();
    let rag_binding = tempfile::tempdir().unwrap();
    let mut binding = json!({"schema_version":1,"actor":"alice","scope":scope,"profile":"policy","identity":identity});
    let binding_path = rag_binding.path().join("config.json");
    std::fs::write(&binding_path, binding.to_string()).unwrap();
    let data = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[42; 32]);
    let mut roots = fastgentic_kernel::artifact::TrustRoots::from([(
        "fixture".into(),
        TrustRoot {
            key: key.verifying_key(),
            valid_until_unix_ms: EXP,
            revoked: false,
        },
    )]);
    let collection = std::env::var_os("FASTGENTIC_COLLECTION_REGISTRY").map(|registry| {
        compile_collection(
            private.path(),
            &cli,
            PathBuf::from(registry),
            endpoint,
            &mut roots,
        )
    });
    let kernel = Kernel::new(
        roots,
        Limits {
            timeout: Duration::from_secs(60),
            memory: 32 << 20,
            fuel: 200_000_000,
            ..Limits::default()
        },
    )
    .unwrap();
    let allowed: BTreeSet<String> = [
        "invoke:worker",
        "invoke:knowledge",
        "invoke:handbook",
        "document:staff",
        "invoke:policy-index",
        "invoke:policy-index-store",
        "invoke:model",
        "fs:model",
        "fs:policy-index",
        "index:read",
        "index:write",
        "index:reindex",
        "document:public",
        "model:embeddings",
        "model:profile:policy",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain([format!("tcp:connect:{endpoint}")])
    .collect();
    register(
        &kernel,
        &key,
        "worker",
        "fixture.worker@1",
        std::fs::read(guests.join("kernel-fixture.wasm")).unwrap(),
        vec![],
        allowed.clone(),
    )
    .await;
    register(
        &kernel,
        &key,
        "model",
        "local.model@1",
        std::fs::read(guests.join("fastgentic-model-adapter-provider.wasm")).unwrap(),
        vec![FileGrant {
            scope: "fs:model".into(),
            path: model_binding.path().into(),
            guest_path: "/binding".into(),
            read_only: true,
        }],
        allowed.clone(),
    )
    .await;
    register(
        &kernel,
        &key,
        "policy-index",
        "local.policy-index@1",
        std::fs::read(guests.join("policy-index-runtime.wasm")).unwrap(),
        vec![],
        allowed.clone(),
    )
    .await;
    register(
        &kernel,
        &key,
        "policy-index-store",
        "local.policy-index-store@1",
        std::fs::read(guests.join("fastgentic-policy-index-provider.wasm")).unwrap(),
        vec![
            FileGrant {
                scope: "fs:policy-index".into(),
                path: rag_binding.path().into(),
                guest_path: "/binding".into(),
                read_only: true,
            },
            FileGrant {
                scope: "fs:policy-index".into(),
                path: data.path().into(),
                guest_path: "/data".into(),
                read_only: false,
            },
        ],
        allowed.clone(),
    )
    .await;
    if let Some(path) = &collection {
        kernel
            .register(
                "handbook".into(),
                std::fs::read(path.join("handbook.wasm")).unwrap(),
                std::fs::read(path.join("handbook.release.json")).unwrap(),
            )
            .await
            .unwrap();
        kernel
            .register(
                "knowledge".into(),
                std::fs::read(path.join("application.wasm")).unwrap(),
                std::fs::read(path.join("application.release.json")).unwrap(),
            )
            .await
            .unwrap();
    }
    let store_scopes: BTreeSet<String> = [
        "invoke:execution-store",
        "fs:execution-store",
        "execution-store.manage",
        "execution.reconcile",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    register(
        &kernel,
        &key,
        "execution-store",
        "local.execution-store@1",
        std::fs::read(std::env::var_os("FASTGENTIC_CONFIG_STORE_WASM").unwrap()).unwrap(),
        vec![FileGrant {
            scope: "fs:execution-store".into(),
            path: state.path().into(),
            guest_path: "/data".into(),
            read_only: false,
        }],
        store_scopes.clone(),
    )
    .await;
    let harness = Harness {
        kernel,
        allowed,
        store: ExecutionStoreBinding {
            route: "execution-store".into(),
            contract: "local.execution-store@1".into(),
            principal: Principal {
                actor: "runtime-service".into(),
                tenant: "acme".into(),
                scopes: store_scopes,
            },
        },
    };
    let allowed = harness.allowed.clone();
    let stale_plan = value(harness.call_to("rag-plan-before-write", allowed.clone(), "policy-index-store",
        json!({"phase":"prepare","operation":{"op":"upsert","id":"policy","expected":0,"access":"public","text":"policy document"}})).await);
    assert_eq!(stale_plan["kind"], "embed");
    if collection.is_some() {
        let principal = |tenant: &str| Principal {
            actor: "alice".into(),
            tenant: tenant.into(),
            scopes: allowed.clone(),
        };
        for (tenant, expected) in [("acme", true), ("other", false)] {
            assert_eq!(
                harness
                    .kernel
                    .application_available(&principal(tenant), "knowledge", "local.knowledge@1")
                    .await,
                expected
            );
        }
        let foreign = harness
            .kernel
            .invoke(
                principal("other"),
                "knowledge".into(),
                "local.knowledge@1".into(),
                "foreign-read".into(),
                br#"{"op":"search","query":"policy"}"#.to_vec(),
                Default::default(),
            )
            .await;
        assert!(matches!(foreign,StepResult::Failed(f) if f.code==ErrorCode::Denied));
        let mut input = json!({"op":"ingest","id":"policy","expected":0,"mime":"application/json","pointer":"/summary","content_base64":"eyJzdW1tYXJ5IjoicG9saWN5IGRvY3VtZW50IiwicHJpdmF0ZSI6Ik5ldmVyIHNlbmQgdGhpcyBmaWVsZCJ9","start":0,"end":15});
        let start = std::time::Instant::now();
        let inserted = value(
            harness
                .call_to("rag-ingest", allowed.clone(), "knowledge", input.clone())
                .await,
        );
        assert_eq!(inserted["version"], 1, "{inserted}");
        println!("signed ingest {:?}", start.elapsed());
        input["expected"] = json!(1);
        let replay = value(
            harness
                .call_to("rag-same", allowed.clone(), "knowledge", input)
                .await,
        );
        assert_eq!(replay["status"], "unchanged");
        let read = value(
            harness
                .call_to(
                    "rag-source",
                    allowed.clone(),
                    "knowledge",
                    json!({"op":"read","id":"policy","version":1}),
                )
                .await,
        );
        assert_eq!(read["citation"]["text"], "policy document");
        assert_eq!(read["citation"]["locator"]["pointer"], "/summary");
        assert_eq!(
            read["citation"]["locator"]["sha256"],
            "d20cbf650eb77f8079eb81e4d456fea2c041448f5e12831ce77715605a270f92"
        );
        assert!(!read.to_string().contains("Never send"));
        let miss = value(
            harness
                .call_to(
                    "rag-absent",
                    allowed.clone(),
                    "knowledge",
                    json!({"op":"search","query":"meteorite"}),
                )
                .await,
        );
        assert_eq!(miss["status"], "no-evidence");
        assert_eq!(miss["citations"], json!([]));
    } else {
        assert_eq!(value(harness.call("rag-upsert",allowed.clone(),json!({"op":"upsert","id":"policy","expected":0,"access":"public","text":"policy document"})).await)["version"],1);
    }
    let conflict = value(harness.call_to("rag-stale-finish", allowed.clone(), "policy-index-store",
        json!({"phase":"finish","operation":{"op":"upsert","id":"policy","expected":0,"access":"public","text":"policy document"},"expected":stale_plan["expected"],"replies":[]})).await);
    assert_eq!(conflict["kind"], "rejected");
    assert_eq!(conflict["code"], "conflict");
    let index_path = std::fs::read_dir(data.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.file_name().unwrap().len() == 64)
        .unwrap();
    let original_index = std::fs::read(&index_path).unwrap();
    let mut corrupted: Value = serde_json::from_slice(&original_index).unwrap();
    corrupted["docs"]["policy"]["vector"] = json!([0., 0., 0.]);
    std::fs::write(&index_path, corrupted.to_string()).unwrap();
    assert_eq!(
        value(
            harness
                .call(
                    "rag-corrupt-vector",
                    allowed.clone(),
                    json!({"op":"search","query":"policy","k":1})
                )
                .await
        )["code"],
        "incompatible"
    );
    std::fs::write(&index_path, original_index).unwrap();
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(
        value(
            harness
                .call(
                    "rag-read",
                    allowed.clone(),
                    json!({"op":"read","id":"policy","version":1})
                )
                .await
        )["citation"]["embedding"],
        old_digest
    );
    assert_eq!(
        value(
            harness
                .call(
                    "rag-search",
                    allowed.clone(),
                    json!({"op":"search","query":"policy","k":1})
                )
                .await
        )["citations"][0]["id"],
        "policy"
    );
    let mut hidden = allowed.clone();
    hidden.remove("document:public");
    assert_eq!(
        value(
            harness
                .call(
                    "rag-hidden",
                    hidden,
                    json!({"op":"search","query":"policy","k":1})
                )
                .await
        )["citations"],
        json!([])
    );
    let mut changed = initial_profile;
    changed["embedding"]["dimensions"] = 4.into();
    changed["embedding"]["revision"] = "r2".into();
    set_profile("update", &changed);
    assert_eq!(
        value(
            harness
                .call(
                    "rag-model-changed",
                    allowed.clone(),
                    json!({"op":"search","query":"policy","k":1})
                )
                .await
        )["status"],
        "reindex-required"
    );
    binding["identity"]["settings"] = changed["embedding"].clone();
    std::fs::write(&binding_path, binding.to_string()).unwrap();
    assert_eq!(
        value(
            harness
                .call(
                    "rag-mismatch",
                    allowed.clone(),
                    json!({"op":"search","query":"policy","k":1})
                )
                .await
        )["status"],
        "reindex-required"
    );
    let mut denied = allowed.clone();
    denied.remove("index:reindex");
    assert_eq!(
        value(
            harness
                .call(
                    "rag-reindex-denied",
                    denied,
                    json!({"op":"reindex","expected_embedding":old_digest})
                )
                .await
        )["code"],
        "denied"
    );
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert_eq!(
        value(
            harness
                .call(
                    "rag-reindex",
                    allowed.clone(),
                    json!({"op":"reindex","expected_embedding":old_digest})
                )
                .await
        )["status"],
        "reindexed"
    );
    assert!(
        matches!(harness.call("rag-reindex",allowed.clone(),json!({"op":"reindex","expected_embedding":old_digest})).await,StepResult::Failed(failure)if failure.code==ErrorCode::Conflict)
    );
    let result = value(
        harness
            .call(
                "rag-search-new",
                allowed.clone(),
                json!({"op":"search","query":"policy","k":1}),
            )
            .await,
    );
    assert_eq!(result["citations"][0]["version"], 1);
    assert_ne!(result["citations"][0]["embedding"], old_digest);
    assert_eq!(
        value(
            harness
                .call(
                    "rag-delete",
                    allowed.clone(),
                    json!({"op":"delete","id":"policy","expected":1})
                )
                .await
        )["version"],
        2
    );
    if collection.is_some() {
        evaluate(&harness, &allowed).await;
    }
    model_task.join().unwrap();
    assert_eq!(
        calls.load(std::sync::atomic::Ordering::SeqCst),
        expected_calls
    );
    assert!(!data.path().join("writer.lock").exists());
}

async fn evaluate(h: &Harness, allowed: &BTreeSet<String>) {
    let rows: Vec<Value> =
        serde_json::from_str(include_str!("../../../../examples/knowledge/corpus.json")).unwrap();
    let call = async |id: String, input: Value| {
        value(h.call_to(&id, allowed.clone(), "knowledge", input).await)
    };
    let mut ingests = vec![];
    let mut searches = vec![];
    for (i, row) in rows.iter().enumerate() {
        let start = std::time::Instant::now();
        let input = &row["input"];
        let response = call(format!("source-{i}"), input.clone()).await;
        ingests.push(start.elapsed().as_micros());
        let version = input["expected"].as_u64().unwrap() + 1;
        assert_eq!(response["version"], version, "{response}");
        let start = std::time::Instant::now();
        let result = call(
            format!("query-{i}"),
            json!({"op":"search","query":row["query"]}),
        )
        .await;
        searches.push(start.elapsed().as_micros());
        let hits = result["citations"].as_array().unwrap();
        assert_eq!(hits.len(), 1);
        let hit = &hits[0];
        assert_eq!(hit["id"], input["id"]);
        assert_eq!(hit["version"], version);
        assert_eq!(hit["text"], row["text"]);
        assert_eq!(hit["locator"]["sha256"], row["sha256"]);
        for key in ["page", "pointer", "start", "end"] {
            assert_eq!(hit["locator"][key], input[key]);
        }
        let read = call(
            format!("verify-{i}"),
            json!({"op":"read","id":input["id"],"version":version}),
        )
        .await;
        assert_eq!(&read["citation"], hit);
    }
    let rivals = call(
        "rank".into(),
        json!({"op":"search","query":"rail guarantee lasts"}),
    )
    .await;
    assert_eq!(rivals["citations"][0]["id"], "plans");
    assert_eq!(rivals["citations"][1]["id"], "transport");
    let seeded=value(h.call("staff-seed",allowed.clone(),json!({"op":"upsert","id":"leave","expected":0,"access":"staff","text":"Parental leave policy"})).await);
    assert_eq!(seeded["version"], 1);
    let private = value(
        h.call_to(
            "staff-search",
            allowed.clone(),
            "handbook",
            json!({"op":"search","query":"parental"}),
        )
        .await,
    );
    assert_eq!(private["citations"][0]["id"], "leave");
    let public = call(
        "public-search".into(),
        json!({"op":"search","query":"parental"}),
    )
    .await;
    assert_eq!(public["status"], "no-evidence");
    let refused = value(
        h.call_to(
            "staff-delete",
            allowed.clone(),
            "handbook",
            json!({"op":"delete","id":"leave","expected":1}),
        )
        .await,
    );
    assert_eq!(refused["code"], "denied");
    let stale = call(
        "stale-version".into(),
        json!({"op":"read","id":"plans","version":1}),
    )
    .await;
    assert_eq!(stale["code"], "conflict");
    let removed = call(
        "remove-refund".into(),
        json!({"op":"delete","id":"refund","expected":1}),
    )
    .await;
    assert_eq!(removed["version"], 2);
    for q in ["refund", "warranty", "meteorite"] {
        let result = call(format!("miss-{q}"), json!({"op":"search","query":q})).await;
        assert_eq!(result["status"], "no-evidence");
    }
    let mut revoked = allowed.clone();
    revoked.remove("document:public");
    let revoked_result = h
        .call_to(
            "revoked",
            revoked,
            "knowledge",
            json!({"op":"search","query":"rail"}),
        )
        .await;
    assert_eq!(
        value(revoked_result),
        json!({"status":"rejected","code":"denied"})
    );
    println!(
        "{} labels passed recall@2 and exact citation checks, ingest_us={ingests:?}, search_us={searches:?}",
        rows.len()
    );
}

// Bind the operator-selected endpoint before signing. Register the CLI envelope
// intact so test-only driver and reindex grants never reach the collection.
fn compile_collection(
    root: &std::path::Path,
    cli: &std::ffi::OsStr,
    source: PathBuf,
    endpoint: std::net::SocketAddr,
    roots: &mut fastgentic_kernel::artifact::TrustRoots,
) -> PathBuf {
    use std::{fs, process::Command};
    let dir = root.join("library");
    let registry = dir.join("registry");
    let run = |cwd: &std::path::Path, args: &[&str]| {
        let mut command = Command::new(cli);
        command.current_dir(cwd).args(args);
        if registry.exists() {
            command.env("FASTGENTIC_REGISTRY", &registry);
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run(root, &["init", "library"]);
    fs::create_dir(&registry).unwrap();
    for name in [
        "router.json",
        "capability-router.wasm",
        "knowledge-runtime.wasm",
    ] {
        fs::copy(source.join(name), registry.join(name)).unwrap();
    }
    let mut app: Value = serde_json::from_str(include_str!(
        "../../../../examples/knowledge/application.json"
    ))
    .unwrap();
    let mut extension: Value = serde_json::from_str(include_str!(
        "../../../../examples/knowledge/knowledge.extension.json"
    ))
    .unwrap();
    let grants = &mut app["capabilities"]["knowledge"]["permissions"];
    assert_eq!(grants, &extension["permissions"]);
    grants
        .as_array_mut()
        .unwrap()
        .push(json!(format!("tcp:connect:{endpoint}")));
    extension["permissions"] = grants.clone();
    let mut settings: Value =
        serde_json::from_slice(&fs::read(dir.join("fastgentic.json")).unwrap()).unwrap();
    settings["scopes"] = grants.clone();
    settings["public"] = json!({"local.knowledge":"knowledge"});
    settings["signing"] = json!({"key_id":"development","tenant":"acme","key_file":".fastgentic/development.pem","valid_until_unix_ms":2_000_000_000_000u64});
    fs::write(dir.join("fastgentic.json"), settings.to_string()).unwrap();
    fs::write(dir.join("application.json"), app.to_string()).unwrap();
    fs::write(
        registry.join("knowledge.extension.json"),
        extension.to_string(),
    )
    .unwrap();
    run(
        &dir,
        &["build", "application.json", "-o", "application.wasm"],
    );
    let mut reader: Value =
        serde_json::from_str(include_str!("../../../../examples/knowledge/handbook.json")).unwrap();
    let reader_grants = &mut reader["capabilities"]["handbook"]["permissions"];
    reader_grants
        .as_array_mut()
        .unwrap()
        .push(json!(format!("tcp:connect:{endpoint}")));
    extension["permissions"] = reader_grants.clone();
    extension["execution"] = json!("read");
    settings["scopes"] = reader_grants.clone();
    settings["public"] = json!({"local.handbook":"handbook"});
    fs::write(dir.join("fastgentic.json"), settings.to_string()).unwrap();
    fs::write(dir.join("handbook.json"), reader.to_string()).unwrap();
    fs::write(
        registry.join("knowledge.extension.json"),
        extension.to_string(),
    )
    .unwrap();
    run(&dir, &["build", "handbook.json", "-o", "handbook.wasm"]);
    let trust: Value =
        serde_json::from_slice(&fs::read(dir.join(".fastgentic/trust.json")).unwrap()).unwrap();
    let key = &trust["development"];
    roots.insert(
        "development".into(),
        TrustRoot::from_hex(
            key["public_key"].as_str().unwrap(),
            key["valid_until_unix_ms"].as_u64().unwrap(),
            false,
        )
        .unwrap(),
    );
    println!(
        "CLI collection {}",
        fastgentic_kernel::artifact::digest(&fs::read(dir.join("application.wasm")).unwrap())
    );
    dir
}

#[tokio::test]
#[ignore = "requires FASTGENTIC_POLICY_GUEST built for wasm32-wasip3"]
async fn workspace_citations() {
    use fastgentic_kernel::artifact::digest;
    use std::fs;
    let guest = fs::read(std::env::var_os("FASTGENTIC_POLICY_GUEST").unwrap()).unwrap();
    let fixtures = root().join("docs/evidence/pc16/calibration");
    let sources: Value =
        serde_json::from_slice(&fs::read(fixtures.join("snapshot-inputs.json")).unwrap()).unwrap();
    let key = SigningKey::from_bytes(&[71; 32]);
    let route = "policy-index-store";
    let contract = "local.policy-index-store@1";
    eprintln!("policy guest {}", digest(&guest));
    for (name, other) in [("network", "travel"), ("travel", "network")] {
        let dir = tempfile::tempdir().unwrap();
        let label = format!("document:{name}");
        let config = json!({"schema_version":1,"tenant":"acme","actors":["alice"],"access":name});
        fs::write(dir.path().join("config.json"), config.to_string()).unwrap();
        let fixture = fs::read(fixtures.join(format!("{name}.json"))).unwrap();
        let rubric: Value = serde_json::from_slice(&fixture).unwrap();
        let report: Value = serde_json::from_slice(
            &fs::read(fixtures.join(format!("{name}-result.json"))).unwrap(),
        )
        .unwrap();
        assert_eq!(report["dataset_sha256"], digest(&fixture));
        let text = rubric["input"].as_str().unwrap();
        let id = digest(text.as_bytes());
        let path = dir.path().join(format!("{id}-1.json"));
        let write = |source: &str, version: u64| {
            fs::write(&path,json!({"version":version,"source":{"mime":"text/plain","content_base64":sources[source]}}).to_string()).unwrap()
        };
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
                timeout: Duration::from_secs(40),
                ..Limits::default()
            },
        )
        .unwrap();
        let allowed: BTreeSet<String> = [
            format!("invoke:{route}"),
            "fs:policy-index".into(),
            "index:read".into(),
            label.clone(),
        ]
        .into();
        register(
            &kernel,
            &key,
            route,
            contract,
            guest.clone(),
            vec![FileGrant {
                scope: "fs:policy-index".into(),
                path: dir.path().into(),
                guest_path: "/binding".into(),
                read_only: true,
            }],
            allowed.clone(),
        )
        .await;
        let read = async |actor: &str, tenant: &str, access: bool| {
            let mut scopes = allowed.clone();
            if !access {
                scopes.remove(&label);
            }
            kernel
                .invoke(
                    Principal {
                        actor: actor.into(),
                        tenant: tenant.into(),
                        scopes,
                    },
                    route.into(),
                    contract.into(),
                    "probe".into(),
                    json!({"phase":"prepare","operation":{"op":"read","id":id,"version":1}})
                        .to_string()
                        .into_bytes(),
                    Default::default(),
                )
                .await
        };
        let fetch = async || value(read("alice", "acme", true).await);
        assert_eq!(fetch().await["code"], "unavailable");
        write(other, 1);
        assert_eq!(fetch().await["code"], "incompatible");
        write(name, 2);
        assert_eq!(fetch().await["code"], "conflict");
        write(name, 1);
        for (actor, access) in [("bob", true), ("alice", false)] {
            assert_eq!(
                value(read(actor, "acme", access).await),
                json!({"kind":"rejected","code":"denied"})
            );
        }
        assert!(matches!(
            read("alice", "foreign", true).await,
            StepResult::Failed(_)
        ));
        let result = fetch().await;
        let citation = &result["output"]["citation"];
        assert_eq!(citation["text"], text);
        assert_eq!(citation["version"], 1);
        assert_eq!(citation["locator"]["sha256"], id);
        eprintln!("{name} citation {id}");
    }
}
