//! Rust replacement for the existing isolated Vault P3 signing build.
//! Keeps its qualified lock and audited entropy change outside the workspace.
use super::*;
use crate::qualification::cancellation::Cancellation;
use std::io::Write;

fn tree(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let metadata = entry.file_type()?;
        let destination = destination.join(entry.file_name());
        if metadata.is_dir() {
            tree(&entry.path(), &destination)?;
        } else if metadata.is_file() {
            fs::copy(entry.path(), destination)?;
        } else {
            return Err("isolated signing input contains a link or special file".into());
        }
    }
    Ok(())
}
pub(super) fn build(archive: &Path, output: &Path) -> Result<()> {
    build_kind(archive, output, Kind::Signing)
}
pub(super) fn build_identity(archive: &Path, output: &Path) -> Result<()> {
    build_kind(archive, output, Kind::Identity)
}
pub(super) fn build_envelope(archive: &Path, output: &Path) -> Result<()> {
    build_kind(archive, output, Kind::Envelope)
}
#[derive(Clone, Copy)]
enum Kind {
    Signing,
    Identity,
    Envelope,
}
fn build_kind(archive: &Path, output: &Path, kind: Kind) -> Result<()> {
    let identity = matches!(kind, Kind::Identity);
    let envelope = matches!(kind, Kind::Envelope);
    let provider = match kind {
        Kind::Signing => "vault",
        Kind::Identity => "identity",
        Kind::Envelope => "envelope-key",
    };
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Err(
            "the isolated signing build is qualified for native Apple Silicon macOS".into(),
        );
    }
    build::check_sources()?;
    if hash(archive)? != "ff2abc00be7fca6ebc474524697ae276ad847ad0a6b3faa4bcb027e9a4614ad0" {
        return Err("audited getrandom archive digest mismatch".into());
    }
    let output = std::path::absolute(output)?;
    fs::create_dir(&output)?;
    let mut expanded = 0u64;
    for entry in
        tar::Archive::new(flate2::read::GzDecoder::new(fs::File::open(archive)?)).entries()?
    {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        expanded = expanded
            .checked_add(entry.size())
            .ok_or("archive size overflow")?;
        if !entry.header().entry_type().is_file()
            || expanded > 8 << 20
            || !path.starts_with("getrandom-0.2.17")
            || !path
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
            || !entry.unpack_in(&output)?
        {
            return Err("unexpected audited entropy archive member".into());
        }
    }
    let entropy = output.join("getrandom-0.2.17");
    let source = entropy.join("src/lib.rs");
    let original = fs::read_to_string(&source)?;
    let before = "    } else if #[cfg(all(target_arch = \"wasm32\", target_os = \"wasi\"))] {";
    if original.matches(before).count() != 1 {
        return Err("audited entropy source marker changed".into());
    }
    let branch = r#"    } else if #[cfg(all(target_arch = "wasm32", target_os = "wasi",target_env="p3"))] {
        mod imp {
            use core::mem::MaybeUninit;
            pub fn getrandom_inner(dest: &mut [MaybeUninit<u8>]) -> Result<(),crate::Error> {
                for chunk in dest.chunks_mut(8) {
                    let random=wasip3::random::random::get_random_u64().to_ne_bytes();
                    for (slot, byte) in chunk.iter_mut().zip(random) { slot.write(byte); }
                }
                Ok(())
            }
        }
