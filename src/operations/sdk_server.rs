//! Authenticated loopback transport for a packaged SDK profile.
mod continuations;
mod launch;
mod parent;
mod rehearsal;
mod schedules;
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
// Legacy document reviews use op/action. Tagged workforce commands share
// the route, but service and flow operations must stay off the browser channel.
fn browser_review(data: &Value) -> bool {
    match data.get("work") {
        None => data.is_object(),
        Some(tag) => matches!(
            tag.as_str(),
            Some("screen" | "directory_change" | "list" | "act")
        ),
    }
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
    renewal: Option<[u8; 32]>,
    actor: String,
    expires: std::time::Instant,
    revoked: AtomicBool,
}
impl Session {
    fn active(&self) -> bool {
        !self.revoked.load(Ordering::Acquire) && self.expires > std::time::Instant::now()
    }
}
// A workspace may open several authenticated tabs together. Keep one writer
// and bound the queue within the SDK’s 190-second deadline for a 180-second dispatch.
async fn admit_request(
    gate: Arc<Semaphore>,
    session: Option<&Session>,
    workspace: bool,
) -> std::result::Result<tokio::sync::OwnedSemaphorePermit, u16> {
    let seconds = if workspace && session.is_some() { 9 } else { 5 };
    let result = tokio::time::timeout(Duration::from_secs(seconds), gate.acquire_owned()).await;
    // Logout and expiry can race admission. Never dispatch a stale queued action.
    if session.is_some_and(|s| !s.active()) {
        return Err(401);
    }
    match result {
        Ok(Ok(permit)) => Ok(permit),
        _ => Err(429),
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

const ARTIFACT_MAX: usize = 4 * 1024 * 1024;

fn authorized_artifact(root: &Path, receipt: &Value) -> Option<Response<Body>> {
    if receipt["status"] != "completed" {
        return None;
    }
    let metadata: Value = serde_json::from_str(receipt["output_json"].as_str()?).ok()?;
    artifact_bytes(
        root,
        metadata["digest"].as_str()?,
        Some(usize::try_from(metadata["bytes"].as_u64()?).ok()?),
        metadata["media_type"].as_str()?,
    )
}

// Only deliver a digest selected by the private, signed access capability.
// Reviewed files must have a durable import receipt before release.
fn authorized_revision(root: &Path, receipt: &Value, part: &str) -> Option<Response<Body>> {
    let metadata = completed_output(&serde_json::to_vec(receipt).ok()?)?;
    match part {
        "original" => (),
        "reviewed" if metadata["received"] == true => (),
        _ => return None,
    }
    let mime = match metadata["format"].as_str()? {
        "docx" => DOCX_MEDIA,
        "pmd" => "text/plain",
        _ => return None,
    };
    artifact_bytes(root, metadata[part].as_str()?, None, mime)
}

const DOCX_MEDIA: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
fn verified_publication(root: &Path, digest: &str, expected: Option<usize>) -> Option<Vec<u8>> {
    use std::io::Read;
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return None;
    }
    let candidate = root.join(digest);
    let file = fs::symlink_metadata(&candidate).ok()?;
    let size = usize::try_from(file.len()).ok()?;
    if !file.is_file() || expected.is_some_and(|n| n != size) || !(1..=ARTIFACT_MAX).contains(&size)
    {
        return None;
    }
    let mut bytes = Vec::with_capacity(size);
    fs::File::open(candidate)
        .ok()?
        .take((size + 1) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() != size || hex::encode(Sha256::digest(&bytes)) != digest {
        return None;
    }
    Some(bytes)
}

fn artifact_bytes(
    root: &Path,
    digest: &str,
    expected: Option<usize>,
    media_type: &str,
) -> Option<Response<Body>> {
    let mime = match media_type {
        DOCX_MEDIA => DOCX_MEDIA,
        "image/svg+xml" => "image/svg+xml",
        "application/pdf" => "application/pdf",
        "text/plain" => "text/plain",
        "text/html" => "text/html",
        _ => return None,
    };
    let bytes = verified_publication(root, digest, expected)?;
    let mut response = body(200, mime, bytes);
    response.headers_mut().insert(
        "content-disposition",
        hyper::header::HeaderValue::from_static("attachment"),
    );
    response.headers_mut().insert(
        "x-content-type-options",
        hyper::header::HeaderValue::from_static("nosniff"),
    );
    response.headers_mut().insert(
        "content-security-policy",
        hyper::header::HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    Some(response)
}

const UPLOAD_MAX: usize = 256 * 1024;
const UPLOAD_FILE_LIMIT: usize = 1024;
const UPLOAD_BODY_MAX: usize = UPLOAD_MAX.div_ceil(3) * 4 + 2048;

struct ArtifactUpload {
    revision_mirrors: Vec<PathBuf>,
    root: PathBuf,
    validator: PathBuf,
}

impl ArtifactUpload {
    fn prepare(source: &Path, config: &Value) -> Result<Self> {
        let root = relative(source, string(config, "directory")?)?.canonicalize()?;
        let validator_path = Path::new(string(config, "validator")?);
        let validator = validator_path.canonicalize()?;
        if root == source
            || !root.starts_with(source)
            || !root.is_dir()
            || !validator_path.is_absolute()
            || !validator.is_file()
            || digest(&validator)? != string(config, "validator_sha256")?
        {
            return Err("invalid artifact upload configuration".into());
        }
        let mut revision_mirrors: Vec<PathBuf> = Vec::new();
        if let Some(paths) = config["revision"].get("mirrors") {
            let paths = paths
                .as_array()
                .filter(|v| v.len() <= 4)
                .ok_or("invalid revision mirrors")?;
            for path in paths {
                let path =
                    relative(source, path.as_str().ok_or("invalid mirror")?)?.canonicalize()?;
                if path.parent() != Some(source)
                    || !path.is_dir()
                    || root.starts_with(&path)
                    || revision_mirrors.contains(&path)
                {
                    return Err("invalid revision mirror directory".into());
                }
                revision_mirrors.push(path);
            }
        }
        Ok(Self {
            root,
            validator,
            revision_mirrors,
        })
    }

    async fn stage(
        &self,
        bytes: &[u8],
        assignment: Option<&Value>,
    ) -> std::result::Result<Option<String>, io::Error> {
        use std::io::Write;
        let digest = hex::encode(Sha256::digest(bytes));
        let validate_pmd = match assignment {
            None => true,
            Some(grant) if grant["can_upload"] == true && grant["reviewed"] == digest => {
                match grant["format"].as_str() {
                    Some("docx") => false, // Exact match to a pre-attested file only.
                    Some("pmd") => true,
                    _ => return Ok(None),
                }
            }
            _ => return Ok(None),
        };
        let path = self.root.join(&digest);
        if !path.exists()
            && fs::read_dir(&self.root)?.take(UPLOAD_FILE_LIMIT).count() >= UPLOAD_FILE_LIMIT
        {
            return Err(io::Error::other("artifact staging capacity exhausted"));
        }
        let mut draft = tempfile::NamedTempFile::new_in(&self.root)?;
        draft.write_all(bytes)?;
        if validate_pmd {
            let mut command = tokio::process::Command::new(&self.validator);
            command
                .arg("check")
                .arg(draft.path())
                .env_clear()
                .current_dir(&self.root)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .kill_on_drop(true);
            let status = tokio::time::timeout(Duration::from_secs(15), command.status()).await??;
            if !status.success() {
                return Ok(None);
            }
        }
        Self::install(draft, &path, bytes)?;
        Ok(Some(digest))
    }

    fn publish(root: &Path, digest: &str, bytes: &[u8]) -> io::Result<()> {
        use std::io::Write;
        let path = root.join(digest);
        if !path.exists()
            && fs::read_dir(root)?.take(UPLOAD_FILE_LIMIT).count() >= UPLOAD_FILE_LIMIT
        {
            return Err(io::Error::other("artifact publication capacity exhausted"));
        }
        let mut draft = tempfile::NamedTempFile::new_in(root)?;
        draft.write_all(bytes)?;
        Self::install(draft, &path, bytes)
    }

    fn install(draft: tempfile::NamedTempFile, path: &Path, bytes: &[u8]) -> io::Result<()> {
        use std::io::Read;
        draft.as_file().sync_all()?;
        if let Err(error) = draft.persist_noclobber(path) {
            if error.error.kind() != io::ErrorKind::AlreadyExists {
                return Err(error.error);
            }
            if !fs::symlink_metadata(path)?.is_file() {
                return Err(io::Error::other("invalid staged artifact"));
            }
            let mut existing = Vec::new();
            fs::File::open(path)?
                .take((bytes.len() + 1) as u64)
                .read_to_end(&mut existing)?;
            if existing != bytes {
                return Err(io::Error::other("invalid staged artifact"));
            }
        }
        fs::File::open(
            path.parent()
                .ok_or_else(|| io::Error::other("invalid store"))?,
        )?
        .sync_all()
    }
}

fn completed_output(bytes: &[u8]) -> Option<Value> {
    let result: Value = serde_json::from_slice(bytes).ok()?;
    if result["status"] != "completed" {
        return None;
    }
    serde_json::from_str(result["output_json"].as_str()?).ok()
}

pub(super) fn demo_migrations(profile: &Value) -> Result<Vec<(&Value, u64)>> {
    let Some(value) = profile.get("record_migrations") else {
        return Ok(Vec::new());
    };
    let plans = value
        .as_array()
        .filter(|v| (1..=8).contains(&v.len()))
        .ok_or("invalid demo record migrations")?;
    let mut validated = Vec::with_capacity(plans.len());
    let mut namespaces = std::collections::BTreeSet::new();
    for plan in plans {
        if !namespaces.insert(string(plan, "namespace")?) {
            return Err("duplicate record migration namespace".into());
        }
        if plan["operation"] != json!({"op":"migrate","dry_run":false}) {
            return Err("only record schema migrations are permitted at startup".into());
        }
        let version = plan["history"]
            .as_array()
            .filter(|h| (1..=8).contains(&h.len()))
            .filter(|h| {
                h.iter()
                    .enumerate()
                    .all(|(i, s)| s["version"].as_u64() == Some(i as u64 + 1))
            })
            .map(|h| h.len() as u64)
            .ok_or("invalid demo record history")?;
        validated.push((plan, version));
    }
    Ok(validated)
}

pub(super) fn migration_pin(profile: &Value) -> Result<String> {
    let plans = demo_migrations(profile)?;
    Ok(hex::encode(<sha2::Sha256 as sha2::Digest>::digest(
        match profile.get("rehearsal") {
            Some(plan) => serde_json::to_vec(&("rehearsal-v1", plans, plan))?,
            None => serde_json::to_vec(&plans)?,
        },
    )))
}

// Only the operator of a signed, local demo can initialize record namespaces.
// The provider independently verifies the whole history and exact plan grant.
async fn initialize_demo_records(server: &Server) -> Result<()> {
    let plans = demo_migrations(&server.profile)?;
    if let Some(directory) = server.profile.get("workforce_directory") {
        let actor = string(&server.profile, "actor")?;
        let route = &server.profile["workforce_review"];
        if route[0] != "workforce" || route[2] != "fs:workforce" {
            return Err("missing scoped workforce directory route".into());
        }
        let host = server
            .resident_host("workspace", &server.workspace_host)
            .await?;
        let output = host
            .dispatch_provider(
                actor,
                HostOperation::Run {
                    route: "workforce".into(),
                    contract: route[1]
                        .as_str()
                        .ok_or("missing workforce contract")?
                        .into(),
                    input: serde_json::to_vec(&json!({"work":"initialize","directory":directory}))?,
                    idempotency_key: None,
                },
                "fs:workforce",
            )
            .await
            .map_err(|_| "workforce initialization denied or failed")?;
        let expected = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(serde_json::to_vec(
            directory,
        )?));
        if serde_json::from_slice::<Value>(&output)? != json!({"initialized":expected}) {
            return Err("workforce initialization digest mismatch".into());
        }
    }
    if plans.is_empty() {
        return Ok(());
    }
    let actor = string(&server.profile, "actor")?;
    let host = server
        .resident_host("workspace", &server.workspace_host)
        .await?;
    for (plan, version) in plans {
        let request = HostOperation::Run {
            route: "sql".into(),
            contract: "local.sql@1".into(),
            input: json_file_bytes(&json!({"records":plan,"arguments":{}}))?,
            idempotency_key: None,
        };
        let output = host
            .dispatch_provider(actor, request, "fs:sql")
            .await
            .map_err(|_| "demo record migration denied or failed")?;
        // Direct provider dispatch returns the payload bytes, without a durable execution receipt.
        if serde_json::from_slice::<Value>(&output).ok()
            != Some(json!({"version":version,"pending":0}))
        {
            return Err("demo record migration did not commit the expected version".into());
        }
    }
    Ok(())
}

// The deployment opts a route into one execution per actor and immutable
// assignment. Aliases share the same route. Host authorization, canonical
// input comparison and current release checks apply to both paths.
fn validate_assignments(profile: &Value) -> Result<()> {
    let Some(bindings) = profile.get("assignment_keys") else {
        return Ok(());
    };
    let map = bindings.as_object().ok_or("invalid assignment bindings")?;
    let public = profile["public"]
        .as_object()
        .ok_or("missing public routes")?;
    if map.is_empty() || map.len() > 128 || profile.get("workspace_deployment").is_none() {
        return Err("invalid assignment bindings".into());
    }
    for (route, field) in map {
        id(route)?;
        id(field.as_str().ok_or("invalid assignment key")?)?;
        if !public
            .values()
            .any(|binding| binding[0].as_str() == Some(route))
        {
            return Err("unknown assignment route".into());
        }
    }
    Ok(())
}

fn assignment_key(profile: &Value, route: &str, data: &Value) -> Result<Option<String>> {
    let Some(field) = profile["assignment_keys"].get(route) else {
        return Ok(None);
    };
    let field = field.as_str().ok_or("invalid assignment field")?;
    let value = data[field]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control))
        .ok_or("invalid assignment reference")?;
    Ok(Some(format!(
        "assignment-{}",
        hex::encode(Sha256::digest(value.as_bytes()))
    )))
}

