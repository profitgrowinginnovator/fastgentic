//! Real signed-component regression with delayed, unmodified Ollama responses.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    error::Error,
    fs::{self, File},
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

struct Owned(Child);
impl Drop for Owned {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            #[cfg(unix)]
            let _ = Command::new("/bin/kill")
                .args(["-TERM", "--", &format!("-{}", self.0.id())])
                .status();
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if self.0.try_wait().ok().flatten().is_some() {
                    return;
                }
                thread::sleep(Duration::from_millis(50));
            }
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}
fn spawn(command: &mut Command) -> Result<Owned> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    Ok(Owned(command.spawn()?))
}
fn env_path(name: &str) -> Result<PathBuf> {
    Ok(std::env::var_os(name)
        .ok_or_else(|| format!("set {name} for this real integration test"))?
        .into())
}
fn curl(path: &str, payload: Option<&str>, seconds: u32) -> Result<Value> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "--fail",
        "--silent",
        "--show-error",
        "--max-time",
        &seconds.to_string(),
    ]);
    if let Some(body) = payload {
        cmd.args([
            "-H",
            "Content-Type: application/json",
            "--data-binary",
            body,
        ]);
    }
    let out = cmd.arg(format!("http://127.0.0.1:49274{path}")).output()?;
    if !out.status.success() {
        return Err("owned model endpoint not ready".into());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}
