//! Actual public preparation and native supervision, with owned checkout isolation.
mod restart;
use super::*;
use crate::qualification::cancellation::Cancellation;
use std::{
    collections::BTreeSet,
    process::{Child, Stdio},
    thread,
    time::{Duration, Instant, SystemTime},
};

struct Checkout {
    root: PathBuf,
    original: fs::Permissions,
    disabled: bool,
}
impl Checkout {
    fn isolate(root: &Path, enabled: bool) -> Result<Self> {
        let mut guard = Self {
            root: root.to_owned(),
            original: fs::metadata(root)?.permissions(),
            disabled: false,
        };
        if enabled {
            if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true")
                || std::env::var("GITHUB_RUN_ID")
                    .ok()
                    .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
                    .is_none()
                || std::env::var_os("GITHUB_WORKSPACE")
                    .map(PathBuf::from)
                    .and_then(|p| p.canonicalize().ok())
                    .as_deref()
                    != Some(root)
            {
                return Err(
                    "checkout isolation requires this disposable GitHub Actions workspace".into(),
                );
            }
            #[cfg(unix)]
            {
                guard.deny()?;
            }
            #[cfg(not(unix))]
            {
                return Err("checkout denial is not qualified on this native platform".into());
            }
        }
        Ok(guard)
    }
    fn deny(&mut self) -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&self.root, fs::Permissions::from_mode(0o000))?;
        self.disabled = true;
        if fs::read_dir(&self.root).is_ok() {
            return Err("filesystem did not deny checkout access".into());
        }
        Ok(())
    }
    fn restore(&mut self) -> Result<()> {
        if self.disabled {
            fs::set_permissions(&self.root, self.original.clone())?;
            self.disabled = false;
        }
        Ok(())
    }
}
impl Drop for Checkout {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

struct Supervisor {
    child: Child,
    stopped: bool,
}
impl Supervisor {
    fn stop(&mut self) -> Result<()> {
        if self.stopped {
            return Ok(());
        }
        if self.child.try_wait()?.is_some() {
            return Err("public supervisor exited unexpectedly".into());
        }
        #[cfg(unix)]
        if !Command::new("/bin/kill")
            .args(["-INT", &self.child.id().to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?
            .success()
        {
            return Err("failed to signal owned public supervisor".into());
        }
        #[cfg(not(unix))]
        {
            return Err("public supervisor cancellation is not qualified on this platform".into());
        }
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(45) {
            if let Some(status) = self.child.try_wait()? {
                if !status.success() {
                    return Err("public supervisor did not stop cleanly".into());
                }
                #[cfg(unix)]
                {
                    let _ = Command::new("/bin/kill")
                        .args(["-KILL", "--", &format!("-{}", self.child.id())])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                    let cleanup = Instant::now();
                    loop {
                        if !Command::new("/bin/kill")
                            .args(["-0", "--", &format!("-{}", self.child.id())])
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status()?
                            .success()
                        {
                            break;
                        }
                        if cleanup.elapsed() >= Duration::from_secs(2) {
                            return Err("owned public descendants survived cleanup".into());
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                }
                self.stopped = true;
                return Ok(());
            }
            thread::sleep(Duration::from_millis(50));
        }
        Err("owned public supervisor exceeded its graceful shutdown deadline".into())
    }
}
impl Drop for Supervisor {
    fn drop(&mut self) {
        if self.stopped {
            return;
        }
        if !self.stopped {
            let _ = self.stop();
        }
        #[cfg(unix)]
        {
            let _ = Command::new("/bin/kill")
                .args(["-KILL", "--", &format!("-{}", self.child.id())])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn executable(name: &str) -> Result<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|p| p.join(name))
        .find(|p| p.is_file())
        .ok_or_else(|| format!("install the qualified publisher prerequisite {name}").into())
        .and_then(|p| Ok(p.canonicalize()?))
}
fn limited(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err("public qualification input exceeds its byte bound".into());
    }
    Ok(data)
}
fn document(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&limited(path, 1 << 20)?)?)
}
fn field<'a>(value: &'a Value, name: &str) -> Result<&'a str> {
    value[name]
        .as_str()
        .ok_or_else(|| format!("missing public session field {name}").into())
}
fn identity(value: &str) -> Result<()> {
    if value.is_empty()
        || value.len() > 128
        || value == "."
        || value == ".."
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    {
        return Err("unsafe public session identity".into());
    }
    Ok(())
}

struct Context {
    home: PathBuf,
    cwd: PathBuf,
    binary: PathBuf,
    tooling: PathBuf,
    node: PathBuf,
    native_path: std::ffi::OsString,
    children: Vec<Supervisor>,
    cancel: Cancellation,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReadFailure {
    NotPublished,
    RateLimit,
    Transport,
    Forbidden,
    NotFound,
    Integrity,
    Storage,
    Other,
}
// Newly published immutable snapshots may take longer than 45 seconds to
// reach the download endpoint. Allow 150 seconds of cancellable backoff.
const PREPARE_ATTEMPTS: u64 = 5;
fn retry_prepare(arguments: &[&str], failure: ReadFailure, attempt: u64) -> bool {
    arguments.first() == Some(&"prepare") && failure.retryable() && attempt < PREPARE_ATTEMPTS - 1
}
#[derive(Debug)]
struct CliFailure {
    kind: ReadFailure,
    diagnostic: PathBuf,
}
impl std::fmt::Display for CliFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "public CLI failed ({}); private diagnostics: {}",
            self.kind.category(),
            self.diagnostic.display()
        )
    }
}
impl Error for CliFailure {}
impl ReadFailure {
    fn classify(bytes: &[u8]) -> Self {
        let has = |text: &str| {
            bytes
                .windows(text.len())
                .any(|window| window == text.as_bytes())
        };
        if has("artifacts not yet available") {
            Self::NotPublished
        } else if has("GitHub rate limit reached") || has("(429 ") {
            Self::RateLimit
        } else if has("signature") || has("checksum mismatch") || has("digest mismatch") {
            Self::Integrity
        } else if has("No space left on device") {
            Self::Storage
        } else if has("(403 ") {
            Self::Forbidden
        } else if has("(404 ") {
            Self::NotFound
        } else if has("error sending request")
            || has("operation timed out")
            || has("connection reset")
            || has("(500 ")
            || has("(502 ")
            || has("(503 ")
            || has("(504 ")
        {
            Self::Transport
        } else {
            Self::Other
        }
    }
    fn category(self) -> &'static str {
        match self {
            Self::NotPublished => "not-published",
            Self::RateLimit => "github-rate-limit",
            Self::Transport => "transport-unavailable",
            Self::Forbidden => "http-forbidden",
            Self::NotFound => "http-not-found",
            Self::Integrity => "integrity-rejected",
            Self::Storage => "storage-exhausted",
            Self::Other => "cli-failed",
        }
    }
    fn retryable(self) -> bool {
        matches!(self, Self::RateLimit | Self::Transport)
    }
}
impl Context {
    fn command(&self) -> Command {
        let mut command = Command::new(self.binary.join("fastgentic"));
        command
            .env_clear()
            .envs(crate::rig::settings())
            .env("HOME", &self.home)
            .env("PATH", &self.native_path)
            .env("TMPDIR", &self.home)
            .current_dir(&self.cwd);
        command
    }
    fn prepare(&self, demo: &str, source: &str) -> Result<Value> {
        let mut args = vec!["prepare", source, "--yes", "--non-interactive"];
        let settings;
        let route;
        if crate::rig::selected(demo) {
            route = crate::rig::Route::load()?;
            settings = tempfile::NamedTempFile::new_in(&self.home)?;
            let mut input = json!({"config":{"inference":"hosted","model_endpoint":route.url,"model_name":route.model,"authenticated":route.project.is_some()},"secrets":{}});
            if let Some(project) = &route.project {
                input["secrets"]["api_key"] = json!({"ref":"api_key"});
                args.extend([
                    "--secret-project",
                    project.to_str().ok_or("invalid credential path")?,
                ]);
            }
            serde_json::to_writer(settings.as_file(), &input)?;
            args.extend([
                "--settings",
                settings.path().to_str().ok_or("invalid settings path")?,
            ]);
        }
        self.cli(&args)
    }

