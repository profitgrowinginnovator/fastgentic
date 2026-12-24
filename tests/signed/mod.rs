//! Private fixture signing and real P3 execution store for example qualification.
use super::support::*;
use fastgentic_kernel::{ExecutionStoreBinding, Kernel, artifact::digest};
use std::{fs, path::Path, process::Command};

pub fn compile(root: &Path, source: &str, registry: &Path) -> Vec<u8> {
    let out = root.join("out");
    assert!(
        Command::new("target/debug/fastgentic-compiler")
            .args(["build", source])
            .arg(registry)
            .arg(&out)
            .status()
            .unwrap()
            .success()
    );
    fs::read(out.join("application.wasm")).unwrap()
}

pub async fn execution_store(k: &Kernel, state: &Path) -> (ExecutionStoreBinding, Vec<u8>) {
    let provider =
        fs::read("target/pc15-guests/wasm32-wasip3/release/sqlite-provider.wasm").unwrap();
    assert_eq!(
        digest(&provider),
        "36f39a2468fb0df78d5f1ee52169540003496984813c911f27c47461f95b41bb"
    );
    let scopes = ["fs:execution-store".into(), "execution-store.manage".into()];
    let binding = ExecutionStoreBinding {
        route: "execution-store".into(),
        contract: "fastgentic.execution-store@1".into(),
        principal: actor("execution-store", &scopes),
    };
    register_contract(
        k,
        "execution-store",
        binding.contract.clone(),
        &provider,
        &scopes,
        Some(state),
    )
    .await;
    (binding, provider)
}
