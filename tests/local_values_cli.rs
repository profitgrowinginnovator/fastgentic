//! Real Rust CLI processes, private files and concurrent CAS; no mocked backend.
#![cfg(unix)]
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};
fn command(project: &Path, arguments: &[&str], input: Option<&str>) -> std::process::Child {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fastgentic"))
        .args(["--json", "secret", "--project-root"])
        .arg(project)
        .args([
            "--project",
            "project",
            "--application",
            "demo",
            "--tenant",
            "firm-a",
            "--local-development",
        ])
        .args(arguments)
        .env_remove("FASTGENTIC_ENV")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(value) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(value.as_bytes())
            .unwrap();
    }
    child
}
fn output(project: &Path, arguments: &[&str], input: Option<&str>) -> Output {
    command(project, arguments, input)
        .wait_with_output()
        .unwrap()
}
#[test]
fn separate_cli_processes_keep_secrets_out_of_output_and_enforce_atomic_versions() {
    use fastgentic_provider_contracts::{Scope, value_secrets::RuntimeGrant};
    let project = tempfile::tempdir().unwrap();
    let secret = "fictional CLI credential\nquotes \" and £ and $(literal)\n";
    let added = output(
        project.path(),
        &["add", "model-key", "--stdin"],
        Some(secret),
    );
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&added.stdout).unwrap();
    assert_eq!(metadata["secret"]["version"], 1);
    let listed = output(project.path(), &["list"], None);
    assert!(listed.status.success());
    assert!(!String::from_utf8_lossy(&listed.stdout).contains("fictional CLI credential"));
    assert!(!String::from_utf8_lossy(&added.stdout).contains("fictional CLI credential"));
    assert!(!String::from_utf8_lossy(&added.stderr).contains("fictional CLI credential"));
    let duplicate = output(
        project.path(),
        &["add", "model-key", "--stdin"],
        Some("never replace an existing secret"),
    );
    assert!(!duplicate.status.success());
    let first = command(
        project.path(),
        &["update", "model-key", "--expected-version", "1", "--stdin"],
        Some("first concurrent fixture"),
    );
    let second = command(
        project.path(),
        &["update", "model-key", "--expected-version", "1", "--stdin"],
        Some("second concurrent fixture"),
    );
    let first = first.wait_with_output().unwrap();
    let second = second.wait_with_output().unwrap();
    assert_ne!(
        first.status.success(),
        second.status.success(),
        "exactly one same-version update must win"
    );
    let scope = Scope {
        project: "project".into(),
        environment: "local".into(),
        application: "demo".into(),
        tenant: "firm-a".into(),
    };
    let grant = RuntimeGrant {
        actor: "worker".into(),
        scope: scope.clone(),
        handles: ["model-key".into()].into(),
    };
    let store =
        fastgentic_local_values::LocalSecrets::open_development(project.path(), scope).unwrap();
    let actual = store
        .resolve(&grant, "worker", "model-key")
        .unwrap()
        .into_inner();
    assert_eq!(
        actual,
        if first.status.success() {
            "first concurrent fixture"
        } else {
            "second concurrent fixture"
        }
    );
    assert!(
        !output(
            project.path(),
            &["remove", "model-key", "--expected-version", "1"],
            None
        )
        .status
        .success()
    );
    let removed = output(
        project.path(),
        &["remove", "model-key", "--expected-version", "2"],
        None,
    );
    assert!(removed.status.success());
    assert!(
        store.resolve(&grant, "worker", "model-key").is_err(),
        "an already-open store must observe a removal from another process"
    );
    let restored = output(
        project.path(),
        &["update", "model-key", "--expected-version", "3", "--stdin"],
        Some("restored fixture"),
    );
    assert!(restored.status.success());
    assert_eq!(
        store
            .resolve(&grant, "worker", "model-key")
            .unwrap()
            .into_inner(),
        "restored fixture"
    );
    let no_stdin = output(project.path(), &["add", "second-key"], None);
    assert!(!no_stdin.status.success());
    assert!(
        !output(
            project.path(),
            &["add", "second-key", "--value", "must-not-accept-arguments"],
            None
        )
        .status
        .success()
    );
    let ignored = project.path().join(".fastgentic/local-values/.gitignore");
    assert!(
        std::fs::read_to_string(ignored)
            .unwrap()
            .lines()
            .any(|line| line == "*")
    );
}
