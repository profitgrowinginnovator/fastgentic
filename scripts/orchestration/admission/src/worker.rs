use super::{Binding, Control, Result, Task, read_backlog, read_control, require, track_attempt};
use nix::errno::Errno;
use nix::sys::signal::killpg;
use nix::sys::statvfs::statvfs;
use nix::unistd::{Pid, getpgrp, getpid, setpgid};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Resources {
    max_workers: usize,
    min_ram_bytes: u64,
    min_free_disk_bytes: u64,
    min_cpu_threads: usize,
}

impl Resources {
    pub(crate) fn verify_host(&self, workspace: &Path) -> Result<()> {
        require(
            (1..=2).contains(&self.max_workers)
                && self.min_ram_bytes > 0
                && self.min_free_disk_bytes > 0
                && self.min_cpu_threads >= self.max_workers,
            "invalid worker resource policy",
        )?;
        require(
            std::thread::available_parallelism()?.get() >= self.min_cpu_threads,
            "insufficient host CPU threads",
        )?;
        require(
            physical_memory()? >= self.min_ram_bytes,
            "insufficient host RAM",
        )?;
        let filesystem = statvfs(workspace)?;
        let available =
            u128::from(filesystem.blocks_available()) * u128::from(filesystem.fragment_size());
        require(
            available >= u128::from(self.min_free_disk_bytes),
            "insufficient workspace disk",
        )
    }
}

#[cfg(target_os = "macos")]
fn physical_memory() -> Result<u64> {
    let output = Command::new("/usr/sbin/sysctl")
        .args(["-n", "hw.memsize"])
        .output()?;
    require(output.status.success(), "could not measure physical RAM")?;
    Ok(std::str::from_utf8(&output.stdout)?.trim().parse()?)
}

