//! Cloud Run HTTP ingress for many short-lived, operator-bound identities.
use bytes::Bytes;
use fastgentic_host::{HostOperation, ResidentHost};
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Request, Response, body::Incoming, server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    convert::Infallible,
    error::Error,
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    sync::{Mutex, Semaphore},
    task::JoinSet,
    time::timeout,
};
type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
const HEALTH_REQUEST_PATH: &str = "health-request.json";
const HEALTH_REQUEST_LIMIT: u64 = 65_536;
struct Service {
    // The deployed providers can reopen their projected secret files on each request.
    _active: tempfile::TempDir,
    config: Value,
    public: Value,
    host: ResidentHost,
    health_host: Option<ResidentHost>,
    health_request: Vec<u8>,
    concurrency: Arc<Semaphore>,
    rate: Arc<Mutex<RateState>>,
}
struct RateState {
    window: Instant,
    counts: BTreeMap<String, u32>,
    max_per_second: u32,
}
fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().ok_or_else(|| format!("missing {k}").into())
}
fn file(root: &Path, name: &str) -> Result<PathBuf> {
    let mut it = Path::new(name).components();
    if !matches!(it.next(), Some(Component::Normal(_))) || it.next().is_some() {
        return Err("invalid image filename".into());
    }
    Ok(root.join(name))
}
fn secret(path: &str) -> Result<&Path> {
    let rel = Path::new(
        path.strip_prefix("/secrets/")
            .ok_or("invalid secret path")?,
    );
    if rel.as_os_str().is_empty() || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err("invalid secret path".into());
    }
    Ok(rel)
}
fn bearer_token(headers: &hyper::HeaderMap) -> Option<String> {
    let value = headers.get("authorization")?.to_str().ok()?;
    let (scheme, token) = value.split_once(char::is_whitespace)?;
    (scheme.eq_ignore_ascii_case("bearer")
        && !token.is_empty()
        && token.bytes().all(|byte| byte.is_ascii_graphic()))
    .then(|| token.to_owned())
}
impl Service {
    async fn prepare(root: PathBuf) -> Result<Self> {
        let read = |n| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(n))?)?) };
        let public = read("ingress.json")?;
        let config = read("deployment.json")?;
        let inventory = public["files"]
            .as_object()
            .ok_or("missing image inventory")?;
        let mut health_request = None;
        for (n, v) in inventory {
            let source = file(&root, n)?;
            let bytes = if n == HEALTH_REQUEST_PATH {
                let mut bytes = Vec::new();
                fs::File::open(source)?
                    .take(HEALTH_REQUEST_LIMIT + 1)
                    .read_to_end(&mut bytes)?;
                if bytes.len() as u64 > HEALTH_REQUEST_LIMIT {
                    return Err("health request exceeds limit".into());
                }
                bytes
            } else {
                fs::read(source)?
            };
            if hex::encode(Sha256::digest(&bytes)) != v.as_str().ok_or("invalid image hash")? {
                return Err("image payload digest mismatch".into());
            }
            if n == HEALTH_REQUEST_PATH {
                health_request = Some(bytes);
            }
        }
        let health_request =
            health_request.ok_or("health request is absent from image inventory")?;
        let active = tempfile::tempdir()?;
        for n in public["secret_paths"]
            .as_array()
            .ok_or("missing secret paths")?
        {
            let n = n.as_str().ok_or("invalid secret path")?;
            let dst = active.path().join("secrets").join(secret(n)?);
            let src = Path::new("/run/fastgentic-volumes")
                .join(hex::encode(Sha256::digest(n.as_bytes())))
                .join("value");
            let mut v = Vec::new();
            fs::File::open(src)?.take(65537).read_to_end(&mut v)?;
            if v.len() > 65536 {
                return Err("secret file exceeds limit".into());
            }
            fs::create_dir_all(dst.parent().ok_or("invalid secret path")?)?;
            let mut opts = fs::OpenOptions::new();
            opts.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o400);
            }
            opts.open(dst)?.write_all(&v)?;
        }
        let tenant_stores = config["execution_stores"]
            .as_object()
            .is_some_and(|stores| !stores.is_empty());
        let deployments = if tenant_stores {
            &["deployment.json"][..]
        } else {
            &["deployment.json", "health-deployment.json"][..]
        };
        for &n in deployments {
            if !inventory.contains_key(n) {
                return Err("deployment is absent from image inventory".into());
            }
            let mut cfg = read(n)?;
            for r in cfg["routes"]
                .as_object_mut()
                .ok_or("missing routes")?
                .values_mut()
            {
                for k in ["component", "release"] {
                    let name = text(r, k)?;
                    if !inventory.contains_key(name) {
                        return Err("unsigned image member".into());
                    }
                    r[k] = json!(file(&root, name)?);
                }
                if let Some(files) = r.get_mut("files").and_then(Value::as_array_mut) {
                    for f in files {
                        f["path"] = json!(
                            active
                                .path()
                                .join("secrets")
                                .join(secret(text(f, "path")?)?)
                        );
                    }
                }
            }
            fs::write(active.path().join(n), serde_json::to_vec(&cfg)?)?;
        }
        let host = ResidentHost::load(&active.path().join("deployment.json"))
            .await
            .map_err(|error| format!("deployment host initialization failed: {error}"))?;
        let health_host = if tenant_stores {
            None
        } else {
            Some(
                ResidentHost::load(&active.path().join("health-deployment.json"))
                    .await
                    .map_err(|error| format!("health host initialization failed: {error}"))?,
            )
        };
        let max_concurrency = config["gateway"]["max_concurrency"].as_u64().unwrap_or(32);
        if !(1..=256).contains(&max_concurrency) {
            return Err("invalid gateway concurrency limit".into());
        }
        let max_per_second = config["gateway"]["max_requests_per_second"]
            .as_u64()
            .unwrap_or(128);
        if !(1..=10_000).contains(&max_per_second) {
            return Err("invalid gateway rate limit".into());
        }
        Ok(Self {
            _active: active,
            config,
            public,
            host,
            health_host,
            health_request,
            concurrency: Arc::new(Semaphore::new(max_concurrency as usize)),
            rate: Arc::new(Mutex::new(RateState {
                window: Instant::now(),
                counts: BTreeMap::new(),
                max_per_second: max_per_second as u32,
            })),
        })
    }
    async fn allow_request(&self, bearer: &str) -> bool {
        let digest = hex::encode(Sha256::digest(bearer.as_bytes()));
        let mut rate = self.rate.lock().await;
        if rate.window.elapsed() >= Duration::from_secs(1) {
            rate.window = Instant::now();
            rate.counts.clear();
        }
        let max_per_second = rate.max_per_second;
        let count = rate.counts.entry(digest).or_default();
        if *count >= max_per_second {
            false
        } else {
            *count += 1;
            true
        }
    }
    async fn health(&self) -> bool {
        match timeout(Duration::from_secs(120), self.host.tenant_stores_ready()).await {
            Ok(Some(ready)) => return ready,
            Ok(None) => {}
            Err(_) => return false,
        }
        let Some(health_host) = &self.health_host else {
            return false;
        };
        let store = &self.config["execution_store"];
        let check = async {
            let v: Value = serde_json::from_slice(
                &timeout(
                    Duration::from_secs(120),
                    health_host.dispatch(
                        text(store, "identity")?,
                        HostOperation::Run {
                            route: text(store, "route")?.into(),
                            contract: text(store, "contract")?.into(),
                            input: self.health_request.clone(),
                            idempotency_key: None,
                        },
                    ),
                )
                .await??,
            )?;
            let h = &v["value"];
            Ok::<_, Box<dyn Error + Send + Sync>>(
                v["type"] == "health"
                    && h["ready"] == true
                    && h["health"] == "healthy"
                    && h["contract_version"] == 1
                    && h["schema"] == 1,
            )
        };
        check.await.unwrap_or(false)
    }
    async fn handle(&self, req: Request<Incoming>) -> Result<(u16, Value)> {
        let path = req.uri().path().to_owned();
        if req.uri().query().is_some() {
            return Ok((404, json!({})));
        }
        if req.method() == "GET" {
            return Ok(match path.as_str() {
                "/live" => (200, json!({"live":true})),
                "/health" => {
                    let ready = self.health().await;
                    (if ready { 200 } else { 503 }, json!({"ready":ready}))
                }
                _ => (404, json!({})),
            });
        }
        if req.method() != "POST" {
            return Ok((405, json!({})));
        }
        let bearer = bearer_token(req.headers()).ok_or("missing bearer authentication")?;
        if !self.allow_request(&bearer).await {
            return Err("rate limit exceeded".into());
        }
        if req
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(';').next())
            .is_none_or(|t| !t.trim().eq_ignore_ascii_case("application/json"))
        {
            return Ok((415, json!({})));
        }
        let len = req
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        if !(1..=65536).contains(&len) || req.headers().contains_key("transfer-encoding") {
            return Ok((413, json!({})));
        }
        let idempotency_key = req
            .headers()
            .get("idempotency-key")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let body = timeout(
            Duration::from_secs(10),
            Limited::new(req.into_body(), 65536).collect(),
        )
        .await?
        .map_err(|_| "invalid body")?
        .to_bytes();
        if body.len() != len {
            return Ok((400, json!({"error":"invalid request"})));
        }
        let payload: Value = serde_json::from_slice(&body)?;
        let operation = if path == "/resume" {
            let id = text(&payload, "execution")?;
            if id.is_empty()
                || id.len() > 160
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            {
                return Err("invalid execution".into());
            }
            HostOperation::Resume {
                execution: id.into(),
            }
        } else if let Some(r) = path
            .strip_prefix("/invoke/")
            .and_then(|alias| self.public["routes"].get(alias))
        {
            HostOperation::Run {
                route: r[0].as_str().ok_or("missing route")?.into(),
                contract: r[1].as_str().ok_or("missing contract")?.into(),
                input: body.to_vec(),
                idempotency_key: Some(
                    idempotency_key
                        .filter(|key| {
                            (1..=128).contains(&key.len())
                                && key.bytes().all(|b| b.is_ascii_graphic())
                        })
                        .ok_or("missing or invalid idempotency key")?,
                ),
            }
        } else {
            return Ok((404, json!({})));
        };
        match timeout(
            Duration::from_secs(180),
            self.host.dispatch_bearer(&bearer, operation),
        )
        .await
        {
            Err(_) => Ok((504, json!({"error":"execution deadline exceeded"}))),
            Ok(Ok(output)) => Ok((200, serde_json::from_slice(&output)?)),
            _ => Ok((422, json!({"error":"invocation rejected"}))),
        }
    }
    async fn reply(
        self: Arc<Self>,
        r: Request<Incoming>,
    ) -> std::result::Result<Response<Full<Bytes>>, Infallible> {
        let permit = self.concurrency.clone().try_acquire_owned();
        if permit.is_err() {
            return Ok(Response::builder()
                .status(429)
                .header("content-type", "application/json")
                .body(Full::new(Bytes::from_static(br#"{"error":"busy"}"#)))
                .expect("static response headers"));
        }
        let (status, v) = match self.handle(r).await {
            Ok(response) => response,
            Err(error) => {
                let message = error.to_string();
                if message == "missing bearer authentication" {
                    (401, json!({"error":"authentication required"}))
                } else if message == "rate limit exceeded" {
                    (429, json!({"error":"rate limit exceeded"}))
                } else if message.contains("bearer token") {
                    (401, json!({"error":"authentication denied"}))
                } else {
                    (400, json!({"error":"invalid request"}))
                }
            }
        };
        Ok(Response::builder()
            .status(status)
            .header("content-type", "application/json")
            .body(Full::new(Bytes::from(v.to_string())))
            .expect("static response headers"))
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let service = Arc::new(Service::prepare(std::env::current_dir()?).await?);
    let port = std::env::var("PORT")
        .unwrap_or_else(|_| "8080".into())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED, port)).await?;
    #[cfg(unix)]
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut connections = JoinSet::new();
    #[cfg(unix)]
    loop {
        let socket = tokio::select! {
            _ = term.recv() => break,
            accepted = listener.accept() => accepted?.0,
        };
        let service = Arc::clone(&service);
        connections.spawn(async move {
            let _ = http1::Builder::new()
                .keep_alive(false)
                .max_buf_size(32768)
                .timer(TokioTimer::new())
                .header_read_timeout(Duration::from_secs(10))
                .serve_connection(
                    TokioIo::new(socket),
                    service_fn(move |r| Arc::clone(&service).reply(r)),
                )
                .await;
        });
    }
    #[cfg(not(unix))]
    loop {
        let (socket, _) = listener.accept().await?;
        let service = Arc::clone(&service);
        connections.spawn(async move {
            let _ = http1::Builder::new()
                .keep_alive(false)
                .max_buf_size(32768)
                .timer(TokioTimer::new())
                .header_read_timeout(Duration::from_secs(10))
                .serve_connection(
                    TokioIo::new(socket),
                    service_fn(move |r| Arc::clone(&service).reply(r)),
                )
                .await;
        });
    }
    while connections.join_next().await.is_some() {}
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearer_scheme_is_case_insensitive_but_requires_a_bounded_token() {
        let headers = |value: &str| {
            let mut headers = hyper::HeaderMap::new();
            headers.insert("authorization", value.parse().unwrap());
            headers
        };
        assert_eq!(
            bearer_token(&headers("Bearer abc123")),
            Some("abc123".into())
        );
        assert_eq!(
            bearer_token(&headers("bEaReR abc123")),
            Some("abc123".into())
        );
        assert!(bearer_token(&headers("Basic abc123")).is_none());
        assert!(bearer_token(&headers("Bearer")).is_none());
        assert!(bearer_token(&headers("Bearer a b")).is_none());
    }
}

#[cfg(test)]
mod qualification;