    fn cli(&self, arguments: &[&str]) -> Result<Value> {
        for attempt in 0..PREPARE_ATTEMPTS {
            match self.cli_once(arguments) {
                Err((failure, error)) if retry_prepare(arguments, failure, attempt) => {
                    // Preparation is an atomic, idempotent download/install.
                    // Never retry a browser action or uncertain model effect.
                    println!(
                        "{}",
                        json!({"stage":"public-prepare-retry","category":failure.category(),"attempt":attempt+1})
                    );
                    let started = Instant::now();
                    while started.elapsed() < Duration::from_secs(15 * (attempt + 1)) {
                        self.cancel.check("public prepare retry")?;
                        thread::sleep(Duration::from_millis(100));
                    }
                    drop(error);
                }
                Err((_, error)) => return Err(error),
                Ok(value) => return Ok(value),
            }
        }
        Err("public prepare retry budget exhausted".into())
    }
    fn cli_once(
        &self,
        arguments: &[&str],
    ) -> std::result::Result<Value, (ReadFailure, Box<dyn Error>)> {
        self.cli_output(arguments).map_err(|error| {
            // Error bodies are never exported; only a fixed category is public.
            (
                error
                    .downcast_ref::<CliFailure>()
                    .map(|failure| failure.kind)
                    .unwrap_or(ReadFailure::Other),
                error,
            )
        })
    }
    fn cli_output(&self, arguments: &[&str]) -> Result<Value> {
        let (stdout, stdout_path) = tempfile::Builder::new()
            .prefix("public-cli-stdout-")
            .tempfile_in(&self.home)?
            .keep()?;
        let (stderr, stderr_path) = tempfile::Builder::new()
            .prefix("public-cli-stderr-")
            .tempfile_in(&self.home)?
            .keep()?;
        let mut command = self.command();
        command
            .args(["--json", "demo"])
            .args(arguments)
            .stdout(stdout)
            .stderr(stderr);
        if source_build::execute(&mut command, "public-cli-command", 1200, &self.cancel).is_err() {
            self.cancel.check("public CLI command")?;
            let bytes = limited(&stderr_path, 1 << 20)?;
            let failure = ReadFailure::classify(&bytes);
            println!(
                "{}",
                json!({"stage":"public-cli-command","event":"failed","category":failure.category()})
            );
            if bytes
                .windows(b"artifacts not yet available".len())
                .any(|w| w == b"artifacts not yet available")
            {
                return Err("artifacts not yet available".into());
            }
            return Err(Box::new(CliFailure {
                kind: failure,
                diagnostic: stderr_path,
            }));
        }
        document(&stdout_path)
    }
    fn stop(&mut self, index: usize) -> Result<()> {
        self.children
            .get_mut(index)
            .ok_or("missing owned supervisor")?
            .stop()
    }
    fn alive(&mut self, index: usize) -> Result<bool> {
        Ok(self
            .children
            .get_mut(index)
            .ok_or("missing owned supervisor")?
            .child
            .try_wait()?
            .is_none())
    }
    fn start(&mut self, entry: &Value, resume: Option<&Path>) -> Result<(usize, PathBuf, Value)> {
        let demo = field(entry, "id")?;
        identity(demo)?;
        let sessions = self
            .home
            .join(".fastgentic/demos")
            .join(demo)
            .join("sessions");
        let existing = directories(&sessions)?;
        let output = fs::OpenOptions::new().create_new(true).write(true).open(
            self.home
                .join(format!("{demo}-{}.log", self.children.len())),
        )?;
        let mut command = self.command();
        command.args(["demo", "run", demo, "--no-open"]);
        if let Some(path) = resume {
            command.arg("--resume").arg(
                path.file_name()
                    .ok_or("missing retained session identity")?,
            );
        }
        command
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let launched = SystemTime::now();
        let child = command.spawn()?;
        let index = self.children.len();
        self.children.push(Supervisor {
            child,
            stopped: false,
        });
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(900) {
            self.cancel.check("public supervisor readiness")?;
            if !self.alive(index)? {
                return Err("public supervisor exited before readiness".into());
            }
            let selected = if let Some(path) = resume {
                vec![path.to_owned()]
            } else {
                directories(&sessions)?
                    .difference(&existing)
                    .cloned()
                    .collect()
            };
            if selected.len() == 1 {
                let session = &selected[0];
                if session.join("session.json").try_exists()? {
                    let record = document(&session.join("session.json"))?;
                    let installation = field(&record, "installation")?;
                    identity(installation)?;
                    let lock = document(
                        &self
                            .home
                            .join(".fastgentic/demos")
                            .join(demo)
                            .join("versions")
                            .join(installation)
                            .join("installation.json"),
                    )?;
                    let services = lock["manifest"]["services"]
                        .as_array()
                        .ok_or("missing installed services")?;
                    let route = crate::rig::Route::for_demo(demo)?;
                    let services: Vec<_> = services
                        .iter()
                        .filter(|s| !route.as_ref().is_some_and(|r| s["id"] == r.server))
                        .cloned()
                        .collect();
                    if ready(session, &services, launched)? {
                        for service in &services {
                            let id = field(service, "id")?;
                            identity(id)?;
                            fs::copy(
                                session.join(format!("{id}.launch.json")),
                                session.join(format!("{id}-launch.json")),
                            )?;
                        }
                        return Ok((index, session.clone(), record));
                    }
                }
            }
            thread::sleep(Duration::from_millis(200));
        }
        Err("public supervisor readiness exceeded 900 seconds".into())
    }
    fn browser(&self, entry: &Value, session: &Path) -> Result<()> {
        let driver = field(entry, "browser")?;
        if !driver.ends_with(".mjs") || driver.contains(['/', '\\']) {
            return Err("unsafe public browser driver".into());
        }
        source_build::execute(
            Command::new(&self.node)
                .env_remove("FASTGENTIC_RIG_SECRET_PROJECT")
                .env("FASTGENTIC_BROWSER_DEMO", field(entry, "id")?)
                .env("FASTGENTIC_COMPLETE_SALE", "1")
                .env_remove("FASTGENTIC_ACTIVATION_STAGE")
                .arg(self.tooling.join("scripts/demos").join(driver))
                .arg(session)
                .current_dir(&self.tooling),
            "public-browser-journey",
            900,
            &self.cancel,
        )
    }
}
fn directories(path: &Path) -> Result<BTreeSet<PathBuf>> {
    if !path.try_exists()? {
        return Ok(BTreeSet::new());
    }
    let mut paths = BTreeSet::new();
    for entry in fs::read_dir(path)?.take(1025) {
        let entry = entry?;
        if !entry.path().symlink_metadata()?.is_dir() {
            return Err("unexpected object in private session collection".into());
        }
        paths.insert(entry.path());
    }
    if paths.len() > 1024 {
        return Err("private session collection exceeds its bound".into());
    }
    Ok(paths)
}
fn ready(session: &Path, services: &[Value], launched: SystemTime) -> Result<bool> {
    if services.is_empty() || services.len() > 64 {
        return Err("invalid public service inventory".into());
    }
    for service in services {
        let id = field(service, "id")?;
        identity(id)?;
        let path = session.join(format!("{id}.ready.json"));
        if !path.try_exists()? || fs::metadata(path)?.modified()? < launched {
            return Ok(false);
        }
    }
    Ok(true)
}
fn separate(a: &Value, b: &Value) -> Result<bool> {
    let ports = |value: &Value| -> Result<BTreeSet<u64>> {
        let ports = value["ports"]
            .as_object()
            .ok_or("missing public session ports")?;
        if ports.is_empty() || ports.len() > 64 {
            return Err("invalid public port count".into());
        }
        let mut selected = BTreeSet::new();
        for value in ports.values() {
            let port = value.as_u64().ok_or("invalid public session port")?;
            if !(1..=65535).contains(&port) || !selected.insert(port) {
                return Err("invalid or duplicate public session port".into());
            }
        }
        Ok(selected)
    };
    Ok(ports(a)?.is_disjoint(&ports(b)?))
}

