use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn cli(root: &Path) -> Command {
    let mut cli = Command::new(env!("CARGO_BIN_EXE_fastgentic"));
    cli.current_dir(root)
        .env_remove("FASTGENTIC_ENV")
        .env_remove("FASTGENTIC_REGISTRY")
        .args(["--json", "catalogue"]);
    cli
}

#[test]
fn bundled_schemas_work_offline_without_project_or_registry() {
    let root = tempfile::tempdir().unwrap();
    for (name, bytes) in [
        (
            "application",
            include_bytes!("../schemas/application.schema.json").as_slice(),
        ),
        (
            "json-render",
            include_bytes!("../schemas/json-render.schema.json").as_slice(),
        ),
        (
            "schedule",
            include_bytes!("../schemas/schedule.schema.json").as_slice(),
        ),
    ] {
        let out = cli(root.path()).args(["--schema", name]).output().unwrap();
        assert!(out.status.success());
        let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(doc, serde_json::from_slice::<Value>(bytes).unwrap());
        assert!(
            doc["$id"]
                .as_str()
                .unwrap()
                .starts_with("https://fastgentic.dev/schemas/")
        );
    }
}

#[test]
fn discovery_uses_project_and_environment_without_echoing_private_config() {
    let root = tempfile::tempdir().unwrap();
    let p = root.path();
    fs::create_dir(p.join("custom")).unwrap();
    fs::write(p.join("fastgentic.json"), r#"{"registry":"custom"}"#).unwrap();
    let manifest = json!({"id":"custom.audit@2","effects":"read","execution":"deterministic",
        "requires":[],"permissions":["read"],"config":{"example":"private-value"}})
    .to_string();
    fs::write(p.join("custom/a.extension.json"), &manifest).unwrap();
    let out = cli(p).output().unwrap();
    assert!(out.status.success());
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        result["declared_capabilities"]["custom.audit@2"]["manifest_sha256"],
        fastgentic_kernel::artifact::digest(manifest.as_bytes())
    );
    assert!(!result.to_string().contains("private-value"));
    let out = cli(p).env("FASTGENTIC_REGISTRY", p).output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap()["declared_capabilities"],
        json!({})
    );
    for bad in [manifest, "private-value".repeat(6000), "{".into()] {
        fs::write(p.join("custom/b.extension.json"), bad).unwrap();
        let out = cli(p).output().unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("private-value"));
    }
}