"#;
    fs::write(
        source,
        original.replace(before, &format!("{branch}{before}")),
    )?;
    fs::OpenOptions::new().append(true).open(entropy.join("Cargo.toml"))?.write_all(b"\n[target.'cfg(all(target_arch = \"wasm32\", target_os = \"wasi\", target_env = \"p3\"))'.dependencies.wasip3]\nversion = \"0.11\"\ndefault-features = false\n")?;
    tree(Path::new("wit/runtime"), &output.join("wit"))?;
    fs::create_dir(output.join("src"))?;
    fs::write(
        output.join("src/main.rs"),
        fs::read_to_string(format!("components/providers/{provider}/src/main.rs"))?
            .replace("../../../wit/runtime", "wit")
            .replace("../../https-json.rs", "https-json.rs"),
    )?;
    if identity {
        fs::copy(
            "components/providers/https-json.rs",
            output.join("src/https-json.rs"),
        )?;
    }
    if envelope {
        fs::create_dir(output.join("provider-contracts"))?;
        tree(
            Path::new("crates/provider-contracts/src"),
            &output.join("provider-contracts/src"),
        )?;
        fs::write(
            output.join("provider-contracts/Cargo.toml"),
            r#"[package]
name = "fastgentic-provider-contracts"
version = "0.1.0"
edition = "2024"
license = "MIT"
publish = false
[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
hex = "0.4"
zeroize = "=1.9.2"
sha2 = "=0.11.3"
"#,
        )?;
    }
    fs::copy(
        "components/fixtures/kernel/build.rs",
        output.join("build.rs"),
    )?;
    // The identity lock uses base64 0.23.1. Vault and envelope-key retain 0.22.1.
    let mut manifest = r#"[package]
name = "fastgentic-vault-provider"
version = "0.1.0"
edition = "2024"
license = "MIT"
publish = false
build = "build.rs"
[workspace]
[dependencies]
wit-bindgen = "0.64"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
hex = "0.4"
rustls = { version = "0.23", default-features = false, features = ["std", "ring", "tls12"] }
base64 = "=0.22.1"
httparse = "1"
[patch.crates-io]
getrandom = { path = "getrandom-0.2.17" }
"#
    .to_owned();
    if identity {
        manifest = manifest
            .replace("fastgentic-vault-provider", "fastgentic-identity-provider")
            .replace("=0.22.1", "=0.23.1")
            .replace("hex = \"0.4\"\n", "");
    }
    if envelope {
        manifest=manifest.replace("fastgentic-vault-provider","fastgentic-envelope-key-provider")
            .replace("[patch.crates-io]","zeroize = \"=1.9.2\"\nfastgentic-provider-contracts = { path = \"provider-contracts\" }\n[patch.crates-io]");
    }
    fs::write(output.join("Cargo.toml"), manifest)?;
    fs::copy(
        format!("scripts/pr10/{provider}.lock"),
        output.join("Cargo.lock"),
    )?;
    let tools = std::env::var_os("P3_DEV_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/private/tmp/fastgentic-p3-qualification".into());
    let sdk = tools.join("wasi-sdk-34.0-arm64-macos");
    let cancel = Cancellation::install()?;
    source_build::execute(
        Command::new("cargo")
            .arg("+nightly-2026-12-05-aarch64-apple-darwin")
            .args([
                "build",
                "--release",
                "--locked",
                "--offline",
                "--target",
                "wasm32-wasip3",
                "--manifest-path",
            ])
            .arg(output.join("Cargo.toml"))
            .env("RUSTUP_HOME", tools.join("rustup"))
            .env("WASI_SDK_PATH", &sdk)
            .env(
                "CARGO_TARGET_WASM32_WASIP3_LINKER",
                sdk.join("bin/wasm32-wasip3-clang"),
            )
            .env("CC_wasm32_wasip3", sdk.join("bin/wasm32-wasip3-clang"))
            .env("AR_wasm32_wasip3", sdk.join("bin/llvm-ar"))
            .env("RUSTFLAGS", "-Clink-self-contained=n")
            .env("CARGO_TARGET_DIR", output.join("target")),
        "build-isolated-p3-signing",
        300,
        &cancel,
    )?;
    let wasm = output.join(format!(
        "target/wasm32-wasip3/release/fastgentic-{provider}-provider.wasm"
    ));
    let wasm_tools = tools.join("wasm-tools-1.264.0-aarch64-macos/wasm-tools");
    source_build::execute(
        Command::new(&wasm_tools)
            .args(["validate", "--features", "all"])
            .arg(&wasm),
        "validate-isolated-signing",
        60,
        &cancel,
    )?;
    let world = tempfile::NamedTempFile::new_in(&output)?;
    source_build::execute(
        Command::new(&wasm_tools)
            .args(["component", "wit"])
            .arg(&wasm)
            .stdout(world.reopen()?),
        "inspect-isolated-signing-imports",
        60,
        &cancel,
    )?;
    if world.as_file().metadata()?.len() > 1 << 20 {
        return Err("signing world exceeds inspection bound".into());
    }
    let world = fs::read_to_string(world.path())?;
    let imports: Vec<_> = world
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("import wasi:"))
        .collect();
    if !imports
        .iter()
        .any(|line| line.starts_with("import wasi:random/random@0.3."))
        || imports.iter().any(|line| !line.contains("@0.3."))
    {
        return Err("signing component contains missing P3 entropy or a non-P3 import".into());
    }
    println!(
        "{}",
        json!({"passed":true,"stage":"isolated-p3-signing-build","provider":provider,"wasm":wasm,"sha256":hash(&wasm)?,"p3_imports":imports.len()})
    );
    Ok(())
}