// The resident execution store already holds the exclusive directory lock.
// Require the observer's own authority as well as current workspace access.
fn permits_resident_history(profile: &Value, actor: &str) -> bool {
    if profile["actor"] != actor {
        return false;
    }
    let Some(route) = profile["history_route"].as_str() else {
        return false;
    };
    let observer = &profile["profiles"]["observation"];
    let viewer = &observer["identities"][actor];
    let workspace = &profile["profiles"]["workspace"]["identities"][actor];
    let reader = &observer["routes"][route];
    let manifest = &reader["manifest"];
    let owner = &profile["profiles"]["workspace"];
    let Some(store) = owner["execution_store"]["route"].as_str() else {
        return false;
    };
    let writer = &owner["routes"][store];
    if reader["infrastructure"] != true
        || writer["infrastructure"] != true
        || reader["component"] != writer["component"]
        || manifest["sha256"] != writer["manifest"]["sha256"]
        || reader["files"]
            != json!([{"scope":"fs:history","guest_path":"/data","path":"state","read_only":true}])
        || writer["files"]
            != json!([{"scope":"fs:state","guest_path":"/data","path":"state","read_only":false}])
    {
        return false;
    }
    let Some(grants) = manifest["max_grants"].as_array() else {
        return false;
    };
    viewer["tenant"].is_string()
        && viewer["tenant"] == workspace["tenant"]
        && viewer["tenant"] == manifest["tenant"]
        && viewer["actor"].is_string()
        && viewer["actor"] == workspace["actor"]
        && manifest["contract"] == "local.execution-history@1"
        && manifest["contract"] == profile["history_contract"]
        && manifest["capability"] == "execution-store"
        && manifest["valid_until_unix_ms"]
            .as_u64()
            .is_some_and(|expiry| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .is_ok_and(|now| now.as_millis() < u128::from(expiry))
            })
        && ["execution:observe-own", "fs:history"]
            .iter()
            .all(|scope| grants.contains(&json!(scope)))
        && [viewer, workspace].iter().all(|identity| {
            identity["scopes"].as_array().is_some_and(|scopes| {
                [
                    json!(format!("invoke:{route}")),
                    json!("execution:observe-own"),
                    json!("fs:history"),
                ]
                .iter()
                .all(|grant| scopes.contains(grant))
            })
        })
}

