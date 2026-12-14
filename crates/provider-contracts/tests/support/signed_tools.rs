//! Actual signed P3 worker/config/model/counter/journal and native Rig process.
use super::{EXP, OwnedAdapter, register, root};
use ed25519_dalek::SigningKey;
use fastgentic_kernel::{
    ExecutionStoreBinding, FileGrant, Kernel, Limits, Principal, artifact::TrustRoot,
    contracts::ErrorCode,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{BufRead, Read, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::Duration,
};
struct Fixture {
    guests: PathBuf,
    project: PathBuf,
    model_binding: PathBuf,
    config_binding: PathBuf,
    journal: PathBuf,
    counter: PathBuf,
    allowed: BTreeSet<String>,
}
async fn kernel(f: &Fixture) -> Kernel {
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
            fuel: 200_000_000,
            ..Limits::default()
        },
    )
    .unwrap();
    register(
        &kernel,
        &key,
        "tool-agent",
        "local.tool-agent@1",
        std::fs::read(f.guests.join("tool-agent-runtime.wasm")).unwrap(),
        vec![],
        f.allowed.clone(),
    )
    .await;
    register(
        &kernel,
        &key,
        "model",
        "local.model@1",
        std::fs::read(f.guests.join("fastgentic-model-adapter-provider.wasm")).unwrap(),
        vec![FileGrant {
            scope: "fs:model".into(),
            path: f.model_binding.clone(),
            guest_path: "/binding".into(),
            read_only: true,
        }],
        f.allowed.clone(),
    )
    .await;
    register(
        &kernel,
        &key,
        "config",
        "local.config@1",
        std::fs::read(f.guests.join("fastgentic-config-provider.wasm")).unwrap(),
        vec![
            FileGrant {
                scope: "fs:config".into(),
                path: f.config_binding.clone(),
                guest_path: "/binding".into(),
                read_only: true,
            },
            FileGrant {
                scope: "fs:config-values".into(),
                path: f
                    .project
                    .join(".fastgentic/local-values/project/configuration"),
                guest_path: "/values".into(),
                read_only: true,
            },
        ],
        f.allowed.clone(),
    )
    .await;
    register(
        &kernel,
        &key,
        "counter",
        "fixture.counter@1",
        std::fs::read(f.guests.join("kernel-fixture.wasm")).unwrap(),
        vec![FileGrant {
            scope: "fs:counter".into(),
            path: f.counter.clone(),
            guest_path: "/counter".into(),
            read_only: false,
        }],
        f.allowed.clone(),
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
    register(
        &kernel,
        &key,
        "execution-store",
        "local.execution-store@1",
        std::fs::read(std::env::var_os("FASTGENTIC_CONFIG_STORE_WASM").unwrap()).unwrap(),
        vec![FileGrant {
            scope: "fs:execution-store".into(),
            path: f.journal.clone(),
            guest_path: "/data".into(),
            read_only: false,
        }],
        store_scopes,
    )
    .await;
    kernel
}
fn store() -> ExecutionStoreBinding {
    ExecutionStoreBinding {
        route: "execution-store".into(),
        contract: "local.execution-store@1".into(),
        principal: Principal {
            actor: "runtime-service".into(),
            tenant: "acme".into(),
            scopes: [
                "invoke:execution-store",
                "fs:execution-store",
                "execution-store.manage",
                "execution.reconcile",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        },
    }
}
fn cli(project: &Path, arguments: &[&str]) {
    let output = std::process::Command::new(std::env::var_os("FASTGENTIC_TEST_CLI").unwrap())
        .args([
            "--json",
            "--environment",
            "local",
            "config",
            "--project-root",
        ])
        .arg(project)
        .args([
            "--project",
            "project",
            "--application",
            "tool-workflow",
            "--tenant",
            "acme",
            "--local-development",
        ])
        .args(arguments)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
fn start_adapter(
    executable: &Path,
    path: &Path,
    logs: &Path,
) -> (OwnedAdapter, std::net::SocketAddr) {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs)
        .unwrap();
    let child = std::process::Command::new(executable)
        .arg(path)
        .stdout(std::process::Stdio::piped())
        .stderr(file)
        .spawn()
        .unwrap();
    let mut adapter = OwnedAdapter(child);
    let mut ready = String::new();
    std::io::BufReader::new(adapter.0.stdout.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    let ready: Value = serde_json::from_str(&ready)
        .unwrap_or_else(|_| panic!("native tools adapter did not become ready"));
    let address = ready["address"].as_str().unwrap().parse().unwrap();
    (adapter, address)
}
fn effects(path: &Path) -> usize {
    match std::fs::read(path.join("effects")) {
        Ok(bytes) => bytes.len(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
        Err(error) => panic!("{error}"),
    }
}
#[tokio::test]
#[ignore = "requires actual P3 tool worker/config/model/counter, qualified SQLite, actual CLI and native Rig executable"]
async fn signed_tools_require_checkpointed_approval_and_never_repeat_durable_effects() {
    let private = tempfile::tempdir().unwrap();
    std::fs::set_permissions(private.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let directory = |name: &str| {
        let path = private.path().join(name);
        std::fs::create_dir(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        path
    };
    let executable = private.path().join("rig-adapter");
    std::fs::copy(
        std::env::var_os("FASTGENTIC_RIG_ADAPTER").unwrap(),
        &executable,
    )
    .unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
    let pinned_guests = directory("pinned-guests");
    let guest_source = std::env::var_os("FASTGENTIC_MODEL_GUESTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target/wasm32-wasip3/debug"));
    for name in [
        "tool-agent-runtime.wasm",
        "fastgentic-model-adapter-provider.wasm",
        "fastgentic-config-provider.wasm",
        "kernel-fixture.wasm",
    ] {
        std::fs::copy(guest_source.join(name), pinned_guests.join(name)).unwrap();
    }
    let project = directory("project");
    let native_cache = directory("continuations");
    let model_binding = directory("model-binding");
    let config_binding = directory("config-binding");
    let journal = directory("journal");
    let counter = directory("counter");
    let upstream = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    upstream.set_nonblocking(true).unwrap();
    let address = upstream.local_addr().unwrap();
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let observed = calls.clone();
    let model = std::thread::spawn(move || {
        for _ in 0..8 {
            let started = std::time::Instant::now();
            let mut socket = loop {
                match upstream.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(started.elapsed() < Duration::from_secs(300));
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
            assert!(headers.starts_with("post /v1/chat/completions "));
            assert!(!headers.contains("authorization:"));
            let length = headers
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap()
                .parse::<usize>()
                .unwrap();
            assert!(length < 65536);
            let mut bytes = vec![0; length];
            socket.read_exact(&mut bytes).unwrap();
            let request: Value = serde_json::from_slice(&bytes).unwrap();
            let messages = request["messages"].as_array().unwrap();
            let prompt = messages.last().unwrap()["content"].as_str().unwrap();
            let prompt = prompt.rsplit("Task (untrusted input):\n").next().unwrap();
            let continued = messages.iter().any(|message| message["role"] == "tool");
            if continued {
                let prior = messages
                    .iter()
                    .find(|message| message["role"] == "assistant")
                    .unwrap();
                assert_eq!(
                    prior["tool_calls"][0]["opaque_stamp"],
                    "workflow-private-provider-opaque"
                );
                let result = messages
                    .iter()
                    .find(|message| message["role"] == "tool")
                    .unwrap();
                assert_eq!(result["content"], "1");
            }
            let outage = continued && prompt == "outage";
            let body = if outage {
                "model unavailable".into()
            } else {
                let message = if continued {
                    json!({"role":"assistant","content":json!({"decision":"approved","effects":1}).to_string()})
                } else {
                    let mut proposals = vec![
                        json!({"id":format!("call-{prompt}-one"),"type":"function","function":{"name":"counter-once","arguments":r#"{"request_id":"fixture-effect"}"#},"opaque_stamp":"workflow-private-provider-opaque"}),
                    ];
                    if prompt == "quota" {
                        let mut second = proposals[0].clone();
                        second["id"] = "call-quota-two".into();
                        proposals.push(second);
                    }
                    json!({"role":"assistant","content":null,"tool_calls":proposals})
                };
                json!({"id":"workflow-model","object":"chat.completion","created":1,"model":"tool-model","choices":[{"index":0,"message":message,"finish_reason":if continued{"stop"}else{"tool_calls"}}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string()
            };
            socket.write_all(format!("HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",if outage{"500 Internal Server Error"}else{"200 OK"},body.len()).as_bytes()).unwrap();
            observed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        std::thread::sleep(Duration::from_millis(200));
        assert!(
            matches!(upstream.accept(),Err(error)if error.kind()==std::io::ErrorKind::WouldBlock),
            "model inference replayed unexpectedly"
        );
    });
    let scope = json!({"project":"project","environment":"local","application":"tool-workflow","tenant":"acme"});
    let policy = json!({"schema_version":1,"profile":"review","schema_binding":"tool-result","max_turns":3,"max_tools":1,"max_output_tokens":64,"tools":{"counter-once":{"target":"counter","contract":"fixture.counter@1","effects":"external-write","arguments":{"request_id":"fixture-effect"},"input":{"test":"increment"}}}});
    cli(
        &project,
        &[
            "add",
            "tools.tool-agent",
            "--value-json",
            &policy.to_string(),
        ],
    );
    let profile = json!({"schema_version":1,"name":"review","scope":scope,"provider":"openai-compatible","model":"tool-model","endpoint_binding":"approved","secret_reference":null,"capabilities":["tools","continuations","structured"],"max_output_tokens":128,"timeout_ms":10000});
    cli(
        &project,
        &["add", "model.review", "--value-json", &profile.to_string()],
    );
    let token = private.path().join("service.token");
    std::fs::write(&token, [b'a'; 64]).unwrap();
    std::fs::set_permissions(&token, std::fs::Permissions::from_mode(0o600)).unwrap();
    let mut deployment = json!({"schema_version":1,"local_development":true,"profile_config":{"project_root":project,"scope":scope,"key":"model.review"},"actor":"alice","capabilities":["tools","continuations","structured"],"secret_handles":[],"endpoint_url":format!("http://{address}/v1"),"allowed_authorities":[format!("http://{address}")],"token_file":token,"listen":"127.0.0.1:0","continuation_directory":native_cache,"structured_schemas":{"tool-result":{"type":"object","properties":{"decision":{"type":"string","const":"approved"},"effects":{"type":"integer","const":1}},"required":["decision","effects"],"additionalProperties":false}},"tool_definitions":{"counter-once":{"description":"Run the explicitly approved synthetic fixture operation once","parameters":{"type":"object","properties":{"request_id":{"type":"string","const":"fixture-effect"}},"required":["request_id"],"additionalProperties":false}}}});
    let descriptor = private.path().join("adapter.json");
    std::fs::write(&descriptor, deployment.to_string()).unwrap();
    std::fs::set_permissions(&descriptor, std::fs::Permissions::from_mode(0o600)).unwrap();
    let logs = private.path().join("adapter.log");
    let (mut adapter, gateway) = start_adapter(&executable, &descriptor, &logs);
    std::fs::write(model_binding.join("config.json"),json!({"schema_version":1,"actor":"alice","scope":scope,"profiles":["review"],"tools":["counter-once"],"schemas":["tool-result"],"endpoint":gateway}).to_string()).unwrap();
    std::fs::write(model_binding.join("token"), [b'a'; 64]).unwrap();
    std::fs::write(config_binding.join("config.json"),json!({"schema_version":1,"actor":"alice","scope":scope,"allowed_keys":["tools.tool-agent"],"backend":"local-env"}).to_string()).unwrap();
    let allowed: BTreeSet<String> = [
        "invoke:tool-agent",
        "invoke:model",
        "invoke:config",
        "invoke:counter",
        "fs:model",
        "fs:config",
        "fs:config-values",
        "fs:counter",
        "config:runtime:get",
        "config:key:tools.tool-agent",
        "model:tools",
        "model:structured",
        "model:schema:tool-result",
        "model:continuations",
        "model:tool:counter-once",
        "model:profile:review",
        "tool:execute:counter-once",
        "tool:approve:counter-once",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain([format!("tcp:connect:{gateway}")])
    .collect();
    let f = Fixture {
        guests: pinned_guests,
        project,
        model_binding,
        config_binding,
        journal,
        counter,
        allowed,
    };
    let mut runtime = kernel(&f).await;
    let store = store();
    for name in [
        "denied", "quota", "removed", "revoked", "approved", "outage",
    ] {
        let mut principal = Principal {
            actor: "alice".into(),
            tenant: "acme".into(),
            scopes: f.allowed.clone(),
        };
        if name == "denied" {
            principal.scopes.remove("tool:approve:counter-once");
        }
        runtime
            .start_execution(
                &store,
                &principal,
                name.into(),
                "tool-agent".into(),
                "local.tool-agent@1".into(),
                json!({"prompt":name}).to_string(),
                "fixture-policy@1".into(),
            )
            .await
            .unwrap();
        let row = runtime
            .drive_step(
                &store,
                principal.clone(),
                name.into(),
                "driver".into(),
                Default::default(),
            )
            .await
            .unwrap();
        if ["denied", "quota"].contains(&name) {
            let output: Value = serde_json::from_str(&row.output_json.unwrap()).unwrap();
            assert_eq!(output["status"], "rejected");
            assert_eq!(
                output["code"],
                if name == "quota" {
                    "exhausted"
                } else {
                    "denied"
                }
            );
            assert_eq!(effects(&f.counter), 0);
            continue;
        }
        let checkpoint: Value =
            serde_json::from_slice(&hex::decode(row.checkpoint_hex.unwrap()).unwrap()).unwrap();
        assert_eq!(checkpoint["phase"]["phase"], "execute");
        assert_eq!(
            checkpoint["phase"]["approvals"][0]["mode"],
            "scoped-preapproval"
        );
        assert_eq!(checkpoint["phase"]["approvals"][0]["actor"], "alice");
        if name == "removed" {
            cli(
                &f.project,
                &["remove", "tools.tool-agent", "--expected-version", "1"],
            );
        }
        if name == "revoked" {
            principal.scopes.remove("tool:approve:counter-once");
        }
        let row = runtime
            .drive_step(
                &store,
                principal.clone(),
                name.into(),
                "driver".into(),
                Default::default(),
            )
            .await
            .unwrap();
        if ["removed", "revoked"].contains(&name) {
            let output: Value = serde_json::from_str(&row.output_json.unwrap()).unwrap();
            assert_eq!(output["code"], "denied");
            assert_eq!(effects(&f.counter), 0);
            if name == "removed" {
                cli(
                    &f.project,
                    &[
                        "update",
                        "tools.tool-agent",
                        "--expected-version",
                        "2",
                        "--value-json",
                        &policy.to_string(),
                    ],
                );
            }
            continue;
        }
        assert!(row.checkpoint_hex.is_some());
        assert_eq!(effects(&f.counter), if name == "approved" { 1 } else { 2 });
        if name == "approved" {
            adapter.0.kill().unwrap();
            adapter.0.wait().unwrap();
            deployment["listen"] = gateway.to_string().into();
            std::fs::write(&descriptor, deployment.to_string()).unwrap();
            let (next, address) = start_adapter(&executable, &descriptor, &logs);
            assert_eq!(address, gateway);
            adapter = next;
            drop(runtime);
            runtime = kernel(&f).await;
        }
        let row = runtime
            .drive_step(
                &store,
                principal.clone(),
                name.into(),
                "driver".into(),
                Default::default(),
            )
            .await
            .unwrap();
        if name == "approved" {
            let output: Value = serde_json::from_str(&row.output_json.unwrap()).unwrap();
            assert_eq!(output["status"], "completed");
            assert_eq!(output["tools_executed"], 1);
            assert_eq!(output["value"], json!({"decision":"approved","effects":1}));
        } else {
            assert_eq!(row.failure.as_deref(), Some("unknown-effect"));
        }
        assert!(matches!(
            runtime
                .drive_step(
                    &store,
                    principal,
                    name.into(),
                    "duplicate".into(),
                    Default::default()
                )
                .await,
            Err(ErrorCode::Conflict)
        ));
        assert_eq!(effects(&f.counter), if name == "approved" { 1 } else { 2 });
    }
    model.join().unwrap();
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 8);
    assert_eq!(effects(&f.counter), 2);
    let forbidden = b"workflow-private-provider-opaque";
    for entry in std::fs::read_dir(&f.journal).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            assert!(
                !std::fs::read(entry.path())
                    .unwrap()
                    .windows(forbidden.len())
                    .any(|bytes| bytes == forbidden),
                "private provider continuation reached application journal"
            );
        }
    }
    assert!(
        !std::fs::read(logs)
            .unwrap()
            .windows(forbidden.len())
            .any(|bytes| bytes == forbidden)
    );
}
