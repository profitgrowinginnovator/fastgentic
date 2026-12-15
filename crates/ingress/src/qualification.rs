//! Opt-in loopback qualification against an operator-supplied signed fixture.
use super::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    process::{Child, Command},
};

const ACME: &str = "synthetic-acme-bearer";
const OTHER: &str = "synthetic-other-bearer";
const EXPIRED: &str = "synthetic-expired-bearer";

struct Gateway {
    address: std::net::SocketAddr,
    child: Child,
}

impl Gateway {
    async fn start(deployment: &Path) -> Self {
        let ready = tempfile::NamedTempFile::new_in(deployment.parent().unwrap()).unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "qualification::resident_gateway_child",
                "--exact",
                "--ignored",
                "--nocapture",
            ])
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
        config: json!({}),
        public: json!({"routes":{
            "greet":["greet","example.text@1"],
            "echo":["echo","example.echo@1"]
        }}),
        host: ResidentHost::load(&deployment).await.unwrap(),
        health_host: None,
        health_request: Vec::new(),
        concurrency: Arc::new(Semaphore::new(8)),
        rate: Arc::new(Mutex::new(RateState {
            window: Instant::now(),
            counts: BTreeMap::new(),
            max_per_second: 32,
        })),
    });
    let endpoint = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = endpoint.local_addr().unwrap();
    fs::write(ready, address.to_string()).unwrap();
    {
        let mut connections = JoinSet::new();
        loop {
            tokio::select! {
                socket = endpoint.accept() => {
                    let (stream, _) = socket.unwrap();
                    let service = service.clone();
                    connections.spawn(async move {
                        http1::Builder::new()
                            .keep_alive(false)
                            .serve_connection(
                                TokioIo::new(stream),
                                service_fn(move |request| service.clone().reply(request)),
                            )
                            .await
                            .unwrap();
                    });
                }
                result = connections.join_next(), if !connections.is_empty() => {
                    result.unwrap().unwrap();
                }
            }
        }
    }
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
