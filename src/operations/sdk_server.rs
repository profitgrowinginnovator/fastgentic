//! Authenticated loopback transport for a packaged SDK profile.
use super::*;
use bytes::Bytes;
use fastgentic_host::{HostOperation, PublicCapability, ResidentHost};
use futures_util::stream;
use http_body_util::{BodyExt, Full, Limited, StreamBody, combinators::UnsyncBoxBody};
use hyper::{
    Request, Response,
    body::{Frame, Incoming},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use sha2::{Digest, Sha256};
use std::{
    convert::Infallible,
    io,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::{OnceCell, Semaphore};
type Body = UnsyncBoxBody<Bytes, io::Error>;

fn body(status: u16, mime: &str, bytes: Vec<u8>) -> Response<Body> {
    Response::builder()
        .status(status)
        .header("content-type", mime)
        .header("cache-control", "no-store")
        .body(
            Full::new(Bytes::from(bytes))
                .map_err(|never| match never {})
                .boxed_unsync(),
        )
        .unwrap()
}
fn reply(status: u16, value: Value) -> Response<Body> {
    body(status, "application/json", value.to_string().into_bytes())
}
// Keep observer operations fixed; caller input cannot select a provider operation.
fn observation_query(path: &str, data: &Value, execution: &str) -> Option<Value> {
    let fields = data.as_object()?;
    let paged = matches!(path, "/history" | "/effects");
    if fields.len() != if paged { 2 } else { 1 }
        || (paged
            && data
                .get("after")
                .is_none_or(|a| !a.is_null() && a.as_str().is_none_or(|s| s.len() > 256)))
    {
        return None;
    }
    Some(json!({"op":match path {
        "/effects" => "inspect_effects",
        "/share-reference" => "share_reference",
        "/history" | "/snapshot" => "observe",
        _ => return None,
    },"execution":execution,"after":data["after"]}))
}

// The local UI receives metadata even when the signed observer has richer grants.
fn redacted_effect_page(data: &Value) -> Option<Value> {
    let revision = data["revision"]
        .as_u64()
        .filter(|r| *r <= 9007199254740991)?;
    let more = data["more"].as_bool()?;
    let rows = data["effects"].as_array()?;
    if rows.len() > 32 || (more && rows.is_empty()) {
        return None;
    }
    let mut effects = Vec::with_capacity(rows.len());
    let mut previous = "";
    for row in rows {
        let text = |key: &str| {
            row[key]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 1024)
        };
        let id = text("id")?;
        if id <= previous {
            return None;
        }
        effects.push(json!({"id":id,"target":text("target")?,"state":text("state")?}));
        previous = id;
    }
    Some(json!({"revision":revision,"more":more,"effects":effects}))
}

fn relative(root: &Path, name: &str) -> Result<PathBuf> {
    let p = Path::new(name);
    if p.as_os_str().is_empty()
        || p.components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err("invalid SDK asset path".into());
    }
    Ok(root.join(p))
}
fn bind_scopes(list: &mut Value, token_scope: &str, listener: &str) -> Result<()> {
    for val in list.as_array_mut().ok_or("missing scope list")? {
        match val.as_str().ok_or("invalid scope")? {
            "$session-token" => *val = json!(token_scope),
            "$guest-listener" => *val = json!(listener),
            s if s.starts_with('$') => return Err("unknown SDK scope binding".into()),
            _ => {}
        }
    }
    Ok(())
}
struct Session {
    actor: String,
    expires: std::time::Instant,
    revoked: AtomicBool,
}
impl Session {
    fn active(&self) -> bool {
        !self.revoked.load(Ordering::Acquire) && self.expires > std::time::Instant::now()
    }
}
type Credentials = std::collections::HashMap<[u8; 32], String>;
fn credentials(file: Option<&Path>, workspace: &Value, default_actor: &str) -> Result<Credentials> {
    let mut result = Credentials::new();
    let Some(path) = file else { return Ok(result) };
    if fs::metadata(path)?.len() > 8192 {
        return Err("principal digest file exceeds budget".into());
    }
    let values = read(path)?;
    let entries = values
        .as_object()
        .filter(|m| !m.is_empty() && m.len() <= 32)
        .ok_or("expected 1 to 32 workspace principals")?;
    for (actor, value) in entries {
        id(actor)?;
        let identity = workspace["identities"]
            .get(actor)
            .ok_or("unknown workspace identity")?;
        if identity.get("actor").and_then(Value::as_str).is_none() || actor == default_actor {
            return Err("invalid additional workspace principal".into());
        }
        let digest: [u8; 32] = hex::decode(value.as_str().ok_or("missing principal digest")?)?
            .try_into()
            .map_err(|_| "invalid principal digest")?;
        if result.insert(digest, actor.clone()).is_some() {
            return Err("duplicate credential digest".into());
        }
    }
    Ok(result)
}

struct Server {
    work: tempfile::TempDir,
    adapter_host: OnceCell<Rc<ResidentHost>>,
    workspace_host: OnceCell<ResidentHost>,
    observation_host: OnceCell<ResidentHost>,
    workforce_host: OnceCell<ResidentHost>,
    web: PathBuf,
    profile: Value,
    guest: u16,
    token: String,
    workspace_identities: Value,
    registry_base: Option<PathBuf>,
    credentials: Credentials,
    sessions: std::cell::RefCell<std::collections::HashMap<[u8; 32], Arc<Session>>>,
    authority: String,
    gate: std::sync::Arc<Semaphore>,
    journal_slots: std::sync::Arc<Semaphore>,
}

