use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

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

#[test]
fn launches_are_bound_to_current_brief_checks_review_approval_and_base() {
    let fixture = tempfile::tempdir().unwrap();
    let state = fixture.path().join("control");
    let mirror = state.join("mirror");
    let root = fixture.path().join("workspaces");
    fs::create_dir_all(mirror.join("prs")).unwrap();
    for issue in ["GH-1", "GH-2", "GH-3"] {
        fs::create_dir_all(root.join(issue)).unwrap();
    }
    git(&mirror, &["init", "--object-format=sha256"]);
    git(&mirror, &["config", "user.name", "RD-0 Test"]);
    git(
        &mirror,
        &["config", "user.email", "rd0-test@example.invalid"],
    );
    let mut tasks: Vec<_> = (0..3)
        .map(|number| {
            let brief = format!("prs/PR-RD-{number}.md");
            let text = format!("Brief for RD-{number}\n");
            fs::write(mirror.join(&brief), &text).unwrap();
            json!({
                "id": format!("RD-{number}"),
                "brief": brief,
                "brief_sha256": format!("{:x}", Sha256::digest(text)),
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
        "bindings": [
            {"issue": 1, "task": "RD-0", "approved_base": base, "attempt_limit": 2},
            {"issue": 2, "task": "RD-1", "approved_base": base, "attempt_limit": 1},
            {"issue": 3, "task": "RD-2", "approved_base": base, "attempt_limit": 1}
        ],
        "accepted": []
    });
    let control_path = state.join("control.json");
    write_json(&control_path, &control);
    let run = |mode: &str, workspace: &str| {
        Command::new(env!("CARGO_BIN_EXE_fastgentic-symphony-admission"))
            .args([mode.as_ref(), root.join(workspace).as_os_str()])
            .env("FASTGENTIC_SYMPHONY_CONTROL", &state)
            .env("FASTGENTIC_SYMPHONY_WORKSPACES", &root)
            .env("GIT_DIR", state.join("untrusted-ambient-git-directory"))
            .output()
            .unwrap()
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
    refused(run("check", "GH-2"), "launch retry budget exhausted");

    fs::create_dir(mirror.join("prs/done")).unwrap();
    git(&mirror, &["mv", "prs/PR-RD-0.md", "prs/done/PR-RD-0.md"]);
    git(&mirror, &["commit", "-m", "Archive accepted milestone"]);
    let new_base = git(&mirror, &["rev-parse", "HEAD"]);
    tasks[0]["brief"] = json!("prs/done/PR-RD-0.md");
    write_json(&backlog, &json!({"tasks": tasks}));
    control["base"] = json!(new_base);
    control["bindings"][1]["approved_base"] = json!(new_base);
    write_json(&control_path, &control);
    fs::rename(root.join("GH-2"), fixture.path().join("retained-GH-2")).unwrap();
    fs::create_dir(root.join("GH-2")).unwrap();
    let output = run("bootstrap", "GH-2");
    assert!(output.status.success(), "{output:?}");
}
