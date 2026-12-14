#![cfg(unix)]
use serde_json::{Value, json};
use std::{
    path::Path,
    process::{Command, Output},
};
fn command(project: &Path, tenant: &str, layer: &str, arguments: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fastgentic"));
    command
        .args(["--json", "config", "--project-root"])
        .arg(project)
        .args([
            "--project",
            "project",
            "--application",
            "demo",
            "--tenant",
            tenant,
            "--local-development",
            "--layer",
            layer,
        ])
        .args(arguments)
        .env_remove("FASTGENTIC_ENV");
    command
}
fn output(project: &Path, tenant: &str, layer: &str, arguments: &[&str]) -> Output {
    command(project, tenant, layer, arguments).output().unwrap()
}
fn successful(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
#[test]
fn real_cli_resolves_sources_without_cross_tenant_fallback_and_rejects_secret_fields() {
    let project = tempfile::tempdir().unwrap();
    for (layer, value) in [
        ("platform", "\"platform\""),
        ("environment", "\"environment\""),
        ("application", "\"application\""),
        ("tenant-application", "\"firm-a\""),
    ] {
        let added = successful(output(
            project.path(),
            "firm-a",
            layer,
            &["add", "model.profile", "--value-json", value],
        ));
        assert_eq!(added["record"]["version"], 1);
    }
    let result = successful(output(
        project.path(),
        "firm-a",
        "tenant-application",
        &["get", "model.profile"],
    ));
    assert_eq!(result["resolution"]["value"], "firm-a");
    assert_eq!(
        result["resolution"]["source"]["scope"]["layer"],
        "tenant-application"
    );
    let other = successful(output(
        project.path(),
        "firm-b",
        "tenant-application",
        &["get", "model.profile"],
    ));
    assert_eq!(other["resolution"]["value"], "application");
    successful(output(
        project.path(),
        "firm-a",
        "tenant-application",
        &["remove", "model.profile", "--expected-version", "1"],
    ));
    let result = successful(output(
        project.path(),
        "firm-a",
        "tenant-application",
        &["get", "model.profile"],
    ));
    assert_eq!(result["resolution"]["status"], "removed");
    assert_eq!(result["resolution"]["source"]["version"], 2);
    assert!(
        !output(
            project.path(),
            "firm-a",
            "tenant-application",
            &[
                "update",
                "model.profile",
                "--expected-version",
                "1",
                "--value-json",
                "null"
            ]
        )
        .status
        .success()
    );
    successful(output(
        project.path(),
        "firm-a",
        "tenant-application",
        &[
            "update",
            "model.profile",
            "--expected-version",
            "2",
            "--value-json",
            "null",
        ],
    ));
    let result = successful(output(
        project.path(),
        "firm-a",
        "tenant-application",
        &["get", "model.profile"],
    ));
    assert_eq!(result["resolution"]["status"], "value");
    assert!(result["resolution"]["value"].is_null());
    let rejected = output(
        project.path(),
        "firm-a",
        "tenant-application",
        &[
            "add",
            "unsafe-setting",
            "--value-json",
            "{\"api_key\":\"fictional-key-value-must-not-be-printed\"}",
        ],
    );
    assert!(!rejected.status.success());
    assert!(
        !String::from_utf8_lossy(&rejected.stderr)
            .contains("fictional-key-value-must-not-be-printed")
    );
    let listed = successful(output(
        project.path(),
        "firm-a",
        "tenant-application",
        &["list"],
    ));
    assert_eq!(listed["records"].as_array().unwrap().len(), 1);
}
#[test]
fn operator_environment_precedence_matches_existing_cli_and_cas_is_process_safe() {
    let project = tempfile::tempdir().unwrap();
    std::fs::write(
        project.path().join("fastgentic.json"),
        serde_json::to_vec(&json!({"environment":"project-env"})).unwrap(),
    )
    .unwrap();
    let result = successful(output(
        project.path(),
        "firm-a",
        "tenant-application",
        &["add", "setting", "--value-json", "1"],
    ));
    assert_eq!(result["record"]["scope"]["environment"], "project-env");
    let result = successful(
        command(
            project.path(),
            "firm-a",
            "tenant-application",
            &["add", "setting", "--value-json", "2"],
        )
        .env("FASTGENTIC_ENV", "process-env")
        .output()
        .unwrap(),
    );
    assert_eq!(result["record"]["scope"]["environment"], "process-env");
    let result = successful(
        command(
            project.path(),
            "firm-a",
            "tenant-application",
            &[
                "add",
                "setting",
                "--value-json",
                "3",
                "--environment",
                "flag-env",
            ],
        )
        .env("FASTGENTIC_ENV", "process-env")
        .output()
        .unwrap(),
    );
    assert_eq!(result["record"]["scope"]["environment"], "flag-env");
    let first = command(
        project.path(),
        "firm-a",
        "tenant-application",
        &[
            "update",
            "setting",
            "--expected-version",
            "1",
            "--value-json",
            "4",
        ],
    )
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::piped())
    .spawn()
    .unwrap();
    let second = command(
        project.path(),
        "firm-a",
        "tenant-application",
        &[
            "update",
            "setting",
            "--expected-version",
            "1",
            "--value-json",
            "5",
        ],
    )
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::piped())
    .spawn()
    .unwrap();
    assert_ne!(
        first.wait_with_output().unwrap().status.success(),
        second.wait_with_output().unwrap().status.success()
    );
    let result = successful(output(
        project.path(),
        "firm-a",
        "tenant-application",
        &["get", "setting"],
    ));
    assert_eq!(result["resolution"]["source"]["version"], 2);
}