impl Server {
    fn prepare(
        source: &Path,
        web: Option<&Path>,
        state: Option<&Path>,
        authority: String,
        principal_digests: Option<&Path>,
    ) -> Result<Self> {
        let source = source.canonicalize()?;
        let profile = read(source.join("profile.json"))?;
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let guest = std::net::TcpListener::bind(("127.0.0.1", 0))?
            .local_addr()?
            .port();
        let mut seed = [0; 32];
        getrandom::fill(&mut seed)?;
        let key = SigningKey::from_bytes(&seed);
        getrandom::fill(&mut seed)?;
        let token = hex::encode(seed);
        let token_scope = format!(
            "http:token-sha256:{}",
            hex::encode(Sha256::digest(token.as_bytes()))
        );
        let mut registry_base = None;
        if let Some(deployment) = profile.get("workspace_deployment") {
            if state.is_some() || profile.get("profiles").is_some() {
                return Err(
                    "existing workspace deployment already owns its routes and state".into(),
                );
            }
            let file = relative(
                &source,
                deployment
                    .as_str()
                    .ok_or("invalid workspace deployment reference")?,
            )?
            .canonicalize()?;
            if !file.starts_with(&source) {
                return Err("workspace deployment escapes profile".into());
            }
            // The signed host validates the original release envelopes and file grants on every call.
            // Existing deployments use absolute local asset paths; preserve the manifest unchanged.
            let workspace = read(&file)?;
            if workspace.get("application_registry").is_some() {
                registry_base = file.parent().map(Path::to_path_buf);
            }
            if workspace["identities"]
                .get(string(&profile, "actor")?)
                .is_none()
            {
                return Err("workspace actor missing".into());
            }
            for binding in workspace["routes"]
                .as_object()
                .ok_or("missing workspace routes")?
                .values()
            {
                for field in ["component", "release"] {
                    if !Path::new(string(binding, field)?).is_absolute() {
                        return Err("existing workspace requires absolute release paths".into());
                    }
                }
            }
            if let Some(value) = profile.get("event_delivery") {
                let names = value
                    .as_array()
                    .filter(|v| !v.is_empty() && v.len() <= 32)
                    .ok_or(
                        "event_delivery requires an array of 1 to 32 public subscription names",
                    )?;
                for name in names {
                    let value = name.as_str().ok_or("invalid public subscription")?;
                    if !(1..=100).contains(&value.len())
                        || !value
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                        || matches!(value, "effects" | "retry")
                    {
                        return Err("invalid public subscription".into());
                    }
                }
            }
            write(root.join("workspace.json"), &workspace)?;
            if let Some(route) = profile.get("workforce_review") {
                let name = route[0].as_str().ok_or("invalid workforce binding")?;
                if route.as_array().map(Vec::len) != Some(3)
                    || !route[2].is_string()
                    || workspace["routes"][name]["infrastructure"] != true
                {
                    return Err("workforce review requires a scoped infrastructure route".into());
                }
                let mut service = workspace;
                service
                    .as_object_mut()
                    .ok_or("invalid workspace")?
                    .remove("execution_store");
                write(root.join("workforce.json"), &service)?;
            }
        } else {
            copy_tree(&source.join("seed"), &root.join("seed"))?;
            let state = state
                .map(Path::to_path_buf)
                .unwrap_or_else(|| root.join("state"));
            fs::create_dir_all(&state)?;
            let state = state.canonicalize()?;
            if fs::read_dir(&state)?.any(|e| {
                e.map_or(true, |e| {
                    !matches!(
                        e.file_name().to_str(),
                        Some("executions.sqlite" | "executions.sqlite-journal")
                    ) || !e.file_type().is_ok_and(|t| t.is_file())
                })
            }) {
                return Err("choose a dedicated SDK execution-state directory".into());
            }
            let listener = format!("tcp:listen:127.0.0.1:{guest}");
            for kind in ["workspace", "adapter", "observation"] {
                let mut cfg = profile["profiles"][kind].clone();
                let mut expiry = u64::MAX;
                for actor in cfg["identities"]
                    .as_object_mut()
                    .ok_or("missing SDK identities")?
                    .values_mut()
                {
                    bind_scopes(&mut actor["scopes"], &token_scope, &listener)?;
                }
                for (name, r) in cfg["routes"].as_object_mut().ok_or("missing SDK routes")? {
                    id(name)?;
                    let component = relative(&source, string(r, "component")?)?.canonicalize()?;
                    if !component.starts_with(&source) {
                        return Err("SDK component escapes its bundle".into());
                    }
                    let mut m = r
                        .as_object_mut()
                        .ok_or("invalid SDK route")?
                        .remove("manifest")
                        .ok_or("missing SDK manifest")?;
                    if m["sha256"] != digest(&component)? {
                        return Err("SDK component digest mismatch".into());
                    }
                    bind_scopes(&mut m["max_grants"], &token_scope, &listener)?;
                    expiry = expiry.min(
                        m["valid_until_unix_ms"]
                            .as_u64()
                            .ok_or("invalid SDK expiry")?,
                    );
                    let msg = serde_json::to_string(&m)?;
                    let envelope = root.join(format!("{kind}-{name}.release.json"));
                    write(
                        &envelope,
                        &json!({"key_id":"session","signature":hex::encode(key.sign(msg.as_bytes()).to_bytes()),"manifest":msg}),
                    )?;
                    r["release"] = json!(envelope);
                    r["component"] = json!(component);
                    if let Some(files) = r.get_mut("files").and_then(Value::as_array_mut) {
                        for f in files {
                            let name = string(f, "path")?;
                            f["path"] = json!(if name == "state" {
                                state.clone()
                            } else {
                                relative(&root.join("seed"), name)?.canonicalize()?
                            });
                        }
                    }
                }
                cfg["trust_roots"] = json!({"session":{"public_key":hex::encode(key.verifying_key().as_bytes()),"revoked":false,"valid_until_unix_ms":expiry}});
                write(root.join(format!("{kind}.json")), &cfg)?;
            }
        }
        write(
            root.join("listen.json"),
            &json!({"listen":format!("127.0.0.1:{guest}")}),
        )?;
        let workspace = read(root.join("workspace.json"))?;
        Ok(Self {
            workspace_identities: workspace["identities"].clone(),
            registry_base,
            adapter_host: OnceCell::new(),
            workspace_host: OnceCell::new(),
            observation_host: OnceCell::new(),
            workforce_host: OnceCell::new(),
            web: web.unwrap_or(&source).canonicalize()?,
            credentials: credentials(principal_digests, &workspace, string(&profile, "actor")?)?,
            profile,
            guest,
            token,
            authority,
            sessions: Default::default(),
            gate: std::sync::Arc::new(Semaphore::new(1)),
            journal_slots: std::sync::Arc::new(Semaphore::new(8)),
            work: tmp,
        })
    }
    fn permits_public(&self, actor: &str, route: &Value) -> bool {
        let Some(parts) = route.as_array() else {
            return false;
        };
        let Some(scopes) = self.workspace_identities[actor]["scopes"].as_array() else {
            return false;
        };
        let [name, contract, extra @ ..] = parts.as_slice() else {
            return false;
        };
        name.as_str()
            .is_some_and(|n| scopes.contains(&json!(format!("invoke:{n}"))))
            && contract.is_string()
            && match extra {
                [] => true,
                [scope] => scope.is_string() && scopes.contains(scope),
                _ => false,
            }
    }

