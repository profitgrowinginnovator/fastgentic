//! Opt-in loopback qualification against an operator-supplied signed fixture.
use super::*;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    process::{Child, Command},
};

const ACME: &str = "synthetic-acme-bearer";
const OTHER: &str = "synthetic-other-bearer";
const PRODUCER: &str = "synthetic-producer-bearer";
const EXPIRED: &str = "synthetic-expired-bearer";

#[derive(serde::Deserialize)]
struct CheckpointReceipt {
    execution: String,
    revision: u64,
    status: String,
    output_json: Option<String>,
}

fn checkpoint_receipt(bytes: &[u8]) -> Option<CheckpointReceipt> {
    if bytes.len() > 128 * 1024 {
        return None;
    }
    let line = std::str::from_utf8(bytes).ok()?.strip_suffix('\n')?;
    if !line.starts_with('{') || !line.ends_with('}') || line.contains(['\r', '\n']) {
        return None;
    }
    let receipt: CheckpointReceipt = serde_json::from_str(line).ok()?;
    if receipt.execution.trim().is_empty()
        || !matches!(receipt.status.as_str(), "runnable" | "completed")
    {
        return None;
    }
    Some(receipt)
}

#[test]
fn checkpoint_requires_typed_fields() {
    let valid = r#"{"execution":"id","status":"runnable","revision":1}"#;
    assert!(checkpoint_receipt(format!("{valid}\n").as_bytes()).is_some());
    assert!(checkpoint_receipt(valid.as_bytes()).is_none());
    assert!(checkpoint_receipt(format!("{valid}\n{valid}\n").as_bytes()).is_none());
    assert!(checkpoint_receipt(&[0xff, b'\n']).is_none());
    for invalid in [
        r#"{"execution":"","status":"runnable","revision":1}"#,
        r#"{"execution":"id","status":"other","revision":1}"#,
        r#"{"execution":"id","status":"runnable"}"#,
        r#"{"execution":null,"status":"completed","revision":1}"#,
        r#"{"execution":"id","status":"completed","revision":1,"output_json":{}}"#,
    ] {
        assert!(checkpoint_receipt(format!("{invalid}\n").as_bytes()).is_none());
    }
}

struct Gateway {
    address: std::net::SocketAddr,
    child: Child,
}

