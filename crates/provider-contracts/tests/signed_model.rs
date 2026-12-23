//! Real signed P3 worker -> host dispatch -> signed scoped model carrier and native Rig process.
use ed25519_dalek::{Signer, SigningKey};
use fastgentic_kernel::{
    ExecutionStoreBinding, FileGrant, Kernel, Limits, Principal,
    artifact::{self, Manifest, SignedRelease, TrustRoot},
    contracts::{ABI, ErrorCode, StepResult},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Duration,
};
const EXP: u64 = 4102444800000;
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn scopes(port: u16) -> BTreeSet<String> {
    [
        "invoke:worker",
        "invoke:model",
        "fs:model",
        "model:chat",
        "model:discover",
        "model:stream",
        "model:profile:review",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain([format!("tcp:connect:127.0.0.1:{port}")])
    .collect()
}
async fn register(
    kernel: &Kernel,
    key: &SigningKey,
    route: &str,
    contract: &str,
    bytes: Vec<u8>,
    files: Vec<FileGrant>,
    allowed: BTreeSet<String>,
) {
    let manifest = serde_json::to_string(&Manifest {
        schema: 1,
        abi: ABI.into(),
        sha256: artifact::digest(&bytes),
        tenant: "acme".into(),
        capability: route.into(),
        contract: contract.into(),
        max_grants: allowed,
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
async fn invoke(
    kernel: &Kernel,
    store: &ExecutionStoreBinding,
    actor: &str,
    tenant: &str,
    allowed: BTreeSet<String>,
    request: Value,
) -> StepResult {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = format!(
        "model-integration-{}",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    );
    invoke_named(kernel, store, actor, tenant, allowed, request, id).await
}
async fn invoke_named(
    kernel: &Kernel,
    store: &ExecutionStoreBinding,
    actor: &str,
    tenant: &str,
    allowed: BTreeSet<String>,
    request: Value,
    id: String,
) -> StepResult {
    let principal = Principal {
        actor: actor.into(),
        tenant: tenant.into(),
        scopes: allowed,
    };
    if let Err(code) = kernel
        .start_execution(
            store,
            &principal,
            id.clone(),
            "worker".into(),
            "fixture.worker@1".into(),
            json!({"test":"provider-contract","route":"model","request":request}).to_string(),
            "fixture-policy@1".into(),
        )
        .await
    {
        return StepResult::failed(code);
    }
    let row = match kernel
        .drive_step(
            store,
            principal,
            id,
            "fixture-driver".into(),
            Default::default(),
        )
        .await
    {
        Ok(row) => row,
        Err(code) => return StepResult::failed(code),
    };
    if let Some(output) = row.output_json {
        return StepResult::Completed(output.into_bytes());
    }
    if let Some(code) = row.failure {
        return StepResult::failed(serde_json::from_value(json!(code)).unwrap());
    }
    panic!("unexpected durable model execution status {:?}", row.status)
}
fn value(result: StepResult) -> Value {
    match result {
        StepResult::Completed(bytes) => serde_json::from_slice(&bytes).unwrap(),
        other => panic!("unexpected signed result: {other:?}"),
    }
}

struct OwnedAdapter(std::process::Child);
impl Drop for OwnedAdapter {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn administer_secret(
    project: &Path,
    arguments: &[&str],
    value: Option<&[u8]>,
) -> std::process::Output {
    use std::io::Write;
    let cli = std::env::var_os("FASTGENTIC_TEST_CLI").expect("compile the actual Rust secret CLI");
    let mut child = std::process::Command::new(cli)
        .args([
            "--json",
            "--environment",
            "local",
            "secret",
            "--project-root",
        ])
        .arg(project)
        .args([
            "--project",
            "project",
            "--application",
            "house-buying",
            "--tenant",
            "acme",
            "--local-development",
        ])
        .args(arguments)
        .stdin(if value.is_some() {
            std::process::Stdio::piped()
        } else {
            std::process::Stdio::null()
        })
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(bytes) = value {
        child.stdin.take().unwrap().write_all(bytes).unwrap();
    }
    child.wait_with_output().unwrap()
}

#[tokio::test]
#[ignore = "requires actual P3 model carrier/worker, qualified SQLite component and compiled native Rig adapter"]
async fn signed_worker_uses_authenticated_native_rig_without_model_credentials() {
    exercise_model(false, false, false).await;
}

#[tokio::test]
#[ignore = "requires actual Rust CLI, signed P3 model carrier, SQLite component and native Rig adapter"]
async fn signed_worker_uses_cli_managed_profile_and_separate_secret_reference() {
    exercise_model(true, false, false).await;
}

#[tokio::test]
#[ignore = "requires actual P3 model carrier/worker, qualified SQLite component and compiled native Rig adapter"]
async fn signed_worker_uses_named_structured_schema_without_chat_permission() {
    exercise_model(false, true, false).await;
}

#[tokio::test]
#[ignore = "requires actual P3 model carrier/worker, qualified SQLite component and compiled native Rig adapter"]
async fn signed_worker_retains_real_stream_fragments_and_failed_trace_without_replay() {
    exercise_model(false, false, true).await;
}

async fn exercise_model(configured: bool, structured: bool, streamed: bool) {
    use std::io::{BufRead, Read, Write};
    use std::os::unix::fs::PermissionsExt;
    let guests = std::env::var_os("FASTGENTIC_MODEL_GUESTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target/wasm32-wasip3/debug"));
    let provider = std::fs::read(guests.join("fastgentic-model-adapter-provider.wasm")).unwrap();
    let worker = std::fs::read(guests.join("kernel-fixture.wasm")).unwrap();
    let adapter_executable = PathBuf::from(
        std::env::var_os("FASTGENTIC_RIG_ADAPTER").expect("compile actual native Rig adapter"),
    );
    let private = tempfile::tempdir().unwrap();
    std::fs::set_permissions(private.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let write_private = |name: &str, bytes: &[u8]| {
        let path = private.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        path
    };
    let credential = b"fixture-only-native-model-credential";
    let replacement = b"fixture-only-rotated-model-credential";
    let administered = administer_secret(
        private.path(),
        &["add", "model-key", "--stdin"],
        Some(credential),
    );
    assert!(
        administered.status.success(),
        "secret administration failed: {}",
        String::from_utf8_lossy(&administered.stderr)
    );
    assert!(
        !administered
            .stdout
            .windows(credential.len())
            .any(|bytes| bytes == credential)
    );
    assert!(
        !administered
            .stderr
            .windows(credential.len())
            .any(|bytes| bytes == credential)
    );
    let token_file = write_private("service.token", &[b'a'; 64]);
    let fixture = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let model_address = fixture.local_addr().unwrap();
    let secondary = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let secondary_address = secondary.local_addr().unwrap();
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let actual_calls = calls.clone();
    let expected_calls = if configured { 3 } else { 2 };
    let model = std::thread::spawn(move || {
        fixture.set_nonblocking(true).unwrap();
        secondary.set_nonblocking(true).unwrap();
        for scenario in 0..expected_calls {
            let start = std::time::Instant::now();
            let listener = if configured && scenario >= 1 {
                &secondary
            } else {
                &fixture
            };
            let mut socket = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(start.elapsed() < Duration::from_secs(180));
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("model fixture accept: {error}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            socket
                .set_write_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut bytes = Vec::new();
            let end = loop {
                let mut chunk = [0; 4096];
                let count = socket.read(&mut chunk).unwrap();
                assert!(count > 0);
                bytes.extend_from_slice(&chunk[..count]);
                assert!(bytes.len() < 65536);
                if let Some(end) = bytes.windows(4).position(|value| value == b"\r\n\r\n") {
                    break end + 4;
                }
            };
            let headers = std::str::from_utf8(&bytes[..end])
                .unwrap()
                .to_ascii_lowercase();
            assert!(headers.starts_with("post /v1/chat/completions http/1.1"));
            let mut authorization = headers
                .lines()
                .filter(|line| line.starts_with("authorization:"));
            if !(streamed || configured && scenario >= 1) {
                let expected: &[u8] = if scenario == 0 {
                    credential
                } else {
                    replacement
                };
                let bearer = format!(
                    "authorization: bearer {}",
                    std::str::from_utf8(expected).unwrap()
                );
                assert!(
                    authorization.next() == Some(bearer.as_str()),
                    "wrong credential version"
                );
            }
            assert!(
                authorization.next().is_none(),
                "unexpected authorization header"
            );
            let length: usize = headers
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap()
                .parse()
                .unwrap();
            assert!(length < 65536);
            while bytes.len() < end + length {
                let mut chunk = [0; 4096];
                let count = socket.read(&mut chunk).unwrap();
                assert!(count > 0);
                bytes.extend_from_slice(&chunk[..count]);
            }
            let request: Value = serde_json::from_slice(&bytes[end..end + length]).unwrap();
            assert_eq!(
                request["model"],
                if configured && scenario >= 1 {
                    "updated-model"
                } else {
                    "fixture-model"
                }
            );
            assert_eq!(request["max_tokens"], 64);
            actual_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let body = if streamed && scenario == 0 {
                [
                    json!({"id":"signed-stream","object":"chat.completion.chunk","created":1,"model":"fixture-model","choices":[{"index":0,"delta":{"role":"assistant","content":"signed "},"finish_reason":null}]}).to_string(),
                    json!({"id":"signed-stream","object":"chat.completion.chunk","created":1,"model":"fixture-model","choices":[{"index":0,"delta":{"content":"stream"},"finish_reason":"stop"}]}).to_string(),
                    json!({"id":"signed-stream","object":"chat.completion.chunk","created":1,"model":"fixture-model","choices":[],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string(),
                    "[DONE]".into(),
                ].into_iter().map(|chunk|format!("data: {chunk}\n\n")).collect::<String>()
            } else if configured && scenario == 1 {
                json!({"id":"switched-fixture-response","object":"chat.completion","created":1,"model":"updated-model","choices":[{"index":0,"message":{"role":"assistant","content":"registered ollama reply"},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string()
            } else if scenario == 0 {
                json!({"id":"signed-fixture-response","object":"chat.completion","created":1,"model":"fixture-model","choices":[{"index":0,"message":{"role":"assistant","content":if structured { r#"{"approved":true}"# } else { "signed fixture reply" }},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string()
            } else {
                "provider fixture failed: fixture-only-native-model-credential".into()
            };
            write!(socket,"HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",if scenario==0 || configured && scenario==1 {"200 OK"}else{"500 Internal Server Error"},if streamed && scenario==0 {"text/event-stream"}else{"application/json"},body.len()).unwrap();
        }
        std::thread::sleep(Duration::from_millis(200));
        assert!(
            matches!(fixture.accept(),Err(error) if error.kind()==std::io::ErrorKind::WouldBlock),
            "uncertain model effect must not be retried"
        );
        assert!(
            matches!(secondary.accept(),Err(error) if error.kind()==std::io::ErrorKind::WouldBlock),
            "no replay or unrequested endpoint access is allowed"
        );
    });
    let scope = json!({"project":"project","environment":"local","application":"house-buying","tenant":"acme"});
    let administer_config = |arguments: &[&str]| {
        std::process::Command::new(std::env::var_os("FASTGENTIC_TEST_CLI").unwrap())
            .args([
                "--json",
                "--environment",
                "local",
                "config",
                "--project-root",
            ])
            .arg(private.path())
            .args([
                "--project",
                "project",
                "--application",
                "house-buying",
                "--tenant",
                "acme",
                "--local-development",
            ])
            .args(arguments)
            .output()
            .unwrap()
    };
    let mut deployment = json!({"schema_version":1,"local_development":true,"profile":{"schema_version":1,"name":"review","scope":scope,"provider":"openai-compatible","model":"fixture-model","endpoint_binding":"fixture","secret_reference":{"scope":scope,"name":"model-key"},"capabilities":["chat"],"max_output_tokens":128,"timeout_ms":10000},"actor":"alice","capabilities":["chat","stream"],"secret_handles":["model-key"],"endpoint_url":format!("http://{model_address}/v1"),"allowed_authorities":[format!("http://{model_address}")],"token_file":token_file,"local_secret_project":private.path(),"listen":"127.0.0.1:0"});
    if structured {
        deployment["profile"]["capabilities"] = json!(["structured"]);
        deployment["capabilities"] = json!(["structured", "stream"]);
        deployment["structured_schemas"] = json!({"approval":{"type":"object","properties":{"approved":{"type":"boolean"}},"required":["approved"],"additionalProperties":false}});
    }
    if streamed {
        deployment["profile"]["capabilities"] = json!(["stream"]);
        deployment["profile"]["secret_reference"] = Value::Null;
        deployment["capabilities"] = json!(["stream"]);
    }
    let original_profile = deployment["profile"].clone();

    if configured {
        deployment.as_object_mut().unwrap().remove("endpoint_url");
        deployment
            .as_object_mut()
            .unwrap()
            .remove("allowed_authorities");
        deployment["schema_version"] = json!(2);
        deployment["endpoint_bindings"] = json!([
            {"name":"fixture","url":format!("http://{model_address}/v1"),"allowed_authorities":[format!("http://{model_address}")],"provider":"openai-compatible","secret_handles":["model-key"],"allow_anonymous":false},
            {"name":"secondary","url":format!("http://{secondary_address}"),"allowed_authorities":[format!("http://{secondary_address}")],"provider":"ollama","secret_handles":[],"allow_anonymous":true}
        ]);
    }

    if configured {
        let profile = deployment
            .as_object_mut()
            .unwrap()
            .remove("profile")
            .unwrap();
        let output = std::process::Command::new(std::env::var_os("FASTGENTIC_TEST_CLI").unwrap())
            .args([
                "--json",
                "--environment",
                "local",
                "config",
                "--project-root",
            ])
            .arg(private.path())
            .args([
                "--project",
                "project",
                "--application",
                "house-buying",
                "--tenant",
                "acme",
                "--local-development",
                "add",
                "model.review",
                "--value-json",
                &profile.to_string(),
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !String::from_utf8_lossy(&output.stdout)
                .contains(std::str::from_utf8(credential).unwrap())
        );
        deployment["profile_config"] =
            json!({"project_root":private.path(), "scope":scope, "key":"model.review"});
    }
    let deployment = write_private("adapter.json", &serde_json::to_vec(&deployment).unwrap());
    let child = std::process::Command::new(&adapter_executable)
        .arg(&deployment)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut adapter = OwnedAdapter(child);
    let mut ready = String::new();
    std::io::BufReader::new(adapter.0.stdout.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    let ready: Value = serde_json::from_str(&ready).expect("native adapter must report readiness");
    let endpoint: std::net::SocketAddr = ready["address"].as_str().unwrap().parse().unwrap();
    let mut allowed = scopes(endpoint.port());
    if structured {
        allowed.remove("model:chat");
        allowed.insert("model:structured".into());
        allowed.insert("model:schema:approval".into());
    }

    if streamed {
        allowed.remove("model:chat");
    }
    let binding = tempfile::tempdir().unwrap();

    std::fs::write(binding.path().join("config.json"),serde_json::to_vec(&json!({"schema_version":1,"actor":"alice","scope":scope,"profiles":["review"],"schemas":if structured {json!(["approval"])}else{json!([])},"endpoint":endpoint})).unwrap()).unwrap();
    std::fs::write(binding.path().join("token"), [b'a'; 64]).unwrap();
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
            timeout: Duration::from_secs(40),
            memory: 32 << 20,
            fuel: 200_000_000,
            ..Limits::default()
        },
    )
    .unwrap();
    assert!(
        !provider
            .windows(credential.len())
            .any(|bytes| bytes == credential)
    );
    assert!(
        !worker
            .windows(credential.len())
            .any(|bytes| bytes == credential)
    );
    register(
        &kernel,
        &key,
        "model",
        "local.model@1",
        provider,
        vec![FileGrant {
            scope: "fs:model".into(),
            path: binding.path().into(),
            guest_path: "/binding".into(),
            read_only: true,
        }],
        allowed.clone(),
    )
    .await;
    register(
        &kernel,
        &key,
        "worker",
        "fixture.worker@1",
        worker,
        vec![],
        allowed.clone(),
    )
    .await;
    let state = tempfile::tempdir().unwrap();
    let store_scopes: BTreeSet<String> = [
        "invoke:execution-store",
        "fs:execution-store",
        "execution-store.manage",
        "execution.reconcile",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let store_wasm = PathBuf::from(
        std::env::var_os("FASTGENTIC_CONFIG_STORE_WASM")
            .expect("actual qualified SQLite infrastructure required"),
    );
    register(
        &kernel,
        &key,
        "execution-store",
        "local.execution-store@1",
        std::fs::read(store_wasm).unwrap(),
        vec![FileGrant {
            scope: "fs:execution-store".into(),
            path: state.path().into(),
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
            tenant: "acme".into(),
            scopes: store_scopes,
        },
    };
    let mut request = json!({"schema_version":1,"profile":"review","prompt":"hello signed fixture","max_output_tokens":64});
    if structured {
        request["operation"] = "structured".into();
        request["schema_binding"] = "approval".into();
        for denied in ["model:structured", "model:schema:approval"] {
            let scopes = allowed
                .iter()
                .filter(|scope| scope.as_str() != denied)
                .cloned()
                .collect();
            assert_eq!(
                value(invoke(&kernel, &store, "alice", "acme", scopes, request.clone()).await)["code"],
                "denied"
            );
        }
        let mut uninstalled = request.clone();
        uninstalled["schema_binding"] = "uninstalled".into();
        assert_eq!(
            value(
                invoke(
                    &kernel,
                    &store,
                    "alice",
                    "acme",
                    allowed.clone(),
                    uninstalled
                )
                .await
            )["code"],
            "denied"
        );
    }

    if streamed {
        request["operation"] = "stream".into();
    }
    let discovery = json!({"schema_version":1,"operation":"discover","profile":"review"});
    let discovery_only = allowed
        .iter()
        .filter(|scope| !matches!(scope.as_str(), "model:chat" | "model:structured"))
        .cloned()
        .collect();
    let discovered = value(
        invoke(
            &kernel,
            &store,
            "alice",
            "acme",
            discovery_only,
            discovery.clone(),
        )
        .await,
    );
    assert_eq!(discovered["kind"], "discovered");
    assert_eq!(
        discovered["result"]["available"],
        if streamed {
            json!(["stream"])
        } else {
            json!([])
        }
    );
    assert_eq!(discovered["result"]["model"], "fixture-model");
    assert_eq!(
        calls.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "discovery must not contact the model"
    );
    if !streamed {
        let stream_request = json!({"schema_version":1,"operation":"stream","profile":"review","prompt":"do not downgrade this to chat","max_output_tokens":64});
        assert_eq!(
            value(
                invoke(
                    &kernel,
                    &store,
                    "alice",
                    "acme",
                    allowed.clone(),
                    stream_request
                )
                .await
            )["code"],
            "unsupported-capability"
        );
        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "unsupported streaming must not invoke an ordinary model chat"
        );
    }
    let without_discovery = allowed
        .iter()
        .filter(|scope| scope.as_str() != "model:discover")
        .cloned()
        .collect();
    assert_eq!(
        value(
            invoke(
                &kernel,
                &store,
                "alice",
                "acme",
                without_discovery,
                discovery
            )
            .await
        )["code"],
        "denied"
    );
    let reply = value(if streamed {
        invoke_named(
            &kernel,
            &store,
            "alice",
            "acme",
            allowed.clone(),
            request.clone(),
            "stream-completed".into(),
        )
        .await
    } else {
        invoke(
            &kernel,
            &store,
            "alice",
            "acme",
            allowed.clone(),
            request.clone(),
        )
        .await
    });
    assert_eq!(reply["kind"], "completed");
    if streamed {
        let trace: fastgentic_provider_contracts::model::StreamReply =
            serde_json::from_value(reply.clone()).unwrap();
        assert!(matches!(
            trace,
            fastgentic_provider_contracts::model::StreamReply::Completed { .. }
        ));
        let events = reply["result"]["events"].as_array().unwrap();
        let text = events
            .iter()
            .filter_map(|event| event["payload"]["text"].as_str())
            .collect::<String>();
        assert_eq!(text, "signed stream");
    } else if structured {
        assert_eq!(reply["result"]["value"], json!({"approved":true}));
        assert_eq!(reply["result"]["schema_binding"], "approval");
    } else {
        assert_eq!(reply["result"]["text"], "signed fixture reply");
    }

    if streamed {
        assert_eq!(
            reply["result"]["events"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()["payload"]["usage"]["input_tokens"],
            3
        );
    } else {
        assert_eq!(reply["result"]["usage"]["input_tokens"], 3);
    }
    if streamed {
        let replay = kernel
            .drive_step(
                &store,
                Principal {
                    actor: "alice".into(),
                    tenant: "acme".into(),
                    scopes: allowed.clone(),
                },
                "stream-completed".into(),
                "replay-check".into(),
                Default::default(),
            )
            .await;
        assert!(
            matches!(replay, Err(ErrorCode::Conflict)),
            "completed stream was inferred again"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
    for (actor, tenant, grants) in [
        ("mallory", "acme", allowed.clone()),
        ("alice", "foreign-firm", allowed.clone()),
        (
            "alice",
            "acme",
            allowed
                .iter()
                .filter(|scope| scope.as_str() != "model:profile:review")
                .cloned()
                .collect(),
        ),
    ] {
        match invoke(&kernel, &store, actor, tenant, grants, request.clone()).await {
            StepResult::Completed(bytes) => assert_eq!(
                serde_json::from_slice::<Value>(&bytes).unwrap()["kind"],
                "rejected"
            ),
            StepResult::Failed(failure) => assert_eq!(failure.code, ErrorCode::Denied),
            other => panic!("unexpected denial: {other:?}"),
        }
    }
    let mut injected = request.clone();
    injected["endpoint"] = "http://169.254.169.254/".into();
    assert_eq!(
        value(invoke(&kernel, &store, "alice", "acme", allowed.clone(), injected).await)["kind"],
        "rejected"
    );
    let original_binding = std::fs::read(binding.path().join("config.json")).unwrap();
    let mut foreign_binding: Value = serde_json::from_slice(&original_binding).unwrap();
    foreign_binding["scope"]["application"] = "another-application".into();
    std::fs::write(
        binding.path().join("config.json"),
        serde_json::to_vec(&foreign_binding).unwrap(),
    )
    .unwrap();
    assert_eq!(
        value(
            invoke(
                &kernel,
                &store,
                "alice",
                "acme",
                allowed.clone(),
                request.clone()
            )
            .await
        )["code"],
        "denied"
    );
    std::fs::write(binding.path().join("config.json"), original_binding).unwrap();
    std::fs::write(binding.path().join("token"), [b'b'; 64]).unwrap();
    assert_eq!(
        value(
            invoke(
                &kernel,
                &store,
                "alice",
                "acme",
                allowed.clone(),
                request.clone()
            )
            .await
        )["code"],
        "denied"
    );
    std::fs::write(binding.path().join("token"), [b'a'; 64]).unwrap();
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    let removed = administer_secret(
        private.path(),
        &["remove", "model-key", "--expected-version", "1"],
        None,
    );
    assert!(removed.status.success());
    if !streamed {
        let removed_reply = invoke(
            &kernel,
            &store,
            "alice",
            "acme",
            allowed.clone(),
            request.clone(),
        )
        .await;
        if structured {
            let denied = value(removed_reply);
            assert_eq!(denied["kind"], "rejected");
            assert_eq!(denied["code"], "unavailable");
        } else {
            assert!(
                matches!(removed_reply,StepResult::Failed(failure) if failure.code==ErrorCode::UnknownEffect)
            );
        }
    }
    assert_eq!(
        calls.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "a removed credential must not be served by an already-running adapter"
    );
    let restored = administer_secret(
        private.path(),
        &["update", "model-key", "--expected-version", "2", "--stdin"],
        Some(replacement),
    );
    assert!(restored.status.success());
    for output in [&restored.stdout, &restored.stderr] {
        assert!(
            !output
                .windows(replacement.len())
                .any(|bytes| bytes == replacement)
        );
    }
    if configured {
        let mut profile = original_profile.clone();
        profile["model"] = "updated-model".into();
        profile["provider"] = "ollama".into();
        profile["endpoint_binding"] = "secondary".into();
        profile["secret_reference"] = Value::Null;
        let updated = administer_config(&[
            "update",
            "model.review",
            "--expected-version",
            "1",
            "--value-json",
            &profile.to_string(),
        ]);
        assert!(
            updated.status.success(),
            "{}",
            String::from_utf8_lossy(&updated.stderr)
        );
    }
    if configured {
        let switched = value(
            invoke(
                &kernel,
                &store,
                "alice",
                "acme",
                allowed.clone(),
                request.clone(),
            )
            .await,
        );
        assert_eq!(switched["kind"], "completed");
        assert_eq!(switched["result"]["provider"], "ollama");
        assert_eq!(switched["result"]["model"], "updated-model");
        assert_eq!(switched["result"]["text"], "registered ollama reply");
    }
    let outage = if streamed {
        invoke_named(
            &kernel,
            &store,
            "alice",
            "acme",
            allowed.clone(),
            request.clone(),
            "stream-failed".into(),
        )
        .await
    } else {
        invoke(
            &kernel,
            &store,
            "alice",
            "acme",
            allowed.clone(),
            request.clone(),
        )
        .await
    };
    if streamed {
        let failed = value(outage);
        assert_eq!(failed["kind"], "failed");
        assert_eq!(failed["code"], "unavailable");
        let events = failed["result"]["events"].as_array().unwrap();
        assert_eq!(events.last().unwrap()["payload"]["kind"], "failed");
        let replay = kernel
            .drive_step(
                &store,
                Principal {
                    actor: "alice".into(),
                    tenant: "acme".into(),
                    scopes: allowed.clone(),
                },
                "stream-failed".into(),
                "failed-replay-check".into(),
                Default::default(),
            )
            .await;
        assert!(
            matches!(replay, Err(ErrorCode::Conflict)),
            "failed stream was inferred again"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
    } else {
        assert!(
            matches!(outage,StepResult::Failed(failure) if failure.code==ErrorCode::UnknownEffect)
        );
    }

    model.join().unwrap();
    if configured {
        let removed = administer_config(&["remove", "model.review", "--expected-version", "2"]);
        assert!(removed.status.success());
        let denied = value(invoke(&kernel, &store, "alice", "acme", allowed, request).await);
        assert_eq!(denied["kind"], "rejected");
        assert_eq!(denied["code"], "invalid-profile");
        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            expected_calls,
            "a removed profile must fail before model HTTP in the existing process"
        );
    }

    assert_eq!(
        calls.load(std::sync::atomic::Ordering::SeqCst),
        expected_calls
    );
    for file in std::fs::read_dir(state.path()).unwrap() {
        let path = file.unwrap().path();
        if path.is_file() {
            let data = std::fs::read(path).unwrap();
            for secret in [credential.as_slice(), replacement.as_slice()] {
                assert!(!data.windows(secret.len()).any(|bytes| bytes == secret));
            }
        }
    }
    for secret in [credential.as_slice(), replacement.as_slice()] {
        assert!(
            !ready
                .to_string()
                .contains(std::str::from_utf8(secret).unwrap())
        );
    }
    adapter.0.kill().unwrap();
    adapter.0.wait().unwrap();
    let mut diagnostics = Vec::new();
    adapter
        .0
        .stderr
        .take()
        .unwrap()
        .read_to_end(&mut diagnostics)
        .unwrap();
    for secret in [credential.as_slice(), replacement.as_slice()] {
        assert!(
            !diagnostics
                .windows(secret.len())
                .any(|bytes| bytes == secret)
        );
    }
    if configured {
        let rejected = std::process::Command::new(&adapter_executable)
            .arg(&deployment)
            .output()
            .unwrap();
        assert!(!rejected.status.success());
        assert!(!String::from_utf8_lossy(&rejected.stdout).contains("ready"));
        assert!(String::from_utf8_lossy(&rejected.stderr).contains("missing or removed"));
        assert!(
            !rejected
                .stderr
                .windows(credential.len())
                .any(|bytes| bytes == credential)
        );
    }
    if streamed {
        println!(
            "signed worker/P3 carrier/native Rig SSE/SQLite journal passed; ordered fragments and usage, explicit failed trace and completed/failed replay conflicts without inference verified"
        );
    } else {
        println!(
            "signed worker -> P3 carrier -> authenticated native Rig -> actual HTTP fixture -> SQLite journal passed; credential denial and unknown-effect/no-retry verified"
        );
    }
}

#[cfg(unix)]
#[path = "support/signed_rag.rs"]
mod signed_rag;

#[cfg(unix)]
#[path = "support/signed_tools.rs"]
mod signed_tools;
