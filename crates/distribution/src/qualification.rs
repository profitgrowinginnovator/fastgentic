//! Publisher qualification of real packages. Browser code remains browser tooling.
use super::*;
pub(crate) mod cancellation;
use cancellation::Cancellation;
use std::{
    io::{Seek, SeekFrom},
    net::TcpListener,
    process::{Child, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Debug)]
enum StageError {
    Cancelled(String),
    Timeout(String),
    Exited(String),
    Invalid(String),
}
impl std::fmt::Display for StageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (code, stage) = match self {
            Self::Cancelled(stage) => ("cancelled", stage),
            Self::Timeout(stage) => ("timeout", stage),
            Self::Exited(stage) => ("process-exited", stage),
            Self::Invalid(stage) => ("invalid-result", stage),
        };
        write!(f, "demo qualification {code}: {stage}")
    }
}
impl Error for StageError {}

struct Worker {
    id: String,
    child: Child,
    log: PathBuf,
}
impl Worker {
    fn stop(&mut self) {
        #[cfg(unix)]
        {
            // Each worker owns a fresh process group; never signal an inherited group.
            let group = format!("-{}", self.child.id());
            let _ = Command::new("/bin/kill")
                .args(["-INT", "--", &group])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            let started = Instant::now();
            while self.child.try_wait().ok().flatten().is_none()
                && started.elapsed() < Duration::from_secs(5)
            {
                thread::sleep(Duration::from_millis(50));
            }
            // Clean up remaining descendants even if their group leader has exited.
            let _ = Command::new("/bin/kill")
                .args(["-KILL", "--", &group])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        #[cfg(windows)]
        {
            if self.child.try_wait().ok().flatten().is_none() {
                if let Ok(mut cleanup) = Command::new("taskkill")
                    .args(["/PID", &self.child.id().to_string(), "/T", "/F"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    let started = Instant::now();
                    while cleanup.try_wait().ok().flatten().is_none()
                        && started.elapsed() < Duration::from_secs(20)
                    {
                        thread::sleep(Duration::from_millis(50));
                    }
                    let _ = cleanup.kill();
                    let _ = cleanup.wait();
                }
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Default)]
struct Workers(Vec<Worker>);
impl std::ops::Deref for Workers {
    type Target = Vec<Worker>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl std::ops::DerefMut for Workers {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
impl Drop for Workers {
    fn drop(&mut self) {
        while let Some(worker) = self.0.pop() {
            drop(worker);
        }
    }
}

fn private_file(path: &Path) -> Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}
fn private_json(path: &Path, value: &Value) -> Result<()> {
    serde_json::to_writer(private_file(path)?, value)?;
    Ok(())
}
fn text<'a>(value: &'a Value, field: &str) -> Result<&'a str> {
    value[field]
        .as_str()
        .ok_or_else(|| format!("missing {field} in qualification input").into())
}
fn list<'a>(value: &'a Value, field: &str) -> Result<&'a Vec<Value>> {
    value[field]
        .as_array()
        .ok_or_else(|| format!("missing {field} in qualification input").into())
}
fn start(
    cli: &Path,
    service: &Value,
    package: &Path,
    session: &Path,
    launch: &Path,
    external: bool,
) -> Result<Worker> {
    let id = text(service, "id")?.to_owned();
    let log = session.join(format!("{id}.log"));
    let output = fs::OpenOptions::new().append(true).open(&log)?;
    let executable = if service["kind"] == "installed" && service["artifact"] == "fastgentic" {
        cli.to_owned()
    } else if service["kind"] == "native-worker" {
        package.join(text(service, "artifact")?)
    } else {
        return Err("unsupported service capability".into());
    };
    let mut command = Command::new(executable);
    command
        .args([std::ffi::OsStr::new("demo-service"), launch.as_os_str()])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(output);
    if external && read(package.join(text(service, "config")?))?["kind"] == "model-adapter" {
        command.envs(crate::rig::settings());
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.env("PATH", "/usr/bin:/bin").process_group(0);
    }
    #[cfg(windows)]
    {
        let system = std::env::var_os("SystemRoot").ok_or("missing Windows system root")?;
        command
            .env("PATH", Path::new(&system).join("System32"))
            .env("SystemRoot", &system);
        for name in ["TEMP", "TMP"] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
    }
    Ok(Worker {
        id,
        child: command.spawn()?,
        log,
    })
}
fn diagnostics(workers: &mut [Worker]) -> Value {
    let labels = [
        (
            "pinned policy indexing did not complete",
            "policy-index-receipt",
        ),
        (
            "pinned policy index write returned an unexpected receipt",
            "policy-index-receipt",
        ),
        ("retained policy index does not match", "policy-index-pins"),
        (
            "signed travel definition export failed",
            "signed-definition-export",
        ),
        (
            "composed component exceeds size limit",
            "component-size-limit",
        ),
        ("address already in use", "port-in-use"),
    ];
    let mut results = Vec::new();
    for worker in workers {
        // Print fixed classifications only; private service logs can contain credentials.
        let tail = (|| -> Result<String> {
            let mut input = fs::File::open(&worker.log)?;
            let size = input.metadata()?.len();
            input.seek(SeekFrom::Start(size.saturating_sub(8192)))?;
            let mut bytes = Vec::new();
            input.take(8192).read_to_end(&mut bytes)?;
            Ok(String::from_utf8_lossy(&bytes).to_lowercase())
        })()
        .unwrap_or_default();
        let categories: BTreeSet<_> = labels
            .iter()
            .filter_map(|(needle, label)| tail.contains(needle).then_some(label))
            .collect();
        let compact: String = tail.chars().filter(|c| !c.is_whitespace()).collect();
        let codes: Vec<_> = [
            "invalid-input",
            "denied",
            "unavailable",
            "conflict",
            "timeout",
            "unknown-effect",
            "incompatible",
            "internal",
            "cancelled",
            "exhausted",
        ]
        .into_iter()
        .filter(|code| compact.contains(&format!("\"code\":\"{code}\"")))
        .collect();
        results.push(json!({"service":worker.id,"exit_code":worker.child.try_wait().ok().flatten().and_then(|s| s.code()),"categories":categories,"error_codes":codes}));
    }
    json!(results)
}
fn ready(
    service: &Value,
    session: &Path,
    port: &Value,
    workers: &mut [Worker],
    cancellation: &Cancellation,
) -> Result<()> {
    let id = text(service, "id")?;
    let path = session.join(format!("{id}.ready.json"));
    let seconds = service["readiness_seconds"]
        .as_u64()
        .filter(|n| *n > 0 && *n <= 3600)
        .ok_or("invalid readiness bound")?;
    let started = Instant::now();
    loop {
        cancellation.check("worker readiness")?;
        if path.try_exists()? {
            let value = read(&path)?;
            if value["ready"] != true || value["port"] != *port {
                return Err(StageError::Invalid(format!("{id} readiness binding")).into());
            }
            return Ok(());
        }
        if workers
            .iter_mut()
            .any(|worker| worker.child.try_wait().map_or(true, |s| s.is_some()))
        {
            println!(
                "{}",
                json!({"event":"service-start-failed","workers":diagnostics(workers)})
            );
            return Err(StageError::Exited(format!(
                "{id} readiness; private case {}",
                session.display()
            ))
            .into());
        }
        if started.elapsed() >= Duration::from_secs(seconds) {
            println!(
                "{}",
                json!({"event":"service-start-failed","workers":diagnostics(workers)})
            );
            return Err(StageError::Timeout(format!(
                "{id} readiness; private case {}",
                session.display()
            ))
            .into());
        }
        thread::sleep(Duration::from_millis(200));
    }
}
fn browser(
    root: &Path,
    demo: &str,
    script: &str,
    argument: &Path,
    seconds: u64,
    before_restart: bool,
    cancellation: &Cancellation,
) -> Result<()> {
    let mut command = Command::new("node");
    command.env_remove("FASTGENTIC_RIG_SECRET_PROJECT");
    command.env("FASTGENTIC_BROWSER_DEMO", demo);
    command.env("FASTGENTIC_COMPLETE_SALE", "1");
    command.env_remove("FASTGENTIC_ACTIVATION_STAGE");
    command.env_remove("FASTGENTIC_BEFORE_RESTART");
    if before_restart {
        command.env("FASTGENTIC_BEFORE_RESTART", "1");
    }
    command
        .arg(root.join("scripts/demos").join(script))
        .arg(argument)
        .stdin(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut worker = Worker {
        id: script.to_owned(),
        child: command.spawn()?,
        log: PathBuf::new(),
    };
    let started = Instant::now();
    loop {
        cancellation.check("browser journey")?;
        if let Some(status) = worker.child.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(StageError::Exited(format!("browser {script}: {status}")).into())
            };
        }
        if started.elapsed() >= Duration::from_secs(seconds) {
            return Err(StageError::Timeout(format!("browser {script}")).into());
        }
        thread::sleep(Duration::from_millis(100));
    }
}
fn check_recipe_runtime(recipe: &Value, banner: &str) -> Result<()> {
    // Even a false flag is an unknown field to older strict recipe readers.
    if recipe.get("requires_evidence_passages").is_some() {
        let version = banner
            .trim()
            .strip_prefix("fastgentic ")
            .ok_or("invalid CLI version response")?;
        validate_series("0.5.7", version).map_err(
            |_| "evidence passage recipes require Fastgentic 0.5.7 or later in the 0.5 series",
        )?;
    } else if recipe.get("requires_supervised_mcp").is_some()
        || recipe.get("requires_activated_continuations").is_some()
    {
        let version = banner
            .trim()
            .strip_prefix("fastgentic ")
            .ok_or("invalid CLI version response")?;
        validate_series("0.5.5", version)
            .map_err(|_| "session recipe requires Fastgentic 0.5.5 or later in the 0.5 series")?;
    }
    Ok(())
}

