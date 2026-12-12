//! One-job release runner admission. Registration tokens stay in child environment.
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
fn admit(run: &Value, main: &Value, jobs: &[Value], head: &str) -> Result<()> {
    if !build_provenance::commit(head)
        || run["head_sha"] != head
        || main["sha"] != head
        || run["head_branch"] != "main"
        || run["event"] != "push"
        || run["path"] != ".github/workflows/publish-main.yml"
        || jobs.iter().filter(|job| eligible(job)).count() != 1
        || !jobs
            .iter()
            .any(|job| eligible(job) && job["name"] == "production-fixture")
    {
        return Err(
            "runner requires the unique queued production fixture on the exact current main push"
                .into(),
        );
    }
    Ok(())
}
fn readiness(run_id: u64, head: &str, cancel: &Cancellation) -> Result<()> {
    let prefix = format!("repos/{REPO}/actions");
    let run = api(&format!("{prefix}/runs/{run_id}"), false, cancel)?;
    let main = api(&format!("repos/{REPO}/commits/main"), false, cancel)?;
    let jobs = pages(
        &format!("{prefix}/runs/{run_id}/jobs?filter=latest"),
        "jobs",
        cancel,
    )?;
    admit(&run, &main, &jobs, head)?;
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
                .any(eligible)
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
    Ok(())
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
            || !path.canonicalize()?.starts_with(&assets)
            || pins.get(name).and_then(Value::as_str) != Some(hash(&path)?.as_str())
        {
            return Err("isolated production asset differs from its qualification digest".into());
        }
    }
    readiness(run_id, head, &cancel)?;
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
    source_build::execute(
        command("./config.sh")
            .args([
                "--unattended",
                "--ephemeral",
                "--disableupdate",
                "--url",
                &format!("https://github.com/{REPO}"),
                "--name",
                &format!("fastgentic-release-{run_id}"),
                "--labels",
                "fastgentic-release",
                "--work",
                "_work",
            ])
            .env("ACTIONS_RUNNER_INPUT_TOKEN", token)
            .stdout(configuration_log.try_clone()?)
            .stderr(configuration_log),
        "register-one-job-runner",
        120,
        &cancel,
    )?;
    drop(registration);
    let execution_log = private_file(&runner.join(format!("execution-{run_id}.log")), false)?;
    source_build::execute(
        command("./run.sh")
            .arg("--once")
            .stdout(execution_log.try_clone()?)
            .stderr(execution_log),
        "isolated-production-fixture",
        3600,
        &cancel,
    )?;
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
    fn runner_admission_requires_unique_exact_main_production_job() {
        let head = "a".repeat(64);
        let run = json!({"head_sha":head,"head_branch":"main","event":"push","path":".github/workflows/publish-main.yml"});
        let main = json!({"sha":head});
        let job = json!({"name":"production-fixture","status":"queued","labels":["self-hosted","macOS","ARM64","fastgentic-release"]});
        let legacy = json!({"name":"quickstart","status":"queued","labels":["self-hosted","macOS","ARM64","fastgentic-p3"]});
        assert!(
            !eligible(&legacy),
            "legacy acceptance must not consume the isolated production runner"
        );
        assert!(admit(&run, &main, std::slice::from_ref(&job), &head).is_ok());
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
