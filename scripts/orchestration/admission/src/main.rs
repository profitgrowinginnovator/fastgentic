mod worker;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Control {
    #[serde(skip)]
    revision: [u8; 32],
    paused: bool,
    resources: worker::Resources,
    mirror: PathBuf,
    backlog: PathBuf,
    backlog_sha256: String,
    base: String,
    bindings: Vec<Binding>,
    accepted: Vec<Acceptance>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    issue: u64,
    task: String,
    approved_base: String,
    attempt_limit: u64,
    heavy: bool,
    write_scopes: Vec<PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Acceptance {
    task: String,
    brief_sha256: String,
    checked_head: String,
    review_head: String,
    owner_approved_head: String,
    integrated_commit: String,
    blockers: Vec<String>,
}

#[derive(Deserialize)]
struct Backlog {
    tasks: Vec<Task>,
}

#[derive(Deserialize)]
struct Task {
    id: String,
    brief: String,
    brief_sha256: String,
    dependencies: Vec<String>,
    resource_class: ResourceClass,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum ResourceClass {
    BoundedRust,
    BrowserOrHeavyBuild,
    EngineeringPilot,
}

fn require(condition: bool, reason: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(reason.into())
    }
}

fn commit_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.as_bytes().iter().all(|c| c.is_ascii_hexdigit())
}

fn git(cwd: &Path, args: &[&OsStr]) -> Result<Vec<u8>> {
    let output = Command::new("/usr/bin/git")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .arg("--no-replace-objects")
        .arg("-c")
        .arg("core.hooksPath=/dev/null")
        .args(args)
        .current_dir(cwd)
        .output()?;
    require(
        output.status.success(),
        "Git verification or checkout failed",
    )?;
    Ok(output.stdout)
}

fn validate_task<'a>(
    task: &'a Task,
    graph: &HashMap<&str, &'a Task>,
    control: &Control,
    accepted: &HashMap<&str, &Acceptance>,
    visiting: &mut HashSet<&'a str>,
    validated: &mut HashSet<&'a str>,
) -> Result<()> {
    if validated.contains(task.id.as_str()) {
        return Ok(());
    }
    require(visiting.insert(&task.id), "cyclic task dependency")?;
    let active = task.brief == format!("prs/PR-{}.md", task.id);
    let archived = accepted.contains_key(task.id.as_str())
        && task.brief == format!("prs/done/PR-{}.md", task.id);
    require(
        (0..=16).any(|number| task.id == format!("RD-{number}")) && (active || archived),
        "invalid brief path",
    )?;
    let object = format!("{}:{}", control.base, task.brief);
    let brief = git(&control.mirror, &["show".as_ref(), object.as_ref()])?;
    require(
        format!("{:x}", Sha256::digest(brief)) == task.brief_sha256,
        "brief digest mismatch",
    )?;

    for dependency in &task.dependencies {
        let predecessor = graph.get(dependency.as_str()).ok_or("unknown dependency")?;
        validate_task(predecessor, graph, control, accepted, visiting, validated)?;
        let receipt = accepted
            .get(dependency.as_str())
            .ok_or("dependency lacks verified acceptance")?;
        require(
            receipt.brief_sha256 == predecessor.brief_sha256
                && receipt.blockers.is_empty()
                && commit_id(&receipt.checked_head)
                && receipt.checked_head == receipt.review_head
                && receipt.checked_head == receipt.owner_approved_head
                && commit_id(&receipt.integrated_commit),
            "dependency acceptance does not match its brief and approved head",
        )?;
        git(
            &control.mirror,
            &[
                "merge-base".as_ref(),
                "--is-ancestor".as_ref(),
                receipt.checked_head.as_ref(),
                receipt.integrated_commit.as_ref(),
            ],
        )?;
        git(
            &control.mirror,
            &[
                "merge-base".as_ref(),
                "--is-ancestor".as_ref(),
                receipt.integrated_commit.as_ref(),
                control.base.as_ref(),
            ],
        )?;
    }
    visiting.remove(task.id.as_str());
    validated.insert(&task.id);
    Ok(())
}

fn track_attempt(state: &Path, binding: &Binding, task: &Task) -> Result<()> {
    let file = format!(
        "{}-{}-{}.attempts",
        task.id, task.brief_sha256, binding.approved_base
    );
    let mut ledger = OpenOptions::new()
        .create(true)
        .append(true)
        .open(state.join(file))?;
    ledger.try_lock()?;
    require(
        ledger.metadata()?.len() < binding.attempt_limit,
        "launch retry budget exhausted",
    )?;
    ledger.write_all(b"1")?;
    ledger.sync_all()?;
    File::open(state)?.sync_all()?;
    Ok(())
}

fn control_directory() -> Result<PathBuf> {
    let location =
        std::env::var_os("FASTGENTIC_SYMPHONY_CONTROL").ok_or("missing control directory")?;
    Ok(fs::canonicalize(location)?)
}

fn read_control(state: &Path) -> Result<Control> {
    let bytes = fs::read(state.join("control.json"))?;
    let mut control: Control = serde_json::from_slice(&bytes)?;
    control.revision = Sha256::digest(bytes).into();
    Ok(control)
}

