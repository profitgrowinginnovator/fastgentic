//! Foreground provisioning for one reviewed main run. Readiness is a scheduling
//! hint only. The existing launchers independently enforce admission at pickup.
use super::*;
use std::time::{Duration, Instant};

pub(super) const ARCHIVE_SHA: &str =
    "7858ee3f0b31047857e4d2a5ab1858ac57dc585152033cc3c806434376826962";
const ARCHIVE: &str = "https://github.com/actions/runner/releases/download/v2.339.1/actions-runner-osx-arm64-2.339.1.tar.gz";

fn attempt(run: &Value, current: &Value, head: &str) -> Result<u64> {
    if !build_provenance::commit(head)
        || current["sha"] != head
        || run["head_sha"] != head
        || run["head_branch"] != "main"
        || run["head_repository"]["full_name"] != REPO
        || !(super::production_run(run)
            || super::isolated_example(run)
            || (run["path"] == ".github/workflows/publish-main.yml"
                && matches!(run["event"].as_str(), Some("push" | "workflow_dispatch"))))
    {
        return Err("requires an exact current-main publication run from this repository".into());
    }
    run["run_attempt"]
        .as_u64()
        .filter(|v| *v > 0)
        .ok_or_else(|| "missing run attempt".into())
}

fn private_temp() -> Result<tempfile::TempDir> {
    let dir = tempfile::Builder::new().prefix("fg-isolated-").tempdir()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700))?;
    }
    private_directory(dir.path())?;
    Ok(dir)
}

fn notify_ready(
    id: u64,
    head: &str,
    attempt: u64,
    role: &str,
    cancel: &Cancellation,
) -> Result<()> {
    source_build::execute(
        Command::new("gh").args([
            "api",
            "--silent",
            "--method",
            "POST",
            &format!("repos/{REPO}/statuses/{head}"),
            "-f",
            "state=success",
            "-f",
            &format!("context=fastgentic/ready/{id}/{attempt}/{role}"),
            "-f",
            "description=Trusted Mac prerequisites verified, qualification still required",
        ]),
        "advertise-isolated-capacity",
        30,
        cancel,
    )
}

fn production(
    assets: Option<PathBuf>,
    lima: Option<PathBuf>,
    work: &Path,
    cancel: &Cancellation,
) -> Result<(PathBuf, PathBuf)> {
    let directory = |value: Option<PathBuf>, name: &str| -> Result<PathBuf> {
        Ok(value
            .or_else(|| std::env::var_os(name).map(PathBuf::from))
            .ok_or_else(|| format!("set {name} or provide an explicit directory"))?
            .canonicalize()
            .map_err(|e| format!("{name} directory unavailable: {e}"))?)
    };
    let assets = directory(assets, "FASTGENTIC_QUALIFIED_ASSETS")?;
    verify_assets(&assets)?;
    let lima = directory(lima, "LIMA_HOME")?;
    if !lima.join("enterprise/ssh.config").is_file() {
        return Err("missing LIMA_HOME/enterprise/ssh.config".into());
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    production_image::preflight(&lima, work, cancel)?;
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    let _ = (work, cancel);
    Ok((assets, lima))
}

fn download_runner(work: &Path, cancel: &Cancellation) -> Result<PathBuf> {
    let archive = work.join("runner.tar.gz");
    source_build::execute(
        Command::new("curl")
            .args([
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "-fsSL",
                "--retry",
                "2",
                "-o",
            ])
            .arg(&archive)
            .arg(ARCHIVE),
        "fetch-runner",
        240,
        cancel,
    )?;
    if hash(&archive)? != ARCHIVE_SHA {
        return Err("GitHub runner archive digest mismatch".into());
    }
    Ok(archive)
}

pub(crate) fn mac_engines(id: u64, head: &str, expected: u64, check_only: bool) -> Result<()> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64"))
        || expected == 0
        || !build_provenance::commit(head)
    {
        return Err(
            "requires a native Apple Silicon host, exact commit and positive attempt".into(),
        );
    }
    let revision = capture(Command::new("git").args(["rev-parse", "HEAD"]))?;
    let workflow =
        capture(Command::new("git").args(["show", "HEAD:.github/workflows/qualify-engines.yml"]))?;
    let pin = capture(Command::new("git").args(["show", "HEAD:scripts/binstall/engine-source"]))?;
    if std::str::from_utf8(&revision)?.trim() != head
        || workflow != include_bytes!("../../../../.github/workflows/qualify-engines.yml")
        || std::str::from_utf8(&pin)?.trim() != engines::source()?
    {
        return Err(
            "engine runner must match the reviewed checkout, workflow and source pin".into(),
        );
    }
    engines::check_sources()?;
    let cancel = Cancellation::install()?;
    let work = private_temp()?;
    download_runner(work.path(), &cancel)?;
    run_once(id, head, work.path(), check_only, MacJob::Engines(expected))
}

pub(crate) fn mac_build(id: u64, head: &str, expected: u64, check_only: bool) -> Result<()> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Err("local installer builds require native Apple Silicon".into());
    }
    let cancel = Cancellation::install()?;
    let run = api(&format!("repos/{REPO}/actions/runs/{id}"), false, &cancel)?;
    let current = api(&format!("repos/{REPO}/commits/main"), false, &cancel)?;
    if attempt(&run, &current, head)? != expected
        || run["event"] != "push"
        || run["status"] == "completed"
    {
        return Err("requires an active main push at the exact approved attempt".into());
    }
    let work = private_temp()?;
    download_runner(work.path(), &cancel)?;
    run_once(
        id,
        head,
        work.path(),
        check_only,
        MacJob::Installer(expected),
    )
}

