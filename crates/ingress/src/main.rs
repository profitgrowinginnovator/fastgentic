//! Cloud Run HTTP ingress for many short-lived, operator-bound identities.
use bytes::Bytes;
use fastgentic_host::{HostOperation, PublicCapability, ResidentHost};
use futures_util::{StreamExt, stream};
use http_body_util::{BodyExt, Full, Limited, StreamBody, combinators::UnsyncBoxBody};
use hyper::{
    Request, Response,
    body::{Frame, Incoming},
    server::conn::http1,
    service::service_fn,
};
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
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore},
    task::JoinSet,
    time::{timeout, timeout_at},
};
type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
type GatewayBody = UnsyncBoxBody<Bytes, Infallible>;
const NDJSON: &str = "application/x-ndjson";
const MAX_STREAM_RECEIPTS: usize = 16;
const EXECUTION_DEADLINE: Duration = Duration::from_secs(180);

fn json_response(status: u16, value: Value) -> Response<GatewayBody> {
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .header("cache-control", "no-store")
        .body(Full::new(Bytes::from(value.to_string())).boxed_unsync())
        .expect("static response headers")
}

fn receipt_frame(value: &Value) -> std::result::Result<Frame<Bytes>, Infallible> {
    let mut encoded = value.to_string();
    encoded.push('\n');
    Ok(Frame::data(Bytes::from(encoded)))
}

fn runnable_cursor(receipt: &Value) -> Option<(String, u64)> {
    if receipt["status"] != "runnable" {
        return None;
    }
    Some((
        receipt["execution"].as_str()?.to_owned(),
        receipt["revision"].as_u64()?,
    ))
}

const HEALTH_REQUEST_PATH: &str = "health-request.json";
const HEALTH_REQUEST_LIMIT: u64 = 65_536;
struct Service {
    // The deployed providers can reopen their projected secret files on each request.
    _active: tempfile::TempDir,
    public: Value,
    host: ResidentHost,
    concurrency: Arc<Semaphore>,
    rate: Arc<Mutex<RateState>>,
}
struct RateState {
    window: Instant,
    counts: BTreeMap<String, u32>,
    total: u32,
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
    let values = headers.get_all("authorization");
    let mut values = values.iter();
    let value = values.next()?.to_str().ok()?;
    if values.next().is_some() {
        return None;
    }
    let (scheme, token) = value.split_once(char::is_whitespace)?;
    (scheme.eq_ignore_ascii_case("bearer")
        && (16..=8192).contains(&token.len())
        && token.bytes().all(|byte| byte.is_ascii_graphic()))
    .then(|| token.to_owned())
}
fn identity_hint(headers: &hyper::HeaderMap) -> Result<Option<String>> {
    let values = headers.get_all("fastgentic-identity");
    let mut values = values.iter();
    let Some(value) = values.next() else {
        return Ok(None);
    };
    let invalid = "invalid identity hint";
    let hint = value.to_str().map_err(|_| invalid)?;
    if values.next().is_some()
        || !(1..=128).contains(&hint.len())
        || !hint
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    {
        return Err(invalid.into());
    }
    Ok(Some(hint.to_owned()))
}

impl Service {
    async fn prepare(root: PathBuf) -> Result<Self> {
        let floor = std::env::var_os("FASTGENTIC_POLICY_FLOOR").map(PathBuf::from);
        Self::prepare_with_floor(root, floor.as_deref()).await
    }

