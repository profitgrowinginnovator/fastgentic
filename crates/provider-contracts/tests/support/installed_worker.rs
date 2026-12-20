//! Optional clean-install arm of the signed integration test. Local fixture
//! authority is created by the CLI, independently of the kernel test key.
use super::*;
use std::{fs, process::Command};
fn cli(dir: &Path, args: &[&str]) -> Value {
    let mut cmd = Command::new(std::env::var_os("FASTGENTIC_WORKER_CLI").unwrap());
    cmd.current_dir(dir).arg("--json").args(args);
    if dir.join("registry").exists() {
        cmd.env("FASTGENTIC_REGISTRY", dir.join("registry"));
    }
    let result = cmd.output().unwrap();
    assert!(
        result.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).unwrap()
}

pub(super) fn trust(f: &Fixture) -> Option<TrustRoot> {
    if !f.allowed.contains("invoke:inventory") {
        return None;
    }
    std::env::var_os("FASTGENTIC_WORKER_CLI")?;
    cli(&f.project, &["init", "clean"]);
    let trust: Value =
        serde_json::from_slice(&fs::read(f.project.join("clean/.fastgentic/trust.json")).unwrap())
            .unwrap();
    let entry = &trust["development"];
    Some(TrustRoot {
        key: ed25519_dalek::VerifyingKey::from_bytes(
            &hex::decode(entry["public_key"].as_str().unwrap())
                .unwrap()
                .try_into()
                .unwrap(),
        )
        .unwrap(),
        valid_until_unix_ms: entry["valid_until_unix_ms"].as_u64().unwrap(),
        revoked: false,
    })
}

pub(super) async fn install(
    runtime: &Kernel,
    f: &Fixture,
    policy: &Value,
    grants: &BTreeSet<String>,
) {
    let dir = f.project.join("clean");
    let registry = dir.join("registry");
    fs::create_dir(&registry).unwrap();
    let lib = PathBuf::from(std::env::var_os("FASTGENTIC_WORKER_CLI").unwrap())
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("libexec/fastgentic");
    let source = lib.join("registry");
    for file in [
        "router.json",
        "capability-router.wasm",
        "worker-runtime.wasm",
    ] {
        fs::copy(source.join(file), registry.join(file)).unwrap();
    }
    let mut extension: Value =
        serde_json::from_slice(&fs::read(source.join("worker.extension.json")).unwrap()).unwrap();
    extension["permissions"] = json!(grants);
    fs::write(
        registry.join("worker.extension.json"),
        extension.to_string(),
    )
    .unwrap();
    let mut app: Value = serde_json::from_str(include_str!(
        "../../../../examples/workers/application.json"
    ))
    .unwrap();
    app["capabilities"]["analyst"]["permissions"] = json!(grants);
    app["capabilities"]["analyst"]["config"] = policy.clone();
    fs::write(dir.join("application.json"), app.to_string()).unwrap();
    let mut cfg: Value =
        serde_json::from_slice(&fs::read(dir.join("fastgentic.json")).unwrap()).unwrap();
    cfg["signing"] = json!({"key_id":"development","tenant":"acme","key_file":".fastgentic/development.pem","valid_until_unix_ms":2_000_000_000_000u64});
    cfg["scopes"] = json!(grants);
    cfg["public"] = json!({"warehouse.analyst":"analyst"});
    fs::write(dir.join("fastgentic.json"), cfg.to_string()).unwrap();
    let build = cli(
        &dir,
        &["build", "application.json", "-o", "application.wasm"],
    );
    let adapter = std::env::var("FASTGENTIC_RIG_ADAPTER").unwrap();
    cli(
        &dir,
        &[
            "package",
            "application.wasm",
            "--target",
            "oci",
            "--rig-adapter",
            &adapter,
            "-o",
            "signed.oci",
        ],
    );
    let installed = cli(
        &dir,
        &[
            "install",
            "signed.oci",
            "releases",
            "--trust",
            ".fastgentic/development.pub.pem",
        ],
    );
    let folder = dir.join(installed["release"].as_str().unwrap());
    let bytes = fs::read(folder.join("application.wasm")).unwrap();
    let envelope = fs::read(folder.join("analyst.release.json")).unwrap();
    assert_eq!(build["sha256"], fastgentic_kernel::artifact::digest(&bytes));
    assert_eq!(
        fs::read(folder.join("rig-adapter")).unwrap(),
        fs::read(adapter).unwrap()
    );
    println!(
        "installed worker {} manifest {}",
        build["sha256"], installed["manifest"]
    );
    runtime
        .register_scoped("analyst".into(), bytes, envelope, vec![])
        .await
        .unwrap();
}