impl Gateway {
    async fn start(deployment: &Path) -> Self {
        Self::start_with_metrics(deployment, false).await
    }
    async fn start_with_metrics(deployment: &Path, metrics: bool) -> Self {
        let ready = tempfile::NamedTempFile::new_in(deployment.parent().unwrap()).unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "qualification::resident_gateway_child",
                "--exact",
                "--ignored",
                "--nocapture",
            ])
            .env(
                "FASTGENTIC_PLATFORM_METRICS",
                if metrics { "1" } else { "0" },
            )
            .env("FASTGENTIC_RD4_CHILD_DEPLOYMENT", deployment)
            .env("FASTGENTIC_RD4_CHILD_READY", ready.path())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let address = timeout(Duration::from_secs(180), async {
            loop {
                if let Some(status) = child.try_wait().unwrap() {
                    panic!("gateway exited before readiness: {status}");
                }
                if let Ok(address) = fs::read_to_string(ready.path()).unwrap().parse() {
                    break address;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .expect("gateway startup deadline");
        Self { address, child }
    }

    async fn stop(mut self) {
        self.child.kill().await.unwrap();
    }

    async fn post(&self, path: &str, bearer: &str, key: &str, body: &str) -> (u16, Value) {
        self.request("POST", path, bearer, key, body).await
    }

    async fn stream_checkpoint(&self, body: &str) -> Vec<CheckpointReceipt> {
        timeout(Duration::from_secs(60), async {
            let mut socket = TcpStream::connect(self.address).await.unwrap();
            let request = format!(
                "POST /invoke/echo HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {OTHER}\r\nIdempotency-Key: stream-checkpoint\r\nAccept: {NDJSON}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(request.as_bytes()).await.unwrap();
            let mut socket = BufReader::new(socket.take(128 * 1024 * (MAX_STREAM_RECEIPTS as u64 + 1)));
            let mut headers = String::new();
            loop {
                let mut line = String::new();
                assert_ne!(socket.read_line(&mut line).await.unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                headers.push_str(&line);
            }
            assert!(headers.starts_with("HTTP/1.1 200 "));
            assert!(headers.contains(&format!("content-type: {NDJSON}")));
            assert!(headers.contains("transfer-encoding: chunked"));

            let mut receipts = Vec::new();
            loop {
                let mut line = String::new();
                assert_ne!(socket.read_line(&mut line).await.unwrap(), 0);
                let length = usize::from_str_radix(line.trim(), 16).unwrap();
                if length == 0 {
                    break;
                }
                assert!(receipts.len() < MAX_STREAM_RECEIPTS);
                assert!(length <= 128 * 1024);
                let mut bytes = vec![0; length + 2];
                socket.read_exact(&mut bytes).await.unwrap();
                assert_eq!(&bytes[length..], b"\r\n");
                receipts.push(checkpoint_receipt(&bytes[..length]).expect("invalid checkpoint receipt"));
            }
            receipts
        })
        .await
        .expect("stream deadline")
    }

    async fn request(
        &self,
        method: &str,
        path: &str,
        bearer: &str,
        key: &str,
        body: &str,
    ) -> (u16, Value) {
        timeout(Duration::from_secs(60), async {
            let mut stream = TcpStream::connect(self.address).await.unwrap();
            let request = format!(
                "{method} {path} HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {bearer}\r\nIdempotency-Key: {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(request.as_bytes()).await.unwrap();
            let mut bytes = Vec::new();
            stream.take(128 * 1024).read_to_end(&mut bytes).await.unwrap();
            let response = std::str::from_utf8(&bytes).unwrap();
            let (headers, body) = response.split_once("\r\n\r\n").unwrap();
            let status = headers.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
            (status, serde_json::from_str(body).unwrap())
        })
        .await
        .expect("HTTP request deadline")
    }
}

#[tokio::test]
#[ignore = "child process of the resident gateway qualification"]
async fn resident_gateway_child() {
    let Some(deployment) = std::env::var_os("FASTGENTIC_RD4_CHILD_DEPLOYMENT").map(PathBuf::from)
    else {
        return;
    };
    let ready = PathBuf::from(std::env::var_os("FASTGENTIC_RD4_CHILD_READY").unwrap());
    let service = Arc::new(Service {
        _active: tempfile::tempdir_in(deployment.parent().unwrap()).unwrap(),
        public: json!({"routes":{
            "greet":["greet","example.text@1"],
            "echo":["echo","example.echo@1"]
        }}),
        host: ResidentHost::load(&deployment).await.unwrap(),
        concurrency: Arc::new(Semaphore::new(8)),
        rate: Arc::new(Mutex::new(RateState {
            window: Instant::now(),
            counts: BTreeMap::new(),
            total: 0,
            max_per_second: 32,
        })),
    });
    let endpoint = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = endpoint.local_addr().unwrap();
    fs::write(ready, address.to_string()).unwrap();
    serve(endpoint, service, std::future::pending())
        .await
        .unwrap();
}

fn deployment(source: &Path, work: &Path) -> PathBuf {
    let mut config: Value =
        serde_json::from_slice(&fs::read(source.join("deployment.json")).unwrap()).unwrap();
    for (name, route) in config["routes"].as_object_mut().unwrap() {
        for field in ["component", "release"] {
            route[field] = json!(source.join(route[field].as_str().unwrap()));
        }
        if let Some(grants) = route.get_mut("files").and_then(Value::as_array_mut) {
            let storage = work.join(name);
            fs::create_dir(&storage).unwrap();
            for grant in grants {
                grant["path"] = json!(storage);
            }
        }
    }
    for (name, token) in [("acme", ACME), ("other", OTHER)] {
        config["identities"][name]["bearer_sha256"] = json!(hex::encode(Sha256::digest(token)));
        config["identities"][name]["expires_unix_ms"] = json!(4_102_444_800_000_u64);
    }
    config["identities"]["other"]["scopes"]
        .as_array_mut()
        .unwrap()
        .push(json!("cancel:echo"));
    config["identities"]["acme"]["scopes"]
        .as_array_mut()
        .unwrap()
        .push(json!("deliver:fixture-event"));
    config["identities"]["event-producer"] = json!({
        "tenant":"other", "actor":"event-producer", "scopes":["deliver:fixture-event"],
        "expires_unix_ms":4_102_444_800_000_u64,
        "bearer_sha256":hex::encode(Sha256::digest(PRODUCER))
    });
    let mut expired = config["identities"]["acme"].clone();
    expired["bearer_sha256"] = json!(hex::encode(Sha256::digest(EXPIRED)));
    expired["expires_unix_ms"] = json!(1);
    config["identities"]["expired"] = expired;
    config["revocation_file"] = json!("revoked.json");
    fs::write(work.join("revoked.json"), "[]").unwrap();
    let path = work.join("deployment.json");
    fs::write(&path, serde_json::to_vec(&config).unwrap()).unwrap();
    path
}

#[tokio::test]
#[ignore = "requires signed greeting, echo and two SQLite store bindings"]
async fn signed_resident_http_replay_isolation_and_restart() {
    let source = PathBuf::from(std::env::var_os("FASTGENTIC_RD4_FIXTURE_DIR").unwrap())
        .canonicalize()
        .unwrap();
    let work = tempfile::tempdir().unwrap();
    let deployment = deployment(&source, work.path());
    let gateway = Gateway::start(&deployment).await;
    assert_eq!(
        gateway.request("GET", "/health", "", "", "").await,
        (200, json!({"ready":true}))
    );
    assert_eq!(
        gateway.request("GET", "/capabilities", ACME, "", "").await,
        (200, json!({"capabilities":["greet"]}))
    );
    assert_eq!(
        gateway.request("GET", "/capabilities", OTHER, "", "").await,
        (200, json!({"capabilities":["echo"]}))
    );
    assert_eq!(
        gateway
            .request("GET", "/capabilities", EXPIRED, "", "")
            .await
            .0,
        401
    );
    let greet = r#"{"text":"Ada"}"#;
    let checkpoint = r#"{"test":"checkpoint"}"#;
    let (greeting, waiting) = tokio::join!(
        gateway.post("/invoke/greet", ACME, "shared-key", greet),
        gateway.post("/invoke/echo", OTHER, "shared-key", checkpoint)
    );
    assert_eq!(greeting.0, 200, "{greeting:?}");
    assert_eq!(waiting.0, 200, "{waiting:?}");
    assert_eq!(greeting.1["status"], "completed");
    assert_eq!(waiting.1["status"], "runnable");
    assert_ne!(greeting.1["execution"], waiting.1["execution"]);
    let resume = json!({"execution": waiting.1["execution"]}).to_string();
    assert_eq!(gateway.post("/resume", ACME, "x", &resume).await.0, 422);
    assert_eq!(gateway.post("/status", ACME, "", &resume).await.0, 422);
    assert_eq!(gateway.post("/status", OTHER, "", &resume).await, waiting);
    assert_eq!(
        gateway
            .post("/invoke/greet", OTHER, "wrong-route", greet)
            .await
            .0,
        422
    );
    assert_eq!(
        gateway
            .post("/invoke/greet", EXPIRED, "expired", greet)
            .await
            .0,
        422
    );
    assert_eq!(
        gateway
            .post("/invoke/greet", ACME, "shared-key", greet)
            .await,
        greeting
    );
    assert_eq!(
        gateway
            .post("/invoke/greet", ACME, "shared-key", r#"{"text":"Eve"}"#)
            .await
            .0,
        422
    );
    gateway.stop().await;

    let gateway = Gateway::start(&deployment).await;
    assert_eq!(
        gateway
            .post("/invoke/greet", ACME, "shared-key", greet)
            .await,
        greeting
    );
    let resumed = gateway.post("/resume", OTHER, "x", &resume).await;
    assert_eq!(resumed.0, 200, "{resumed:?}");
    assert_eq!(resumed.1["status"], "completed");
    assert_eq!(resumed.1["output_json"], "42");
    let receipts = gateway.stream_checkpoint(checkpoint).await;
    assert_eq!(receipts.len(), 2);
    assert_eq!(receipts[0].status, "runnable");
    assert_eq!(receipts[1].status, "completed");
    assert_eq!(receipts[1].output_json.as_deref(), Some("42"));
    assert_eq!(receipts[0].execution, receipts[1].execution);
    assert!(receipts[0].revision < receipts[1].revision);

    let cancellable = gateway
        .post("/invoke/echo", OTHER, "cancel-checkpoint", checkpoint)
        .await;
    assert_eq!(cancellable.0, 200, "{cancellable:?}");
    let cancel = json!({
        "execution": cancellable.1["execution"],
        "revision": cancellable.1["revision"]
    })
    .to_string();
    assert_eq!(gateway.post("/cancel", ACME, "", &cancel).await.0, 422);
    let cancelled = gateway.post("/cancel", OTHER, "", &cancel).await;
    assert_eq!(cancelled.0, 200, "{cancelled:?}");
    assert_eq!(cancelled.1["status"], "cancelled");
    assert_eq!(gateway.post("/resume", OTHER, "", &cancel).await.0, 422);

    let suspended = gateway
        .post(
            "/invoke/echo",
            OTHER,
            "external-wait",
            r#"{"test":"durable-wait"}"#,
        )
        .await;
    assert_eq!(suspended.0, 200, "{suspended:?}");
    assert_eq!(suspended.1["status"], "waiting");
    let event = json!({
        "execution": suspended.1["execution"],
        "revision": suspended.1["revision"],
        "subscription": suspended.1["subscription"],
        "event_id": "fixture-wake-1",
        "payload": {"source":"test"}
    })
    .to_string();
    assert_eq!(gateway.post("/deliver", ACME, "", &event).await.0, 422);
    assert_eq!(gateway.post("/deliver", OTHER, "", &event).await.0, 422);
    let woke = gateway.post("/deliver", PRODUCER, "", &event).await;
    assert_eq!(woke.0, 200, "{woke:?}");
    assert_eq!(woke.1["status"], "runnable");
    assert_eq!(gateway.post("/deliver", PRODUCER, "", &event).await, woke);
    let wake_cursor =
        json!({"execution":woke.1["execution"],"revision":woke.1["revision"]}).to_string();
    let completed = gateway.post("/resume", OTHER, "", &wake_cursor).await;
    assert_eq!(completed.0, 200, "{completed:?}");
    assert_eq!(completed.1["status"], "completed");
    assert_eq!(
        serde_json::from_str::<Value>(completed.1["output_json"].as_str().unwrap()).unwrap(),
        json!({"event_id":"fixture-wake-1","producer":"event-producer","payload":{"source":"test"}})
    );

    // Measure an already warm listener and persisted idempotency entry.
    let mut replay_ms = Vec::with_capacity(20);
    for _ in 0..20 {
        let start = Instant::now();
        assert_eq!(
            gateway
                .post("/invoke/greet", ACME, "shared-key", greet)
                .await,
            greeting
        );
        replay_ms.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    replay_ms.sort_by(f64::total_cmp);
    println!(
        "warm JSON replay: n=20, p50={:.2} ms, p95={:.2} ms",
        replay_ms[9], replay_ms[18]
    );
    if let Some(pid) = gateway.child.id()
        && let Ok(output) = std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &pid.to_string()])
            .output()
        && output.status.success()
    {
        println!(
            "resident gateway PID {pid}, RSS {} KiB",
            String::from_utf8_lossy(&output.stdout).trim()
        );
    }
    fs::write(
        work.path().join("revoked.json"),
        json!([hex::encode(Sha256::digest(OTHER))]).to_string(),
    )
    .unwrap();
    assert_eq!(
        gateway
            .post("/invoke/echo", OTHER, "revoked", checkpoint)
            .await
            .0,
        422
    );
    gateway.stop().await;
}

#[tokio::test]
#[ignore = "requires a loopback listener"]
async fn platform_metrics_http() {
    let work = tempfile::tempdir().unwrap();
    let path = work.path().join("deployment.json");
    let identity = |token: &str, scope: &str| json!({"tenant":"local","actor":"fixture","scopes":[scope],"expires_unix_ms":4102444800000_u64,"bearer_sha256":hex::encode(Sha256::digest(token))});
    let config = json!({"routes":{},"trust_roots":{},"identities":{"operator":identity(ACME,"platform:metrics"),"observer":identity(OTHER,"execution:inspect-tenant")}});
    fs::write(&path, config.to_string()).unwrap();
    let disabled = Gateway::start(&path).await;
    assert_eq!(
        disabled.request("GET", "/metrics", ACME, "", "").await.0,
        404
    );
    disabled.stop().await;
    let enabled = Gateway::start_with_metrics(&path, true).await;
    for token in [OTHER, EXPIRED] {
        assert_eq!(
            enabled.request("GET", "/metrics", token, "", "").await.0,
            403
        );
    }
    let (status, metrics) = enabled.request("GET", "/metrics", ACME, "", "").await;
    assert_eq!(status, 200);
    assert_eq!(metrics["runtime"]["calls"], 0);
    enabled.stop().await;
}