    async fn resident_host<'a>(
        &self,
        configuration: &str,
        resident: &'a OnceCell<ResidentHost>,
    ) -> std::result::Result<&'a ResidentHost, String> {
        resident
            .get_or_try_init(|| async {
                let path = self.work.path().join(format!("{configuration}.json"));
                if let Some(base) = &self.registry_base {
                    ResidentHost::load_relocated(&path, base).await
                } else {
                    ResidentHost::load(&path).await
                }
            })
            .await
    }

    async fn agent(
        &self,
        data: &Value,
        permit: tokio::sync::OwnedSemaphorePermit,
    ) -> Result<Response<Body>> {
        let adapter = tokio::time::timeout(
            Duration::from_secs(100),
            self.adapter_host.get_or_try_init(|| async {
                ResidentHost::load(&self.work.path().join("adapter.json"))
                    .await
                    .map(Rc::new)
            }),
        )
        .await??
        .clone();
        let identity = string(&self.profile, "adapter_identity")?.to_owned();
        let operation = HostOperation::Run {
            route: string(&self.profile, "adapter_route")?.into(),
            contract: string(&self.profile, "adapter_contract")?.into(),
            input: fs::read(self.work.path().join("listen.json"))?,
            idempotency_key: None,
        };
        struct Worker(tokio::task::JoinHandle<()>);
        impl Drop for Worker {
            fn drop(&mut self) {
                self.0.abort();
            }
        }
        let worker = Worker(tokio::task::spawn_local(async move {
            let _ = adapter.dispatch(&identity, operation).await;
        }));
        #[allow(deprecated)] // Use the workspace TLS provider even for the loopback-only client.
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(90))
            .build()?;
        let fetch = async {
            loop {
                if worker.0.is_finished() {
                    return Err("signed streaming adapter exited before binding".into());
                }
                match client
                    .post(format!("http://127.0.0.1:{}/agent", self.guest))
                    .bearer_auth(&self.token)
                    .json(data)
                    .send()
                    .await
                {
                    Ok(resp) => return Ok::<_, Failure>(resp),
                    Err(e) if e.is_connect() => {
                        tokio::time::sleep(Duration::from_millis(100)).await
                    }
                    Err(e) => return Err(e.into()),
                }
            }
        };
        let response = tokio::time::timeout(Duration::from_secs(100), fetch).await??;
        let status = response.status();
        let mime = response
            .headers()
            .get("content-type")
            .cloned()
            .ok_or("missing adapter content type")?;
        let chunks = stream::try_unfold(
            (response, worker, permit, 0usize),
            |(mut response, worker, permit, used)| async move {
                match response.chunk().await.map_err(io::Error::other)? {
                    Some(bytes) if used + bytes.len() <= 262144 => {
                        let size = used + bytes.len();
                        Ok::<_, io::Error>(Some((
                            Frame::data(bytes),
                            (response, worker, permit, size),
                        )))
                    }
                    Some(_) => Err(io::Error::other("stream exceeds budget")),
                    None => Ok(None),
                }
            },
        );
        Ok(Response::builder()
            .status(status)
            .header("content-type", mime)
            .body(StreamBody::new(chunks).boxed_unsync())?)
    }
}