#[cfg(target_os = "linux")]
fn physical_memory() -> Result<u64> {
    use nix::unistd::{SysconfVar, sysconf};
    let pages = sysconf(SysconfVar::_PHYS_PAGES)?.ok_or("physical page count unavailable")?;
    let size = sysconf(SysconfVar::PAGE_SIZE)?.ok_or("physical page size unavailable")?;
    u64::try_from(pages)?
        .checked_mul(u64::try_from(size)?)
        .ok_or_else(|| "physical RAM overflow".into())
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Lease {
    issue: u64,
    task: String,
    base: String,
    workspace: PathBuf,
    process_group: i32,
    heavy: bool,
    write_scopes: Vec<PathBuf>,
    clean_exit: bool,
}

fn valid_task_id(task: &str) -> bool {
    (0..=16).any(|number| task == format!("RD-{number}"))
}

fn controller_lock(state: &Path) -> Result<File> {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(state.join("reservations.lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn save_lease(state: &Path, lease: &Lease) -> Result<()> {
    write_state(
        state,
        &format!("{}.lease", lease.task),
        &serde_json::to_vec(lease)?,
    )
}

fn write_state(state: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    let temp = state.join(format!("{name}.tmp"));
    let mut file = File::create(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(temp, state.join(name))?;
    File::open(state)?.sync_all()?;
    Ok(())
}

fn group_is_gone(group: i32) -> Result<bool> {
    require(group > 1, "invalid worker process group")?;
    match killpg(Pid::from_raw(group), None) {
        Err(Errno::ESRCH) => Ok(true),
        Ok(()) | Err(Errno::EPERM) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn load_lease(path: &Path) -> Result<Lease> {
    let lease: Lease = serde_json::from_reader(File::open(path)?)?;
    require(
        valid_task_id(&lease.task)
            && path.file_stem().and_then(|s| s.to_str()) == Some(&lease.task),
        "invalid persisted lease identity",
    )?;
    Ok(lease)
}

fn active_leases(state: &Path) -> Result<Vec<Lease>> {
    let mut active = Vec::new();
    for entry in fs::read_dir(state)? {
        let path = entry?.path();
        if path.extension().and_then(|s| s.to_str()) != Some("lease") {
            continue;
        }
        let lease = load_lease(&path)?;
        if lease.clean_exit && group_is_gone(lease.process_group)? {
            fs::remove_file(&path)?;
            File::open(state)?.sync_all()?;
        } else {
            active.push(lease);
        }
    }
    Ok(active)
}

fn reserve(
    state: &Path,
    workspace: &Path,
    control: &Control,
    binding: &Binding,
    task: &Task,
) -> Result<Lease> {
    let current = read_control(state)?;
    require(
        current.revision == control.revision,
        "control snapshot changed during admission",
    )?;
    read_backlog(control)?;
    control.resources.verify_host(workspace)?;
    require(
        !binding.write_scopes.is_empty()
            && binding.write_scopes.iter().all(|scope| {
                !scope.as_os_str().is_empty()
                    && scope
                        .components()
                        .all(|component| matches!(component, Component::Normal(_)))
            }),
        "worker write scopes must be declared repository-relative paths",
    )?;
    let active = active_leases(state)?;
    require(
        !active.iter().any(|lease| {
            lease.task == task.id || lease.issue == binding.issue || lease.workspace == workspace
        }),
        "issue, task or workspace already has an execution lease",
    )?;
    require(
        active.len() < control.resources.max_workers,
        "worker capacity exhausted",
    )?;
    require(
        !binding.heavy || !active.iter().any(|lease| lease.heavy),
        "heavy worker capacity exhausted",
    )?;
    require(
        !active.iter().any(|lease| {
            lease.write_scopes.iter().any(|held| {
                binding
                    .write_scopes
                    .iter()
                    .any(|requested| held.starts_with(requested) || requested.starts_with(held))
            })
        }),
        "worker write scopes overlap",
    )?;
    track_attempt(state, binding, task)?;
    let process_group = getpid();
    if getpgrp() != process_group {
        setpgid(process_group, process_group)?;
    }
    let lease = Lease {
        issue: binding.issue,
        task: task.id.clone(),
        base: control.base.clone(),
        workspace: workspace.to_path_buf(),
        process_group: process_group.as_raw(),
        heavy: binding.heavy,
        write_scopes: binding.write_scopes.clone(),
        clean_exit: false,
    };
    save_lease(state, &lease)?;
    Ok(lease)
}

pub(crate) fn serve(
    state: &Path,
    workspace: &Path,
    control: &Control,
    binding: &Binding,
    task: &Task,
) -> Result<()> {
    let codex =
        std::env::var_os("FASTGENTIC_SYMPHONY_CODEX").ok_or("missing pinned Codex binary")?;
    let codex_home =
        std::env::var_os("FASTGENTIC_SYMPHONY_CODEX_HOME").ok_or("missing isolated Codex home")?;
    require(
        Path::new(&codex).is_absolute() && Path::new(&codex_home).is_absolute(),
        "Codex paths must be absolute",
    )?;
    let codex = fs::canonicalize(codex)?;
    let codex_home = fs::canonicalize(codex_home)?;
    let root = workspace.parent().ok_or("invalid workspace root")?;
    require(
        !codex.starts_with(root) && !codex_home.starts_with(root),
        "Codex paths must be outside worker workspaces",
    )?;
    let lock = controller_lock(state)?;
    let mut lease = reserve(state, workspace, control, binding, task)?;
    let mut command = Command::new(codex);
    command
        .env_clear()
        .env("CODEX_HOME", codex_home)
        .env("DO_NOT_TRACK", "1");
    for name in ["HOME", "PATH", "USER", "LANG", "LC_ALL"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let mut child = command
        .args([
            "-c",
            "model=\"gpt-5.6-luna\"",
            "-c",
            "model_reasoning_effort=\"high\"",
            "-c",
            "features.apps=false",
            "-c",
            "features.plugins=false",
            "-c",
            "features.hooks=false",
            "-c",
            "features.multi_agent=false",
            "app-server",
        ])
        .current_dir(workspace)
        .spawn()?;
    drop(lock);
    let status = child.wait()?;
    require(
        status.success(),
        "Codex exited unexpectedly; execution lease requires reconciliation",
    )?;
    let _lock = controller_lock(state)?;
    lease.clean_exit = true;
    save_lease(state, &lease)
}

pub(crate) fn reconcile(state: &Path, task: &str) -> Result<()> {
    require(valid_task_id(task), "invalid task ID")?;
    let _lock = controller_lock(state)?;
    let control = read_control(state)?;
    require(
        control.paused,
        "pause admission before reconciling execution leases",
    )?;
    let path = state.join(format!("{task}.lease"));
    let lease = load_lease(&path)?;
    require(
        group_is_gone(lease.process_group)?,
        "worker process group is still present",
    )?;
    fs::remove_file(path)?;
    File::open(state)?.sync_all()?;
    Ok(())
}

pub(crate) fn publish(state: &Path, source: &Path) -> Result<()> {
    let _lock = controller_lock(state)?;
    let bytes = fs::read(source)?;
    serde_json::from_slice::<Control>(&bytes)?;
    write_state(state, "control.json", &bytes)
}
