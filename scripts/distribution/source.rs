//! Cargo source installs fetch the native asset pinned in the published crate.
mod cache;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::Path,
    process::Command,
};

fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
fn verify(path: &Path, expected: &str, length: u64) -> io::Result<()> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() != length {
        return Err(invalid("invalid cached release length or type"));
    }
    let mut file = fs::File::open(path)?;
    let mut buf = [0; 65536];
    let mut hash = Sha256::new();
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    if hex::encode(hash.finalize()) != expected {
        return Err(invalid("Fastgentic release checksum mismatch"));
    }
    Ok(())
}
fn start() -> io::Result<()> {
    let assets: serde_json::Value = serde_json::from_str(include_str!("assets.json"))?;
    let asset = &assets[env!("FASTGENTIC_TARGET")];
    let digest = asset["sha256"]
        .as_str()
        .ok_or_else(|| invalid("no release for this target"))?;
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid("invalid pinned digest"));
    }
    let size = asset["size"]
        .as_u64()
        .ok_or_else(|| invalid("missing pinned size"))?;
    let dir = cache::cache_directory("fastgentic-source")?;
    let dest = dir.join(format!("{digest}{}", std::env::consts::EXE_SUFFIX));
    if !dest.try_exists()? {
        let tmp = tempfile::tempdir_in(&dir)?;
        let path = tmp.path().join("asset");
        let url = asset["url"]
            .as_str()
            .ok_or_else(|| invalid("missing release URL"))?;
        let status = Command::new("curl")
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
                "--max-time",
                "120",
                "--max-filesize",
                &size.to_string(),
                "--output",
            ])
            .arg(&path)
            .arg(url)
            .status()?;
        if !status.success() {
            return Err(invalid(
                "release download failed; use the signed platform binary for offline installation",
            ));
        }
        verify(&path, digest, size)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        }
        if let Err(e) = fs::rename(&path, &dest)
            && !dest.try_exists()?
        {
            return Err(e);
        }
    }
    verify(&dest, digest, size)?;
    let mut cmd = Command::new(dest);
    cmd.args(std::env::args_os().skip(1));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(cmd.exec())
    }
    #[cfg(windows)]
    std::process::exit(cmd.status()?.code().unwrap_or(1))
}
fn main() {
    if let Err(e) = start() {
        eprintln!("fastgentic: {e}");
        std::process::exit(1)
    }
}