// The packaged adapter and workspace share exclusive state and SQL mounts.
// Keep one owner and reject conflicting policies before signing any route.
fn streaming_workspace(profile: &Value) -> Result<Value> {
    let mut workspace = profile["profiles"]["workspace"].clone();
    let mut adapter = profile["profiles"]["adapter"].clone();
    let take_routes = |cfg: &mut Value| cfg.as_object_mut()?.remove("routes");
    let mut routes = take_routes(&mut workspace).ok_or("missing workspace routes")?;
    let mut shared = take_routes(&mut adapter).ok_or("missing adapter routes")?;
    let name = string(profile, "adapter_route")?;
    let route = shared
        .as_object_mut()
        .and_then(|r| r.remove(name))
        .ok_or("missing streaming route")?;
    if workspace != adapter
        || shared
            .as_object()
            .is_none_or(|r| r.iter().any(|(key, value)| routes.get(key) != Some(value)))
    {
        return Err("incompatible streaming policy or shared route".into());
    }
    let map = routes.as_object_mut().ok_or("invalid workspace routes")?;
    if map.insert(name.into(), route).is_some() {
        return Err("streaming route conflicts with workspace".into());
    }
    workspace["routes"] = routes;
    Ok(workspace)
}

type WorkspacePolicy = Arc<dyn fastgentic_kernel::access::AccessPolicy>;

fn workspace_policy(
    required: bool,
    floor: Option<&Path>,
    source: &Path,
    web: &Path,
    deployment: &Path,
) -> Result<Option<WorkspacePolicy>> {
    match (required, floor) {
        (true, Some(dir)) => {
            let policy =
                fastgentic_events::operator::pinned_workspace(dir, source, web, deployment)?;
            Ok(Some(policy))
        }
        (false, None) => Ok(None),
        _ => Err("governed workspace and operator policy must be configured together".into()),
    }
}

