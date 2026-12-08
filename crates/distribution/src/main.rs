//! Maintainer-side release construction. Never installed as a sibling of the public CLI.
use clap::{Parser, Subcommand};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::Command,
};
mod build;
mod publish;
mod sdk;
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const REPO: &str = "profitgrowinginnovator/fastgentic";
const BASE: &str = "c03bbb157428a368af8dcd21028270d2e500e9a2e62d33bff4ffc841a8ad18bb";
const MAC: &str = "aarch64-apple-darwin";
const LINUX: &str = "x86_64-unknown-linux-gnu";
const TARGETS: [&str; 6] = [
    MAC,
    "x86_64-apple-darwin",
    "aarch64-pc-windows-msvc",
    "x86_64-pc-windows-msvc",
    LINUX,
    "aarch64-unknown-linux-gnu",
];
const TOOLS: [(&str, &str); 2] = [
    ("wac", "wac/bin/wac"),
    ("wasm-tools", "wasm-tools-1.264.0-aarch64-macos/wasm-tools"),
];

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    Sdk {
        manifest: PathBuf,
        archive: PathBuf,
    },
    Build {
        target: String,
        version: String,
    },
    Publish {
        version: String,
        #[arg(long)]
        prepare_only: bool,
    },
}
fn run(cmd: &mut Command) -> Result<()> {
    if !cmd.status()?.success() {
        return Err(format!("{} failed", cmd.get_program().to_string_lossy()).into());
    }
    Ok(())
}
fn capture(cmd: &mut Command) -> Result<Vec<u8>> {
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(format!(
            "{} failed: {}",
            cmd.get_program().to_string_lossy(),
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(out.stdout)
}
fn hash(file: &Path) -> Result<String> {
    let mut sha = Sha256::new();
    let mut input = fs::File::open(file)?;
    let mut buffer = [0; 65536];
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        sha.update(&buffer[..count]);
    }
    Ok(hex::encode(sha.finalize()))
}
fn read(p: impl AsRef<Path>) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}
fn write(p: impl AsRef<Path>, v: &Value) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(v)?;
    bytes.push(b'\n');
    fs::write(p, bytes)?;
    Ok(())
}
fn copy(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> Result<()> {
    let (src, dst) = (src.as_ref(), dst.as_ref());
    let md = src.symlink_metadata()?;
    if md.is_dir() {
        fs::create_dir_all(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy(e.path(), dst.join(e.file_name()))?;
        }
    } else if md.is_file() {
        fs::create_dir_all(dst.parent().ok_or("invalid destination")?)?;
        fs::copy(src, dst)?;
    } else {
        return Err(format!("unexpected release input {}", src.display()).into());
    }
    Ok(())
}
fn fetch(url: &str, dest: &Path, max: u64) -> Result<()> {
    run(Command::new("curl")
        .args([
            "--disable",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--retry",
            "2",
            "--max-time",
            "180",
            "--max-filesize",
            &max.to_string(),
            "-o",
        ])
        .arg(dest)
        .arg(url))
}
fn supported_version(version: &str) -> Result<()> {
    if !version
        .strip_prefix("0.1.")
        .is_some_and(|s| s.parse::<u64>().is_ok_and(|v| v > 0 && v.to_string() == s))
    {
        return Err("invalid release version".into());
    }
    Ok(())
}
fn main() -> Result<()> {
    match Cli::parse().action {
        Action::Sdk { manifest, archive } => sdk::package(&manifest, &archive),
        Action::Build { target, version } => {
            supported_version(&version)?;
            build::build(&target, &version)
        }
        Action::Publish {
            version,
            prepare_only,
        } => {
            supported_version(&version)?;
            publish::publish(&version, prepare_only)
        }
    }
}