fn read_backlog(control: &Control) -> Result<Backlog> {
    let bytes = fs::read(&control.backlog)?;
    require(
        format!("{:x}", Sha256::digest(&bytes)) == control.backlog_sha256,
        "backlog snapshot digest mismatch",
    )?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn run(mode: &OsStr, workspace: &Path) -> Result<()> {
    let state = control_directory()?;
    let root =
        std::env::var_os("FASTGENTIC_SYMPHONY_WORKSPACES").ok_or("missing workspace root")?;
    let root = fs::canonicalize(root)?;
    let canonical = fs::canonicalize(workspace)?;
    require(
        !state.starts_with(&root)
            && !root.starts_with(&state)
            && canonical.parent() == Some(&root)
            && canonical.file_name() == workspace.file_name(),
        "control state and per-issue workspaces must be isolated",
    )?;
    let workspace = canonical;
    let identifier = workspace
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or("invalid workspace name")?;
    let issue: u64 = identifier
        .strip_prefix("GH-")
        .ok_or("workspace is not a GitHub issue")?
        .parse()?;
    require(
        issue > 0 && identifier == format!("GH-{issue}"),
        "invalid issue identity",
    )?;

    let mut control = read_control(&state)?;
    require(
        !control.paused && commit_id(&control.base),
        "admission paused or no verified base",
    )?;
    control.mirror = fs::canonicalize(&control.mirror)?;
    control.backlog = fs::canonicalize(&control.backlog)?;
    require(
        !control.mirror.starts_with(&root) && !control.backlog.starts_with(&root),
        "mirror or backlog is worker-writable",
    )?;
    let mut issue_ids = HashSet::new();
    let mut task_ids = HashSet::new();
    for entry in &control.bindings {
        require(
            entry.issue > 0 && issue_ids.insert(entry.issue) && task_ids.insert(&entry.task),
            "ambiguous issue binding",
        )?;
    }
    let binding = control
        .bindings
        .iter()
        .find(|entry| entry.issue == issue)
        .ok_or("issue has no trusted binding")?;
    require(
        binding.approved_base == control.base && (1..=3).contains(&binding.attempt_limit),
        "scope not approved for this base or invalid attempt limit",
    )?;
    let backlog = read_backlog(&control)?;
    let graph: HashMap<_, _> = backlog
        .tasks
        .iter()
        .map(|task| (task.id.as_str(), task))
        .collect();
    require(
        graph.len() == backlog.tasks.len(),
        "duplicate task ID in backlog",
    )?;
    let task = graph.get(binding.task.as_str()).ok_or("unknown task")?;
    require(
        binding.heavy || !matches!(task.resource_class, ResourceClass::BrowserOrHeavyBuild),
        "heavy milestone requires a heavy worker reservation",
    )?;
    let accepted: HashMap<_, _> = control
        .accepted
        .iter()
        .map(|record| (record.task.as_str(), record))
        .collect();
    require(
        accepted.len() == control.accepted.len(),
        "ambiguous dependency acceptance",
    )?;
    require(
        !accepted.contains_key(task.id.as_str()),
        "task already accepted",
    )?;
    validate_task(
        task,
        &graph,
        &control,
        &accepted,
        &mut HashSet::new(),
        &mut HashSet::new(),
    )?;
    let branch = format!("symphony/{}", task.id);

    match mode.to_str() {
        Some("bootstrap") => {
            control.resources.verify_host(&workspace)?;
            git(
                &workspace,
                &[
                    "clone".as_ref(),
                    "--no-local".as_ref(),
                    "--no-tags".as_ref(),
                    "--no-checkout".as_ref(),
                    "--".as_ref(),
                    control.mirror.as_os_str(),
                    ".".as_ref(),
                ],
            )?;
            git(
                &workspace,
                &["remote".as_ref(), "remove".as_ref(), "origin".as_ref()],
            )?;
            git(
                &workspace,
                &[
                    "switch".as_ref(),
                    "-c".as_ref(),
                    branch.as_ref(),
                    control.base.as_ref(),
                ],
            )?;
        }
        Some("check" | "serve") => {
            let top = git(
                &workspace,
                &["rev-parse".as_ref(), "--show-toplevel".as_ref()],
            )?;
            let top = std::str::from_utf8(&top)?.trim_end_matches('\n');
            require(
                Path::new(top) == workspace,
                "task checkout does not own its workspace",
            )?;
            let current = git(
                &workspace,
                &["symbolic-ref".as_ref(), "--short".as_ref(), "HEAD".as_ref()],
            )?;
            require(
                current.strip_suffix(b"\n") == Some(branch.as_bytes()),
                "unexpected task branch",
            )?;
            let head = git(&workspace, &["rev-parse".as_ref(), "HEAD".as_ref()])?;
            let head = std::str::from_utf8(&head)?.trim();
            require(commit_id(head), "invalid workspace head")?;
            git(
                &workspace,
                &[
                    "merge-base".as_ref(),
                    "--is-ancestor".as_ref(),
                    control.base.as_ref(),
                    head.as_ref(),
                ],
            )?;
            if mode == "serve" {
                worker::serve(&state, &workspace, &control, binding, task)?;
            }
        }
        _ => return Err("expected bootstrap, check or serve".into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let result = match args.as_slice() {
        [mode, source] if mode == "publish" => {
            control_directory().and_then(|state| worker::publish(&state, Path::new(source)))
        }
        [mode, task] if mode == "reconcile" => control_directory().and_then(|state| {
            worker::reconcile(&state, task.to_str().ok_or("invalid task ID")?)
        }),
        [mode, workspace] => run(mode, Path::new(workspace)),
        _ => Err("usage: fastgentic-symphony-admission bootstrap|check|serve WORKSPACE, publish CONTROL_FILE, or reconcile TASK".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Symphony admission refused: {error}");
            ExitCode::FAILURE
        }
    }
}