pub(super) fn qualify(
    packages: &Path,
    selected: Option<&str>,
    cli: Option<&Path>,
    receipt_directory: Option<&Path>,
) -> Result<()> {
    let cancellation = Cancellation::install()?;
    let root = std::env::current_dir()?.canonicalize()?;
    let packages = packages.canonicalize()?;
    let receipt_inputs = if receipt_directory.is_some() {
        if !cfg!(any(
            all(target_os = "macos", target_arch = "aarch64"),
            all(target_os = "linux", target_arch = "x86_64")
        )) {
            return Err(
                "website qualification receipts are not yet qualified on this native platform"
                    .into(),
            );
        }
        Some(receipts::inputs(&root, &packages, &cancellation)?)
    } else {
        None
    };
    let cli = cli
        .ok_or("provide the installed Fastgentic executable with --cli")?
        .canonicalize()?;
    let ollama = if build_provenance::demo_tools(&root)?.models {
        Some(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
                .map(|path| path.join(format!("ollama{}", std::env::consts::EXE_SUFFIX)))
                .find(|path| path.is_file())
                .ok_or("install pinned Ollama before publisher qualification")?
                .canonicalize()?,
        )
    } else {
        None
    };
    let catalog = build_provenance::catalog(&root)?;
    let mut entries: Vec<_> = list(&catalog, "demos")?
        .iter()
        .filter(|entry| selected.is_none_or(|id| entry["id"] == id))
        .collect();
    if entries.is_empty() {
        return Err("no matching demo in qualification catalog".into());
    }
    entries.sort_by_key(|entry| entry.get("full_qualification").is_some());
    for entry in entries {
        cancellation.check("demo startup")?;
        let demo = text(entry, "id")?;
        let manifest = crate::build_provenance::launch(&root.join(text(entry, "manifest")?))?;
        let route = crate::rig::Route::for_demo(demo)?;
        if let Some(route) = &route {
            route.validate_services(&packages.join(demo), &manifest["services"])?;
        } else if let Some(required) = entry.get("qualification_min_memory_bytes") {
            let required = required
                .as_u64()
                .filter(|value| *value > 0 && *value <= 128 * 1024 * 1024 * 1024)
                .ok_or("invalid qualification memory requirement")?;
            let actual = host_memory(&cancellation)?;
            println!(
                "{}",
                json!({"stage":"qualification-host-capacity","installed_memory_bytes":actual,"required_memory_bytes":required})
            );
            require_memory(actual, required)?;
        }
        let services = list(&manifest, "services")?;
        let session = tempfile::Builder::new()
            .prefix(&format!("fastgentic-{demo}-qualification-"))
            .tempdir()?
            .keep()
            .canonicalize()?;
        println!(
            "{}",
            json!({"event":"qualification-started","demo":demo,"private_evidence":session})
        );
        let mut ports = serde_json::Map::new();
        let mut listeners = Vec::new();
        let mut names: Vec<&str> = services
            .iter()
            .map(|s| text(s, "id"))
            .collect::<Result<_>>()?;
        if let Some(extra) = manifest["private_ports"].as_array() {
            for name in extra {
                names.push(name.as_str().ok_or("invalid private port")?);
            }
        }
        for name in names {
            let listener = TcpListener::bind(("127.0.0.1", 0))?;
            if ports
                .insert(name.to_owned(), json!(listener.local_addr()?.port()))
                .is_some()
            {
                return Err("duplicate demo endpoint declaration".into());
            }
            listeners.push(listener);
        }
        let declarations = packages.join(demo).join("private-ports.json");
        if declarations.try_exists()? {
            let required = read(declarations)?;
            if required
                .as_array()
                .ok_or("invalid endpoint declarations")?
                .iter()
                .any(|name| name.as_str().is_none_or(|name| !ports.contains_key(name)))
            {
                return Err("manifest omits factory endpoint bindings".into());
            }
        }
        drop(listeners);
        let package = packages.join(demo);
        let recipe = package.join("factory.json");
        if recipe.try_exists()? {
            let output = tempfile::NamedTempFile::new()?;
            source_build::execute(
                Command::new(&cli)
                    .arg("--version")
                    .stdout(output.reopen()?)
                    .stderr(Stdio::null()),
                "identify-session-runtime",
                30,
                &cancellation,
            )?;
            if output.as_file().metadata()?.len() > 128 {
                return Err("invalid CLI version response".into());
            }
            check_recipe_runtime(&read(recipe)?, &fs::read_to_string(output.path())?)?;
        }
        let mut workers = Workers::default();
        for service in services {
            cancellation.check("service startup")?;
            let id = text(service, "id")?;
            if route.as_ref().is_some_and(|r| r.server == id) {
                continue;
            }
            let launch = session.join(format!("{id}-launch.json"));
            let descriptor = json!({"schema_version":1,"session":session,"assets":package,
                "config":package.join(text(service,"config")?),"runtime":cli,"ports":ports,
                "service":id,"ready_file":session.join(format!("{id}.ready.json")),"models":manifest["models"],
                "ollama":ollama,"model_cache":root.join("target/pr-07/embedding-models")});
            private_json(&launch, &descriptor)?;
            if service["frontend"] == true && entry["verify_handoff"] == true {
                let mut dir = fs::DirBuilder::new();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::DirBuilderExt;
                    dir.mode(0o700);
                }
                dir.create(session.join(format!("{id}.ready.tabs")))?;
            }
            private_file(&session.join(format!("{id}.log")))?;
            let worker = start(&cli, service, &package, &session, &launch, route.is_some())?;
            println!(
                "{}",
                json!({"event":"service-started","demo":demo,"service":id,"pid":worker.child.id()})
            );
            workers.push(worker);
            ready(service, &session, &ports[id], &mut workers, &cancellation)?;
        }
        let restart_website = |workers: &mut Vec<Worker>, external: bool| -> Result<()> {
            let ready_file = session.join("website.ready.json");
            if ready_file.try_exists()? {
                fs::remove_file(ready_file)?;
            }
            let service = services.last().ok_or("missing website declaration")?;
            workers.push(start(
                &cli,
                service,
                &package,
                &session,
                &session.join("website-launch.json"),
                external,
            )?);
            ready(service, &session, &ports["website"], workers, &cancellation)?;
            Ok(())
        };
        if entry["verify_restart"] == true {
            browser(
                &root,
                demo,
                text(entry, "browser")?,
                &session,
                900,
                true,
                &cancellation,
            )?;
            let website = workers.pop().ok_or("missing restartable service")?;
            if website.id != "website" {
                return Err("last service must be the website for restart verification".into());
            }
            drop(website);
            restart_website(&mut workers, route.is_some())?;
            println!("Restarted website using the original private workspace");
        }
        browser(
            &root,
            demo,
            text(entry, "browser")?,
            &session,
            900,
            false,
            &cancellation,
        )?;
        if let Some(extra) = entry["extra_browsers"].as_array() {
            for script in extra {
                browser(
                    &root,
                    demo,
                    script.as_str().ok_or("invalid browser script")?,
                    &session,
                    3600,
                    false,
                    &cancellation,
                )?;
            }
        }
        if let Some(full) = entry["full_qualification"].as_str() {
            let website = workers
                .pop()
                .ok_or("full qualification requires a website service")?;
            if website.id != "website" {
                return Err("last service is not the full qualification website".into());
            }
            drop(website);
            browser(
                &root,
                demo,
                full,
                &session.join("website-launch.json"),
                3900,
                false,
                &cancellation,
            )?;
            restart_website(&mut workers, false)?;
        }
        cancellation.check("completed journey")?;
        if workers.iter_mut().any(|worker| {
            worker
                .child
                .try_wait()
                .map_or(true, |status| status.is_some())
        }) {
            return Err(StageError::Exited(
                "service exited before journey qualification completed".into(),
            )
            .into());
        }
        while let Some(worker) = workers.pop() {
            #[cfg(unix)]
            let pid = worker.child.id();
            drop(worker);
            #[cfg(unix)]
            if receipt_directory.is_some() {
                let started = Instant::now();
                while Command::new("/bin/kill")
                    .args(["-0", "--", &format!("-{pid}")])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()?
                    .success()
                {
                    if started.elapsed() >= Duration::from_secs(2) {
                        return Err("owned qualification descendants survived cleanup".into());
                    }
                    thread::sleep(Duration::from_millis(50));
                }
            }
        }
        if let (Some(directory), Some(inputs)) = (receipt_directory, receipt_inputs.as_ref()) {
            receipts::record(&root, &packages, demo, directory, &cancellation, inputs)?;
        }
        println!(
            "{}",
            json!({"demo":demo,"passed":true,"private_evidence":session,"orchestrator":"rust","service_path":"native system tools only; no Node/Python/Bun installation used"})
        );
    }
    Ok(())
}