    async fn prepare_with_floor(root: PathBuf, floor: Option<&Path>) -> Result<Self> {
        if let Some(path) = floor
            && (!path.is_absolute()
                || !path.symlink_metadata()?.is_dir()
                || path.canonicalize()?.starts_with(root.canonicalize()?))
        {
            return Err(
                "policy floor requires an absolute operator directory outside the image".into(),
            );
        }
        let read = |n| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(n))?)?) };
        let public = read("ingress.json")?;
        let inventory = public["files"]
            .as_object()
            .ok_or("missing image inventory")?;
        let mut health_request_verified = false;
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
                if serde_json::from_slice::<Value>(&bytes)? != json!({"op":"health"}) {
                    return Err("unsupported health request".into());
                }
                health_request_verified = true;
            }
        }
        if !health_request_verified {
            return Err("health request is absent from image inventory".into());
        }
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
        let name = "deployment.json";
        if !inventory.contains_key(name) {
            return Err("deployment is absent from image inventory".into());
        }
        let mut config = read(name)?;
        for route in config["routes"]
            .as_object_mut()
            .ok_or("missing routes")?
            .values_mut()
        {
            for field in ["component", "release"] {
                let asset = text(route, field)?;
                if !inventory.contains_key(asset) {
                    return Err("unsigned image member".into());
                }
                route[field] = json!(file(&root, asset)?);
            }
            if let Some(files) = route.get_mut("files").and_then(Value::as_array_mut) {
                for binding in files {
                    binding["path"] = json!(
                        active
                            .path()
                            .join("secrets")
                            .join(secret(text(binding, "path")?)?)
                    );
                }
            }
        }
        let deployment = active.path().join(name);
        fs::write(&deployment, serde_json::to_vec(&config)?)?;
        let policy_name = "authorization.json";
        let host = if inventory.contains_key(policy_name) {
            let bytes = fs::read(root.join(policy_name))?;
            if bytes.len() > 524288 || inventory[policy_name] != hex::encode(Sha256::digest(&bytes))
            {
                return Err("invalid authorization profile".into());
            }
            let profile: fastgentic_policy::Profile =
                serde_json::from_slice(&bytes).map_err(|_| "invalid authorization profile")?;
            let registry = config
                .get("application_registry")
                .map(|_| Path::new("/run/fastgentic-applications"));
            let policy = match floor {
                Some(directory) => profile.open_pinned(directory)?,
                None => profile.open()?,
            };
            ResidentHost::load_governed(&deployment, registry, policy).await
        } else if floor.is_some() {
            return Err("policy floor requires an inventoried authorization profile".into());
        } else if root.join(policy_name).try_exists()? {
            return Err("untracked authorization profile".into());
        } else if config.get("application_registry").is_some() {
            ResidentHost::load_relocated(&deployment, Path::new("/run/fastgentic-applications"))
                .await
        } else {
            ResidentHost::load(&deployment).await
        }
        .map_err(|error| format!("deployment host initialization failed: {error}"))?;
        let host = if inventory.contains_key("oidc.json") {
            let bytes = fs::read(root.join("oidc.json"))?;
            if bytes.len() > 1_048_576
                || inventory["oidc.json"] != hex::encode(Sha256::digest(&bytes))
            {
                return Err("invalid OIDC profile".into());
            }
            let verifier = fastgentic_oidc::Verifier::discover(serde_json::from_slice(&bytes)?)
                .await
                .ok_or("OIDC discovery failed")?;
            host.with_verifier(Box::new(verifier))?
        } else {
            if root.join("oidc.json").try_exists()? {
                return Err("untracked OIDC profile".into());
            }
            host
        };
        let max_concurrency = public["gateway"]["max_concurrency"].as_u64().unwrap_or(32);
        if !(1..=256).contains(&max_concurrency) {
            return Err("invalid gateway concurrency limit".into());
        }
        let max_per_second = public["gateway"]["max_requests_per_second"]
            .as_u64()
            .unwrap_or(128);
        if !(1..=10_000).contains(&max_per_second) {
            return Err("invalid gateway rate limit".into());
        }
        Ok(Self {
            _active: active,
            public,
            host,
            concurrency: Arc::new(Semaphore::new(max_concurrency as usize)),
            rate: Arc::new(Mutex::new(RateState {
                window: Instant::now(),
                counts: BTreeMap::new(),
                total: 0,
                max_per_second: max_per_second as u32,
            })),
        })
    }
    fn rate_window(&self) -> Result<std::sync::MutexGuard<'_, RateState>> {
        let mut rate = self.rate.lock().map_err(|_| "rate admission unavailable")?;
        if rate.window.elapsed() >= Duration::from_secs(1) {
            rate.window = Instant::now();
            rate.counts.clear();
            rate.total = 0;
        }
        Ok(rate)
    }

    fn admit_attempt(&self) -> Result<()> {
        let mut rate = self.rate_window()?;
        if rate.total >= rate.max_per_second.saturating_mul(32) {
            return Err("rate limit exceeded".into());
        }
        rate.total += 1;
        Ok(())
    }

    fn admit_identity(&self, identity: &str) -> std::result::Result<(), String> {
        let mut rate = self.rate_window().map_err(|error| error.to_string())?;
        let max_per_second = rate.max_per_second;
        if rate.counts.len() >= 4096 && !rate.counts.contains_key(identity) {
            return Err("rate limit exceeded".into());
        }
        let count = rate.counts.entry(identity.to_owned()).or_default();
        if *count >= max_per_second {
            return Err("rate limit exceeded".into());
        }
        *count += 1;
        Ok(())
    }
    async fn health(&self) -> bool {
        matches!(
            timeout(Duration::from_secs(120), self.host.stores_ready()).await,
            Ok(Some(true))
        )
    }
    async fn handle(
        self: Arc<Self>,
        req: Request<Incoming>,
        permit: OwnedSemaphorePermit,
    ) -> Result<Response<GatewayBody>> {
        let path = req.uri().path().to_owned();
        let identity = identity_hint(req.headers())?;
        if req.uri().query().is_some() {
            return Ok(json_response(404, json!({})));
        }
        if req.method() == "GET"
            && path == "/metrics"
            && std::env::var("FASTGENTIC_PLATFORM_METRICS").as_deref() == Ok("1")
        {
            self.admit_attempt()?;
            let Some(bearer) = bearer_token(req.headers()) else {
                return Ok(json_response(401, json!({})));
            };
            let mut response = match timeout(
                EXECUTION_DEADLINE,
                self.host
                    .metrics_bearer(&bearer, identity.as_deref(), |name| {
                        self.admit_identity(name)
                    }),
            )
            .await
            {
                Ok(Ok(metrics)) => json_response(200, json!({"schema":1,"runtime":metrics})),
                Ok(Err(e)) if e == "rate limit exceeded" => json_response(429, json!({})),
                Ok(Err(_)) => json_response(403, json!({})),
                Err(_) => json_response(504, json!({})),
            };
            response.headers_mut().insert(
                "cache-control",
                hyper::header::HeaderValue::from_static("no-store"),
            );
            return Ok(response);
        }
        if req.method() == "GET" && path == "/capabilities" {
            let bearer = bearer_token(req.headers()).ok_or("missing bearer authentication")?;
            self.admit_attempt()?;
            let routes: BTreeMap<String, (String, String)> =
                serde_json::from_value(self.public["routes"].clone())?;
            let public = routes
                .into_iter()
                .map(|(alias, (route, contract))| {
                    (
                        alias,
                        PublicCapability {
                            route,
                            contract,
                            required_scope: None,
                        },
                    )
                })
                .collect();
            return Ok(
                match timeout(
                    EXECUTION_DEADLINE,
                    self.host
                        .discover_bearer(&bearer, identity.as_deref(), &public, |name| {
                            self.admit_identity(name)
                        }),
                )
                .await
                {
                    Ok(Ok(aliases)) => json_response(200, json!({"capabilities": aliases})),
                    Ok(Err(error)) if error == "rate limit exceeded" => {
                        json_response(429, json!({"error":"rate limit exceeded"}))
                    }
                    Ok(Err(_)) => json_response(401, json!({"error":"authentication denied"})),
                    Err(_) => json_response(504, json!({"error":"discovery deadline exceeded"})),
                },
            );
        }
        if req.method() == "GET" {
            let (status, output) = match path.as_str() {
                "/live" => (200, json!({"live":true})),
                "/health" => {
                    let ready = self.health().await;
                    (if ready { 200 } else { 503 }, json!({"ready":ready}))
                }
                _ => (404, json!({})),
            };
            return Ok(json_response(status, output));
        }
        if req.method() != "POST" {
            return Ok(json_response(405, json!({})));
        }
        let bearer = bearer_token(req.headers()).ok_or("missing bearer authentication")?;
        self.admit_attempt()?;
        if req
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(';').next())
            .is_none_or(|t| !t.trim().eq_ignore_ascii_case("application/json"))
        {
            return Ok(json_response(415, json!({})));
        }
        let len = req
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        if !(1..=65536).contains(&len) || req.headers().contains_key("transfer-encoding") {
            return Ok(json_response(413, json!({})));
        }
        let stream_requested = req
            .headers()
            .get("accept")
            .and_then(|value| value.to_str().ok())
            == Some(NDJSON);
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
            return Ok(json_response(400, json!({"error":"invalid request"})));
        }
        let payload: Value = serde_json::from_slice(&body)?;
        let operation = if path == "/presentation-actions" && payload.get("executions").is_some() {
            let Some(query) = fastgentic_host::OfferQuery::parse(&payload) else {
                return Ok(json_response(400, json!({"error":"invalid action query"})));
            };
            HostOperation::PresentationOffers(query)
        } else if matches!(
            path.as_str(),
            "/resume"
                | "/cancel"
                | "/status"
                | "/deliver"
                | "/presentation"
                | "/presentation-action"
                | "/presentation-actions"
                | "/conversation"
                | "/conversation-message"
                | "/conversation-turn"
                | "/execution-state"
                | "/execution-transitions"
        ) {
            let id = text(
                &payload,
                if matches!(
                    path.as_str(),
                    "/conversation" | "/conversation-turn" | "/conversation-message"
                ) {
                    "conversation"
                } else {
                    "execution"
                },
            )?;
            if id.is_empty()
                || id.len() > 160
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            {
                return Err("invalid execution".into());
            }
            match path.as_str() {
                "/cancel" => HostOperation::Cancel {
                    execution: id.into(),
                    revision: payload["revision"].as_u64().ok_or("invalid revision")?,
                },
                "/deliver" => HostOperation::Deliver {
                    execution: id.into(),
                    revision: payload["revision"].as_u64().ok_or("invalid revision")?,
                    subscription: text(&payload, "subscription")?.into(),
                    event_id: text(&payload, "event_id")?.into(),
                    payload: payload
                        .get("payload")
                        .ok_or("missing event payload")?
                        .to_string(),
                },
                "/execution-transitions" => {
                    let query: fastgentic_host::ExecutionTransitionsQuery =
                        serde_json::from_value(payload)?;
                    if !query.valid() {
                        return Ok(json_response(
                            400,
                            json!({"error":"invalid execution history query"}),
                        ));
                    }
                    HostOperation::ExecutionTransitions {
                        execution: query.execution,
                        after: query.after,
                        include_presentation: query.include_presentation,
                    }
                }
                "/execution-state" => {
                    let query: fastgentic_host::ExecutionStateQuery =
                        serde_json::from_value(payload)?;
                    if !query.valid() {
                        return Ok(json_response(
                            400,
                            json!({"error":"invalid execution state query"}),
                        ));
                    }
                    HostOperation::ExecutionState {
                        execution: query.execution,
                        after: query.after,
                    }
                }
                "/conversation-message" => {
                    let query: fastgentic_host::ConversationMessageQuery =
                        serde_json::from_value(payload)?;
                    if query.message().is_none() {
                        return Ok(json_response(
                            400,
                            json!({"error":"invalid conversation message"}),
                        ));
                    }
                    HostOperation::ConversationMessage(query)
                }
                "/conversation" => {
                    let query: fastgentic_host::ConversationQuery =
                        serde_json::from_value(payload)?;
                    if !query.valid() {
                        return Ok(json_response(400, json!({"error":"invalid conversation"})));
                    }
                    HostOperation::Conversation(query)
                }
                "/conversation-turn" => {
                    let query: fastgentic_host::ConversationTurnInput =
                        serde_json::from_value(payload)?;
                    if !query.valid() {
                        return Ok(json_response(
                            400,
                            json!({"error":"invalid conversation turn"}),
                        ));
                    }
                    let Some(route) = self.public["routes"].get(&query.alias) else {
                        return Ok(json_response(404, json!({})));
                    };
                    HostOperation::ConversationTurn {
                        query,
                        route: route[0].as_str().ok_or("missing route")?.into(),
                        contract: route[1].as_str().ok_or("missing contract")?.into(),
                    }
                }
                "/presentation-actions" => {
                    if payload.as_object().is_none_or(|fields| fields.len() != 1) {
                        return Ok(json_response(
                            400,
                            json!({"error":"invalid presentation query"}),
                        ));
                    }
                    HostOperation::PresentationActions {
                        execution: id.into(),
                    }
                }
                "/presentation-action" => {
                    let query: fastgentic_host::PresentationActionQuery =
                        serde_json::from_value(payload)?;
                    if !query.valid() {
                        return Ok(json_response(
                            400,
                            json!({"error":"invalid presentation action"}),
                        ));
                    }
                    HostOperation::PresentationAction(query)
                }
                "/presentation" => HostOperation::Presentation {
                    execution: id.into(),
                },
                "/status" => HostOperation::Status {
                    execution: id.into(),
                },
                _ => HostOperation::Resume {
                    execution: id.into(),
                    expected_revision: payload
                        .get("revision")
                        .map(|value| value.as_u64().ok_or("invalid revision"))
                        .transpose()?,
                },
            }
        } else if let Some(route) = path
            .strip_prefix("/record-page/")
            .and_then(|alias| self.public["routes"].get(alias))
        {
            let Some(after) = payload["after"]
                .as_i64()
                .filter(|value| (0..=9_007_199_254_740_991).contains(value))
            else {
                return Ok(json_response(400, json!({"error":"invalid page cursor"})));
            };
            HostOperation::RecordPage {
                route: route[0].as_str().ok_or("missing route")?.into(),
                contract: route[1].as_str().ok_or("missing contract")?.into(),
                digest: text(&payload, "application_digest")?.into(),
                after,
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
            return Ok(json_response(404, json!({})));
        };
        let deadline = tokio::time::Instant::now() + EXECUTION_DEADLINE;
        match timeout_at(
            deadline,
            self.host
                .dispatch_bearer(&bearer, identity.as_deref(), operation, |name| {
                    self.admit_identity(name)
                }),
        )
        .await
        {
            Err(_) => Ok(json_response(
                504,
                json!({"error":"execution deadline exceeded"}),
            )),
            Ok(Ok(output)) => {
                let receipt = serde_json::from_slice(&output)?;
                if stream_requested && (path == "/resume" || path.starts_with("/invoke/")) {
                    Ok(self.stream_receipts(receipt, bearer, identity, deadline, permit))
                } else {
                    Ok(json_response(200, receipt))
                }
            }
            Ok(Err(error)) if error == "rate limit exceeded" => Err(error.into()),
            _ => Ok(json_response(422, json!({"error":"invocation rejected"}))),
        }
    }

    fn stream_receipts(
        self: Arc<Self>,
        receipt: Value,
        bearer: String,
        identity: Option<String>,
        deadline: tokio::time::Instant,
        permit: OwnedSemaphorePermit,
    ) -> Response<GatewayBody> {
        // Sending the first durable receipt does not wait for the next step.
        // The continuation is polled with the body, holding the admission
        // permit. Dropping the body cancels the pending host call.
        let next = runnable_cursor(&receipt);
        let first = stream::once(async move { receipt_frame(&receipt) });
        let subsequent = stream::unfold(
            (
                self,
                bearer,
                identity,
                next,
                MAX_STREAM_RECEIPTS - 1,
                permit,
            ),
            move |(service, bearer, identity, next, remaining, permit)| async move {
                let (execution, revision) = next.filter(|_| remaining > 0)?;
                let operation = HostOperation::Resume {
                    execution,
                    expected_revision: Some(revision),
                };
                let result = timeout_at(
                    deadline,
                    service
                        .host
                        .dispatch_bearer(&bearer, identity.as_deref(), operation, |name| {
                            service.admit_identity(name)
                        }),
                )
                .await;
                let (value, next) = match result {
                    Ok(Ok(bytes)) => match serde_json::from_slice(&bytes) {
                        Ok(receipt) => {
                            let next = runnable_cursor(&receipt);
                            (receipt, next)
                        }
                        Err(_) => (json!({"error":"invalid execution receipt"}), None),
                    },
                    Err(_) => (json!({"error":"execution deadline exceeded"}), None),
                    Ok(Err(error)) if error == "rate limit exceeded" => {
                        (json!({"error":"rate limit exceeded"}), None)
                    }
                    Ok(Err(_)) => (json!({"error":"invocation rejected"}), None),
                };
                Some((
                    receipt_frame(&value),
                    (service, bearer, identity, next, remaining - 1, permit),
                ))
            },
        );
        Response::builder()
            .status(200)
            .header("content-type", NDJSON)
            .header("cache-control", "no-store")
            .body(StreamBody::new(first.chain(subsequent)).boxed_unsync())
            .expect("static response headers")
    }

    async fn reply(
        self: Arc<Self>,
        r: Request<Incoming>,
    ) -> std::result::Result<Response<GatewayBody>, Infallible> {
        let Ok(permit) = self.concurrency.clone().try_acquire_owned() else {
            return Ok(json_response(429, json!({"error":"busy"})));
        };
        Ok(match self.handle(r, permit).await {
            Ok(response) => response,
            Err(error) => {
                let message = error.to_string();
                if message == "missing bearer authentication" {
                    json_response(401, json!({"error":"authentication required"}))
                } else if message == "rate limit exceeded" {
                    json_response(429, json!({"error":"rate limit exceeded"}))
                } else if message.contains("bearer token") {
                    json_response(401, json!({"error":"authentication denied"}))
                } else {
                    json_response(400, json!({"error":"invalid request"}))
                }
            }
        })
    }
}

