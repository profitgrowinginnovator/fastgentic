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
    // Keep the same reader open across competing updates, removal and restoration.
    assert!(
        store
            .resolve(&grant, "worker", "model-key")
            .unwrap()
            .into_inner()
            == secret.strip_suffix('\n').unwrap(),
        "the reader must see the original value before rotation"
    );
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

#[test]
fn importing_a_legacy_token_preserves_it_and_missing_update_does_not_upsert() {
    use fastgentic_local_values::LocalSecrets;
    use fastgentic_provider_contracts::{Scope, value_secrets::RuntimeGrant};
    use std::os::unix::fs::PermissionsExt;
    let project = tempfile::tempdir().unwrap();
    let original = b"fictional legacy token\n";
    let path = project.path().join("legacy-token");
    std::fs::write(&path, original).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let missing = output(
        project.path(),
        &["update", "model-key", "--expected-version", "1", "--stdin"],
        Some("must not upsert"),
    );
    assert!(!missing.status.success());
    let imported = Command::new(env!("CARGO_BIN_EXE_fastgentic"))
        .args(["--json", "secret", "--project-root"])
        .arg(project.path())
        .args([
            "--project",
            "project",
            "--application",
            "demo",
            "--tenant",
            "firm-a",
            "--local-development",
            "add",
            "model-key",
            "--stdin",
        ])
        .env_remove("FASTGENTIC_ENV")
        .stdin(Stdio::from(std::fs::File::open(&path).unwrap()))
        .output()
        .unwrap();
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let scope = Scope {
        project: "project".into(),
        environment: "local".into(),
        application: "demo".into(),
        tenant: "firm-a".into(),
    };
    let store = LocalSecrets::open_development(project.path(), scope.clone()).unwrap();
    let grant = RuntimeGrant {
        actor: "worker".into(),
        scope,
        handles: ["model-key".into()].into(),
    };
    assert_eq!(
        store
            .resolve(&grant, "worker", "model-key")
            .unwrap()
            .into_inner(),
        "fictional legacy token"
    );
    assert!(
        output(
            project.path(),
            &["update", "model-key", "--expected-version", "1", "--stdin"],
            Some("rotated fixture")
        )
        .status
        .success()
    );
    assert_eq!(
        store
            .resolve(&grant, "worker", "model-key")
            .unwrap()
            .into_inner(),
        "rotated fixture"
    );
    assert_eq!(std::fs::read(&path).unwrap(), original);
    for bytes in [
        &imported.stdout,
        &imported.stderr,
        &missing.stdout,
        &missing.stderr,
    ] {
        assert!(!String::from_utf8_lossy(bytes).contains("fictional legacy token"));
        assert!(!String::from_utf8_lossy(bytes).contains("must not upsert"));
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn terminal_case(project: &Path, name: &str, input: &[u8], success: bool) {
    use std::{
        io::Read,
        sync::mpsc,
        time::{Duration, Instant},
    };
    fn quote(value: &str) -> String {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
    let arguments = [
        env!("CARGO_BIN_EXE_fastgentic"),
        "--json",
        "secret",
        "--project-root",
        project.to_str().unwrap(),
        "--project",
        "project",
        "--application",
        "demo",
        "--tenant",
        "firm-a",
        "--local-development",
        "add",
        name,
    ];
    let invocation = arguments
        .iter()
        .map(|value| quote(value))
        .collect::<Vec<_>>()
        .join(" ");
    let shell = format!(
        "trap '' INT\nstty echo\n{invocation}\nresult_code=$?\nstty -a\nexit \"$result_code\"\n"
    );
    let mut command = Command::new("/usr/bin/script");
    #[cfg(target_os = "macos")]
    command.args(["-q", "/dev/null", "/bin/sh", "-c", &shell]);
    #[cfg(target_os = "linux")]
    command.args(["-qefc", &shell, "/dev/null"]);
    struct Owned(std::process::Child);
    impl Drop for Owned {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut child = Owned(
        command
            .env_remove("FASTGENTIC_ENV")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let stdout = child.0.stdout.take().unwrap();
    let (sender, receiver) = mpsc::sync_channel(8);
    let reader = std::thread::spawn(move || {
        let mut stdout = stdout;
        loop {
            let mut buffer = [0; 4096];
            match stdout.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => {
                    if sender.send(buffer[..count].to_vec()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let mut output = Vec::new();
    let started = Instant::now();
    let mut entered = false;
    let status = loop {
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "real terminal interaction exceeded its bound"
        );
        match receiver.recv_timeout(Duration::from_millis(50)) {
            Ok(bytes) => {
                output.extend_from_slice(&bytes);
                assert!(output.len() < 65536);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {}
        }
        if !entered && String::from_utf8_lossy(&output).contains("Secret value: ") {
            child.0.stdin.as_mut().unwrap().write_all(input).unwrap();
            entered = true;
        }
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
    };
    child.0.stdin.take();
    while let Ok(bytes) = receiver.recv_timeout(Duration::from_millis(100)) {
        output.extend_from_slice(&bytes);
    }
    reader.join().unwrap();
    let mut errors = Vec::new();
    child
        .0
        .stderr
        .take()
        .unwrap()
        .read_to_end(&mut errors)
        .unwrap();
    assert!(
        entered,
        "the actual controlling-terminal prompt did not appear"
    );
    assert_eq!(
        status.success(),
        success,
        "{}",
        String::from_utf8_lossy(&output)
    );
    assert!(!String::from_utf8_lossy(&output).contains("fictional-PTY-only-secret"));
    assert!(!String::from_utf8_lossy(&errors).contains("fictional-PTY-only-secret"));
    assert!(
        String::from_utf8_lossy(&output)
            .split_whitespace()
            .any(|word| word == "echo"),
        "terminal echo must be restored before the parent continues"
    );
}

#[test]
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn real_terminal_hides_input_restores_echo_and_cancels_without_a_record() {
    let project = tempfile::tempdir().unwrap();
    terminal_case(
        project.path(),
        "terminal-key",
        b"fictional-PTY-only-secret\n",
        true,
    );
    terminal_case(project.path(), "cancelled-key", b"\x03", false);
    let listed = output(project.path(), &["list"], None);
    assert!(listed.status.success());
    let metadata: serde_json::Value = serde_json::from_slice(&listed.stdout).unwrap();
    assert_eq!(metadata["secrets"].as_array().unwrap().len(), 1);
    assert_eq!(metadata["secrets"][0]["name"], "terminal-key");
}

#[test]
fn github_actions_import_is_scoped_redacted_and_versioned() {
    let project = tempfile::tempdir().unwrap();
    let sentinel = "synthetic-actions-input";
    let invoke = |event: &str, args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_fastgentic"))
            .args(["--json", "secrets", "--project-root"])
            .arg(project.path())
            .args([
                "--local-development",
                "--project",
                "project",
                "--application",
                "demo",
                "--tenant",
                "firm-a",
            ])
            .args(args)
            .env_remove("FASTGENTIC_ENV")
            .env("GITHUB_ACTIONS", "true")
            .env("GITHUB_EVENT_NAME", event)
            .env("GITHUB_REF", "refs/heads/main")
            .env("FASTGENTIC_SECRET_INPUT", sentinel)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        for stream in [&output.stdout, &output.stderr] {
            assert!(!String::from_utf8_lossy(stream).contains(sentinel));
        }
        output.status.success()
    };
    let add = ["add", "service_token", "--from-github-actions"];
    assert!(!invoke("pull_request_target", &add));
    assert!(invoke("push", &add));
    assert!(!invoke("push", &add));
    let update = [
        "update",
        "service_token",
        "--expected-version",
        "1",
        "--from-github-actions",
    ];
    assert!(invoke("workflow_dispatch", &update));
    assert!(!invoke("workflow_dispatch", &update));
    assert!(invoke("push", &["list"]));
    assert!(!invoke(
        "push",
        &["add", "other", "--from-github-actions", "--stdin"]
    ));
}
