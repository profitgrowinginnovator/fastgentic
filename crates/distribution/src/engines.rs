//! A separate, unprivileged native build supplies these binaries. Never take
//! executable bytes or expected digests from a restored Cargo cache.
use super::*;

pub(super) fn source() -> Result<&'static str> {
    let source = include_str!("../../../scripts/binstall/engine-source").trim();
    if source.len() != 64 || !source.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid frozen engine commit".into());
    }
    Ok(source)
}

pub(super) fn check_sources() -> Result<()> {
    let base = source()?;
    let output = capture(Command::new("git").args([
        "diff",
        "--name-only",
        base,
        "HEAD",
        "--",
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        ".cargo",
        "wit",
        "schemas",
        // Embedded by the compiler for offline deployment validation.
        "docs/demos/deployment.schema.json",
        "docs/demos/descriptor.schema.json",
        "docs/demos/manifest.schema.json",
        "crates/kernel",
        "crates/compiler",
        "crates/host",
        "crates/contracts",
        "scripts/build-invoice.py",
    ]))?;
    if !output.is_empty() {
        return Err(format!(
            "native engine inputs differ from {base}. Requalify engines before packaging:\n{}",
            String::from_utf8_lossy(&output)
        )
        .into());
    }
    Ok(())
}

pub(super) fn pins() -> Result<Value> {
    let pins = read("scripts/binstall/engine-pins.json")?;
    validate(&pins, source()?)?;
    Ok(pins)
}

fn validate(pins: &Value, commit: &str) -> Result<()> {
    if pins["source_commit"] != commit
        || pins["workflow_run"].as_u64().unwrap_or_default() == 0
        || pins["platforms"]
            .as_object()
            .is_none_or(|rows| rows.len() != TARGETS.len())
    {
        return Err("engine qualification provenance incomplete or stale".into());
    }
    for target in TARGETS {
        for kind in ["host", "compiler"] {
            if !pins["platforms"][target][kind]
                .as_str()
                .is_some_and(|digest| {
                    digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit())
                })
            {
                return Err(format!("missing qualified {kind} digest for {target}").into());
            }
        }
    }
    Ok(())
}

fn filename(target: &str, kind: &str) -> String {
    let suffix = if target.ends_with("-msvc") {
        ".exe"
    } else {
        ""
    };
    format!("fastgentic-{kind}{suffix}")
}

pub(super) fn propose(run: u64, directory: &Path) -> Result<Value> {
    let commit = source()?;
    let mut pins = json!({"workflow_run": run, "source_commit": commit, "platforms": {}});
    for target in TARGETS {
        let pair = directory.join(format!("native-engines-{target}"));
        if !pair.symlink_metadata()?.is_dir() || fs::read_dir(&pair)?.count() != 2 {
            return Err(format!("expected one engine pair for {target}").into());
        }
        for kind in ["host", "compiler"] {
            let path = pair.join(filename(target, kind));
            let metadata = path.symlink_metadata()?;
            if !metadata.is_file() || metadata.len() == 0 {
                return Err(format!("invalid engine input {}", path.display()).into());
            }
            pins["platforms"][target][kind] = json!(hash(&path)?);
        }
    }
    validate(&pins, commit)?;
    Ok(pins)
}

pub(super) fn install(pins: &Value, target: &str, kind: &str, dest: &Path) -> Result<()> {
    let file = filename(target, kind);
    let input = Path::new("target/qualified-engines")
        .join(target)
        .join(&file);
    install_verified(&input, &dest.join(file), &pins["platforms"][target][kind])
}

fn install_verified(input: &Path, dest: &Path, expected: &Value) -> Result<()> {
    if !input.symlink_metadata()?.is_file() || expected != &hash(input)? {
        return Err(format!("qualified engine digest mismatch: {}", input.display()).into());
    }
    copy(input, dest)?;
    if expected != &hash(dest)? {
        return Err("engine changed during packaging".into());
    }
    // GitHub artifact downloads do not preserve POSIX mode bits.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dest, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_all_target_pairs_bound_to_one_source() {
        let mut pins = json!({"source_commit":"revision","workflow_run":1,"platforms":{}});
        for target in TARGETS {
            pins["platforms"][target] = json!({"host":"1".repeat(64),"compiler":"2".repeat(64)});
        }
        assert!(validate(&pins, "revision").is_ok());
        assert!(validate(&pins, "different").is_err());
        pins["platforms"][LINUX]["host"] = Value::Null;
        assert!(validate(&pins, "revision").is_err());
        pins["platforms"].as_object_mut().unwrap().remove(LINUX);
        assert!(validate(&pins, "revision").is_err());
    }

    #[test]
    fn proposal_requires_complete_pairs_and_no_extra_inputs() -> Result<()> {
        let dir = tempfile::tempdir()?;
        for target in TARGETS {
            let pair = dir.path().join(format!("native-engines-{target}"));
            fs::create_dir(&pair)?;
            for kind in ["host", "compiler"] {
                fs::write(
                    pair.join(filename(target, kind)),
                    format!("{target}-{kind}"),
                )?;
            }
        }
        assert!(propose(0, dir.path()).is_err());
        let proposal = propose(1, dir.path())?;
        assert_eq!(
            proposal["platforms"][LINUX]["host"],
            hex::encode(Sha256::digest(format!("{LINUX}-host")))
        );
        let pair = dir.path().join(format!("native-engines-{LINUX}"));
        fs::write(pair.join("other"), b"unexpected")?;
        assert!(propose(1, dir.path()).is_err());
        fs::remove_file(pair.join("other"))?;
        fs::remove_file(pair.join("fastgentic-host"))?;
        assert!(propose(1, dir.path()).is_err());
        Ok(())
    }

    #[test]
    fn substitution_is_rejected_before_installation() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let input = temp.path().join("input");
        let out = temp.path().join("installed");
        fs::write(&input, b"approved")?;
        let pin = json!(hash(&input)?);
        fs::write(&input, b"other")?;
        assert!(install_verified(&input, &out, &pin).is_err());
        assert!(!out.exists());
        fs::write(&input, b"approved")?;
        install_verified(&input, &out, &pin)?;
        assert_eq!(fs::read(out)?, b"approved");
        Ok(())
    }
}