async fn serve(
    listener: tokio::net::TcpListener,
    service: Arc<Service>,
    shutdown: impl Future<Output = ()>,
) -> Result<()> {
    let max_connections = service.concurrency.available_permits() * 2;
    let mut connections = JoinSet::new();
    tokio::pin!(shutdown);
    loop {
        let socket = tokio::select! {
            _ = &mut shutdown => break,
            _ = connections.join_next(), if !connections.is_empty() => continue,
            accepted = listener.accept(), if connections.len() < max_connections => accepted?.0,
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
    while connections.join_next().await.is_some() {}
    Ok(())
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
    serve(listener, service, async {
        #[cfg(unix)]
        term.recv().await;
        #[cfg(not(unix))]
        let _ = tokio::signal::ctrl_c().await;
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn required_authorization_cannot_downgrade() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mut public = json!({"files":{},"secret_paths":[],"routes":{}});
        for (name, value) in [
            (
                "deployment.json",
                json!({"authorization_required":true,"routes":{},"identities":{},"trust_roots":{}}),
            ),
            (HEALTH_REQUEST_PATH, json!({"op":"health"})),
            (
                "authorization.json",
                json!({"minimum_revision":1,"public_key":"00".repeat(32),"envelope":{}}),
            ),
        ] {
            let data = serde_json::to_vec(&value).unwrap();
            fs::write(root.join(name), &data).unwrap();
            if name == "authorization.json" {
                assert!(
                    matches!(Service::prepare(root.into()).await,Err(e) if e.to_string()=="untracked authorization profile")
                );
            }
            public["files"][name] = json!(hex::encode(Sha256::digest(&data)));
            fs::write(root.join("ingress.json"), public.to_string()).unwrap();
            if name == HEALTH_REQUEST_PATH {
                let outside = tempfile::tempdir().unwrap();
                assert!(
                    matches!(Service::prepare_with_floor(root.into(),Some(outside.path())).await,Err(e) if e.to_string().contains("policy floor requires an inventoried"))
                );
                assert!(
                    Service::prepare_with_floor(root.into(), Some(root))
                        .await
                        .is_err()
                );
                assert!(
                    matches!(Service::prepare(root.into()).await,Err(e) if e.to_string().contains("authorization profile required"))
                );
            }
        }
        assert!(
            matches!(Service::prepare(root.into()).await,Err(e) if e.to_string()=="invalid authorization profile")
        );
    }
    #[tokio::test]
    async fn optional_identity_profile_requires_inventory_and_production_issuer() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mut public = json!({"files":{},"secret_paths":[],"routes":{}});
        for (name, value) in [
            (
                "deployment.json",
                json!({"routes":{},"identities":{},"trust_roots":{}}),
            ),
            (HEALTH_REQUEST_PATH, json!({"op":"health"})),
            (
                "oidc.json",
                json!({"issuer":"https://127.0.0.2","format":"rauthy","audience":"test","bindings":[{"client":"reader","subject":"alice","tenant":"org","identity":"user","kind":"human"}]}),
            ),
        ] {
            let data = serde_json::to_vec(&value).unwrap();
            fs::write(root.join(name), &data).unwrap();
            if name == "oidc.json" {
                assert!(
                    matches!(Service::prepare(root.into()).await,Err(e) if e.to_string()=="untracked OIDC profile")
                );
            }
            public["files"][name] = json!(hex::encode(Sha256::digest(&data)));
            fs::write(root.join("ingress.json"), public.to_string()).unwrap();
            if name == HEALTH_REQUEST_PATH {
                Service::prepare(root.into()).await.unwrap();
            }
        }
        assert!(
            matches!(Service::prepare(root.into()).await,Err(e) if e.to_string()=="OIDC discovery failed")
        );
        fs::write(root.join("oidc.json"), b"{}").unwrap();
        assert!(
            matches!(Service::prepare(root.into()).await,Err(e) if e.to_string()=="image payload digest mismatch")
        );
    }
    #[test]
    fn bearer_scheme_is_case_insensitive_but_requires_a_bounded_token() {
        let headers = |value: &str| {
            let mut headers = hyper::HeaderMap::new();
            headers.insert("authorization", value.parse().unwrap());
            headers
        };
        assert_eq!(
            bearer_token(&headers("Bearer synthetic-token-123")),
            Some("synthetic-token-123".into())
        );
        assert_eq!(
            bearer_token(&headers("bEaReR synthetic-token-123")),
            Some("synthetic-token-123".into())
        );
        assert!(bearer_token(&headers("Basic synthetic-token-123")).is_none());
        assert!(bearer_token(&headers("Bearer")).is_none());
        assert!(bearer_token(&headers("Bearer a b")).is_none());
    }
}

#[cfg(test)]
mod qualification;

#[cfg(test)]
mod policy_rollout;
