//! One-job release runner admission. Registration tokens stay in child environment.
pub(super) mod provision;
use super::*;
use crate::qualification::cancellation::Cancellation;
use std::io::Write;

fn api(path: &str, post: bool, cancel: &Cancellation) -> Result<Value> {
    let output = tempfile::NamedTempFile::new()?;
    let errors = tempfile::NamedTempFile::new()?;
    let mut command = Command::new("gh");
    command.args(["api", path]);
    if post {
        command.args(["--method", "POST"]);
    }
    command.stdout(output.reopen()?).stderr(errors.reopen()?);
    source_build::execute(&mut command, "release-runner-api", 45, cancel)?;
    if output.as_file().metadata()?.len() > 8 << 20 {
        return Err("oversized release runner API response".into());
    }
    serde_json::from_slice(&fs::read(output.path())?)
        .map_err(|_| "invalid release runner API response".into())
}
fn pages(path: &str, field: &str, cancel: &Cancellation) -> Result<Vec<Value>> {
    let mut result = Vec::new();
    for page in 1..=100 {
        let value = api(&format!("{path}&per_page=100&page={page}"), false, cancel)?;
        let entries = value[field]
            .as_array()
            .ok_or("missing paginated runner API field")?;
        result.extend(entries.iter().cloned());
        if entries.len() < 100 {
            return Ok(result);
        }
    }
    Err("release runner admission exceeds API pagination bound".into())
}
fn eligible(job: &Value) -> bool {
    job["status"] == "queued"
        && job["labels"].as_array().is_some_and(|labels| {
            let labels: Option<BTreeSet<String>> = labels
                .iter()
                .map(|value| value.as_str().map(str::to_ascii_lowercase))
                .collect();
            labels.is_some_and(|labels| {
                labels.contains("self-hosted")
                    && labels.iter().all(|label| {
                        ["self-hosted", "macos", "arm64", "fastgentic-release"]
                            .contains(&label.as_str())
                    })
            })
        })
}
fn production_run(run: &Value) -> bool {
    run["path"] == ".github/workflows/production.yml"
        && run["event"] == "workflow_dispatch"
        && run["repository"]["full_name"] == REPO
}