impl Server {
    async fn journal_page(
        &self,
        actor: &str,
        session: Option<&Session>,
        query: &fastgentic_host::ExecutionTransitionsQuery,
    ) -> Result<Value> {
        let _permit =
            tokio::time::timeout(Duration::from_secs(5), self.gate.clone().acquire_owned())
                .await??;
        let host = self
            .resident_host("workspace", &self.workspace_host)
            .await?;
        if !session.is_none_or(Session::active) {
            return Err("journal session expired".into());
        }
        let bytes = host
            .dispatch(
                actor,
                HostOperation::ExecutionTransitions {
                    execution: query.execution.clone(),
                    after: query.after.clone(),
                    include_presentation: query.include_presentation,
                },
            )
            .await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    async fn journal_stream(
        self: Rc<Self>,
        session: Option<Arc<Session>>,
        actor: String,
        mut query: fastgentic_host::ExecutionTransitionsQuery,
    ) -> Result<Response<Body>> {
        if !query.valid() {
            return Ok(reply(400, json!({})));
        }
        let Ok(slot) = self.journal_slots.clone().try_acquire_owned() else {
            return Ok(reply(429, json!({})));
        };
        let first_page = tokio::time::timeout(
            Duration::from_secs(180),
            self.journal_page(&actor, session.as_deref(), &query),
        )
        .await?;
        if !session.as_deref().is_none_or(Session::active) {
            return Ok(reply(401, json!({})));
        }
        let mut page = match first_page {
            Ok(page) => page,
            Err(_) => return Ok(reply(422, json!({"error":"request rejected"}))),
        };
        let (sender, receiver) = tokio::sync::mpsc::channel(1);
        let output_session = session.clone();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(12);
        tokio::task::spawn_local(async move {
            let _slot = slot;
            let produce = async {
                for index in 0..12 {
                    if index > 0 {
                        tokio::time::sleep(Duration::from_millis(400)).await;
                        if !session.as_deref().is_none_or(Session::active) {
                            return Err(io::Error::other("journal session expired"));
                        }
                        page = tokio::time::timeout(
                            Duration::from_secs(10),
                            self.journal_page(&actor, session.as_deref(), &query),
                        )
                        .await
                        .map_err(|_| io::Error::other("journal timeout"))?
                        .map_err(|_| io::Error::other("journal unavailable"))?;
                    }
                    let Ok(buffer) = sender.reserve().await else {
                        break;
                    };
                    if !session.as_deref().is_none_or(Session::active) {
                        return Err(io::Error::other("journal session expired"));
                    }
                    query.after = page["cursor"].as_str().map(str::to_owned);
                    let terminal = page["more"] == false
                        && page["caught_up"] != false
                        && matches!(
                            page["snapshot"]["status"].as_str(),
                            Some("completed" | "failed" | "cancelled")
                        );
                    let mut bytes = serde_json::to_vec(&page).map_err(io::Error::other)?;
                    if bytes.len() >= 262_144 {
                        return Err(io::Error::other("journal page exceeds budget"));
                    }
                    bytes.push(b'\n');
                    buffer.send(Ok(Frame::data(Bytes::from(bytes))));
                    if terminal {
                        break;
                    }
                }
                Ok(())
            };
            tokio::select! {
                _ = sender.closed() => {}
                result = tokio::time::timeout_at(deadline, produce) => match result {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => { let _ = sender.try_send(Err(error)); }
                    Err(_) => { let _ = sender.try_send(Err(io::Error::other("journal window expired"))); }
                }
            }
        });
        let frames = stream::unfold(Some(receiver), move |receiver| {
            let session = output_session.clone();
            async move {
                let mut receiver = receiver?;
                let frame = receiver.recv().await?;
                if tokio::time::Instant::now() >= deadline
                    || !session.as_deref().is_none_or(Session::active)
                {
                    return Some((Err(io::Error::other("journal authorization expired")), None));
                }
                Some((frame, Some(receiver)))
            }
        });
        Ok(Response::builder()
            .status(200)
            .header("content-type", "application/x-ndjson")
            .header("cache-control", "no-store")
            .body(StreamBody::new(frames).boxed_unsync())?)
    }

    async fn handle(self: Rc<Self>, req: Request<Incoming>) -> Result<Response<Body>> {
        let path = req.uri().path().to_owned();
        let wants_journal = path == "/execution-transitions"
            && req
                .headers()
                .get("accept")
                .is_some_and(|value| value == "application/x-ndjson");
        if req.headers().get("host").and_then(|v| v.to_str().ok()) != Some(&self.authority) {
            return Ok(reply(403, json!({})));
        }
        if req.method() == "GET" {
            let (file, mime) = match path.as_str() {
                "/" => ("index.html", "text/html"),
                "/app.js" => ("app.js", "text/javascript"),
                _ => return Ok(reply(404, json!({}))),
            };
            return Ok(body(200, mime, fs::read(self.web.join(file))?));
        }
        let known = [
            "/agent",
            "/local-access-token",
            "/history",
            "/effects",
            "/snapshot",
            "/share-reference",
            "/cancel",
            "/discover",
            "/whoami",
            "/logout",
            "/session",
            "/resume",
            "/presentation",
            "/presentation-action",
            "/presentation-actions",
            "/conversation",
            "/conversation-message",
            "/conversation-turn",
            "/execution-state",
            "/execution-transitions",
        ]
        .contains(&path.as_str())
            || (path == "/deliver" && self.profile["event_delivery"].is_array())
            || (matches!(
                path.as_str(),
                "/workforce/review" | "/workforce/document" | "/workforce/import"
            ) && self.profile.get("workforce_review").is_some())
            || path
                .strip_prefix("/invoke/")
                .or_else(|| path.strip_prefix("/record-page/"))
                .is_some_and(|alias| self.profile["public"].get(alias).is_some());
        if req.method() != "POST"
            || !known
            || req
                .headers()
                .get("origin")
                .is_some_and(|v| v.to_str().ok() != Some(&format!("http://{}", self.authority)))
        {
            return Ok(reply(403, json!({})));
        }
        let idempotency_key = if path.starts_with("/invoke/") {
            let mut values = req.headers().get_all("idempotency-key").iter();
            match values.next() {
                None => None,
                Some(value) => {
                    let Some(key) = value.to_str().ok().filter(|key| {
                        (1..=128).contains(&key.len())
                            && key.bytes().all(|byte| byte.is_ascii_graphic())
                    }) else {
                        return Ok(reply(400, json!({})));
                    };
                    if values.next().is_some() {
                        return Ok(reply(400, json!({})));
                    }
                    Some(key.to_owned())
                }
            }
        } else {
            None
        };
        let expected = Sha256::digest(format!("Bearer {}", self.token).as_bytes());
        let received: [u8; 32] = Sha256::digest(
            req.headers()
                .get("authorization")
                .map(|v| v.as_bytes())
                .unwrap_or_default(),
        )
        .into();
        let default_actor = string(&self.profile, "actor")?;
        let actor = if expected.as_slice() == received {
            default_actor.to_owned()
        } else if path == "/local-access-token"
            && let Some(actor) = self.credentials.get(&received)
        {
            actor.clone()
        } else if path != "/local-access-token"
            && let Some(session) = self
                .sessions
                .borrow()
                .get(&received)
                .filter(|session| session.active())
        {
            session.actor.clone()
        } else {
            return Ok(reply(401, json!({})));
        };
        // The streaming adapter has its own fixed signed identity. It cannot proxy another principal.
        if self.profile.get("workspace_deployment").is_some()
            && matches!(
                path.as_str(),
                "/agent" | "/history" | "/effects" | "/snapshot" | "/share-reference"
            )
        {
            return Ok(reply(404, json!({})));
        }
        if path == "/agent" && actor != default_actor {
            return Ok(reply(403, json!({})));
        }
        if actor != default_actor
            && matches!(
                path.as_str(),
                "/history" | "/effects" | "/snapshot" | "/share-reference"
            )
        {
            return Ok(reply(403, json!({})));
        }
        let Some(length) = req
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<usize>().ok())
        else {
            return Ok(reply(411, json!({})));
        };
        if !(1..=8192).contains(&length)
            || req.headers().contains_key("transfer-encoding")
            || req
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.split(';').next())
                .is_none_or(|v| !v.trim().eq_ignore_ascii_case("application/json"))
        {
            return Ok(reply(400, json!({})));
        }
        let raw = tokio::time::timeout(
            Duration::from_secs(10),
            Limited::new(req.into_body(), 8192).collect(),
        )
        .await?
        .map_err(|_| "invalid request body")?
        .to_bytes();
        let Ok(data) = serde_json::from_slice::<Value>(&raw) else {
            return Ok(reply(400, json!({})));
        };
        if path == "/whoami" || path == "/logout" {
            if data != json!({}) {
                return Ok(reply(400, json!({})));
            }
            if path == "/logout" {
                if let Some(session) = self.sessions.borrow_mut().remove(&received) {
                    session.revoked.store(true, Ordering::Release);
                }
                return Ok(reply(200, json!({})));
            }
            return Ok(reply(200, json!({"identity":actor})));
        }
        if path == "/local-access-token" {
            if data != json!({}) {
                return Ok(reply(400, json!({})));
            }
            let mut sessions = self.sessions.borrow_mut();
            let now = std::time::Instant::now();
            sessions.retain(|_, session| session.expires > now);
            if sessions.len() >= 64 {
                return Ok(reply(429, json!({})));
            }
            let mut bytes = [0; 32];
            getrandom::fill(&mut bytes)?;
            let token = hex::encode(bytes);
            sessions.insert(
                Sha256::digest(format!("Bearer {token}")).into(),
                Arc::new(Session {
                    actor,
                    expires: now + Duration::from_secs(20),
                    revoked: AtomicBool::new(false),
                }),
            );
            return Ok(reply(200, json!({"access_token":token,"expires_in":20})));
        }
        if wants_journal {
            let Ok(query) = serde_json::from_value(data) else {
                return Ok(reply(400, json!({})));
            };
            let session = if expected.as_slice() == received {
                None
            } else {
                let Some(session) = self
                    .sessions
                    .borrow()
                    .get(&received)
                    .cloned()
                    .filter(|session| session.active() && session.actor == actor)
                else {
                    return Ok(reply(401, json!({})));
                };
                Some(session)
            };
            return self.journal_stream(session, actor, query).await;
        }
        let permit =
            match tokio::time::timeout(Duration::from_secs(5), self.gate.clone().acquire_owned())
                .await
            {
                Ok(Ok(p)) => p,
                _ => return Ok(reply(429, json!({}))),
            };
        if path == "/agent" {
            return self.agent(&data, permit).await;
        }
        let actor = actor.as_str();
        if path == "/discover" {
            if data != json!({}) {
                return Ok(reply(400, json!({})));
            }
            let routes = self.profile["public"]
                .as_object()
                .ok_or("missing public routes")?;
            let public = routes
                .iter()
                .filter_map(|(alias, route)| {
                    if !self.permits_public(actor, route) {
                        return None;
                    }
                    Some((
                        alias.clone(),
                        PublicCapability {
                            route: route[0].as_str()?.into(),
                            contract: route[1].as_str()?.into(),
                            required_scope: route[2].as_str().map(str::to_owned),
                        },
                    ))
                })
                .collect();
            let discover = async {
                let host = self
                    .resident_host("workspace", &self.workspace_host)
                    .await?;
                host.discover_as(actor, &public).await
            };
            return Ok(
                match tokio::time::timeout(Duration::from_secs(180), discover).await? {
                    Ok(names) => reply(200, json!({"protocol":1,"capabilities":names})),
                    Err(_) => reply(403, json!({"error":"discovery denied"})),
                },
            );
        }
        if path == "/session" {
            let Some(items) = data["components"].as_array() else {
                return Ok(reply(400, json!({})));
            };
            let valid = |v: &Value| {
                v.as_str()
                    .and_then(|s| s.split_once('@'))
                    .is_some_and(|(n, v)| {
                        n.len() <= 64
                            && n.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
                            && n.bytes().all(|b| b.is_ascii_alphanumeric())
                            && (1..=6).contains(&v.len())
                            && !v.starts_with('0')
                            && v.bytes().all(|b| b.is_ascii_digit())
                    })
            };
            if data
                .as_object()
                .is_none_or(|o| o.len() != 2 || !o.contains_key("protocol"))
                || items.len() > 64
                || !items.iter().all(valid)
            {
                return Ok(reply(400, json!({})));
            }
            if data["protocol"].as_u64() == Some(1)
                && let Some(selected) = self.profile["components"]
                    .as_array()
                    .ok_or("invalid catalogue")?
                    .iter()
                    .find(|v| items.contains(v))
            {
                return Ok(reply(200, json!({"protocol":1,"components":[selected]})));
            }
            return Ok(reply(426, json!({"error":"upgrade required"})));
        }
        let observe = matches!(
            path.as_str(),
            "/history" | "/effects" | "/snapshot" | "/share-reference"
        );
        let mut required_scope = None;
        let (configuration, resident, operation) = if matches!(
            path.as_str(),
            "/workforce/review" | "/workforce/document" | "/workforce/import"
        ) {
            let route = &self.profile["workforce_review"];
            if !self.permits_public(actor, route) {
                return Ok(reply(403, json!({})));
            }
            required_scope = route[2].as_str();
            let input = if path == "/workforce/document" || path == "/workforce/import" {
                let upload = path == "/workforce/import";
                if data.as_object().is_none_or(|o| {
                    o.len() != if upload { 4 } else { 3 }
                        || !["task", "revision", "original"]
                            .iter()
                            .all(|k| o.contains_key(*k))
                        || (upload && !o.contains_key("base64"))
                }) {
                    return Ok(reply(400, json!({})));
                }
                let action = if upload {
                    json!({"op":"import_attested","base64":data["base64"]})
                } else {
                    json!({"op":"download_original"})
                };
                json!({"task":data["task"],"revision":data["revision"],"original":data["original"],"action":action})
            } else {
                data
            };
            (
                "workforce",
                &self.workforce_host,
                HostOperation::Run {
                    route: route[0].as_str().ok_or("missing workforce route")?.into(),
                    contract: route[1]
                        .as_str()
                        .ok_or("missing workforce contract")?
                        .into(),
                    input: json_file_bytes(&input)?,
                    idempotency_key: None,
                },
            )
        } else if let Some(alias) = path.strip_prefix("/record-page/") {
            let route = &self.profile["public"][alias];
            if !self.permits_public(actor, route) {
                return Ok(reply(403, json!({})));
            }
            let (Some(digest), Some(after)) = (
                data["application_digest"].as_str().filter(|digest| {
                    digest.len() == 64
                        && digest
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                }),
                data["after"]
                    .as_i64()
                    .filter(|after| (0..=9_007_199_254_740_991).contains(after)),
            ) else {
                return Ok(reply(400, json!({})));
            };
            required_scope = route[2].as_str();
            (
                "workspace",
                &self.workspace_host,
                HostOperation::RecordPage {
                    route: route[0].as_str().ok_or("missing route")?.into(),
                    contract: route[1].as_str().ok_or("missing contract")?.into(),
                    digest: digest.into(),
                    after,
                },
            )
        } else if let Some(alias) = path.strip_prefix("/invoke/") {
            let route = &self.profile["public"][alias];
            if !self.permits_public(actor, route) {
                return Ok(reply(403, json!({})));
            }
            required_scope = route[2].as_str();
            (
                "workspace",
                &self.workspace_host,
                HostOperation::Run {
                    route: route[0].as_str().ok_or("missing route")?.into(),
                    contract: route[1].as_str().ok_or("missing contract")?.into(),
                    input: json_file_bytes(&data)?,
                    idempotency_key,
                },
            )
        } else {
            let identifier = if matches!(
                path.as_str(),
                "/conversation" | "/conversation-turn" | "/conversation-message"
            ) {
                "conversation"
            } else {
                "execution"
            };
            let Some(execution) = data[identifier].as_str().filter(|s| {
                (1..=160).contains(&s.len())
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            }) else {
                return Ok(reply(400, json!({})));
            };
            let fields = data.as_object().map(|m| m.len()).unwrap_or(0);
            if observe {
                let Some(query) = observation_query(&path, &data, execution) else {
                    return Ok(reply(400, json!({})));
                };
                (
                    "observation",
                    &self.observation_host,
                    HostOperation::Run {
                        route: string(&self.profile, "history_route")?.into(),
                        contract: string(&self.profile, "history_contract")?.into(),
                        input: json_file_bytes(&query)?,
                        idempotency_key: None,
                    },
                )
            } else if path == "/execution-transitions" {
                let query =
                    serde_json::from_value::<fastgentic_host::ExecutionTransitionsQuery>(data);
                let Ok(query) = query else {
                    return Ok(reply(400, json!({})));
                };
                if !query.valid() {
                    return Ok(reply(400, json!({})));
                }
                (
                    "workspace",
                    &self.workspace_host,
                    HostOperation::ExecutionTransitions {
                        execution: query.execution,
                        after: query.after,
                        include_presentation: query.include_presentation,
                    },
                )
            } else if path == "/execution-state" {
                let query = serde_json::from_value::<fastgentic_host::ExecutionStateQuery>(data);
                let Ok(query) = query else {
                    return Ok(reply(400, json!({})));
                };
                if !query.valid() {
                    return Ok(reply(400, json!({})));
                }
                (
                    "workspace",
                    &self.workspace_host,
                    HostOperation::ExecutionState {
                        execution: query.execution,
                        after: query.after,
                    },
                )
            } else if path == "/conversation-message" {
                let Ok(query) =
                    serde_json::from_value::<fastgentic_host::ConversationMessageQuery>(data)
                else {
                    return Ok(reply(400, json!({})));
                };
                if query.message().is_none() {
                    return Ok(reply(400, json!({})));
                }
                (
                    "workspace",
                    &self.workspace_host,
                    HostOperation::ConversationMessage(query),
                )
            } else if path == "/conversation" {
                let Ok(query) = serde_json::from_value::<fastgentic_host::ConversationQuery>(data)
                else {
                    return Ok(reply(400, json!({})));
                };
                if !query.valid() {
                    return Ok(reply(400, json!({})));
                }
                (
                    "workspace",
                    &self.workspace_host,
                    HostOperation::Conversation(query),
                )
            } else if path == "/conversation-turn" {
                let Ok(query) =
                    serde_json::from_value::<fastgentic_host::ConversationTurnInput>(data)
                else {
                    return Ok(reply(400, json!({})));
                };
                if !query.valid() {
                    return Ok(reply(400, json!({})));
                }
                let Some(route) = self.profile["public"].get(&query.alias) else {
                    return Ok(reply(404, json!({})));
                };
                if !self.permits_public(actor, route) {
                    return Ok(reply(403, json!({})));
                }
                required_scope = route[2].as_str();
                (
                    "workspace",
                    &self.workspace_host,
                    HostOperation::ConversationTurn {
                        query,
                        route: route[0].as_str().ok_or("missing route")?.into(),
                        contract: route[1].as_str().ok_or("missing contract")?.into(),
                    },
                )
            } else if path == "/presentation-actions" {
                if fields != 1 {
                    return Ok(reply(400, json!({})));
                }
                (
                    "workspace",
                    &self.workspace_host,
                    HostOperation::PresentationActions {
                        execution: execution.into(),
                    },
                )
            } else if path == "/presentation-action" {
                let Ok(query) =
                    serde_json::from_value::<fastgentic_host::PresentationActionQuery>(data)
                else {
                    return Ok(reply(400, json!({})));
                };
                if !query.valid() {
                    return Ok(reply(400, json!({})));
                }
                (
                    "workspace",
                    &self.workspace_host,
                    HostOperation::PresentationAction(query),
                )
            } else if path == "/deliver" {
                let id = |key: &str| {
                    data[key].as_str().filter(|s| {
                        (1..=100).contains(&s.len())
                            && s.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                    })
                };
                let (Some(subscription), Some(event), Some(revision)) = (
                    id("subscription"),
                    id("event_id"),
                    data["revision"].as_u64().filter(|r| *r <= 9007199254740991),
                ) else {
                    return Ok(reply(400, json!({})));
                };
                if fields != 5
                    || data.get("payload").is_none()
                    || data["payload"].to_string().len() > 12000
                {
                    return Ok(reply(400, json!({})));
                }
                if !self.profile["event_delivery"]
                    .as_array()
                    .is_some_and(|allowed| allowed.contains(&json!(subscription)))
                {
                    return Ok(reply(403, json!({})));
                }
                (
                    "workspace",
                    &self.workspace_host,
                    HostOperation::Deliver {
                        execution: execution.into(),
                        revision,
                        subscription: subscription.into(),
                        event_id: event.into(),
                        payload: {
                            let bytes = json_file_bytes(&data["payload"])?;
                            if bytes.len() > 12000 {
                                return Ok(reply(422, json!({"error":"request rejected"})));
                            }
                            String::from_utf8(bytes)?
                        },
                    },
                )
            } else if path == "/cancel" {
                let Some(rev) = data["revision"]
                    .as_u64()
                    .filter(|r| *r <= 9007199254740991 && fields == 2)
                else {
                    return Ok(reply(400, json!({})));
                };
                (
                    "workspace",
                    &self.workspace_host,
                    HostOperation::Cancel {
                        execution: execution.into(),
                        revision: rev,
                    },
                )
            } else {
                let revision = if path == "/resume" && fields == 2 {
                    let Some(revision) = data["revision"]
                        .as_u64()
                        .filter(|r| *r <= 9_007_199_254_740_991)
                    else {
                        return Ok(reply(400, json!({})));
                    };
                    Some(revision)
                } else if fields == 1 {
                    None
                } else {
                    return Ok(reply(400, json!({})));
                };
                (
                    "workspace",
                    &self.workspace_host,
                    if path == "/presentation" {
                        HostOperation::Presentation {
                            execution: execution.into(),
                        }
                    } else {
                        HostOperation::Resume {
                            execution: execution.into(),
                            expected_revision: revision,
                        }
                    },
                )
            }
        };
        let dispatch = async {
            let host = self.resident_host(configuration, resident).await?;
            host.dispatch_with_scope(actor, operation, required_scope)
                .await
        };
        let output = match tokio::time::timeout(Duration::from_secs(180), dispatch).await? {
            Ok(output) => output,
            Err(message) => {
                let status = if observe {
                    if message.contains("\"code\":\"denied\"") {
                        404
                    } else {
                        503
                    }
                } else if path == "/cancel" && message == "cancel failed Conflict" {
                    409
                } else {
                    422
                };
                return Ok(reply(status, json!({"error":"request rejected"})));
            }
        };
        let mut data: Value = serde_json::from_slice(&output)?;
        if path == "/effects" {
            data = redacted_effect_page(&data).ok_or("invalid effect page")?;
        }
        if path == "/snapshot" {
            data = data["snapshot"].clone();
        }
        if matches!(path.as_str(), "/cancel" | "/deliver") {
            for k in ["output_json", "subscription", "failure"] {
                data[k] = Value::Null;
            }
        }
        Ok(reply(200, data))
    }
}

