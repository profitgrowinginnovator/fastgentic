use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

fn git(path: &Path, args: &[&str]) -> String {
    let output = Command::new("/usr/bin/git")
        .args(args)
        .current_dir(path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().into()
}

fn write_json(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
}

fn refused(output: Output, reason: &str) {
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(reason),
        "{output:?}"
    );
}

fn wait_for(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready() {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for fixture worker"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

struct FixtureWorker {
    child: Child,
    workspace: PathBuf,
}

impl FixtureWorker {
    fn start(mut command: Command, probe: &Path, workspace: PathBuf) -> Self {
        let child = command
            .env("FASTGENTIC_SYMPHONY_CODEX", probe)
            .env("FASTGENTIC_SYMPHONY_ISSUES_READ_TOKEN", "fixture-only")
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let worker = Self { child, workspace };
        wait_for(|| worker.workspace.join(".running").exists());
        worker
    }

    fn finish(&mut self) {
        fs::write(self.workspace.join(".finish"), "").unwrap();
        assert!(self.child.wait().unwrap().success());
    }
}

impl Drop for FixtureWorker {
    fn drop(&mut self) {
        let _ = fs::write(self.workspace.join(".finish"), "");
        let _ = self.child.wait();
    }
}

#[test]
fn launches_are_bound_to_current_brief_checks_review_approval_and_base() {
    let fixture = tempfile::tempdir().unwrap();
    let state = fixture.path().join("control");
    let mirror = state.join("mirror");
    let root = fixture.path().join("workspaces");
    fs::create_dir_all(mirror.join("prs")).unwrap();
    for issue in ["GH-1", "GH-2", "GH-3", "GH-4"] {
        fs::create_dir_all(root.join(issue)).unwrap();
    }
    git(&mirror, &["init", "--object-format=sha256"]);
    git(&mirror, &["config", "user.name", "RD-0 Test"]);
    git(
        &mirror,
        &["config", "user.email", "rd0-test@example.invalid"],
    );
    let mut tasks: Vec<_> = (0..4)
        .map(|number| {
            let brief = format!("prs/PR-RD-{number}.md");
            let text = format!("Brief for RD-{number}\n");
            fs::write(mirror.join(&brief), &text).unwrap();
            json!({
                "id": format!("RD-{number}"),
                "brief": brief,
                "brief_sha256": format!("{:x}", Sha256::digest(text)),
                "resource_class": "bounded-rust",
                "dependencies": if number == 1 { vec!["RD-0"] } else { vec![] }
            })
        })
        .collect();
    git(&mirror, &["add", "prs"]);
    git(&mirror, &["commit", "-m", "Add fixture briefs"]);
    let original = git(&mirror, &["rev-parse", "HEAD"]);
    git(
        &mirror,
        &["commit", "--allow-empty", "-m", "Integrate reviewed head"],
    );
    let base = git(&mirror, &["rev-parse", "HEAD"]);
    let backlog = state.join("backlog.json");
    write_json(&backlog, &json!({"tasks": tasks}));
    let mut control = json!({
        "paused": false, "mirror": mirror, "backlog": backlog, "base": base,
        "backlog_sha256": format!("{:x}", Sha256::digest(fs::read(&backlog).unwrap())),
        "resources": {"max_workers": 2, "min_cpu_threads": 2, "min_ram_bytes": 1, "min_free_disk_bytes": 1},
        "bindings": [
            {"issue": 1, "task": "RD-0", "approved_base": base, "attempt_limit": 2, "heavy": false, "write_scopes": ["crates/a"]},
            {"issue": 2, "task": "RD-1", "approved_base": base, "attempt_limit": 1, "heavy": false, "write_scopes": ["crates/b"]},
            {"issue": 3, "task": "RD-2", "approved_base": base, "attempt_limit": 1, "heavy": false, "write_scopes": ["crates/c"]},
            {"issue": 4, "task": "RD-3", "approved_base": base, "attempt_limit": 1, "heavy": false, "write_scopes": ["crates/d"]}
        ],
        "accepted": []
    });
    let control_path = state.join("control.json");
    write_json(&control_path, &control);
    let codex_home = state.join("codex-home");
    fs::create_dir(&codex_home).unwrap();
    let command = |mode: &str, argument: &Path| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fastgentic-symphony-admission"));
        command
            .arg(mode)
            .arg(argument)
            .env("FASTGENTIC_SYMPHONY_CONTROL", &state)
            .env("FASTGENTIC_SYMPHONY_WORKSPACES", &root)
            .env("FASTGENTIC_SYMPHONY_CODEX", "/usr/bin/true")
            .env("FASTGENTIC_SYMPHONY_CODEX_HOME", &codex_home)
            .env("GIT_DIR", state.join("untrusted-ambient-git-directory"));
        command
    };
    let run = |mode: &str, workspace: &str| command(mode, &root.join(workspace)).output().unwrap();
    let publish = |value: &Value| {
        let next = state.join("next-control.json");
        write_json(&next, value);
        let output = command("publish", &next).output().unwrap();
        assert!(output.status.success(), "{output:?}");
    };

    let output = run("bootstrap", "GH-1");
    assert!(output.status.success(), "{output:?}");
    assert!(git(&root.join("GH-1"), &["remote"]).is_empty());
    assert_eq!(
        git(&root.join("GH-1"), &["branch", "--show-current"]),
        "symphony/RD-0"
    );
    let output = run("bootstrap", "GH-3");
    assert!(output.status.success(), "{output:?}");
    refused(
        run("bootstrap", "GH-2"),
        "dependency lacks verified acceptance",
    );
    assert!(!root.join("GH-2/.git").exists());

    let backlog_digest = control["backlog_sha256"].clone();
    control["backlog_sha256"] = json!("0".repeat(64));
    publish(&control);
    refused(run("bootstrap", "GH-4"), "backlog snapshot digest mismatch");
    control["backlog_sha256"] = backlog_digest;
    control["resources"]["min_ram_bytes"] = json!(u64::MAX);
    publish(&control);
    refused(run("bootstrap", "GH-4"), "insufficient host RAM");
    control["resources"]["min_ram_bytes"] = json!(1);
    control["resources"]["min_free_disk_bytes"] = json!(u64::MAX);
    publish(&control);
    refused(run("bootstrap", "GH-4"), "insufficient workspace disk");
    control["resources"]["min_free_disk_bytes"] = json!(1);
    control["resources"]["min_cpu_threads"] = json!(usize::MAX);
    publish(&control);
    refused(run("bootstrap", "GH-4"), "insufficient host CPU threads");
    control["resources"]["min_cpu_threads"] = json!(2);
    control["bindings"][0]["heavy"] = json!(true);
    control["bindings"][2]["heavy"] = json!(true);
    publish(&control);
    let output = run("bootstrap", "GH-4");
    assert!(output.status.success(), "{output:?}");

    let probe = state.join("worker-probe");
    fs::write(
        &probe,
        "#!/bin/sh\nset -eu\n: \"${CODEX_HOME:?}\"\ntest -z \"${FASTGENTIC_SYMPHONY_ISSUES_READ_TOKEN:-}\"\ntest -z \"${FASTGENTIC_SYMPHONY_CONTROL:-}\"\ntouch .running\nwhile [ ! -f .finish ]; do sleep .02; done\n",
    ).unwrap();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o700)).unwrap();
    let mut a = FixtureWorker::start(
        command("serve", &root.join("GH-1")),
        &probe,
        root.join("GH-1"),
    );
    let lease_path = state.join("RD-0.lease");
    let lease: Value = serde_json::from_slice(&fs::read(&lease_path).unwrap()).unwrap();
    assert_eq!(lease["process_group"], a.child.id());
    assert_eq!(lease["clean_exit"], false);
    refused(run("serve", "GH-1"), "already has an execution lease");
    refused(run("serve", "GH-3"), "heavy worker capacity exhausted");

    control["bindings"][2]["heavy"] = json!(false);
    control["bindings"][2]["write_scopes"] = json!(["crates/a/subdir"]);
    publish(&control);
    refused(run("serve", "GH-3"), "worker write scopes overlap");
    control["bindings"][2]["write_scopes"] = json!(["crates/c"]);
    publish(&control);
    let mut c = FixtureWorker::start(
        command("serve", &root.join("GH-3")),
        &probe,
        root.join("GH-3"),
    );
    refused(run("serve", "GH-4"), "worker capacity exhausted");
    c.finish();
    let output = run("serve", "GH-4");
    assert!(output.status.success(), "{output:?}");

    let group = nix::unistd::Pid::from_raw(i32::try_from(a.child.id()).unwrap());
    a.child.kill().unwrap();
    assert!(!a.child.wait().unwrap().success());
    refused(run("serve", "GH-1"), "already has an execution lease");
    refused(
        command("reconcile", Path::new("RD-0")).output().unwrap(),
        "pause admission",
    );
    control["paused"] = json!(true);
    publish(&control);
    refused(
        command("reconcile", Path::new("RD-0")).output().unwrap(),
        "process group is still present",
    );
    fs::write(a.workspace.join(".finish"), "").unwrap();
    wait_for(|| nix::sys::signal::killpg(group, None) == Err(nix::errno::Errno::ESRCH));
    let output = command("reconcile", Path::new("RD-0")).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(!lease_path.exists());
    control["paused"] = json!(false);
    publish(&control);

    control["accepted"] = json!([{
        "task": "RD-0",
        "brief_sha256": tasks[0]["brief_sha256"],
        "checked_head": base, "review_head": base, "owner_approved_head": original,
        "integrated_commit": original, "blockers": []
    }]);
    write_json(&control_path, &control);
    refused(
        run("bootstrap", "GH-2"),
        "dependency acceptance does not match",
    );
    control["accepted"][0]["owner_approved_head"] = json!(base);
    write_json(&control_path, &control);
    refused(
        run("bootstrap", "GH-2"),
        "Git verification or checkout failed",
    );
    control["accepted"][0]["integrated_commit"] = json!(base);
    write_json(&control_path, &control);
    let output = run("bootstrap", "GH-2");
    assert!(output.status.success(), "{output:?}");

    control["paused"] = json!(true);
    write_json(&control_path, &control);
    refused(run("check", "GH-2"), "admission paused");
    control["paused"] = json!(false);
    write_json(&control_path, &control);
    let output = run("check", "GH-2");
    assert!(output.status.success(), "{output:?}");
    let output = run("serve", "GH-2");
    assert!(output.status.success(), "{output:?}");
    refused(run("serve", "GH-2"), "launch retry budget exhausted");

    fs::create_dir(mirror.join("prs/done")).unwrap();
    git(&mirror, &["mv", "prs/PR-RD-0.md", "prs/done/PR-RD-0.md"]);
    git(&mirror, &["commit", "-m", "Archive accepted milestone"]);
    let new_base = git(&mirror, &["rev-parse", "HEAD"]);
    tasks[0]["brief"] = json!("prs/done/PR-RD-0.md");
    write_json(&backlog, &json!({"tasks": tasks}));
    control["backlog_sha256"] = json!(format!("{:x}", Sha256::digest(fs::read(&backlog).unwrap())));
    control["base"] = json!(new_base);
    control["bindings"][1]["approved_base"] = json!(new_base);
    write_json(&control_path, &control);
    fs::rename(root.join("GH-2"), fixture.path().join("retained-GH-2")).unwrap();
    fs::create_dir(root.join("GH-2")).unwrap();
    let output = run("bootstrap", "GH-2");
    assert!(output.status.success(), "{output:?}");
}
