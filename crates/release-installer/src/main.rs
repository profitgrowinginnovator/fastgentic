use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

const PAYLOAD: (&[u8], &str) = include!(concat!(env!("OUT_DIR"), "/payload.rs"));
const LIMIT: u64 = 2 << 30;

fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}

mod cache;
fn portable_component(part: &std::ffi::OsStr) -> bool {
    let Some(name) = part.to_str() else {
        return false;
    };
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    !name.contains(['\\', ':'])
        && !name.ends_with([' ', '.'])
        && !name.chars().any(char::is_control)
        && !matches!(stem.as_str(), "CON" | "NUL" | "AUX" | "PRN")
        && !["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p)
                .is_some_and(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"))
        })
}

fn unpack(src: impl Read, root: &Path) -> io::Result<()> {
    let mut total = 0u64;
    for (i, entry) in tar::Archive::new(GzDecoder::new(src))
        .entries()?
        .enumerate()
    {
        let mut entry = entry?;
        let path = entry.path()?;
        if i >= 100_000
            || path.components().any(|c| match c {
                Component::Normal(name) => !portable_component(name),
                Component::CurDir => false,
                _ => true,
            })
        {
            return Err(invalid("invalid release archive path or entry count"));
        }
        let dest = root.join(path);
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            fs::create_dir_all(dest)?;
        } else if kind.is_file() {
            total = total
                .checked_add(entry.size())
                .filter(|n| *n <= LIMIT)
                .ok_or_else(|| invalid("release exceeds extraction budget"))?;
            fs::create_dir_all(dest.parent().ok_or_else(|| invalid("missing parent"))?)?;
            let mut opts = OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(if entry.header().mode()? & 0o111 != 0 {
                    0o700
                } else {
                    0o600
                });
            }
            let mut file = opts.open(dest)?;
            if io::copy(&mut entry, &mut file)? != entry.size() {
                return Err(invalid("truncated release member"));
            }
        } else {
            return Err(invalid("unsupported release member"));
        }
    }
    Ok(())
}

fn install(bytes: &[u8], digest: &str, cache: &Path) -> io::Result<PathBuf> {
    if bytes.is_empty()
        || bytes.len() as u64 > LIMIT
        || digest.len() != 64
        || !digest.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(invalid("missing or invalid embedded release"));
    }
    let dest = cache.join(digest);
    let cli = Path::new("bin").join(format!("fastgentic{}", std::env::consts::EXE_SUFFIX));
    let validate = |root: &Path| -> io::Result<()> {
        for p in [root.to_owned(), root.join("bin")] {
            if !p.symlink_metadata()?.is_dir() {
                return Err(invalid("invalid release cache"));
            }
        }
        if !root.join(&cli).symlink_metadata()?.is_file() {
            return Err(invalid("missing release executable"));
        }
        Ok(())
    };
    if dest.try_exists()? {
        validate(&dest)?;
        return Ok(dest.join(cli));
    }
    if hex::encode(Sha256::digest(bytes)) != digest {
        return Err(invalid("embedded release SHA-256 mismatch"));
    }
    let stage = tempfile::tempdir_in(cache)?;
    let tree = stage.path().join("release");
    fs::create_dir(&tree)?;
    unpack(bytes, &tree)?;
    validate(&tree)?;
    if let Err(err) = fs::rename(&tree, &dest) {
        if !dest.try_exists()? {
            return Err(err);
        }
        validate(&dest)?;
    }
    Ok(dest.join(cli))
}

// Compiled into the signed launcher. Do not trust a replaceable cache manifest.
fn check_files(root: &Path, pins: &str) -> io::Result<()> {
    if pins.is_empty() {
        return Err(invalid("missing signed file inventory"));
    }
    for pin in pins.split(';') {
        let (expected, relative) = pin
            .split_once('=')
            .ok_or_else(|| invalid("invalid signed file inventory"))?;
        let mut path = root.to_path_buf();
        for part in relative.split('/') {
            if part.is_empty() || matches!(part, "." | "..") || !portable_component(part.as_ref()) {
                return Err(invalid("invalid installed tool path"));
            }
            path.push(part);
            if path.symlink_metadata()?.file_type().is_symlink() {
                return Err(invalid("linked installed tool"));
            }
        }
        if !path.symlink_metadata()?.is_file() {
            return Err(invalid("missing installed tool"));
        }
        let mut hash = Sha256::new();
        let mut file = fs::File::open(path)?;
        let mut buffer = [0u8; 65536];
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
        }
        if hex::encode(hash.finalize()) != expected {
            return Err(invalid("installed runtime differs from the signed release"));
        }
    }
    Ok(())
}

#[test]
fn signed_tool_pins_reject_changed_providers() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("adapter");
    fs::write(&file, b"original").unwrap();
    let pins = format!("{}=adapter", hex::encode(Sha256::digest(b"original")));
    check_files(root.path(), &pins).unwrap();
    fs::write(file, b"modified").unwrap();
    assert!(check_files(root.path(), &pins).is_err());
}

fn start() -> io::Result<()> {
    let development = option_env!("FASTGENTIC_DEV_VERSION");
    if let Some(version) = development
        && std::env::args_os().len() == 2
        && std::env::args_os()
            .nth(1)
            .is_some_and(|v| v == "--version" || v == "-V")
    {
        println!("fastgentic-dev {version}");
        return Ok(());
    }
    let path = install(
        PAYLOAD.0,
        PAYLOAD.1,
        &cache::cache_directory(if development.is_some() {
            "fastgentic-dev"
        } else if cfg!(windows) {
            "Fastgentic"
        } else {
            "fastgentic"
        })?,
    )?;
    let root = path
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| invalid("missing installed tree"))?;
    check_files(
        root,
        option_env!("FASTGENTIC_RUNTIME_PINS").unwrap_or_default(),
    )?;
    let mut cmd = Command::new(path);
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
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};

    fn archive(names: &[&str]) -> Vec<u8> {
        let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for name in names {
            let mut header = tar::Header::new_gnu();
            header.set_size(1);
            header.set_mode(0o755);
            tar.append_data(&mut header, name, &b"x"[..]).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn rejects_duplicate_members_and_corruption_without_installing() {
        let cache = tempfile::tempdir().unwrap();
        let name = format!("bin/fastgentic{}", std::env::consts::EXE_SUFFIX);
        let bytes = archive(&[&name, &name]);
        assert!(install(&bytes, &hex::encode(Sha256::digest(&bytes)), cache.path()).is_err());
        assert!(install(&bytes, &"0".repeat(64), cache.path()).is_err());
        assert_eq!(cache.path().read_dir().unwrap().count(), 0);
    }

    #[test]
    fn rejects_ambiguous_platform_paths() {
        for name in [
            "NUL.txt",
            "file:stream",
            "dir\\child",
            "report.",
            "COM1",
            "LPT9.log",
        ] {
            assert!(!portable_component(name.as_ref()));
        }
        assert!(portable_component("fastgentic-host.exe".as_ref()));
    }

    #[test]
    fn concurrent_installers_observe_one_complete_release() {
        let cache = tempfile::tempdir().unwrap();
        let name = format!("bin/fastgentic{}", std::env::consts::EXE_SUFFIX);
        let bytes = archive(&[&name]);
        let sha = hex::encode(Sha256::digest(&bytes));
        std::thread::scope(|scope| {
            let workers: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| install(&bytes, &sha, cache.path())))
                .collect();
            for worker in workers {
                assert_eq!(fs::read(worker.join().unwrap().unwrap()).unwrap(), b"x");
            }
        });
        assert_eq!(cache.path().read_dir().unwrap().count(), 1);
    }
}