pub(crate) async fn serve(
    source: &Path,
    port: u16,
    token_file: &Path,
    web: Option<&Path>,
    state: Option<&Path>,
    principal_digests: Option<&Path>,
) -> Result<()> {
    let l = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let authority = l.local_addr()?.to_string();
    let server = Rc::new(Server::prepare(
        source,
        web,
        state,
        authority.clone(),
        principal_digests,
    )?);
    let mut opts = fs::OpenOptions::new();
    opts.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut token = opts.open(token_file)?;
    struct Remove<'a>(&'a Path);
    impl Drop for Remove<'_> {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0);
        }
    }
    let _remove = Remove(token_file);
    token.write_all(server.token.as_bytes())?;
    drop(token);
    println!("http://{authority}");
    let slots = std::sync::Arc::new(Semaphore::new(32));
    let local = tokio::task::LocalSet::new();
    local
        .run_until(async {
            let signal = tokio::signal::ctrl_c();
            tokio::pin!(signal);
            loop {
                let (socket, _) = tokio::select! {_=&mut signal=>break,s=l.accept()=>s?};
                let Ok(slot) = slots.clone().try_acquire_owned() else {
                    continue;
                };
                let server = server.clone();
                tokio::task::spawn_local(async move {
                    let _slot = slot;
                    let handler = service_fn(|req| async {
                        Ok::<_, Infallible>(server.clone().handle(req).await.unwrap_or_else(|_| {
                            reply(503, json!({"error":"SDK transport unavailable"}))
                        }))
                    });
                    let _ = http1::Builder::new()
                        .keep_alive(false)
                        .max_buf_size(32768)
                        .timer(TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(10))
                        .serve_connection(TokioIo::new(socket), handler)
                        .await;
                });
            }
            Ok(())
        })
        .await
}