struct Server {
    rehearsal: Option<rehearsal::Board>,
    policy: Option<WorkspacePolicy>,
    continuations: Option<continuations::Continuations>,
    activated: Vec<continuations::Activated>,
    schedules: Option<schedules::Board>,
    work: tempfile::TempDir,
    workspace_host: OnceCell<ResidentHost>,
    observation_host: OnceCell<ResidentHost>,
    web: PathBuf,
    artifact_root: Option<PathBuf>,
    artifact_upload: Option<ArtifactUpload>,
    submissions: tokio::sync::watch::Sender<()>,
    profile: Value,
    guest: u16,
    token: String,
    workspace_identities: Value,
    registry_base: Option<PathBuf>,
    launches: launch::Launches,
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
        floor: Option<&Path>,
    ) -> Result<Self> {
        let source = source.canonicalize()?;
        let profile = read(source.join("profile.json"))?;
        let web = web.unwrap_or(&source).canonicalize()?;
        if floor.is_some() && profile.get("workspace_deployment").is_none() {
            return Err("a pinned operator policy requires a workspace deployment".into());
        }
        validate_assignments(&profile)?;
        let artifact_root = if let Some(config) = profile.get("artifact_read") {
            let folder = relative(&source, string(config, "directory")?)?.canonicalize()?;
            if folder == source || !folder.starts_with(&source) || !folder.is_dir() {
                return Err("invalid private artifact directory".into());
            }
            Some(folder)
        } else {
            None
        };
        let artifact_upload = profile
            .get("artifact_upload")
            .map(|config| ArtifactUpload::prepare(&source, config))
            .transpose()?;
        if let (Some(upload), Some(publications)) = (&artifact_upload, &artifact_root)
            && (upload.root.starts_with(publications)
                || publications.starts_with(&upload.root)
                || upload
                    .revision_mirrors
                    .iter()
                    .any(|folder| publications.starts_with(folder)))
        {
            return Err("artifact staging must be separate from publications".into());
        }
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
            for (kind, mut cfg) in [
                ("workspace", streaming_workspace(&profile)?),
                ("observation", profile["profiles"]["observation"].clone()),
            ] {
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
        let policy = workspace_policy(
            workspace["authorization_required"] == true,
            floor,
            &source,
            &web,
            &root.join("workspace.json"),
        )?;
        let credentials = credentials(principal_digests, &workspace, string(&profile, "actor")?)?;
        Ok(Self {
            rehearsal: rehearsal::Board::prepare(&profile, &source)?,
            activated: continuations::Activated::prepare(&profile, &workspace, &credentials)?,
            continuations: continuations::Continuations::prepare(
                &profile,
                &workspace,
                &credentials,
            )?,
            schedules: schedules::Board::prepare(&source, &profile)?,
            workspace_identities: workspace["identities"].clone(),
            registry_base,
            workspace_host: OnceCell::new(),
            observation_host: OnceCell::new(),
            web,
            policy,
            artifact_root,
            artifact_upload,
            submissions: tokio::sync::watch::channel(()).0,
            launches: Default::default(),
            credentials,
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
                if let Some(policy) = &self.policy {
                    ResidentHost::load_governed(
                        &path,
                        self.registry_base.as_deref(),
                        policy.clone(),
                    )
                    .await
                } else if let Some(base) = &self.registry_base {
                    ResidentHost::load_relocated(&path, base).await
                } else {
                    ResidentHost::load(&path).await
                }
            })
            .await
    }

    async fn upload_artifact(&self, actor: &str, data: Value) -> Result<Response<Body>> {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let identifier = |key| {
            data[key]
                .as_str()
                .filter(|id| !id.is_empty() && id.len() <= 128 && !id.chars().any(char::is_control))
        };
        let (Some(case_id), Some(request_id), Some(encoded)) = (
            identifier("case_id"),
            identifier("request_id"),
            data["content"].as_str(),
        ) else {
            return Ok(reply(400, json!({})));
        };
        let revision = data.get("assigned_revision") == Some(&Value::Bool(true));
        if data
            .as_object()
            .is_none_or(|fields| fields.len() != 3 + usize::from(revision))
            || encoded.len() > UPLOAD_MAX.div_ceil(3) * 4
        {
            return Ok(reply(400, json!({})));
        }
        let Ok(bytes) = STANDARD.decode(encoded) else {
            return Ok(reply(400, json!({})));
        };
        if !(1..=UPLOAD_MAX).contains(&bytes.len()) {
            return Ok(reply(400, json!({})));
        }
        let config = &self.profile["artifact_upload"];
        let config = if revision {
            &config["revision"]
        } else {
            config
        };
        let authorize = &config["authorize"];
        let record = &config["record"];
        if !self.permits_public(actor, authorize) || !self.permits_public(actor, record) {
            return Ok(reply(403, json!({})));
        }
        let host = self
            .resident_host("workspace", &self.workspace_host)
            .await?;
        let run = |route: &Value, input: Value| -> Result<HostOperation> {
            Ok(HostOperation::Run {
                route: route[0]
                    .as_str()
                    .ok_or("invalid artifact upload route")?
                    .into(),
                contract: route[1]
                    .as_str()
                    .ok_or("invalid artifact upload contract")?
                    .into(),
                input: json_file_bytes(&input)?,
                idempotency_key: None,
            })
        };
        let request = json!({"case_id":case_id,"request_id":request_id});
        let authorization = host
            .dispatch_with_scope(actor, run(authorize, request)?, authorize[2].as_str())
            .await
            .ok()
            .and_then(|output| completed_output(&output));
        let Some(principal) = authorization else {
            return Ok(reply(404, json!({"error":"request unavailable"})));
        };
        let (Some(tenant), Some(subject)) =
            (principal["tenant"].as_str(), principal["actor"].as_str())
        else {
            return Ok(reply(404, json!({"error":"request unavailable"})));
        };
        let store = self.artifact_upload.as_ref().ok_or("upload unavailable")?;
        let digest = match store.stage(&bytes, revision.then_some(&principal)).await {
            Ok(Some(digest)) => digest,
            Ok(None) => return Ok(reply(422, json!({"error":"document failed validation"}))),
            Err(_) => return Ok(reply(503, json!({"error":"document storage unavailable"}))),
        };
        // Only pre-attested revisions enter the immutable reader store. The
        // signed record route must still commit before any reader gets a grant.
        if revision
            && self.artifact_root.as_deref().is_none_or(|root| {
                store
                    .revision_mirrors
                    .iter()
                    .map(PathBuf::as_path)
                    .chain([root])
                    .any(|dir| ArtifactUpload::publish(dir, &digest, &bytes).is_err())
            })
        {
            return Ok(reply(
                503,
                json!({"error":"document publication unavailable"}),
            ));
        }
        let field = if revision { "digest" } else { "pmd_sha256" };
        let input = json!({
            "tenant":tenant, "actor":subject, "case_id":case_id, "request_id":request_id,
            (field):&digest, "byte_count":bytes.len()
        });
        let receipt = host
            .dispatch_with_scope(actor, run(record, input)?, record[2].as_str())
            .await
            .ok()
            .and_then(|output| completed_output(&output));
        let expected = json!({(field):digest,"byte_count":bytes.len()});
        if receipt.as_ref() != Some(&expected) {
            return Ok(reply(422, json!({"error":"submission was not recorded"})));
        }
        if !revision {
            self.submissions.send_replace(());
        }
        Ok(reply(200, expected))
    }

    async fn agent(
        self: Rc<Self>,
        data: &Value,
        permit: tokio::sync::OwnedSemaphorePermit,
    ) -> Result<Response<Body>> {
        tokio::time::timeout(
            Duration::from_secs(100),
            self.resident_host("workspace", &self.workspace_host),
        )
        .await??;
        let server = self.clone();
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
            if let Some(host) = server.workspace_host.get() {
                let _ = host.dispatch(&identity, operation).await;
            }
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
    async fn admit(
        &self,
        session: Option<&Session>,
    ) -> std::result::Result<tokio::sync::OwnedSemaphorePermit, u16> {
        admit_request(
            self.gate.clone(),
            session,
            self.profile.get("workspace_deployment").is_some(),
        )
        .await
    }

    async fn journal_page(
        self: &Rc<Self>,
        actor: &str,
        session: Option<&Session>,
        query: &fastgentic_host::ExecutionTransitionsQuery,
        permit: tokio::sync::OwnedSemaphorePermit,
    ) -> Result<Value> {
        self.resident_host("workspace", &self.workspace_host)
            .await?;
        if !session.is_none_or(Session::active) {
            return Err("journal session expired".into());
        }
        let operation = HostOperation::ExecutionTransitions {
            execution: query.execution.clone(),
            after: query.after.clone(),
            include_presentation: query.include_presentation,
        };
        // The stream can close or expire while the guest holds a SQLite
        // lock. Let an admitted read finish under the host deadline, with
        // its permit. The stream independently checks expiry before output.
        let server = self.clone();
        let actor = actor.to_owned();
        let bytes = tokio::task::spawn_local(async move {
            let _permit = permit;
            let host = server.workspace_host.get().ok_or("workspace unavailable")?;
            host.dispatch(&actor, operation).await
        })
        .await??;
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
        // Distinguish capacity and expired sessions from a rejected query.
        let permit = match self.admit(session.as_deref()).await {
            Ok(permit) => permit,
            Err(status) => return Ok(reply(status, json!({}))),
        };
        let first_page = tokio::time::timeout(
            Duration::from_secs(180),
            self.journal_page(&actor, session.as_deref(), &query, permit),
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
                            return Ok(());
                        }
                        page = tokio::time::timeout(Duration::from_secs(10), async {
                            let permit = self
                                .admit(session.as_deref())
                                .await
                                .map_err(|_| "journal admission denied")?;
                            self.journal_page(&actor, session.as_deref(), &query, permit)
                                .await
                        })
                        .await
                        .map_err(|_| io::Error::other("journal timeout"))?
                        .map_err(|_| io::Error::other("journal unavailable"))?;
                    }
                    let Ok(buffer) = sender.reserve().await else {
                        break;
                    };
                    if !session.as_deref().is_none_or(Session::active) {
                        return Ok(());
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
        Ok(Response::builder()
            .status(200)
            .header("content-type", "application/x-ndjson")
            .header("cache-control", "no-store")
            .body(Self::journal_body(receiver, output_session, deadline))?)
    }

    fn journal_body(
        receiver: tokio::sync::mpsc::Receiver<io::Result<Frame<Bytes>>>,
        output_session: Option<Arc<Session>>,
        deadline: tokio::time::Instant,
    ) -> Body {
        let frames = stream::unfold(Some(receiver), move |receiver| {
            let session = output_session.clone();
            async move {
                let mut receiver = receiver?;
                let frame = receiver.recv().await?;
                // A logout or expiry can race a queued frame. Discard it and
                // finish the HTTP body cleanly. A reconnect must authenticate.
                if !session.as_deref().is_none_or(Session::active) {
                    return None;
                }
                if tokio::time::Instant::now() >= deadline {
                    return Some((Err(io::Error::other("journal window expired")), None));
                }
                Some((frame, Some(receiver)))
            }
        });
        StreamBody::new(frames).boxed_unsync()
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
            || (path == "/rehearsal" && self.rehearsal.is_some())
            || (path == "/schedules" && self.schedules.is_some())
            || (path == "/artifact" && self.artifact_root.is_some())
            || (path == "/artifact-upload" && self.artifact_upload.is_some())
            || (path == "/deliver" && self.profile["event_delivery"].is_array())
            || (matches!(
                path.as_str(),
                "/workforce/review" | "/workforce/document" | "/workforce/import"
            ) && self.profile.get("workforce_review").is_some())
            || path
                .strip_prefix("/invoke/")
                .or_else(|| path.strip_prefix("/assignment/"))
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
        let launch = if path == "/local-access-token" {
            self.launches.actor(&received)
        } else {
            None
        };
        let actor = if let Some(actor) = launch.as_ref() {
            actor.clone()
        } else if expected.as_slice() == received {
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
        let body_max = if path == "/artifact-upload" {
            UPLOAD_BODY_MAX
        } else {
            8192
        };
        if !(1..=body_max).contains(&length)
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
            Limited::new(req.into_body(), body_max).collect(),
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
                    if let Some(hash) = session.renewal {
                        self.launches.revoke(&hash);
                    }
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
            let renewal = if launch.is_some() {
                let Some(key) = self.launches.exchange(&received, &actor)? else {
                    return Ok(reply(401, json!({})));
                };
                Some(key)
            } else {
                None
            };
            let mut bytes = [0; 32];
            getrandom::fill(&mut bytes)?;
            let token = hex::encode(bytes);
            sessions.insert(
                Sha256::digest(format!("Bearer {token}")).into(),
                Arc::new(Session {
                    renewal: renewal.as_deref().map(launch::digest),
                    actor,
                    expires: now + Duration::from_secs(20),
                    revoked: AtomicBool::new(false),
                }),
            );
            let mut response = json!({"access_token":token,"expires_in":20});
            if let Some(key) = renewal {
                response["renewal"] = json!(key);
            }
            return Ok(reply(200, response));
        }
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
        if path == "/schedules" {
            let host = self
                .resident_host("workspace", &self.workspace_host)
                .await?;
            if session.as_deref().is_some_and(|s| !s.active()) {
                return Ok(reply(401, json!({})));
            }
            return self
                .schedules
                .as_ref()
                .ok_or("schedule profile missing")?
                .handle(host, &actor, &raw)
                .await;
        }
        if wants_journal {
            let Ok(query) = serde_json::from_value(data) else {
                return Ok(reply(400, json!({})));
            };
            return self.journal_stream(session, actor, query).await;
        }
        if path == "/rehearsal" {
            let (Some(board), Some(auth)) = (&self.rehearsal, session) else {
                return Ok(reply(403, json!({})));
            };
            return board.request(&self, auth, data).await;
        }
        self.dispatch_authenticated(session, actor, path, data, idempotency_key)
            .await
    }

    async fn dispatch_authenticated(
        self: &Rc<Self>,
        session: Option<Arc<Session>>,
        actor: String,
        path: String,
        data: Value,
        idempotency_key: Option<String>,
    ) -> Result<Response<Body>> {
        let permit = match self.admit(session.as_deref()).await {
            Ok(permit) => permit,
            Err(status) => return Ok(reply(status, json!({}))),
        };
        if path == "/agent" {
            return self.clone().agent(&data, permit).await;
        }
        let revision_part = if path == "/artifact" {
            data.get("revision_part")
                .and_then(Value::as_str)
                .map(str::to_owned)
        } else {
            None
        };
        let actor = actor.as_str();
        if path == "/artifact-upload" {
            return match tokio::time::timeout(
                Duration::from_secs(180),
                self.upload_artifact(actor, data),
            )
            .await
            {
                Ok(result) => result,
                Err(_) => Ok(reply(503, json!({"error":"upload unavailable"}))),
            };
        }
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
        let resident_history = self.profile["resident_history"] == true
            && matches!(path.as_str(), "/history" | "/snapshot");
        let mut required_scope = None;
        let workforce = matches!(
            path.as_str(),
            "/workforce/review" | "/workforce/document" | "/workforce/import"
        );
        let (configuration, resident, operation) = if workforce {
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
            } else if browser_review(&data) {
                data
            } else {
                return Ok(reply(403, json!({})));
            };
            (
                "workspace",
                &self.workspace_host,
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
        } else if path == "/artifact" {
            let (route, input) = if let Some(part) = &revision_part {
                if !matches!(part.as_str(), "original" | "reviewed")
                    || data.as_object().is_none_or(|m| m.len() != 3)
                {
                    return Ok(reply(400, json!({})));
                }
                (
                    &self.profile["artifact_upload"]["revision"]["authorize"],
                    json!({"case_id":data["case_id"],"request_id":data["request_id"]}),
                )
            } else {
                (&self.profile["artifact_read"]["route"], data)
            };
            if !self.permits_public(actor, route) {
                return Ok(reply(403, json!({})));
            }
            required_scope = route[2].as_str();
            (
                "workspace",
                &self.workspace_host,
                HostOperation::Run {
                    route: route[0]
                        .as_str()
                        .ok_or("missing artifact authorization route")?
                        .into(),
                    contract: route[1]
                        .as_str()
                        .ok_or("missing artifact authorization contract")?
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
        } else if path == "/presentation-actions" && data.get("executions").is_some() {
            let Some(query) = fastgentic_host::OfferQuery::parse(&data) else {
                return Ok(reply(400, json!({})));
            };
            (
                "workspace",
                &self.workspace_host,
                HostOperation::PresentationOffers(query),
            )
        } else if let Some(alias) = path
            .strip_prefix("/invoke/")
            .or_else(|| path.strip_prefix("/assignment/"))
        {
            let binding = &self.profile["public"][alias];
            if !self.permits_public(actor, binding) {
                return Ok(reply(403, json!({})));
            }
            required_scope = binding[2].as_str();
            let route = binding[0].as_str().ok_or("missing route")?.to_owned();
            let contract = binding[1].as_str().ok_or("missing contract")?.to_owned();
            let Ok(assignment) = assignment_key(&self.profile, &route, &data) else {
                return Ok(reply(400, json!({})));
            };
            let input = json_file_bytes(&data)?;
            let operation = if path.starts_with("/assignment/") {
                if assignment.is_none() {
                    return Ok(reply(403, json!({})));
                }
                HostOperation::Lookup {
                    route,
                    contract,
                    input,
                    idempotency_key: assignment,
                }
            } else {
                HostOperation::Run {
                    route,
                    contract,
                    input,
                    idempotency_key: assignment.or(idempotency_key),
                }
            };
            ("workspace", &self.workspace_host, operation)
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
                if resident_history {
                    if !permits_resident_history(&self.profile, actor) {
                        return Ok(reply(404, json!({})));
                    }
                    required_scope = Some("execution:observe-own");
                    let page = fastgentic_host::ExecutionTransitionsQuery {
                        execution: execution.into(),
                        after: query["after"].as_str().map(str::to_owned),
                        include_presentation: false,
                    };
                    if !page.valid() {
                        return Ok(reply(400, json!({})));
                    }
                    (
                        "workspace",
                        &self.workspace_host,
                        HostOperation::ExecutionTransitions {
                            execution: page.execution,
                            after: page.after,
                            include_presentation: false,
                        },
                    )
                } else {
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
                }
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
            if workforce {
                let scope = required_scope.ok_or("missing workforce scope")?;
                host.dispatch_provider(actor, operation, scope).await
            } else {
                host.dispatch_with_scope(actor, operation, required_scope)
                    .await
            }
        };
        let output = match tokio::time::timeout(Duration::from_secs(180), dispatch).await? {
            Ok(output) => output,
            Err(message) => {
                let status = if observe {
                    if message.contains("\"code\":\"denied\"")
                        || (resident_history
                            && matches!(
                                message.as_str(),
                                "execution unavailable Denied"
                                    | "execution unavailable Unavailable"
                            ))
                    {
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
        if path == "/artifact" {
            return Ok(self
                .artifact_root
                .as_deref()
                .and_then(|root| match revision_part.as_deref() {
                    Some(part) => authorized_revision(root, &data, part),
                    None => authorized_artifact(root, &data),
                })
                .unwrap_or_else(|| reply(404, json!({"error":"artifact unavailable"}))));
        }
        if path == "/effects" {
            data = redacted_effect_page(&data).ok_or("invalid effect page")?;
        }
        if resident_history {
            data = json!({"snapshot":data["snapshot"],"events":data["events"],"cursor":data["cursor"],"more":data["more"],"reset":data["reset"]});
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

const CONNECTIONS: u32 = 32;

async fn drain_connections(slots: &Semaphore) -> Result<()> {
    let _drained = tokio::time::timeout(Duration::from_secs(180), slots.acquire_many(CONNECTIONS))
        .await
        .map_err(|_| "SDK shutdown timed out waiting for active requests")??;
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn shutdown_waits_for_detached_handlers_after_disconnect() {
    let slots = Semaphore::new(CONNECTIONS as usize);
    let connection = Rc::new(slots.acquire().await.unwrap());
    let handler = connection.clone();
    drop(connection);
    let drain = drain_connections(&slots);
    tokio::pin!(drain);
    assert!(futures_util::poll!(&mut drain).is_pending());
    drop(handler);
    assert!(futures_util::poll!(&mut drain).is_ready());
}

pub(super) enum Startup {
    Standalone,
    Parent,
    LocalDemo {
        show: bool,
        no_open: bool,
    },
    InstalledDemo {
        credentials: PathBuf,
        tabs: PathBuf,
        migration_pin: Option<String>,
    },
}

pub(super) async fn serve(
    source: &Path,
    port: u16,
    token_file: &Path,
    web: Option<&Path>,
    state: Option<&Path>,
    principal_digests: Option<&Path>,
    startup: Startup,
) -> Result<()> {
    let l = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let authority = l.local_addr()?.to_string();
    let server = Rc::new(Server::prepare(
        source,
        web,
        state,
        authority.clone(),
        principal_digests,
        std::env::var_os("FASTGENTIC_POLICY_FLOOR")
            .as_deref()
            .map(Path::new),
    )?);
    if server.rehearsal.is_some()
        && !matches!(
            &startup,
            Startup::InstalledDemo {
                migration_pin: Some(_),
                ..
            }
        )
    {
        return Err("rehearsals require a pinned local installation".into());
    }
    if let Startup::InstalledDemo {
        migration_pin: Some(expected),
        ..
    } = &startup
        && migration_pin(&server.profile)? != *expected
    {
        return Err("materialized workspace migrations differ from authenticated plans".into());
    }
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
    let slots = std::sync::Arc::new(Semaphore::new(CONNECTIONS as usize));
    let local = tokio::task::LocalSet::new();
    local
        .run_until(async {
            // Resolve the deployment before issuing one-use launch tickets. Concurrent
            // tabs must not spend their admission or sign-in deadlines on a cold load.
            let interactive = matches!(
                startup,
                Startup::InstalledDemo { .. } | Startup::LocalDemo { .. }
            ) && server.profile.get("workspace_deployment").is_some();
            if interactive
                || server.policy.is_some()
                || server.continuations.is_some()
                || server
                    .schedules
                    .as_ref()
                    .is_some_and(|board| board.runs_locally())
            {
                tokio::time::timeout(
                    Duration::from_secs(600),
                    server.resident_host("workspace", &server.workspace_host),
                )
                .await
                .map_err(|_| "workspace startup timed out")?
                .map_err(|_| "workspace initialization failed")?;
            }
            if interactive {
                tokio::time::timeout(Duration::from_secs(120), initialize_demo_records(&server))
                    .await
                    .map_err(|_| "demo record migration timed out")??;
            }
            if !interactive && !server.activated.is_empty(){return Err("activated starts require an isolated demo workspace".into())}
            for index in 0..server.activated.len(){
                let owner=server.clone();
                tokio::task::spawn_local(async move {
                    if let Some(host)=owner.workspace_host.get() && owner.activated[index].run(host,&owner).await.is_err(){
                        eprintln!("Activated service suspended. Check the enrollment, grants and saved execution.");
                    }
                });
            }
            if let Some(set) = &server.continuations {
                let host = server
                    .workspace_host
                    .get()
                    .ok_or("missing continuation host")?;
                let executions = tokio::time::timeout(
                    Duration::from_secs(120),
                    set.initialize(host, interactive),
                )
                .await
                .map_err(|_| "initial execution timeout")??;
                let owner = server.clone();
                tokio::task::spawn_local(async move {
                    if let (Some(set), Some(host)) =
                        (&owner.continuations, owner.workspace_host.get())
                    {
                        set.run(host, executions).await;
                    }
                });
            }
            if matches!(startup, Startup::Parent) {
                parent::start(server.clone())?;
            }
            println!("http://{authority}");
            let participants = |root: &Path, local: bool| {
                super::demo::participants(
                    &server.profile,
                    &server.workspace_identities,
                    root,
                    local,
                    server
                        .credentials
                        .iter()
                        .map(|(digest, name)| (name.clone(), hex::encode(digest))),
                )
            };
            match startup {
                Startup::LocalDemo { show, no_open } => {
                    let people = if show {
                        participants(source, true)
                    } else {
                        vec![]
                    };
                    let links = if no_open {
                        Default::default()
                    } else {
                        server.launches.create(&people)?
                    };
                    let url = format!("http://{authority}");
                    tokio::task::spawn_local(async move {
                        super::demo::open_participants(&url, &people, &links, no_open).await;
                    });
                }
                Startup::InstalledDemo {
                    credentials, tabs, ..
                } if super::demo::validate_private_dir(&tabs).is_ok() => {
                    let people = participants(&credentials, false);
                    let links = server.launches.create(&people)?;
                    super::demo::atomic(&tabs.join("links.json"), &serde_json::to_vec(&links)?)?;
                }
                _ => {}
            }
            // Build the resident workspace independently of any one HTTP
            // request. A slow cold load must survive client timeouts, without
            // starting a business operation or extending its deadline.
            if server.profile.get("workspace_deployment").is_some() {
                let startup = server.clone();
                tokio::task::spawn_local(async move {
                    let load = startup.resident_host("workspace", &startup.workspace_host);
                    if !matches!(
                        tokio::time::timeout(Duration::from_secs(600), load).await,
                        Ok(Ok(_))
                    ) {
                        eprintln!("workspace initialization failed or timed out");
                    } else if let (Some(board), Some(host)) =
                        (&startup.schedules, startup.workspace_host.get())
                    {
                        board.run(host).await;
                    }
                });
            }
            let signal = tokio::signal::ctrl_c();
            tokio::pin!(signal);
            loop {
                let (socket, _) = tokio::select! {_=&mut signal=>break,s=l.accept()=>s?};
                let Ok(slot) = slots.clone().try_acquire_owned() else {
                    continue;
                };
                let server = server.clone();
                tokio::task::spawn_local(async move {
                    // Navigating away may drop Hyper's service future during a
                    // guest journal transaction. Keep the connection budget
                    // and dispatch alive through the bounded operation. Explicit
                    // business cancellation still goes through the host.
                    let slot = Rc::new(slot);
                    let handler = service_fn(move |req| {
                        let server = server.clone();
                        let slot = slot.clone();
                        async move {
                            let response = tokio::task::spawn_local(async move {
                                let _slot = slot;
                                server.handle(req).await
                            })
                            .await;
                            Ok::<_, Infallible>(match response {
                                Ok(Ok(response)) => response,
                                _ => reply(503, json!({"error":"SDK transport unavailable"})),
                            })
                        }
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
            // A closed browser may still have a detached journal write. Keep
            // the LocalSet alive until the last connection and handler exit.
            drop(l);
            drain_connections(&slots).await
        })
        .await
}

#[cfg(test)]
mod inspection_tests {
    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn five_workspace_sessions_survive_a_busy_start() {
        let gate = Arc::new(Semaphore::new(1));
        let startup = gate.clone().acquire_owned().await.unwrap();
        let tabs = (0..5).map(|n| {
            let gate = gate.clone();
            async move {
                let session = Session {
                    actor: n.to_string(),
                    renewal: None,
                    expires: std::time::Instant::now() + Duration::from_secs(20),
                    revoked: AtomicBool::new(false),
                };
                let _permit = admit_request(gate.clone(), Some(&session), true)
                    .await
                    .unwrap();
                assert_eq!(gate.available_permits(), 0);
                tokio::task::yield_now().await;
            }
        });
        let release = async {
            tokio::time::sleep(Duration::from_secs(6)).await;
            drop(startup);
        };
        let (_, _, ordinary) = tokio::join!(
            release,
            futures_util::future::join_all(tabs),
            admit_request(gate.clone(), None, false)
        );
        assert_eq!(ordinary.unwrap_err(), 429);
        assert_eq!(gate.available_permits(), 1);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn workspace_admission_serializes_tabs_and_rechecks_logout() {
        let gate = Arc::new(Semaphore::new(1));
        let held = gate.clone().acquire_owned().await.unwrap();
        let session = Session {
            actor: "reader".into(),
            renewal: None,
            expires: std::time::Instant::now() + Duration::from_secs(20),
            revoked: AtomicBool::new(false),
        };
        let waiting = admit_request(gate.clone(), Some(&session), true);
        tokio::pin!(waiting);
        assert!(futures_util::poll!(&mut waiting).is_pending());
        session.revoked.store(true, Ordering::Release);
        drop(held);
        assert_eq!(waiting.await.unwrap_err(), 401);
        assert_eq!(gate.available_permits(), 1);
        let expired = Session {
            expires: std::time::Instant::now(),
            revoked: AtomicBool::new(false),
            actor: "reader".into(),
            renewal: None,
        };
        assert_eq!(
            admit_request(gate.clone(), Some(&expired), true)
                .await
                .unwrap_err(),
            401
        );
        let active = Session {
            expires: std::time::Instant::now() + Duration::from_secs(20),
            ..expired
        };
        let permit = admit_request(gate.clone(), Some(&active), true)
            .await
            .unwrap();
        assert_eq!(gate.available_permits(), 0);
        drop(permit);
        gate.close();
        assert_eq!(admit_request(gate, None, false).await.unwrap_err(), 429);
    }

    #[test]
    fn review_transport_excludes_service_commands() {
        for work in ["screen", "directory_change", "list", "act"] {
            assert!(browser_review(&json!({"work":work})));
        }
        assert!(browser_review(&json!({"op":"list_tasks"})));
        assert!(browser_review(&json!({"action":{"op":"open"}})));
        for work in [
            "initialize",
            "activation",
            "check_activation",
            "observe_activation",
            "start",
            "collect",
            "advice",
            "next_advice",
            "prepare_advice",
            "reconcile_advice",
            "unknown",
        ] {
            assert!(!browser_review(&json!({"work":work,"op":"list_tasks"})));
        }
        assert!(!browser_review(&json!({"work":null})));
        assert!(!browser_review(&json!([])));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn workspace_authorization_restricts_resident_event_scopes() {
        let root = tempfile::tempdir().unwrap();
        let floor = tempfile::tempdir().unwrap();
        let source = root.path();
        let dir = floor.path();
        write(
            source.join("profile.json"),
            &json!({
                "actor":"operator","workspace_deployment":"deployment.json","public":{}
            }),
        )
        .unwrap();
        write(
            source.join("deployment.json"),
            &json!({
                "authorization_required":true,"trust_roots":{},"routes":{},
                "identities":{"operator":{"tenant":"local","actor":"auditor",
                    "scopes":["events:inspect:journeys","events:replay:journeys"]}}
            }),
        )
        .unwrap();
        let mut seed = [0; 32];
        getrandom::fill(&mut seed).unwrap();
        let key = SigningKey::from_bytes(&seed);
        let public = hex::encode(key.verifying_key().as_bytes());
        let document=json!({"schema":1,"revision":1,"expires":4102444800u64,
            "actors":[{"id":"auditor","tenant":"local","kind":"service","roles":["audit"]}],
            "resources":[{"operation":"event","tenant":"local","target":"events:inspect:journeys","class":"events","owner":"auditor"}],
            "policies":["permit(principal,action,resource);"]
        }).to_string();
        let signature = hex::encode(
            key.sign(&[b"fastgentic.policy.v1\0".as_slice(), document.as_bytes()].concat())
                .to_bytes(),
        );
        write(dir.join("authorization.json"),&json!({
            "minimum_revision":1,"public_key":public,"envelope":{"document":document,"signature":signature}
        })).unwrap();
        let pin = fastgentic_kernel::artifact::digest(document.as_bytes());
        write(
            dir.join("current.json"),
            &json!({
                "schema":1,"revision":1,"digest":pin,"public_key":public
            }),
        )
        .unwrap();
        let prepare =
            |selection| Server::prepare(source, None, None, "127.0.0.1:1".into(), None, selection);
        assert!(prepare(None).is_err());
        let server = prepare(Some(dir)).unwrap();
        let host = server
            .resident_host("workspace", &server.workspace_host)
            .await
            .unwrap();
        assert_eq!(
            host.authorize_event("operator", "local", "events:inspect:journeys")
                .await
                .unwrap(),
            "auditor"
        );
        assert!(
            host.authorize_event("operator", "local", "events:replay:journeys")
                .await
                .is_err()
        );
        // A valid observation with no available gateway must not look like
        // an invalid query. Release its stream slot even on admission failure.
        let server = Rc::new(server);
        let slots = server.journal_slots.available_permits();
        server.gate.close();
        let query = fastgentic_host::ExecutionTransitionsQuery {
            execution: "pending".into(),
            after: None,
            include_presentation: true,
        };
        let response = server
            .clone()
            .journal_stream(None, "operator".into(), query)
            .await
            .unwrap();
        assert_eq!(response.status(), 429);
        assert_eq!(server.journal_slots.available_permits(), slots);
        fs::write(dir.join("current.json"), b"{}").unwrap();
        assert!(prepare(Some(dir)).is_err());
    }

    #[test]
    fn workspace_authorization_never_falls_back() {
        let workspace = tempfile::tempdir().unwrap();
        let floor = tempfile::tempdir().unwrap();
        let root = workspace.path();
        assert!(
            workspace_policy(false, None, root, root, root)
                .unwrap()
                .is_none()
        );
        assert!(workspace_policy(true, None, root, root, root).is_err());
        assert!(workspace_policy(false, Some(floor.path()), root, root, root).is_err());
        assert!(workspace_policy(true, Some(floor.path()), root, root, root).is_err());
    }

    #[tokio::test]
    async fn logout_discards_queued_journal_frame_and_closes_body() {
        let session = Arc::new(Session {
            renewal: None,
            actor: "observer".into(),
            expires: std::time::Instant::now() + Duration::from_secs(60),
            revoked: AtomicBool::new(false),
        });
        let (sender, receiver) = tokio::sync::mpsc::channel(1);
        let mut body = Server::journal_body(
            receiver,
            Some(session.clone()),
            tokio::time::Instant::now() + Duration::from_secs(12),
        );
        sender
            .try_send(Ok(Frame::data(Bytes::from_static(b"first"))))
            .unwrap();
        let first = body.frame().await.unwrap().unwrap().into_data().unwrap();
        assert_eq!(first, "first");
        sender
            .try_send(Ok(Frame::data(Bytes::from_static(b"private"))))
            .unwrap();
        session.revoked.store(true, Ordering::Release);
        assert!(body.frame().await.is_none());
        assert!(sender.is_closed());
    }

    #[test]
    fn demo_startup_accepts_only_bounded_unique_schema_migrations() {
        assert!(demo_migrations(&json!({})).unwrap().is_empty());
        let plan = json!({"namespace":"files","history":[{"version":1}],
            "operation":{"op":"migrate","dry_run":false}});
        let profile = json!({"record_migrations":[plan]});
        assert_eq!(demo_migrations(&profile).unwrap()[0].1, 1);
        assert_ne!(
            migration_pin(&profile).unwrap(),
            migration_pin(&json!({})).unwrap()
        );
        let mut changed = profile.clone();
        changed["record_migrations"][0]["namespace"] = json!("redirect");
        assert_ne!(
            migration_pin(&profile).unwrap(),
            migration_pin(&changed).unwrap()
        );
        for invalid in [json!([]), json!([plan, plan]), json!(vec![plan.clone(); 9])] {
            assert!(demo_migrations(&json!({"record_migrations":invalid})).is_err());
        }
        for history in [
            json!([{"version":2}]),
            json!([{"version":1},{"version":1}]),
            json!([{},{"version":2}]),
        ] {
            let mut bad = profile.clone();
            bad["record_migrations"][0]["history"] = history;
            assert!(demo_migrations(&bad).is_err());
        }
        for op in [
            json!({"op":"transaction","changes":[]}),
            json!({"op":"migrate","dry_run":true}),
            json!({"op":"migrate","dry_run":false,"sql":"unexpected"}),
        ] {
            let mut bad = profile.clone();
            bad["record_migrations"][0]["operation"] = op;
            assert!(demo_migrations(&bad).is_err());
        }
    }

    #[test]
    fn resident_history_requires_both_profiles_and_same_store() {
        let profile: Value = serde_json::from_str(include_str!(
            "../../examples/embedded-react/release/profile.json"
        ))
        .unwrap();
        assert!(permits_resident_history(&profile, "noc"));
        assert!(!permits_resident_history(&profile, "visitor"));
        for (pointer, replacement) in [
            (
                "/profiles/observation/identities/noc/tenant",
                json!("other"),
            ),
            ("/profiles/observation/identities/noc/actor", json!("other")),
            ("/profiles/observation/identities/noc/scopes", json!([])),
            ("/profiles/workspace/identities/noc/scopes", json!([])),
            (
                "/profiles/observation/routes/history/manifest/valid_until_unix_ms",
                json!(1),
            ),
            (
                "/profiles/observation/routes/history/manifest/max_grants",
                json!([]),
            ),
            (
                "/profiles/observation/routes/history/files/0/read_only",
                json!(false),
            ),
            (
                "/profiles/workspace/routes/state/files/0/path",
                json!("other"),
            ),
            (
                "/profiles/workspace/routes/state/component",
                json!("other.wasm"),
            ),
        ] {
            let mut broken = profile.clone();
            *broken.pointer_mut(pointer).unwrap() = replacement;
            assert!(!permits_resident_history(&broken, "noc"), "{pointer}");
        }
    }

    #[test]
    fn streaming_requires_identical_policy_and_shared_routes() {
        let profile: Value = serde_json::from_str(include_str!(
            "../../examples/embedded-react/release/profile.json"
        ))
        .unwrap();
        let merged = streaming_workspace(&profile).unwrap();
        let name = profile["adapter_route"].as_str().unwrap();
        assert_eq!(
            merged["routes"][name],
            profile["profiles"]["adapter"]["routes"][name]
        );
        for field in [
            "execution_store",
            "identities",
            "resource_policy",
            "execution_limits",
        ] {
            let mut broken = profile.clone();
            broken["profiles"]["adapter"][field] = Value::Null;
            assert!(streaming_workspace(&broken).is_err());
        }
        let mut broken = profile.clone();
        broken["profiles"]["adapter"]["routes"]["sql"] = Value::Null;
        assert!(streaming_workspace(&broken).is_err());
        broken = profile.clone();
        broken["profiles"]["workspace"]["routes"][name] = json!({});
        assert!(streaming_workspace(&broken).is_err());
    }

    #[test]
    fn artifact_delivery_requires_verified_bounded_publication_bytes() {
        let root = tempfile::tempdir().unwrap();
        let bytes = b"immutable PMD bytes";
        let digest = hex::encode(Sha256::digest(bytes));
        fs::write(root.path().join(&digest), bytes).unwrap();

        let receipt = |status: &str, digest: &str, size: usize, media_type: &str| {
            json!({"status": status, "output_json": json!({
                "digest": digest, "bytes": size, "media_type": media_type
            }).to_string()})
        };
        let good = receipt("completed", &digest, bytes.len(), "text/plain");
        let response = authorized_artifact(root.path(), &good).unwrap();
        assert_eq!(response.headers()["content-disposition"], "attachment");
        assert_eq!(response.headers()["cache-control"], "no-store");
        for bad in [
            receipt("failed", &digest, bytes.len(), "text/plain"),
            receipt("completed", "../outside", bytes.len(), "text/plain"),
            receipt("completed", &digest, bytes.len() - 1, "text/plain"),
            receipt("completed", &digest, ARTIFACT_MAX + 1, "text/plain"),
            receipt("completed", &digest, bytes.len(), "application/javascript"),
        ] {
            assert!(authorized_artifact(root.path(), &bad).is_none());
        }
        fs::write(root.path().join(&digest), vec![0; bytes.len()]).unwrap();
        assert!(authorized_artifact(root.path(), &good).is_none());
    }

    #[tokio::test]
    async fn assigned_revision_requires_exact_bytes_and_current_grant() {
        let root = tempfile::tempdir().unwrap();
        let store = ArtifactUpload {
            revision_mirrors: vec![],
            root: root.path().into(),
            validator: root.path().join("not-a-validator"),
        };
        let bytes = b"synthetic pre-attested bytes";
        let digest = hex::encode(Sha256::digest(bytes));
        let mut grant =
            json!({"can_upload":true,"reviewed":digest,"format":"docx","received":false});
        assert!(store.stage(b"other", Some(&grant)).await.unwrap().is_none());
        grant["can_upload"] = json!(false);
        assert!(store.stage(bytes, Some(&grant)).await.unwrap().is_none());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
        grant["can_upload"] = json!(true);
        assert_eq!(
            store.stage(bytes, Some(&grant)).await.unwrap(),
            Some(digest)
        );
        let receipt = |value: &Value| json!({"status":"completed","output_json":value.to_string()});
        assert!(authorized_revision(root.path(), &receipt(&grant), "reviewed").is_none());
        let published = tempfile::tempdir().unwrap();
        let hash = grant["reviewed"].as_str().unwrap();
        ArtifactUpload::publish(published.path(), hash, bytes).unwrap();
        ArtifactUpload::publish(published.path(), hash, bytes).unwrap();
        fs::write(published.path().join(hash), b"corrupted").unwrap();
        assert!(ArtifactUpload::publish(published.path(), hash, bytes).is_err());
        grant["received"] = json!(true);
        assert_eq!(
            authorized_revision(root.path(), &receipt(&grant), "reviewed")
                .unwrap()
                .headers()["content-type"],
            DOCX_MEDIA
        );
        assert!(authorized_revision(root.path(), &receipt(&grant), "../").is_none());
        grant["format"] = json!("pmd");
        assert!(store.stage(bytes, Some(&grant)).await.is_err());
        grant["format"] = json!("unknown");
        assert!(store.stage(bytes, Some(&grant)).await.unwrap().is_none());
    }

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

#[cfg(test)]
mod assignment_tests {
    use super::*;
    #[test]
    fn assignments_are_opt_in_and_bound_to_an_immutable_reference() {
        let mut profile = json!({"workspace_deployment":"workspace.json","public":{"app.read":["read","app.read@1"]}});
        let data = json!({"record":"007","revision":1});
        assert!(assignment_key(&profile, "read", &data).unwrap().is_none());
        profile["assignment_keys"] = json!({"read":"record"});
        validate_assignments(&profile).unwrap();
        let key = assignment_key(&profile, "read", &data).unwrap().unwrap();
        assert_eq!(
            Some(key.clone()),
            assignment_key(&profile, "read", &json!({"record":"007","revision":2})).unwrap()
        );
        assert_ne!(
            Some(key),
            assignment_key(&profile, "read", &json!({"record":"008"})).unwrap()
        );
        for bad in [
            json!(null),
            json!(""),
            json!(true),
            json!(1),
            json!("x".repeat(257)),
        ] {
            assert!(assignment_key(&profile, "read", &json!({"record":bad})).is_err());
        }
        profile["assignment_keys"] = json!({"missing":"field"});
        assert!(validate_assignments(&profile).is_err());
    }
}

#[cfg(test)]
mod migration_startup {
    use super::*;

    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires the audited P3 SQLite guest and loopback"]
    async fn installed_gateway_withholds_invitations_until_migrations_commit() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let tabs = base.join("tabs");
        let credentials = base.join("credentials");
        let data = base.join("data");
        for dir in [&tabs, &credentials, &data] {
            super::super::demo::private_dir(dir).unwrap();
        }
        let code = "b".repeat(64);
        super::super::demo::atomic(&credentials.join("reader"), code.as_bytes()).unwrap();
        let principal = base.join("users.json");
        write(
            &principal,
            &json!({"reader":hex::encode(Sha256::digest(format!("Bearer {code}")))}),
        )
        .unwrap();
        // Fixed canonical plan bytes also check compatibility with old grants.
        let canonical = r#"{"namespace":"items","history":[{"version":1,"entities":{"item":{"fields":{"name":"text"},"unique":[],"indexes":[],"references":{},"invariant":null}}}],"operation":{"op":"migrate","dry_run":false}}"#;
        let grant = format!("sql:plan:{}", hex::encode(Sha256::digest(canonical)));
        let plan: Value = serde_json::from_str(canonical).unwrap();
        let second = canonical.replace(r#""items""#, r#""catalog""#);
        let second_grant = format!("sql:plan:{}", hex::encode(Sha256::digest(&second)));
        let second_plan: Value = serde_json::from_str(&second).unwrap();
        let profile = json!({"actor":"operator","workspace_deployment":"deployment.json","record_migrations":[plan, second_plan]});
        let pin = migration_pin(&profile).unwrap();
        write(base.join("profile.json"), &profile).unwrap();
        let guest = Path::new("target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm")
            .canonicalize()
            .unwrap();
        let digest = hex::encode(Sha256::digest(fs::read(&guest).unwrap()));
        assert_eq!(
            digest,
            "a8e7f74d599377f00b7a69651d115b0572b0c77991bc18bda2b1fc7381c17189"
        );
        let key = SigningKey::from_bytes(&[63; 32]);
        let expires = 4102444800000u64;
        let release = base.join("sql.release");
        let manifest=json!({"schema":1,"abi":"fastgentic:runtime/application@0.1.0","sha256":digest,"tenant":"acme","capability":"sql","contract":"local.sql@1","max_grants":["fs:sql",grant,second_grant],"valid_until_unix_ms":expires}).to_string();
        write(&release,&json!({"key_id":"test","signature":hex::encode(key.sign(manifest.as_bytes()).to_bytes()),"manifest":manifest})).unwrap();
        let mut deployment = json!({
           "trust_roots":{"test":{"public_key":hex::encode(key.verifying_key().as_bytes()),"valid_until_unix_ms":expires,"revoked":false}},
           "identities":{"operator":{"tenant":"acme","actor":"operator","scopes":["invoke:sql","fs:sql"]},
              "reader":{"tenant":"acme","actor":"reader","scopes":[]}},
           "routes":{"sql":{"component":guest,"release":release,"infrastructure":true,"files":[{"scope":"fs:sql","guest_path":"/data","path":data,"read_only":false}]}}
        });
        let token = base.join("token");
        let links = tabs.join("links.json");
        let start = |expected| {
            serve(
                &base,
                0,
                &token,
                None,
                None,
                Some(&principal),
                Startup::InstalledDemo {
                    credentials: credentials.clone(),
                    tabs: tabs.clone(),
                    migration_pin: Some(expected),
                },
            )
        };
        write(base.join("deployment.json"), &deployment).unwrap();
        let mismatch = start("0".repeat(64)).await.unwrap_err();
        assert!(
            mismatch
                .to_string()
                .contains("differ from authenticated plans")
        );
        assert!(!links.exists() && !token.exists());
        let denied = start(pin.clone()).await.unwrap_err();
        assert!(denied.to_string().contains("migration denied"), "{denied}");
        assert!(!links.exists() && !token.exists());
        deployment["identities"]["operator"]["scopes"]
            .as_array_mut()
            .unwrap()
            .push(json!(grant));
        write(base.join("deployment.json"), &deployment).unwrap();
        // Allow only the first namespace. Its migration commits, but the
        // gateway must not admit a participant to a partially upgraded store.
        let partial = start(pin.clone()).await.unwrap_err();
        assert!(
            partial.to_string().contains("migration denied"),
            "{partial}"
        );
        assert!(!links.exists() && !token.exists());
        {
            let db = rusqlite::Connection::open_with_flags(
                data.join("business.sqlite"),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .unwrap();
            assert_eq!(
                db.query_row("SELECT version FROM fg5items_schema", [], |row| row
                    .get::<_, i64>(0))
                    .unwrap(),
                1
            );
            assert_eq!(
                db.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name='fg7catalog_schema'",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
                0
            );
        }
        deployment["identities"]["operator"]["scopes"]
            .as_array_mut()
            .unwrap()
            .push(json!(second_grant));
        write(base.join("deployment.json"), &deployment).unwrap();
        tokio::select! {
            result=start(pin) => panic!("gateway exited before handoff: {result:?}"),
            _=async {while !links.exists() {tokio::time::sleep(Duration::from_millis(10)).await;}} => {
                let invitations=read(&links).unwrap();
                assert!(invitations["reader"].is_string());
                assert!(invitations.get("operator").is_none());
                let db=rusqlite::Connection::open_with_flags(data.join("business.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
                for table in ["fg5items_schema", "fg7catalog_schema"] {
                    assert_eq!(db.query_row(&format!("SELECT count(*) FROM {table} WHERE version=1"), [],|row|row.get::<_,i64>(0)).unwrap(),1);
                }
            }
            _=tokio::time::sleep(Duration::from_secs(730))=>panic!("gateway handoff timeout")
        }
    }
}