fn invitation_digests(session: &Path) -> Result<(BTreeSet<std::ffi::OsString>, BTreeSet<String>)> {
    let mut names = BTreeSet::new();
    let mut digests = BTreeSet::new();
    for entry in fs::read_dir(session.join("credentials/website"))?.take(65) {
        let entry = entry?;
        let metadata = entry.path().symlink_metadata()?;
        if names.len() >= 64
            || !metadata.is_file()
            || !(1..=4096).contains(&metadata.len())
            || !names.insert(entry.file_name())
            || !digests.insert(hash(&entry.path())?)
        {
            return Err("invalid or repeated website credential".into());
        }
    }
    if names.is_empty() {
        return Err("missing website credentials".into());
    }
    Ok((names, digests))
}

fn independent_invitations(left: &Path, right: &Path) -> Result<bool> {
    let (names, secrets) = invitation_digests(left)?;
    let (other_names, other_secrets) = invitation_digests(right)?;
    Ok(names == other_names && secrets.is_disjoint(&other_secrets))
}

pub(super) fn qualify(candidate: &Path, disable_checkout: bool) -> Result<()> {
    let root = std::env::current_dir()?.canonicalize()?;
    let expected = std::env::var("GITHUB_SHA")
        .map_err(|_| "public acceptance requires an exact GITHUB_SHA")?;
    if ![40, 64].contains(&expected.len())
        || !expected
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err("public acceptance requires a full immutable source commit".into());
    }
    let external = independent_origin::selected()?;
    let (publisher, expected) = external.as_ref().map_or((REPO, expected), |o| {
        (o.repository.as_str(), o.commit.clone())
    });
    let candidate = candidate.canonicalize()?;
    let aggregate = build_provenance::selected().is_none();
    let catalog = build_provenance::catalog(&root)?;
    let entries = catalog["demos"]
        .as_array()
        .ok_or("missing public catalog")?;
    if entries.len() != build_provenance::demos(&root)?.len() || (!aggregate && entries.len() != 1)
    {
        return Err("unexpected public demo catalog".into());
    }
    let home = tempfile::Builder::new()
        .prefix("fastgentic-public-native-home-")
        .tempdir()?
        .keep()
        .canonicalize()?;
    let tooling = tempfile::Builder::new()
        .prefix("fastgentic-public-browser-tools-")
        .tempdir()?
        .keep();
    let binary = home.join("bin");
    fs::create_dir(&binary)?;
    let cwd = home.join("unrelated-working-directory");
    fs::create_dir(&cwd)?;
    copy(candidate, binary.join("fastgentic"))?;
    let node = executable("node")?;
    #[cfg(unix)]
    if build_provenance::demo_tools(&root)?.models {
        std::os::unix::fs::symlink(executable("ollama")?, binary.join("ollama"))?;
    }
    for package in ["playwright", "playwright-core", "axe-core"] {
        copy(
            root.join("sdk/node_modules").join(package),
            tooling.join("sdk/node_modules").join(package),
        )?;
    }
    fs::write(tooling.join("sdk/package.json"), b"{}")?;
    for script in [
        "house-actions.mjs",
        "house-auto-delivery.mjs",
        "house-clearance.mjs",
        "house-journal-interrupt.mjs",
        "house-sale-audit.mjs",
        "house-signature-proofs.mjs",
        "house-signing.mjs",
        "house-firm-review.mjs",
        "house-warmup.mjs",
        "journal-revocation.mjs",
    ] {
        copy(
            root.join("sdk/tests").join(script),
            tooling.join("sdk/tests").join(script),
        )?;
    }
    // Independent comparison bytes for the browser verifier only. The CLI
    // receives its uploads from the installed, authenticated package.
    for (folder, extension) in [("buyerlegal", "docx"), ("signing", "pmd")] {
        for revision in ["original", "reviewed"] {
            let file = format!("examples/house-buying/{folder}/documents/{revision}.{extension}");
            copy(root.join(&file), tooling.join(&file))?;
        }
    }
    let cleanup = "scripts/demos/webchat-exit.mjs";
    copy(root.join(cleanup), tooling.join(cleanup))?;
    stage_browser_inputs(&root, &tooling, entries)?;
    let native_path =
        std::env::join_paths([binary.as_path(), Path::new("/usr/bin"), Path::new("/bin")])?;
    let mut context = Context {
        home: home.clone(),
        cwd,
        binary,
        tooling,
        node,
        native_path,
        children: Vec::new(),
        cancel: Cancellation::install()?,
    };
    let mut checkout = Checkout::isolate(&root, disable_checkout)?;
    let result = (|| -> Result<()> {
        let mut first_network = None;
        let mut house = None;
        for entry in entries {
            context.cancel.check("public snapshot prepare")?;
            let demo = field(entry, "id")?;
            let manifest = field(entry, "manifest")?;
            let source = format!("github:{publisher}@{expected}:{manifest}");
            let mut prepared = None;
            for attempt in 0..4 {
                match context.prepare(demo, &source) {
                    Ok(value) => {
                        prepared = Some(value);
                        break;
                    }
                    Err(error)
                        if error.to_string() == "artifacts not yet available" && attempt < 3 =>
                    {
                        let delay = Instant::now();
                        while delay.elapsed() < Duration::from_secs(15) {
                            context.cancel.check("public index propagation")?;
                            thread::sleep(Duration::from_millis(100));
                        }
                    }
                    Err(error) => return Err(error),
                }
            }
            let prepared = prepared.ok_or("public snapshot was never prepared")?;
            if prepared["commit"] != expected {
                return Err("prepared snapshot differs from the reviewed source commit".into());
            }
            let published = format!("github:{publisher}@published:{manifest}");
            let repeated = context.prepare(demo, &published)?;
            if repeated["commit"] != expected
                || repeated["cache"] != "verified"
                || repeated["version"] != prepared["version"]
            {
                return Err(
                    "repeat public prepare did not verify the original installation".into(),
                );
            }
            let (child, session, record) = context.start(entry, None)?;
            context.browser(entry, &session)?;
            if demo == "network" {
                let (other, second, other_record) = context.start(entry, None)?;
                if session == second
                    || !separate(&record, &other_record)?
                    || !independent_invitations(&session, &second)?
                {
                    return Err("concurrent public sessions reused ports or credentials".into());
                }
                context.stop(other)?;
                first_network = Some((entry, session.clone(), record.clone()));
            }
            if aggregate && demo == "house-buying" {
                house = Some((child, entry, session, record));
                continue;
            }
            if aggregate && demo == "network" {
                let (peer, peer_entry, peer_session, peer_record) = house
                    .take()
                    .ok_or("House Buying must be active before Network")?;
                if !context.alive(peer)? || !separate(&peer_record, &record)? {
                    return Err("concurrent House Buying/Network lost native isolation".into());
                }
                context.stop(peer)?;
                let evidence = restart::snapshot(peer_entry, &peer_session)?;
                let (restarted, retained, restored) =
                    context.start(peer_entry, Some(&peer_session))?;
                if restored != peer_record || retained != peer_session {
                    return Err("House Buying resume changed its original immutable pins".into());
                }
                if context.cli(&["doctor", "house-buying"])?["verified"] != true {
                    return Err("resumed house session failed public verification".into());
                }
                context.stop(restarted)?;
                restart::verify(peer_entry, &peer_session, &evidence)?;
                println!(
                    "{}",
                    json!({"demo":"house-buying","passed":true,"concurrent_with_network":true,"original_pin_resume":true})
                );
            }
            context.stop(child)?;
            let evidence = restart::snapshot(entry, &session)?;
            let (resumed, retained, after) = context.start(entry, Some(&session))?;
            if retained != session || after != record {
                return Err("public resume changed original pins or ports".into());
            }
            if context.cli(&["doctor", demo])?["verified"] != true {
                return Err("public snapshot failed authenticated doctor verification".into());
            }
            context.stop(resumed)?;
            restart::verify(entry, &session, &evidence)?;
            println!(
                "{}",
                json!({"demo":demo,"passed":true,"commit":record["commit"],"repeat_prepare":"verified-cache","original_pin_resume":true})
            );
        }
        if aggregate {
            let (entry, session, record) =
                first_network.ok_or("missing retained Network session")?;
            let (resumed, retained, after) = context.start(entry, Some(&session))?;
            if after != record || retained != session {
                return Err("preparing other demos changed the retained Network session".into());
            }
            context.stop(resumed)?;
        }
        if context.children.iter().any(|child| !child.stopped) {
            return Err("public acceptance left an unstopped supervisor".into());
        }
        Ok(())
    })();
    // Restore the disposable checkout before any potentially slow child cleanup.
    let restore = checkout.restore();
    while let Some(child) = context.children.pop() {
        drop(child);
    }
    restore?;
    result?;
    println!(
        "{}",
        json!({"public_github_smoke":"passed","demos":entries.len(),"source_checkout_access_disabled":disable_checkout,"orchestrator":"rust","private_evidence":home})
    );
    Ok(())
}