#[cfg(test)]
mod inspection_tests {
    use super::*;

    #[test]
    fn observer_query_cannot_select_privileged_operations() {
        let input = json!({"execution":"owned","after":null});
        assert_eq!(
            observation_query("/effects", &input, "owned").unwrap()["op"],
            "inspect_effects"
        );
        for input in [
            json!({"execution":"owned"}),
            json!({"execution":"owned","after":0}),
            json!({"execution":"owned","after":null,"op":"cancel"}),
            json!({"execution":"owned","after":"x".repeat(257)}),
        ] {
            assert!(observation_query("/effects", &input, "owned").is_none());
        }
        assert!(observation_query("/cancel", &json!({"execution":"owned"}), "owned").is_none());
    }

    #[test]
    fn effect_response_discards_privileged_fields_and_rejects_bad_pages() {
        let row = json!({"id":"a","target":"sql","state":"receipt", "fields":{"secret":"private"},"input_digest":"private"});
        let result =
            redacted_effect_page(&json!({"revision":1,"more":false,"effects":[row.clone()]}))
                .unwrap();
        assert_eq!(
            result["effects"][0],
            json!({"id":"a","target":"sql","state":"receipt"})
        );
        for page in [
            json!({"revision":1,"more":true,"effects":[]}),
            json!({"revision":1,"more":false,"effects":[row.clone(),row]}),
            json!({"revision":-1,"more":false,"effects":[]}),
        ] {
            assert!(redacted_effect_page(&page).is_none());
        }
    }
}