pub(super) fn require_memory(actual: u64, required: u64) -> Result<()> {
    if actual < required {
        return Err(format!("website qualification needs {required} bytes of physical memory; this host has {actual}").into());
    }
    Ok(())
}
pub(super) fn host_memory(cancel: &Cancellation) -> Result<u64> {
    if cfg!(target_os = "linux") {
        cancel.check("identify-native-host-memory")?;
        let info = fs::read_to_string("/proc/meminfo")?;
        let memory = info
            .lines()
            .find_map(|l| l.strip_prefix("MemTotal:"))
            .and_then(|s| s.trim().strip_suffix(" kB"))
            .and_then(|s| s.parse::<u64>().ok())
            .and_then(|n| n.checked_mul(1024))
            .ok_or("invalid Linux memory information")?;
        return Ok(memory);
    }
    if !cfg!(target_os = "macos") {
        return Err(
            "physical-memory qualification is not implemented for this publisher platform".into(),
        );
    }
    let output = tempfile::NamedTempFile::new()?;
    source_build::execute(
        Command::new("/usr/sbin/sysctl")
            .args(["-n", "hw.memsize"])
            .stdout(output.reopen()?)
            .stderr(Stdio::null()),
        "identify-native-host-memory",
        5,
        cancel,
    )?;
    if output.as_file().metadata()?.len() > 128 {
        return Err("invalid physical memory response".into());
    }
    Ok(std::str::from_utf8(&fs::read(output.path())?)?
        .trim()
        .parse::<u64>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_recipe_readers_require_matching_runtime() {
        for flag in [true, false] {
            let recipe = json!({"requires_activated_continuations": true,"requires_evidence_passages": flag});
            assert!(check_recipe_runtime(&recipe, "fastgentic 0.5.6").is_err());
            assert!(check_recipe_runtime(&recipe, "fastgentic 0.5.7").is_ok());
        }
        assert!(check_recipe_runtime(&json!({}), "fastgentic 0.5.4").is_ok());
        for key in [
            "requires_supervised_mcp",
            "requires_activated_continuations",
        ] {
            for flag in [true, false] {
                let recipe = json!({(key): flag});
                assert!(check_recipe_runtime(&recipe, "fastgentic 0.5.4").is_err());
                assert!(check_recipe_runtime(&recipe, "fastgentic 0.5.5-dev").is_err());
                assert!(check_recipe_runtime(&recipe, "fastgentic 0.5.5\n").is_ok());
                assert!(check_recipe_runtime(&recipe, "fastgentic 0.5.10").is_ok());
            }
        }
    }
    #[test]
    fn full_website_memory_floor_rejects_the_standard_hosted_arm_mac() {
        let gib = 1024 * 1024 * 1024;
        assert!(require_memory(7 * gib, 16 * gib).is_err());
        assert!(require_memory(15 * gib, 16 * gib).is_err());
        assert!(require_memory(16 * gib, 16 * gib).is_ok());
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    #[ignore = "requires an actual prepared House Buying package, Node/browser tools and pinned Ollama/model cache"]
    fn prepared_advice_reuses_the_actual_rust_owned_model_service() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let package = PathBuf::from(
            std::env::var_os("FASTGENTIC_HOUSE_PACKAGE")
                .expect("actual House Buying package required"),
        )
        .canonicalize()
        .unwrap();
        let ollama = PathBuf::from(
            std::env::var_os("FASTGENTIC_TEST_OLLAMA").expect("pinned actual Ollama required"),
        )
        .canonicalize()
        .unwrap();
        let cli = package.join("bin/fastgentic").canonicalize().unwrap();
        let manifest = read(root.join("examples/house-buying/legacy/demo.json")).unwrap();
        let services = list(&manifest, "services").unwrap();
        let session = tempfile::Builder::new()
            .prefix("fastgentic-owned-advice-regression-")
            .tempdir()
            .unwrap()
            .keep();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&session, fs::Permissions::from_mode(0o700)).unwrap();
        let cancel = Cancellation::install().unwrap();
        let mut ports = serde_json::Map::new();
        let mut reservations = Vec::new();
        let mut names = services
            .iter()
            .map(|service| text(service, "id").unwrap())
            .collect::<Vec<_>>();
        names.extend(
            manifest["private_ports"]
                .as_array()
                .unwrap()
                .iter()
                .map(|name| name.as_str().unwrap()),
        );
        for name in names {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            assert!(
                ports
                    .insert(name.into(), json!(listener.local_addr().unwrap().port()))
                    .is_none()
            );
            reservations.push(listener);
        }
        drop(reservations);
        let mut workers = Workers::default();
        for service in services.iter().take(2) {
            let id = text(service, "id").unwrap();
            let launch = session.join(format!("{id}-launch.json"));
            private_json(&launch,&json!({"schema_version":1,"session":session,"assets":package,"config":package.join(text(service,"config").unwrap()),"runtime":cli,"ports":ports,"service":id,"ready_file":session.join(format!("{id}.ready.json")),"models":manifest["models"],"ollama":ollama,"model_cache":root.join("target/pr-07/embedding-models")})).unwrap();
            private_file(&session.join(format!("{id}.log"))).unwrap();
            workers.push(start(&cli, service, &package, &session, &launch, false).unwrap());
            ready(service, &session, &ports[id], &mut workers, &cancel).unwrap();
        }
        assert_eq!(workers.len(), 2);
        // Fresh prepared cases share the packaged visitor frontend. The full
        // clearance driver normally builds this optional standalone web folder.
        copy(
            session.join("workspace/web"),
            session.join("workspace/advice/web"),
        )
        .unwrap();
        let mut bindings = ports.clone();
        bindings.insert("p49328".into(), ports["p49273"].clone());
        let path = std::env::join_paths(std::iter::once(package.join("bin")).chain(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
        ))
        .unwrap();
        for mapped_environment in [true, false] {
            let mut command = Command::new("node");
            command
                .arg(root.join("examples/house-buying/portal/advice-browser-check.mjs"))
                .arg(session.join("workspace/advice"))
                .current_dir(&root)
                .env("FASTGENTIC_RELEASE_LIB", package.join("libexec/fastgentic"))
                .env(
                    "FASTGENTIC_QUALIFICATION_MANIFEST",
                    package.join("runtime.json"),
                )
                .env("PATH", &path);
            if mapped_environment {
                command.env(
                    "FASTGENTIC_DEMO_PORTS",
                    serde_json::to_string(&bindings).unwrap(),
                );
            } else {
                command
                    .env_remove("FASTGENTIC_DEMO_PORTS")
                    .arg(format!("127.0.0.1:{}", ports["p49273"].as_u64().unwrap()));
            }
            source_build::execute(&mut command, "actual-prepared-advice-browser", 900, &cancel)
                .unwrap();
        }
        assert!(
            workers
                .iter_mut()
                .all(|worker| worker.child.try_wait().unwrap().is_none())
        );
        drop(workers);
        println!(
            "{}",
            json!({"focused_regression":"prepared-advice-model-reuse","passed":true,"private_case":session,"whole_house_journey":false})
        );
    }

    #[test]
    fn readiness_must_match_the_allocated_port() {
        let session = tempfile::tempdir().unwrap();
        private_json(
            &session.path().join("website.ready.json"),
            &json!({"ready":true,"port":1234}),
        )
        .unwrap();
        let error = ready(
            &json!({"id":"website","readiness_seconds":1}),
            session.path(),
            &json!(4321),
            &mut [],
            &Cancellation::fixture(),
        )
        .unwrap_err();
        assert!(matches!(
            error.downcast_ref::<StageError>(),
            Some(StageError::Invalid(_))
        ));
    }

    #[test]
    fn descriptors_cannot_overwrite_an_existing_binding() {
        let session = tempfile::tempdir().unwrap();
        let file = session.path().join("launch.json");
        private_json(&file, &json!({"bound":true})).unwrap();
        assert!(private_json(&file, &json!({"bound":false})).is_err());
        assert_eq!(read(file).unwrap(), json!({"bound":true}));
    }

    #[cfg(unix)]
    #[test]
    fn startup_diagnostics_never_export_private_worker_content() {
        use std::os::unix::process::CommandExt;
        let session = tempfile::tempdir().unwrap();
        let log = session.path().join("worker.log");
        fs::write(
            &log,
            b"private-credential-canary composed component exceeds size limit address already in use {\"code\": \"denied\"}",
        )
        .unwrap();
        let child = Command::new("/usr/bin/false")
            .process_group(0)
            .spawn()
            .unwrap();
        let mut worker = Worker {
            id: "fixture".into(),
            child,
            log,
        };
        let result = diagnostics(std::slice::from_mut(&mut worker));
        let exported = result.to_string();
        assert!(!exported.contains("private-credential-canary"));
        assert_eq!(
            result[0]["categories"],
            json!(["component-size-limit", "port-in-use"])
        );
        assert_eq!(result[0]["error_codes"], json!(["denied"]));
    }
}