fn relay(mut incoming: TcpStream, observations: &Mutex<Vec<Value>>) -> Result<()> {
    incoming.set_read_timeout(Some(Duration::from_secs(10)))?;
    incoming.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut request = Vec::new();
    let header_end = loop {
        if request.len() > 16_384 {
            return Err("request headers too large".into());
        }
        let mut block = [0; 1024];
        let n = incoming.read(&mut block)?;
        if n == 0 {
            return Err("incomplete model request".into());
        }
        request.extend_from_slice(&block[..n]);
        if let Some(i) = request.windows(4).position(|b| b == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let headers = std::str::from_utf8(&request[..header_end])?;
    let generation = headers.starts_with("POST /api/generate HTTP/1.0\r\n");
    if !generation && !headers.starts_with("GET /api/tags HTTP/1.0\r\n") {
        return Err("unexpected model operation".into());
    }
    let length = headers
        .lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .map(|(_, v)| v.trim().parse::<usize>())
        .transpose()?
        .unwrap_or(0);
    if length > 8192 {
        return Err("model input exceeds the existing provider bound".into());
    }
    let received = request.len();
    if received > header_end + length {
        return Err("unexpected pipelined model request".into());
    }
    request.resize(header_end + length, 0);
    incoming.read_exact(&mut request[received..])?;
    let mut upstream =
        TcpStream::connect_timeout(&"127.0.0.1:49274".parse()?, Duration::from_secs(5))?;
    upstream.set_read_timeout(Some(Duration::from_secs(180)))?;
    upstream.set_write_timeout(Some(Duration::from_secs(10)))?;
    upstream.write_all(&request)?;
    let mut response = Vec::new();
    upstream.take(48 * 1024 + 1).read_to_end(&mut response)?;
    if response.len() > 48 * 1024 {
        return Err("model response exceeds provider bound".into());
    }
    if generation {
        thread::sleep(Duration::from_secs(65));
    }
    let delivered = incoming.write_all(&response).is_ok();
    observations.lock().map_err(|_| "relay observations poisoned")?.push(json!({
        "generation":generation,"delay_seconds":if generation {65} else {0},
        "unmodified_response_sha256":hex::encode(Sha256::digest(&response)),"delivered":delivered
    }));
    Ok(())
}
fn run_review(project: &Path, host: &Path, expected: &str) -> Result<Value> {
    let cfg: Value = serde_json::from_slice(&fs::read(project.join("deployment.json"))?)?;
    let state = PathBuf::from(
        cfg["routes"]["state"]["files"][0]["path"]
            .as_str()
            .ok_or("state binding absent")?,
    )
    .join("executions.sqlite");
    if state.exists() {
        return Err("use a new disposable fixture; existing executions are never retried".into());
    }
    let output = project.join("deadline-host.stdout");
    let mut cmd = Command::new(host);
    cmd.arg("run")
        .arg(project.join("deployment.json"))
        .args(["engine", "review", "buyerlegal.review@1"])
        .arg(project.join("input.json"))
        .current_dir(project)
        .stdout(File::create(&output)?)
        .stderr(File::create(project.join("deadline-host.stderr"))?);
    let started = Instant::now();
    let mut child = spawn(&mut cmd)?;
    let end = Instant::now() + Duration::from_secs(180);
    loop {
        if let Some(status) = child.0.try_wait()? {
            if !status.success() {
                return Err("real signed host failed; retained fixture has diagnostics".into());
            }
            break;
        }
        if Instant::now() > end {
            return Err("bounded signed-host invocation timed out".into());
        }
        thread::sleep(Duration::from_millis(50));
    }
    let result: Value = serde_json::from_slice(&fs::read(output)?)?;
    let execution = result["execution"].as_str().ok_or("execution ID absent")?;
    let db =
        rusqlite::Connection::open_with_flags(state, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut statement =
        db.prepare("SELECT target,state FROM effects WHERE execution=? ORDER BY target")?;
    let effects = statement
        .query_map([execution], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let workforce = PathBuf::from(
        cfg["routes"]["workforce"]["files"][0]["path"]
            .as_str()
            .ok_or("workforce binding absent")?,
    )
    .join("workforce.db");
    let workforce = rusqlite::Connection::open_with_flags(
        workforce,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    let offers: u32 = workforce.query_row(
        "SELECT count(*) FROM offer WHERE task=?",
        [execution],
        |r| r.get(0),
    )?;
    if result["status"] != "waiting" {
        return Err(format!("review did not wait: {result}").into());
    }
    if expected == "review" {
        if !result["failure"].is_null()
            || result["subscription"] != "review-FG-CONV-001"
            || offers != 1
            || effects
                != [
                    ("model".into(), "receipt".into()),
                    ("workforce".into(), "receipt".into()),
                ]
        {
            return Err(format!("real review/receipt invariant failed: {result}; offers={offers}; effects={effects:?}").into());
        }
    } else {
        if result["failure"] != "unknown-effect"
            || result["subscription"] != "effects"
            || offers != 0
            || effects != [("model".into(), "unknown".into())]
        {
            return Err(format!(
                "uncertainty was not preserved: {result}; offers={offers}; effects={effects:?}"
            )
            .into());
        }
    }
    Ok(
        json!({"expected":expected,"deadline_ms":cfg["execution_limits"]["deadline_ms"],
        "elapsed_seconds":started.elapsed().as_secs_f64(),"result":result,"effects":effects,
        "offers":offers,"retried_effect":false}),
    )
}

#[test]
#[ignore = "requires fresh signed review fixtures, qualified native host and the real pinned local model"]
fn real_model_response_delay_preserves_review_and_uncertainty() -> Result<()> {
    let new = env_path("FASTGENTIC_REVIEW_FIXTURE_120")?;
    let old = env_path("FASTGENTIC_REVIEW_FIXTURE_60")?;
    let host = env_path("FASTGENTIC_RELEASE_LIB")?.join("fastgentic-host");
    let ollama = env_path("FASTGENTIC_OLLAMA")?;
    let models = env_path("FASTGENTIC_MODEL_CACHE")?;
    if new.canonicalize()? == old.canonicalize()? {
        return Err("two independent fixtures are required".into());
    }
    for project in [&new, &old] {
        let cfg: Value = serde_json::from_slice(&fs::read(project.join("deployment.json"))?)?;
        let state = PathBuf::from(
            cfg["routes"]["state"]["files"][0]["path"]
                .as_str()
                .ok_or("state binding absent")?,
        )
        .join("executions.sqlite");
        if state.exists() {
            return Err("use fresh disposable fixtures; no existing execution is modified".into());
        }
        if project == &new && cfg["execution_limits"]["deadline_ms"] != 120000 {
            return Err("new source fixture must declare the bounded 120-second budget".into());
        }
    }
    let mut old_cfg: Value = serde_json::from_slice(&fs::read(old.join("deployment.json"))?)?;
    old_cfg["execution_limits"]["deadline_ms"] = json!(60000);
    fs::write(old.join("deployment.json"), serde_json::to_vec(&old_cfg)?)?;
    let listener = TcpListener::bind("127.0.0.1:49273")?;
    drop(TcpListener::bind("127.0.0.1:49274")?);
    let mut command = Command::new(ollama);
    command
        .arg("serve")
        .env("OLLAMA_HOST", "127.0.0.1:49274")
        .env("OLLAMA_MODELS", models)
        .env("OLLAMA_NO_CLOUD", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let _model = spawn(&mut command)?;
    let until = Instant::now() + Duration::from_secs(60);
    let tags = loop {
        if let Ok(tags) = curl("/api/tags", None, 1) {
            break tags;
        }
        if Instant::now() > until {
            return Err("owned real model failed to start".into());
        }
        thread::sleep(Duration::from_millis(100));
    };
    assert!(
        tags["models"]
            .as_array()
            .ok_or("model list absent")?
            .iter()
            .any(|v| v["name"] == "gemma3:latest"
                && v["digest"]
                    == "a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a")
    );
    assert_eq!(
        curl(
            "/api/generate",
            Some(r#"{"model":"gemma3:latest","prompt":"","stream":false,"keep_alive":"10m"}"#),
            180
        )?["done"],
        true
    );
    listener.set_nonblocking(true)?;
    let stopped = Arc::new(AtomicBool::new(false));
    let observations = Arc::new(Mutex::new(Vec::new()));
    let stop = stopped.clone();
    let observed = observations.clone();
    let server = thread::spawn(move || -> Result<()> {
        let mut handlers = Vec::new();
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    if handlers.len() >= 16 {
                        return Err("unexpected model request count".into());
                    }
                    let observed = observed.clone();
                    handlers.push(thread::spawn(move || relay(stream, &observed)));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10))
                }
                Err(e) => return Err(e.into()),
            }
        }
        for handler in handlers {
            handler.join().map_err(|_| "relay handler panicked")??;
        }
        Ok(())
    });
    let outcome = (|| -> Result<Value> {
        Ok(
            json!({"new":run_review(&new,&host,"review")?,"old":run_review(&old,&host,"reconciliation")?}),
        )
    })();
    stopped.store(true, Ordering::Relaxed);
    server.join().map_err(|_| "relay server panicked")??;
    let result = outcome?;
    let observed = observations
        .lock()
        .map_err(|_| "relay observations poisoned")?;
    assert_eq!(
        observed.iter().filter(|v| v["generation"] == true).count(),
        2
    );
    let proof = json!({"passed":true,"real_model":true,"transport_delay_seconds":65,
        "response_payloads_unmodified":true,"outcomes":result,"relay":*observed});
    fs::write(
        new.join("deadline-regression-result.json"),
        serde_json::to_vec_pretty(&proof)?,
    )?;
    println!("{proof}");
    Ok(())
}