pub(crate) fn watch(
    id: u64,
    head: &str,
    assets: Option<PathBuf>,
    lima: Option<PathBuf>,
    temporary_vm: bool,
    check_only: bool,
) -> Result<()> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Err("provisioning requires a trusted Apple Silicon Mac".into());
    }
    let cancel = Cancellation::install()?;
    let prefix = format!("repos/{REPO}/actions/runs/{id}");
    let current = || api(&format!("repos/{REPO}/commits/main"), false, &cancel);
    let first = api(&prefix, false, &cancel)?;
    let initial = attempt(&first, &current()?, head)?;
    if first["status"] == "completed" {
        return Err("run already completed".into());
    }
    let work = private_temp()?;
    let promoting = super::production_run(&first);
    let house = qualification::host_memory(&cancel)
        .and_then(|n| qualification::require_memory(n, 16 * 1024 * 1024 * 1024));
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    let mut owned_vm = None;
    if temporary_vm && !promoting {
        return Err("temporary VM requires an explicit production promotion".into());
    }
    let prod = promoting.then(|| {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        let lima = if temporary_vm {
            let source = assets
                .clone()
                .or_else(|| std::env::var_os("FASTGENTIC_QUALIFIED_ASSETS").map(PathBuf::from))
                .ok_or("missing qualified assets")?;
            verify_assets(&source.canonicalize()?)?;
            owned_vm = Some(production_image::DisposableVm::start(&cancel)?);
            owned_vm.as_ref().map(|vm| vm.home().to_path_buf())
        } else {
            lima
        };
        production(assets, lima, work.path(), &cancel)
    });
    let house_ready = !promoting && house.is_ok();
    let ready = prod.as_ref().is_some_and(Result::is_ok);
    if !promoting {
        house?;
    } else if let Some(Err(error)) = prod.as_ref() {
        return Err(format!("production preflight failed: {error}").into());
    }
    let archive = download_runner(work.path(), &cancel)?;
    println!(
        "{}",
        json!({"run":id,"attempt":initial,"house":house_ready,"production":ready,"registered":false})
    );
    if check_only {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        if let Some(vm) = owned_vm.take() {
            vm.close()?;
        }
        return Ok(());
    }
    if attempt(&api(&prefix, false, &cancel)?, &current()?, head)? != initial {
        return Err("attempt changed".into());
    }
    if house_ready {
        notify_ready(id, head, initial, "house", &cancel)?;
    }
    if ready {
        notify_ready(id, head, initial, "production", &cancel)?;
    }
    let start = Instant::now();
    let mut served = BTreeSet::new();
    let mut failed = false;
    while start.elapsed() < Duration::from_secs(4 * 3600) {
        cancel.check("provision-release")?;
        let run = api(&prefix, false, &cancel)?;
        if attempt(&run, &current()?, head)? != initial {
            return Err("attempt changed, restart provisioning".into());
        }
        if run["status"] == "completed" {
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            if let Some(vm) = owned_vm.take() {
                vm.close()?;
            }
            return if failed || run["conclusion"] != "success" {
                Err("release attempt incomplete, inspect GitHub jobs".into())
            } else {
                Ok(())
            };
        }
        let jobs = pages(&format!("{prefix}/jobs?filter=latest"), "jobs", &cancel)?;
        let queued = |name: &str| {
            jobs.iter()
                .any(|j| j["name"] == name && j["status"] == "queued")
        };
        let result = if house_ready
            && jobs
                .iter()
                .any(|j| j["status"] == "queued" && super::house_job(&run, j))
            && served.insert("house")
        {
            let runner = private_temp()?;
            fs::copy(&archive, runner.path().join("runner.tar.gz"))?;
            Some(run_website(id, head, runner.path(), false))
        } else if let Some(Ok((assets, lima))) = &prod
            && queued("production-fixture")
            && served.insert("production")
        {
            let runner = private_temp()?;
            if hash(&archive)? != ARCHIVE_SHA {
                return Err("runner archive changed".into());
            }
            source_build::execute(
                Command::new("/usr/bin/tar")
                    .arg("-xzf")
                    .arg(&archive)
                    .current_dir(runner.path()),
                "extract-production-runner",
                120,
                &cancel,
            )?;
            Some(super::run(id, head, assets, runner.path(), lima, false))
        } else {
            None
        };
        if let Some(Err(e)) = result {
            failed = true;
            eprintln!("Isolated job failed: {e}");
        }
        for _ in 0..20 {
            cancel.check("provision-release")?;
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    Err("isolated provisioning deadline exceeded".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_untrusted_or_stale_release_requests() {
        let sha = "a".repeat(64);
        let current = json!({"sha":sha});
        let run = json!({"head_branch":"main","head_sha":sha,"head_repository":{"full_name":REPO},"event":"push","path":".github/workflows/publish-main.yml","run_attempt":2});
        assert_eq!(attempt(&run, &current, &sha).unwrap(), 2);
        let mut promotion = run.clone();
        promotion["path"] = json!(".github/workflows/production.yml");
        assert!(attempt(&promotion, &current, &sha).is_err());
        promotion["event"] = json!("workflow_dispatch");
        promotion["repository"] = json!({"full_name": REPO});
        assert_eq!(attempt(&promotion, &current, &sha).unwrap(), 2);
        assert!(!super::super::production_run(&run));
        for (key, value) in [
            ("head_branch", json!("feature")),
            ("event", json!("pull_request")),
            ("head_repository", json!({"full_name":"other/fork"})),
            ("path", json!("other.yml")),
            ("run_attempt", json!(0)),
        ] {
            let mut changed = run.clone();
            changed[key] = value;
            assert!(attempt(&changed, &current, &sha).is_err());
        }
        assert!(attempt(&run, &json!({"sha":"b".repeat(64)}), &sha).is_err());
    }
}