fn stage_browser_inputs(root: &Path, tooling: &Path, entries: &[Value]) -> Result<()> {
    let mut copied = BTreeSet::new();
    for entry in entries {
        // The verifier compares assigned inbox entries with the installed
        // journal. Stage each declared public workspace even when several
        // demos share a single driver. Never copy the entire example.
        let id = field(entry, "id")?;
        let workspace = format!("examples/{id}/workspace.json");
        if entry["delivery_inputs"]
            .as_array()
            .is_some_and(|files| files.iter().any(|file| file == &workspace))
        {
            let path = Path::new(&workspace);
            if !path
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
                || id.contains(['/', '\\'])
            {
                return Err("unsafe browser workspace path".into());
            }
            let source = root.join(path);
            if !root.join("examples").symlink_metadata()?.is_dir()
                || !root.join("examples").join(id).symlink_metadata()?.is_dir()
                || !source.symlink_metadata()?.is_file()
            {
                return Err("expected public workspace file".into());
            }
            copy(source, tooling.join(path))?;
        }
        let driver = field(entry, "browser")?;
        if driver.contains(['/', '\\']) {
            return Err("unsafe browser tooling path".into());
        }
        if !copied.insert(driver) {
            continue;
        }
        copy(
            root.join("scripts/demos").join(driver),
            tooling.join("scripts/demos").join(driver),
        )?;
        let fixture = Path::new(driver).with_extension("json");
        if root.join("scripts/demos").join(&fixture).is_file() {
            copy(
                root.join("scripts/demos").join(&fixture),
                tooling.join("scripts/demos").join(&fixture),
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolated_reviewer_can_load_the_catalogued_inbox() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let tools = tempfile::tempdir().unwrap();
        let load = |path: std::path::PathBuf| -> Value {
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
        };
        let catalog = load(root.join("scripts/demos/catalog.json"));
        let entries = catalog["demos"].as_array().unwrap();
        stage_browser_inputs(&root, tools.path(), entries).unwrap();
        let scenarios = load(tools.path().join("scripts/demos/webchat-browser.json"));
        let mut checked = 0;
        for (id, scenario) in scenarios.as_object().unwrap() {
            if let Some(reviewer) = scenario.get("reviewer") {
                let workspace = load(tools.path().join(format!("examples/{id}/workspace.json")));
                assert!(reviewer["actor"].is_string());
                assert_eq!(reviewer["actor"], workspace["assignedInbox"]["actor"]);
                checked += 1;
            }
        }
        assert!(checked > 0);
    }

    #[test]
    fn shared_driver_stages_only_declared_workspaces_before_isolation() {
        let checkout = tempfile::tempdir().unwrap();
        let tools = tempfile::tempdir().unwrap();
        let root = checkout.path();
        let scripts = root.join("scripts/demos");
        fs::create_dir_all(&scripts).unwrap();
        fs::write(scripts.join("shared.mjs"), "driver").unwrap();
        fs::write(scripts.join("shared.json"), "browser").unwrap();
        let mut entries = Vec::new();
        for id in ["one", "two", "three"] {
            let dir = root.join("examples").join(id);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("workspace.json"), id).unwrap();
            fs::write(dir.join("private.json"), "excluded").unwrap();
            let mut entry = json!({"id":id,"browser":"shared.mjs","delivery_inputs":[]});
            if id != "three" {
                entry["delivery_inputs"] = json!([format!("examples/{id}/workspace.json")]);
            }
            entries.push(entry);
        }
        stage_browser_inputs(root, tools.path(), &entries).unwrap();
        checkout.close().unwrap();
        for id in ["one", "two"] {
            let dir = tools.path().join("examples").join(id);
            assert_eq!(fs::read_to_string(dir.join("workspace.json")).unwrap(), id);
            assert!(!dir.join("private.json").exists());
        }
        assert!(!tools.path().join("examples/three").exists());
        assert!(tools.path().join("scripts/demos/shared.json").is_file());
    }

    #[test]
    fn concurrent_sessions_require_matching_roles_and_disjoint_credentials() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        for (session, first, second) in [(a.path(), "a", "b"), (b.path(), "c", "d")] {
            let dir = session.join("credentials/website");
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("one"), first).unwrap();
            fs::write(dir.join("two"), second).unwrap();
        }
        assert!(independent_invitations(a.path(), b.path()).unwrap());
        let dir = b.path().join("credentials/website");
        fs::write(dir.join("two"), "a").unwrap();
        assert!(!independent_invitations(a.path(), b.path()).unwrap());
        fs::write(dir.join("two"), "c").unwrap();
        assert!(independent_invitations(a.path(), b.path()).is_err());
        fs::remove_file(dir.join("two")).unwrap();
        assert!(!independent_invitations(a.path(), b.path()).unwrap());
    }

    #[test]
    fn public_read_errors_are_classified_without_private_output_or_effect_retries() {
        for (bytes, expected) in [
            (
                &b"private-credential-canary error sending request"[..],
                ReadFailure::Transport,
            ),
            (
                &b"GitHub rate limit reached private-credential-canary"[..],
                ReadFailure::RateLimit,
            ),
            (
                &b"signature rejected; error sending request"[..],
                ReadFailure::Integrity,
            ),
            (
                &b"HTTP status client error (403 Forbidden)"[..],
                ReadFailure::Forbidden,
            ),
            (&b"No space left on device"[..], ReadFailure::Storage),
            (
                &b"unknown private-credential-canary"[..],
                ReadFailure::Other,
            ),
        ] {
            let kind = ReadFailure::classify(bytes);
            assert_eq!(kind, expected);
            let error = CliFailure {
                kind,
                diagnostic: PathBuf::from("private/diagnostic.log"),
            }
            .to_string();
            assert!(!error.contains("private-credential-canary"));
            assert!(error.contains(kind.category()));
            for operation in ["run", "action", "reset", "resume", "doctor"] {
                assert!(!retry_prepare(&[operation], kind, 0));
            }
        }
        assert!(retry_prepare(&["prepare"], ReadFailure::Transport, 0));
        assert!(retry_prepare(&["prepare"], ReadFailure::RateLimit, 1));
        assert!(retry_prepare(&["prepare"], ReadFailure::Transport, 3));
        assert!(!retry_prepare(&["prepare"], ReadFailure::Transport, 4));
        assert!(!retry_prepare(&["prepare"], ReadFailure::Integrity, 0));
    }
    #[test]
    #[ignore = "requires a qualified actual native CLI and an existing signed SDK profile fixture"]
    fn real_native_service_stops_cleanly_under_public_supervision() {
        use std::{
            io::Write,
            net::{SocketAddr, TcpStream},
            os::unix::process::CommandExt,
        };
        let cli =
            PathBuf::from(std::env::var_os("FASTGENTIC_PUBLIC_CLI").expect("set qualified CLI"));
        let source = PathBuf::from(
            std::env::var_os("FASTGENTIC_PUBLIC_PROFILE").expect("set real signed profile"),
        )
        .canonicalize()
        .unwrap();
        let temporary = tempfile::tempdir().unwrap();
        let profile = temporary.path().join("profile");
        copy(&source, &profile).unwrap();
        let profile = profile.canonicalize().unwrap();
        // Relocate only copied deployment file bindings. Signed component bytes,
        // releases, trust roots and the original fixture remain unchanged.
        let definition = read(profile.join("profile.json")).unwrap();
        let deployment = profile.join(definition["workspace_deployment"].as_str().unwrap());
        let mut workspace = read(&deployment).unwrap();
        for route in workspace["routes"].as_object_mut().unwrap().values_mut() {
            for key in ["component", "release"] {
                let old = PathBuf::from(route[key].as_str().unwrap());
                route[key] = json!(profile.join(old.strip_prefix(&source).unwrap()));
            }
            if let Some(files) = route.get_mut("files").and_then(Value::as_array_mut) {
                for file in files {
                    let old = PathBuf::from(file["path"].as_str().unwrap());
                    file["path"] = json!(profile.join(old.strip_prefix(&source).unwrap()));
                }
            }
        }
        write(&deployment, &workspace).unwrap();
        let token = temporary.path().join("native-token");
        let log = temporary.path().join("native-server.log");
        let output = fs::File::create(&log).unwrap();
        let child = Command::new(cli)
            .args(["sdk", "serve"])
            .arg(&profile)
            .args(["--port", "0", "--token-file"])
            .arg(&token)
            .env_remove("FASTGENTIC_RELEASE_LIB")
            .env_remove("FASTGENTIC_QUALIFICATION_MANIFEST")
            .env_remove("MINISIGN_SECRET_KEY")
            .stdin(Stdio::null())
            .stdout(output.try_clone().unwrap())
            .stderr(output)
            .process_group(0)
            .spawn()
            .unwrap();
        let pid = child.id();
        let mut supervisor = Supervisor {
            child,
            stopped: false,
        };
        let started = Instant::now();
        let endpoint = loop {
            let text = fs::read_to_string(&log).unwrap();
            if let Some(address) = text.lines().find_map(|line| {
                line.strip_prefix("http://")
                    .and_then(|address| address.parse::<SocketAddr>().ok())
            }) && token.metadata().is_ok_and(|m| m.len() == 64)
            {
                break address;
            }
            assert!(
                supervisor.child.try_wait().unwrap().is_none(),
                "native SDK server exited; private fixture {temporary:?}"
            );
            assert!(
                started.elapsed() < Duration::from_secs(30),
                "native SDK readiness exceeded30s"
            );
            thread::sleep(Duration::from_millis(50));
        };
        assert!(endpoint.ip().is_loopback());
        let bearer = fs::read_to_string(&token).unwrap();
        let mut socket = TcpStream::connect_timeout(&endpoint, Duration::from_secs(3)).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        write!(socket,"POST /discover HTTP/1.1\r\nHost: {endpoint}\r\nAuthorization: Bearer {bearer}\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}").unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200"));
        assert!(response.contains("invoice.validate"));
        supervisor.stop().unwrap();
        assert!(supervisor.stopped);
        drop(supervisor);
        assert!(
            !token.exists(),
            "native SDK shutdown retained its token file"
        );
        assert!(
            !Command::new("/bin/kill")
                .args(["-0", "--", &format!("-{pid}")])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .unwrap()
                .success()
        );
    }
    #[test]
    fn owned_checkout_denial_is_real_and_drop_restores_access() {
        use std::os::unix::fs::PermissionsExt;
        let workspace = tempfile::tempdir().unwrap();
        let source = workspace.path().join("source");
        fs::write(&source, b"owned disposable fixture").unwrap();
        let original = fs::metadata(workspace.path()).unwrap().permissions();
        {
            let mut guard = Checkout {
                root: workspace.path().to_owned(),
                original: original.clone(),
                disabled: false,
            };
            guard.deny().unwrap();
            assert!(fs::read(&source).is_err());
        }
        assert_eq!(fs::read(source).unwrap(), b"owned disposable fixture");
        assert_eq!(
            fs::metadata(workspace.path()).unwrap().permissions().mode(),
            original.mode()
        );
    }
    #[test]
    fn resumed_readiness_requires_fresh_owned_service_files() {
        let session = tempfile::tempdir().unwrap();
        let services = vec![json!({"id":"website"})];
        assert!(!ready(session.path(), &services, SystemTime::now()).unwrap());
        let path = session.path().join("website.ready.json");
        fs::write(&path, b"{}").unwrap();
        let launched = fs::metadata(path).unwrap().modified().unwrap();
        assert!(ready(session.path(), &services, launched).unwrap());
        assert!(!ready(session.path(), &services, launched + Duration::from_secs(1)).unwrap());
        assert!(ready(session.path(), &[json!({"id":"../outside"})], launched).is_err());
    }
    #[test]
    fn concurrent_port_and_session_inputs_fail_closed() {
        assert!(
            separate(
                &json!({"ports":{"website":1234}}),
                &json!({"ports":{"website":1235}})
            )
            .unwrap()
        );
        assert!(
            !separate(
                &json!({"ports":{"website":1234}}),
                &json!({"ports":{"website":1234}})
            )
            .unwrap()
        );
        assert!(
            separate(
                &json!({"ports":{"a":1234,"b":1234}}),
                &json!({"ports":{"website":1235}})
            )
            .is_err()
        );
        assert!(identity("../session").is_err());
        assert!(identity("session-with-pins").is_ok());
    }
}