fn admit(run: &Value, main: &Value, jobs: &[Value], head: &str) -> Result<Option<String>> {
    let label = run["id"]
        .as_u64()
        .map(|id| format!("fastgentic-release-{id}"));
    let matches =
        |job: &&Value| eligible(job) || label.as_ref().is_some_and(|l| isolated_job(job, l));
    let mut candidates = jobs.iter().filter(matches);
    let job = candidates
        .next()
        .ok_or("missing queued production fixture")?;
    let dedicated = label.clone().filter(|l| isolated_job(job, l));
    if !build_provenance::commit(head)
        || run["head_sha"] != head
        || main["sha"] != head
        || run["head_branch"] != "main"
        || !production_run(run)
        || run["head_repository"]["full_name"] != REPO
        || candidates.next().is_some()
        || job["name"] != "production-fixture"
        || (dedicated.is_none()
            && job["labels"] != json!(["self-hosted", "macOS", "ARM64", "fastgentic-release"]))
    {
        return Err(
            "runner requires the unique queued production fixture on the exact current main promotion"
                .into(),
        );
    }
    Ok(dedicated)
}
fn readiness(run_id: u64, head: &str, cancel: &Cancellation) -> Result<Option<String>> {
    let prefix = format!("repos/{REPO}/actions");
    let run = api(&format!("{prefix}/runs/{run_id}"), false, cancel)?;
    let main = api(&format!("repos/{REPO}/commits/main"), false, cancel)?;
    let jobs = pages(
        &format!("{prefix}/runs/{run_id}/jobs?filter=latest"),
        "jobs",
        cancel,
    )?;
    if run["id"] != run_id {
        return Err("unexpected workflow identity".into());
    }
    let dedicated = admit(&run, &main, &jobs, head)?;
    if !pages(&format!("{prefix}/runners?"), "runners", cancel)?.is_empty() {
        return Err("an existing self-hosted runner prevents isolated admission".into());
    }
    // Ask GitHub for every queued run, rather than inspecting only its first page.
    for status in ["queued", "in_progress", "waiting", "requested", "pending"] {
        for other in pages(
            &format!("{prefix}/runs?status={status}"),
            "workflow_runs",
            cancel,
        )? {
            let id = other["id"]
                .as_u64()
                .ok_or("missing workflow run identity")?;
            if id != run_id
                && pages(
                    &format!("{prefix}/runs/{id}/jobs?filter=latest"),
                    "jobs",
                    cancel,
                )?
                .iter()
                .any(|job| {
                    eligible(job) || dedicated.as_ref().is_some_and(|l| isolated_job(job, l))
                })
            {
                return Err("another queued job can consume this ephemeral runner".into());
            }
        }
    }
    // An open two-command brief deliberately holds final stable publication.
    // Read its Git object without confusing network/API errors with absence.
    let tree = api(
        &format!("repos/{REPO}/git/trees/{head}?recursive=1"),
        false,
        cancel,
    )?;
    if tree["truncated"] != false
        || tree["tree"]
            .as_array()
            .ok_or("missing main tree")?
            .iter()
            .any(|entry| entry["path"] == "prs/PR-20-add-GitHub-Two-Command-Demos.md")
    {
        return Err(
            "stable release acceptance brief remains open or its complete tree is unavailable"
                .into(),
        );
    }
    Ok(dedicated)
}
fn private_directory(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() || !path.symlink_metadata()?.is_dir() {
        return Err("runner paths must be absolute real directories".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let metadata = path.metadata()?;
        if metadata.mode() & 0o077 != 0
            || metadata.uid()
                != fs::metadata(std::env::var_os("HOME").ok_or("missing user home")?)?.uid()
        {
            return Err(
                "runner directory requires current-user ownership and private permissions".into(),
            );
        }
    }
    Ok(path.canonicalize()?)
}

fn isolated_job(job: &Value, label: &str) -> bool {
    job["status"] == "queued"
        && job["labels"]
            .as_array()
            .is_some_and(|labels| labels.len() == 1 && labels[0].as_str() == Some(label))
}
fn remove_owned_runner(id: u64, cancel: &Cancellation) -> Result<()> {
    let errors = tempfile::NamedTempFile::new()?;
    source_build::execute(
        Command::new("gh")
            .args([
                "api",
                "--method",
                "DELETE",
                &format!("repos/{REPO}/actions/runners/{id}"),
            ])
            .stdout(std::process::Stdio::null())
            .stderr(errors.reopen()?),
        "remove-owned-runner",
        45,
        cancel,
    )
}
#[derive(Clone, Copy)]
enum MacJob {
    House,
    Installer(u64),
    Engines(u64),
}

impl MacJob {
    fn label(self, run_id: u64) -> String {
        match self {
            Self::House => format!("fastgentic-house-{run_id}"),
            Self::Engines(attempt) => format!("fastgentic-mac-engines-{run_id}-{attempt}"),
            Self::Installer(attempt) => format!("fastgentic-mac-build-{run_id}-{attempt}"),
        }
    }
}

fn isolated_example(run: &Value) -> bool {
    run["event"] == "workflow_dispatch"
        && run["head_branch"] == "main"
        && run["path"] == ".github/workflows/example.yml"
        && run["repository"]["full_name"] == REPO
        && run["head_repository"]["full_name"] == REPO
}
const AGGREGATE_MODEL_JOB: &str = "demo-qualification / qualify (house-buying-assisted)";
fn house_job(run: &Value, job: &Value) -> bool {
    if !isolated_example(run) {
        return job["name"] == AGGREGATE_MODEL_JOB;
    }
    let Some(name) = job["name"].as_str() else {
        return false;
    };
    let Ok(catalog) =
        serde_json::from_str::<Value>(include_str!("../../../scripts/demos/catalog.json"))
    else {
        return false;
    };
    job["run_id"] == run["id"]
        && job["head_sha"] == run["head_sha"]
        && job["run_attempt"] == run["run_attempt"]
        && catalog["demos"].as_array().is_some_and(|entries| {
            entries.iter().any(|entry| {
                entry["qualification_min_memory_bytes"].as_u64() == Some(16 * 1024 * 1024 * 1024)
                    && entry["id"]
                        .as_str()
                        .is_some_and(|id| name == format!("demo-qualification / qualify ({id})"))
            })
        })
}

fn admit_mac(
    role: MacJob,
    run: &Value,
    branch: &Value,
    jobs: &[Value],
    run_id: u64,
    head: &str,
) -> Result<u64> {
    let label = role.label(run_id);
    let event = run["event"].as_str().unwrap_or("");
    let name = run["head_branch"].as_str().unwrap_or("");
    let website = (event == "push" && name == "main")
        || (event == "workflow_dispatch"
            && ["main", "release/v0.3.0-pipeline-recovery"].contains(&name));
    let workflow = if matches!(role, MacJob::Engines(_)) {
        ".github/workflows/qualify-engines.yml"
    } else if matches!(role, MacJob::House) && isolated_example(run) {
        ".github/workflows/example.yml"
    } else {
        ".github/workflows/publish-main.yml"
    };
    let (allowed, expected) = match role {
        MacJob::Engines(attempt) => (
            attempt > 0
                && matches!(event, "push" | "workflow_dispatch")
                && name.starts_with("release/")
                && run["id"] == run_id
                && run["run_attempt"] == attempt
                && run["repository"]["full_name"] == REPO
                && matches!(run["status"].as_str(), Some("queued" | "in_progress")),
            "engines (macos-15, aarch64-apple-darwin)",
        ),
        MacJob::House => (website, AGGREGATE_MODEL_JOB),
        MacJob::Installer(attempt) => (
            attempt > 0
                && event == "push"
                && name == "main"
                && run["id"] == run_id
                && run["run_attempt"] == attempt
                && run["repository"]["full_name"] == REPO,
            "build (macos-15, aarch64-apple-darwin)",
        ),
    };
    let eligible = jobs
        .iter()
        .filter(|job| isolated_job(job, &label))
        .collect::<Vec<_>>();
    if !allowed
        || !build_provenance::commit(head)
        || run["head_sha"] != head
        || branch["sha"] != head
        || run["path"] != workflow
        || run["head_repository"]["full_name"] != REPO
        || eligible.len() != 1
        || if matches!(role, MacJob::House) {
            (isolated_example(run) && run["id"] != run_id) || !house_job(run, eligible[0])
        } else {
            eligible[0]["name"] != expected
        }
        || matches!(role, MacJob::Installer(attempt) | MacJob::Engines(attempt) if eligible[0]["run_attempt"]!=attempt || eligible[0]["head_sha"] != head || eligible[0]["run_id"] != run_id)
    {
        return Err("isolated runner requires exactly one matching queued job on the current trusted branch/head with its run-specific label".into());
    }
    eligible[0]["id"]
        .as_u64()
        .ok_or_else(|| "missing website job identity".into())
}

/// An independent role from the production runner. It registers without default
/// labels, so neither generic self-hosted nor production/legacy jobs can use it.
pub(super) fn run_website(run_id: u64, head: &str, runner: &Path, check_only: bool) -> Result<()> {
    run_once(run_id, head, runner, check_only, MacJob::House)
}

fn run_once(run_id: u64, head: &str, runner: &Path, check_only: bool, role: MacJob) -> Result<()> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Err("the website runner needs native Apple Silicon macOS".into());
    }
    let cancel = Cancellation::install()?;
    let memory = qualification::host_memory(&cancel)?;
    qualification::require_memory(memory, 16 * 1024 * 1024 * 1024)?;
    let runner = private_directory(runner)?;
    let entries = fs::read_dir(&runner)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    if entries.len() != 1
        || entries[0] != "runner.tar.gz"
        || !runner.join("runner.tar.gz").symlink_metadata()?.is_file()
        || hash(&runner.join("runner.tar.gz"))? != provision::ARCHIVE_SHA
    {
        return Err("use a fresh private website-runner directory containing only the verified official 2.339.1 archive".into());
    }
    let prefix = format!("repos/{REPO}/actions");
    let run = api(&format!("{prefix}/runs/{run_id}"), false, &cancel)?;
    let branch = run["head_branch"]
        .as_str()
        .ok_or("missing website run branch")?;
    if matches!(role, MacJob::Engines(_)) {
        if !branch.starts_with("release/")
            || !branch
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_/.".contains(&b))
        {
            return Err("expected reviewed engine release branch".into());
        }
    } else if !["main", "release/v0.3.0-pipeline-recovery"].contains(&branch) {
        return Err("untrusted website runner branch".into());
    }
    let current = api(
        &format!("repos/{REPO}/commits/{}", branch.replace('/', "%2F")),
        false,
        &cancel,
    )?;
    let jobs = pages(
        &format!("{prefix}/runs/{run_id}/jobs?filter=latest"),
        "jobs",
        &cancel,
    )?;
    let job_id = admit_mac(role, &run, &current, &jobs, run_id, head)?;
    let label = role.label(run_id);
    if !pages(&format!("{prefix}/runners?"), "runners", &cancel)?.is_empty() {
        return Err("another registered runner prevents isolated website admission".into());
    }
    for status in ["queued", "in_progress", "waiting", "requested", "pending"] {
        for other in pages(
            &format!("{prefix}/runs?status={status}"),
            "workflow_runs",
            &cancel,
        )? {
            let id = other["id"]
                .as_u64()
                .ok_or("missing competing run identity")?;
            if id != run_id
                && pages(
                    &format!("{prefix}/runs/{id}/jobs?filter=latest"),
                    "jobs",
                    &cancel,
                )?
                .iter()
                .any(|job| isolated_job(job, &label))
            {
                return Err("another job can consume the website runner label".into());
            }
        }
    }
    if check_only {
        println!(
            "{}",
            json!({"stage":"website-runner-admission","passed":true,"run_id":run_id,"job_id":job_id,"head":head,"installed_memory_bytes":memory,"registered":false})
        );
        return Ok(());
    }
    source_build::execute(
        Command::new("/usr/bin/tar")
            .args(["-xzf", "runner.tar.gz"])
            .current_dir(&runner),
        "extract-verified-website-runner",
        120,
        &cancel,
    )?;
    let home = runner.join("private-home");
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(&home)?;
    }
    let user_home = PathBuf::from(std::env::var_os("HOME").ok_or("missing user home")?);
    let rustup = std::env::var_os("RUSTUP_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| user_home.join(".rustup"))
        .canonicalize()?;
    for path in [&runner, &home, &rustup] {
        if path.to_string_lossy().contains(['\n', '\r']) {
            return Err("invalid website runner environment path".into());
        }
    }
    let allowed = [
        "USER",
        "LOGNAME",
        "SHELL",
        "TMPDIR",
        "LANG",
        "LC_ALL",
        "LC_CTYPE",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "NO_PROXY",
        "http_proxy",
        "https_proxy",
        "all_proxy",
        "no_proxy",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
        "CURL_CA_BUNDLE",
        "GIT_SSL_CAINFO",
    ];
    let environment: BTreeMap<_, _> = std::env::vars_os()
        .filter(|(key, _)| allowed.iter().any(|allowed| key == allowed))
        .collect();
    let path = std::env::join_paths([
        PathBuf::from("/opt/homebrew/bin"),
        user_home.join(".cargo/bin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/bin"),
        PathBuf::from("/usr/sbin"),
        PathBuf::from("/sbin"),
    ])?;
    let command = |program: &str| {
        let mut command = Command::new(program);
        command
            .current_dir(&runner)
            .env_clear()
            .envs(&environment)
            .env("HOME", &home)
            .env("RUSTUP_HOME", &rustup)
            .env("PATH", &path);
        command
    };
    let mut env = private_file(&runner.join(".env"), false)?;
    writeln!(
        env,
        "HOME={}\nRUSTUP_HOME={}",
        home.display(),
        rustup.display()
    )?;
    env.sync_all()?;
    let registration = api(
        &format!("{prefix}/runners/registration-token"),
        true,
        &cancel,
    )?;
    let token = registration["token"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or("missing website registration token")?;
    let name = label.clone();
    let configuration = private_file(&runner.join("configuration.log"), false)?;
    let configured = source_build::execute(
        command("./config.sh")
            .args([
                "--unattended",
                "--ephemeral",
                "--disableupdate",
                "--no-default-labels",
                "--url",
                &format!("https://github.com/{REPO}"),
                "--name",
                &name,
                "--labels",
                &label,
                "--work",
                "_work",
            ])
            .env("ACTIONS_RUNNER_INPUT_TOKEN", token)
            .stdout(configuration.try_clone()?)
            .stderr(configuration),
        "register-isolated-website-runner",
        120,
        &cancel,
    );
    if let Err(error) = configured {
        let cleanup = Cancellation::for_cleanup();
        if let Ok(runners) = pages(&format!("{prefix}/runners?"), "runners", &cleanup) {
            for runner in runners.iter().filter(|runner| runner["name"] == name) {
                if let Some(id) = runner["id"].as_u64() {
                    let _ = remove_owned_runner(id, &cleanup);
                }
            }
        }
        return Err(error);
    }
    drop(registration);
    let registered = pages(&format!("{prefix}/runners?"), "runners", &cancel)?;
    let own = registered
        .iter()
        .find(|runner| runner["name"] == name)
        .ok_or("website runner registration was not found")?;
    let id = own["id"]
        .as_u64()
        .ok_or("missing registered website runner identity")?;
    let only_label = own["labels"]
        .as_array()
        .is_some_and(|labels| labels.len() == 1 && labels[0]["name"] == label);
    let cleanup = Cancellation::for_cleanup();
    if registered.len() != 1 || !only_label {
        remove_owned_runner(id, &cleanup)?;
        return Err(
            "website runner unexpectedly has default or competing labels; it was not started"
                .into(),
        );
    }
    // Recheck the job and commit after registering but before accepting work.
    if matches!(role, MacJob::Installer(_) | MacJob::Engines(_)) {
        let recheck = (|| -> Result<()> {
            let latest = api(&format!("{prefix}/runs/{run_id}"), false, &cancel)?;
            let tip = api(
                &format!("repos/{REPO}/commits/{}", branch.replace('/', "%2F")),
                false,
                &cancel,
            )?;
            if latest["head_branch"] != branch {
                return Err("runner branch changed".into());
            }
            let queued = pages(
                &format!("{prefix}/runs/{run_id}/jobs?filter=latest"),
                "jobs",
                &cancel,
            )?;
            if admit_mac(role, &latest, &tip, &queued, run_id, head)? != job_id {
                return Err("installer job changed".into());
            }
            Ok(())
        })();
        if let Err(error) = recheck {
            remove_owned_runner(id, &cleanup)?;
            return Err(error);
        }
    }
    let log = private_file(&runner.join("execution.log"), false)?;
    let result = source_build::execute(
        command("./run.sh")
            .arg("--once")
            .stdout(log.try_clone()?)
            .stderr(log),
        match role {
            MacJob::House => "isolated-house-buying-qualification",
            MacJob::Installer(_) => "isolated-mac-installer",
            MacJob::Engines(_) => "isolated-mac-engines",
        },
        match role {
            MacJob::House | MacJob::Engines(_) => 7200,
            MacJob::Installer(_) => 9600,
        },
        &cancel,
    );
    if result.is_err() {
        if matches!(role, MacJob::House) {
            let _ = api(&format!("{prefix}/runs/{run_id}/cancel"), true, &cleanup);
        }
        let removed = remove_owned_runner(id, &cleanup).is_ok();
        println!(
            "{}",
            json!({"stage":"website-runner-cleanup","run_id":run_id,"removed":removed})
        );
    }
    result?;
    let mut outcome = Value::Null;
    for _ in 0..30 {
        outcome = api(&format!("{prefix}/jobs/{job_id}"), false, &cleanup)?;
        if outcome["status"] == "completed" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    println!(
        "{}",
        json!({"stage":"website-runner-exited","run_id":run_id,"job_id":job_id,"head":head,"github_status":outcome["status"],"github_conclusion":outcome["conclusion"],"installed_memory_bytes":memory})
    );
    if outcome["status"] != "completed"
        || outcome["conclusion"] != "success"
        || outcome["runner_id"] != id
        || outcome["head_sha"] != head
    {
        return Err("the expected isolated GitHub job did not succeed on this runner".into());
    }
    Ok(())
}
fn private_file(path: &Path, replace: bool) -> Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true);
    if replace {
        if path.try_exists()? && !path.symlink_metadata()?.is_file() {
            return Err("unsafe existing runner environment file".into());
        }
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}
fn verify_assets(assets: &Path) -> Result<()> {
    let pins = read(assets.join("qualification.json"))?;
    let pins = pins["pins"]
        .as_object()
        .ok_or("missing qualified asset inventory")?;
    let expected = [
        "pr-10/durable-profile/infrastructure.wasm",
        "x86_64-unknown-linux-gnu/release/fastgentic-host",
        "x86_64-unknown-linux-musl/release/fastgentic-ingress",
    ];
    if pins.len() != expected.len() {
        return Err("incomplete qualified asset inventory".into());
    }
    for name in expected {
        let path = assets.join(name);
        if !path.symlink_metadata()?.is_file()
            || !path.canonicalize()?.starts_with(assets)
            || pins.get(name).and_then(Value::as_str) != Some(hash(&path)?.as_str())
        {
            return Err("isolated production asset differs from its qualification digest".into());
        }
    }
    Ok(())
}
pub(super) fn run(
    run_id: u64,
    head: &str,
    assets: &Path,
    runner: &Path,
    lima_home: &Path,
    check_only: bool,
) -> Result<()> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Err(
            "isolated release runner is qualified only on native Apple Silicon macOS".into(),
        );
    }
    let cancel = Cancellation::install()?;
    let runner = private_directory(runner)?;
    let assets = assets.canonicalize()?;
    let lima_home = lima_home.canonicalize()?;
    for path in [&runner, &assets, &lima_home] {
        if path.to_string_lossy().contains(['\n', '\r']) {
            return Err("invalid runner path".into());
        }
    }
    verify_assets(&assets)?;
    if !lima_home.join("enterprise/ssh.config").is_file() {
        return Err("missing isolated enterprise SSH configuration".into());
    }
    let dedicated = readiness(run_id, head, &cancel)?;
    if check_only {
        println!(
            "{}",
            json!({"stage":"isolated-runner-admission","passed":true,"run_id":run_id,"head":head,"registered":false})
        );
        return Ok(());
    }
    let allowed = [
        "HOME",
        "USER",
        "LOGNAME",
        "PATH",
        "SHELL",
        "TMPDIR",
        "LANG",
        "LC_ALL",
        "LC_CTYPE",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "NO_PROXY",
        "http_proxy",
        "https_proxy",
        "all_proxy",
        "no_proxy",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
        "REQUESTS_CA_BUNDLE",
        "CURL_CA_BUNDLE",
        "GIT_SSL_CAINFO",
    ];
    let environment: BTreeMap<_, _> = std::env::vars_os()
        .filter(|(key, _)| allowed.iter().any(|allowed| key == allowed))
        .collect();
    let command = |program: &str| {
        let mut command = Command::new(program);
        command
            .current_dir(&runner)
            .env_clear()
            .envs(&environment)
            .env("FASTGENTIC_QUALIFIED_ASSETS", &assets)
            .env("LIMA_HOME", &lima_home);
        command
    };
    let mut environment_file = private_file(&runner.join(".env"), true)?;
    writeln!(
        environment_file,
        "FASTGENTIC_QUALIFIED_ASSETS={}\nLIMA_HOME={}",
        assets.display(),
        lima_home.display()
    )?;
    environment_file.sync_all()?;
    let registration = api(
        &format!("repos/{REPO}/actions/runners/registration-token"),
        true,
        &cancel,
    )?;
    let token = registration["token"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or("missing runner registration token")?;
    let configuration_log =
        private_file(&runner.join(format!("configuration-{run_id}.log")), false)?;
    let name = format!("fastgentic-release-{run_id}");
    let mut config = command("./config.sh");
    if dedicated.is_some() {
        config.arg("--no-default-labels");
    }
    let registered = source_build::execute(
        config
            .args([
                "--unattended",
                "--ephemeral",
                "--disableupdate",
                "--url",
                &format!("https://github.com/{REPO}"),
                "--name",
                &name,
                "--labels",
                dedicated.as_deref().unwrap_or("fastgentic-release"),
                "--work",
                "_work",
            ])
            .env("ACTIONS_RUNNER_INPUT_TOKEN", token)
            .stdout(configuration_log.try_clone()?)
            .stderr(configuration_log),
        "register-one-job-runner",
        120,
        &cancel,
    );
    drop(registration);
    let cleanup = Cancellation::for_cleanup();
    let list = format!("repos/{REPO}/actions/runners?");
    let runners = pages(&list, "runners", &cleanup)?;
    let own = runners
        .iter()
        .find(|r| r["name"] == name)
        .ok_or("missing production runner registration")?;
    let id = own["id"].as_u64().ok_or("missing production runner ID")?;
    let outcome = (|| -> Result<()> {
        registered?;
        if runners.len() != 1
            || dedicated.as_ref().is_some_and(|label| {
                !own["labels"]
                    .as_array()
                    .is_some_and(|items| items.len() == 1 && items[0]["name"] == *label)
            })
        {
            return Err("unexpected production runner labels or competing registration".into());
        }
        let log = private_file(&runner.join(format!("execution-{run_id}.log")), false)?;
        source_build::execute(
            command("./run.sh")
                .arg("--once")
                .stdout(log.try_clone()?)
                .stderr(log),
            "isolated-production-fixture",
            3600,
            &cancel,
        )
    })();
    if pages(&list, "runners", &cleanup)?
        .iter()
        .any(|r| r["id"] == id && r["name"] == name)
    {
        remove_owned_runner(id, &cleanup)?;
    }
    outcome?;
    println!(
        "{}",
        json!({"stage":"ephemeral-runner-exited","run_id":run_id,"head":head,"github_result_required":true})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_installer_requires_the_approved_push_job_attempt_and_no_other_labels() {
        let head = "b".repeat(64);
        let run = json!({"id":921,"head_sha":head,"head_branch":"main","run_attempt":3,"event":"push","path":".github/workflows/publish-main.yml","head_repository":{"full_name":REPO},"repository":{"full_name":REPO}});
        let branch = json!({"sha":head});
        let job = json!({"id":137,"run_id":921,"head_sha":head,"run_attempt":3,"name":"build (macos-15, aarch64-apple-darwin)","status":"queued","labels":["fastgentic-mac-build-921-3"]});
        let accept = |r: &Value, j: &Value| {
            admit_mac(
                MacJob::Installer(3),
                r,
                &branch,
                std::slice::from_ref(j),
                921,
                &head,
            )
        };
        assert_eq!(accept(&run, &job).unwrap(), 137);
        for (key, value) in [
            ("event", json!("pull_request")),
            ("event", json!("workflow_dispatch")),
            ("head_branch", json!("fork")),
            ("head_sha", json!("c".repeat(64))),
            ("run_attempt", json!(2)),
            ("id", json!(922)),
            ("head_repository", json!({"full_name":"other/repo"})),
            ("path", json!("other.yml")),
        ] {
            let mut wrong = run.clone();
            wrong[key] = value;
            assert!(accept(&wrong, &job).is_err(), "{key}");
        }
        for (key, value) in [
            ("status", json!("in_progress")),
            ("name", json!("preview")),
            ("labels", json!(["fastgentic-house-921"])),
            (
                "labels",
                json!(["fastgentic-mac-build-921-3", "self-hosted"]),
            ),
            ("head_sha", json!("c".repeat(64))),
            ("run_attempt", json!(2)),
            ("run_id", json!(922)),
        ] {
            let mut wrong = job.clone();
            wrong[key] = value;
            assert!(accept(&run, &wrong).is_err(), "{key}");
        }
        assert!(
            admit_mac(
                MacJob::House,
                &run,
                &branch,
                std::slice::from_ref(&job),
                921,
                &head
            )
            .is_err()
        );
        assert!(
            admit_mac(
                MacJob::Installer(3),
                &run,
                &branch,
                &[job.clone(), job],
                921,
                &head
            )
            .is_err()
        );
        let workflow = include_str!("../../../.github/workflows/publish-main.yml");
        assert!(
            workflow.contains(
                "format('fastgentic-mac-build-{0}-{1}', github.run_id, github.run_attempt)"
            )
        );
    }

    #[test]
    fn engine_runner_is_scoped_to_the_reviewed_release_attempt() {
        let head = "a".repeat(64);
        let run = json!({"id":921,"repository":{"full_name":REPO},"head_repository":{"full_name":REPO},"head_branch":"release/test","head_sha":head,"run_attempt":2,"status":"in_progress","event":"push","path":".github/workflows/qualify-engines.yml"});
        let branch = json!({"sha":head});
        let job = json!({"id":123,"run_id":921,"run_attempt":2,"name":"engines (macos-15, aarch64-apple-darwin)","status":"queued","labels":["fastgentic-mac-engines-921-2"],"head_sha":head});
        let admit = |r: &Value, j: &Value| {
            admit_mac(
                MacJob::Engines(2),
                r,
                &branch,
                std::slice::from_ref(j),
                921,
                &head,
            )
        };
        assert_eq!(admit(&run, &job).unwrap(), 123);
        let mut manual = run.clone();
        manual["event"] = json!("workflow_dispatch");
        assert_eq!(admit(&manual, &job).unwrap(), 123);
        for (key, value) in [
            ("head_branch", json!("main")),
            ("head_branch", json!("pull/123")),
            ("event", json!("pull_request")),
            ("head_sha", json!("b".repeat(64))),
            ("run_attempt", json!(1)),
            ("status", json!("completed")),
            ("path", json!(".github/workflows/publish-main.yml")),
            ("head_repository", json!({"full_name":"someone/else"})),
        ] {
            let mut other = run.clone();
            other[key] = value;
            assert!(admit(&other, &job).is_err());
        }
        for (key, value) in [
            ("labels", json!(["macos-15"])),
            (
                "labels",
                json!(["fastgentic-mac-engines-921-2", "self-hosted"]),
            ),
            ("status", json!("in_progress")),
            ("run_attempt", json!(1)),
            ("run_id", json!(922)),
            ("name", json!("build (macos-15, aarch64-apple-darwin)")),
        ] {
            let mut other = job.clone();
            other[key] = value;
            assert!(admit(&run, &other).is_err());
        }
        assert!(
            admit_mac(
                MacJob::Engines(2),
                &run,
                &branch,
                &[job.clone(), job],
                921,
                &head
            )
            .is_err()
        );
    }

    #[test]
    fn website_admission_is_exact_head_job_and_unique_label_without_production_labels() {
        let head = "a".repeat(64);
        let run_id = 921;
        let run = json!({"head_sha":head,"head_branch":"release/v0.3.0-pipeline-recovery","event":"workflow_dispatch","path":".github/workflows/publish-main.yml","head_repository":{"full_name":REPO}});
        let branch = json!({"sha":head});
        let job = json!({"id":123,"name":"demo-qualification / qualify (house-buying-assisted)","status":"queued","labels":["fastgentic-house-921"]});
        assert_eq!(
            admit_mac(
                MacJob::House,
                &run,
                &branch,
                std::slice::from_ref(&job),
                run_id,
                &head
            )
            .unwrap(),
            123
        );
        assert!(
            !eligible(&job),
            "website jobs cannot consume the production runner"
        );
        for labels in [
            json!(["self-hosted", "macOS", "ARM64", "fastgentic-release"]),
            json!(["self-hosted", "fastgentic-p3"]),
            json!(["fastgentic-house-922"]),
            json!(["self-hosted", "fastgentic-house-921"]),
        ] {
            let mut other = job.clone();
            other["labels"] = labels;
            assert!(!isolated_job(&other, "fastgentic-house-921"));
        }
        let mut other = run.clone();
        other["event"] = json!("pull_request");
        assert!(
            admit_mac(
                MacJob::House,
                &other,
                &branch,
                std::slice::from_ref(&job),
                run_id,
                &head
            )
            .is_err()
        );
        other = run.clone();
        other["head_repository"]["full_name"] = json!("another/repository");
        assert!(
            admit_mac(
                MacJob::House,
                &other,
                &branch,
                std::slice::from_ref(&job),
                run_id,
                &head
            )
            .is_err()
        );
        assert!(
            admit_mac(
                MacJob::House,
                &run,
                &json!({"sha":"b".repeat(64)}),
                std::slice::from_ref(&job),
                run_id,
                &head
            )
            .is_err()
        );
        assert!(
            admit_mac(
                MacJob::House,
                &run,
                &branch,
                &[job.clone(), job.clone()],
                run_id,
                &head
            )
            .is_err()
        );
        let mut wrong = job;
        wrong["name"] = json!("demo-qualification / qualify (house-buying)");
        assert!(
            admit_mac(
                MacJob::House,
                &run,
                &branch,
                std::slice::from_ref(&wrong),
                run_id,
                &head
            )
            .is_err()
        );
        wrong["name"] = json!("other-job");
        assert!(admit_mac(MacJob::House, &run, &branch, &[wrong], run_id, &head).is_err());
    }
    #[test]
    fn isolated_example_admission_requires_a_declared_memory_bound_job() {
        let head = "a".repeat(64);
        let mut run = json!({"id":921,"event":"workflow_dispatch","head_branch":"main","path":".github/workflows/example.yml","repository":{"full_name":REPO},"head_repository":{"full_name":REPO},"head_sha":head,"run_attempt":2});
        let mut job = json!({"run_id":921,"run_attempt":2,"head_sha":head,"id":7,"status":"queued","name":"demo-qualification / qualify (house-buying-assisted)","labels":["fastgentic-house-921"]});
        let branch = json!({"sha":head});
        let valid = |run: &Value, job: &Value| {
            admit_mac(
                MacJob::House,
                run,
                &branch,
                std::slice::from_ref(job),
                921,
                &head,
            )
            .is_ok()
        };
        assert!(valid(&run, &job));
        job["run_attempt"] = json!(1);
        assert!(!valid(&run, &job));
        job["run_attempt"] = json!(2);
        job["name"] = json!("demo-qualification / qualify (review-desk)");
        assert!(!valid(&run, &job));
        run["event"] = json!("pull_request");
        assert!(!valid(&run, &job));
    }

    #[test]
    fn runner_admission_requires_unique_exact_main_production_job() {
        let head = "a".repeat(64);
        let run = json!({"id":921,"head_repository":{"full_name":REPO},"head_sha":head,"head_branch":"main","event":"workflow_dispatch","repository":{"full_name":REPO},"path":".github/workflows/production.yml"});
        let main = json!({"sha":head});
        let job = json!({"name":"production-fixture","status":"queued","labels":["self-hosted","macOS","ARM64","fastgentic-release"]});
        let legacy = json!({"name":"quickstart","status":"queued","labels":["self-hosted","macOS","ARM64","fastgentic-p3"]});
        assert!(
            !eligible(&legacy),
            "legacy acceptance must not consume the isolated production runner"
        );
        assert!(
            admit(&run, &main, std::slice::from_ref(&job), &head)
                .unwrap()
                .is_none()
        );
        let mut scoped = job.clone();
        scoped["labels"] = json!(["fastgentic-release-921"]);
        assert_eq!(
            admit(&run, &main, &[scoped.clone()], &head)
                .unwrap()
                .as_deref(),
            Some("fastgentic-release-921")
        );
        for labels in [
            json!(["fastgentic-release-922"]),
            json!(["self-hosted"]),
            json!(["fastgentic-release-921", "macOS"]),
        ] {
            scoped["labels"] = labels;
            assert!(admit(&run, &main, &[scoped.clone()], &head).is_err());
        }
        assert!(admit(&run, &main, &[job.clone(), job.clone()], &head).is_err());
        assert!(
            admit(
                &run,
                &json!({"sha":"b".repeat(64)}),
                std::slice::from_ref(&job),
                &head
            )
            .is_err()
        );
        let mut other = run.clone();
        other["event"] = json!("push");
        other["path"] = json!(".github/workflows/publish-main.yml");
        assert!(admit(&other, &main, std::slice::from_ref(&job), &head).is_err());
        other["event"] = json!("pull_request");
        assert!(admit(&other, &main, std::slice::from_ref(&job), &head).is_err());
        let mut labels = job.clone();
        labels["labels"] = json!(["self-hosted", "other"]);
        assert!(!eligible(&labels));
        let mut missing = job;
        missing["name"] = json!("another-job");
        assert!(admit(&run, &main, &[missing], &head).is_err());
    }
}
