//! A process-local hint from a previous successful watched build to an
//! already retained release. Never cache executable code, keys or authority.
use super::*;

#[derive(Default)]
pub(super) struct Recent(std::collections::VecDeque<(String, String)>);

impl Recent {
    pub(super) fn remember(&mut self, key: String, version: String) {
        self.0.retain(|(k, _)| k != &key);
        if self.0.len() == 16 {
            self.0.pop_front();
        }
        self.0.push_back((key, version));
    }
    pub(super) fn lookup(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

// Special configurations and non-flat installations keep the full build path.
// The deployment and CLI configuration are fixed for the listener's lifetime.
fn installation(lib: &Path, cfg: &Value) -> Result<String> {
    if !cfg["signing"].is_null()
        || !cfg["registry"].is_null()
        || [
            "FASTGENTIC_REGISTRY",
            "FASTGENTIC_COMPILER_STORE_POLICY",
            "FASTGENTIC_REGISTRY_BYTE_BUDGET",
        ]
        .iter()
        .any(|name| std::env::var_os(name).is_some())
    {
        return Err("custom build settings".into());
    }
    let pem = bounded(Path::new(".fastgentic/development.pem"), 8192)?;
    let signing = SigningKey::from_pkcs8_pem(std::str::from_utf8(&pem)?)?;
    let mut files = BTreeMap::new();
    let mut remaining = 128 << 20;
    for path in [
        tool(lib, "fastgentic-compiler"),
        tool(lib, "tools/wac/bin/wac"),
        tool(lib, "tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools"),
    ]
    .into_iter()
    .map(Ok)
    .chain(fs::read_dir(lib.join("registry"))?.map(|entry| entry.map(|e| e.path())))
    {
        let path = path?;
        if files.len() >= 256 {
            return Err("large installation".into());
        }
        let data = bounded(&path, remaining.min(64 << 20))?;
        remaining -= data.len() as u64;
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            path.metadata()?.permissions().mode()
        };
        #[cfg(not(unix))]
        let mode = 0;
        files.insert(path, (sha(&data), mode));
    }
    Ok(sha(&serde_json::to_vec(&(
        files,
        signing.verifying_key().to_bytes(),
        cfg,
    ))?))
}

pub(super) fn snapshot(path: &Path, expected: &str) -> Option<Vec<u8>> {
    let bytes = bounded(path, 65536).ok()?;
    let definition: Value = serde_json::from_slice(&bytes).ok()?;
    if definition.get("$include").is_some() || definition.get("application_id").is_none() {
        return None;
    }
    // Compile exactly these bytes even if the editor replaces the source
    // and changes it back while the compiler is running.
    let hash = sha(&serde_json::to_vec(&BTreeMap::from([(path, sha(&bytes))])).ok()?);
    (hash == expected).then_some(bytes)
}

pub(super) fn key(lib: &Path, cfg: &Value, source: &str) -> Option<String> {
    Some(format!("{source}:{}", installation(lib, cfg).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_exact_single_file_can_be_reused() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("app.json");
        let first = br#"{"application_id":"first"}"#;
        fs::write(&path, first)?;
        let hash = source_hash(&path).unwrap();
        let captured = snapshot(&path, &hash).unwrap();
        fs::write(&path, br#"{"application_id":"second"}"#)?;
        assert_eq!(captured, first);
        assert!(snapshot(&path, &hash).is_none());
        fs::write(&path, br#"{"application_id":"x","$include":[]}"#)?;
        assert!(snapshot(&path, &source_hash(&path).unwrap()).is_none());
        Ok(())
    }

    #[test]
    fn history_is_bounded_and_custom_builds_are_excluded() {
        let mut recent = Recent::default();
        for n in 0..20 {
            recent.remember(n.to_string(), format!("v{n}"));
        }
        assert_eq!(recent.lookup("3"), None);
        assert_eq!(recent.lookup("4"), Some("v4"));
        recent.remember("4".into(), "changed".into());
        assert_eq!(recent.lookup("4"), Some("changed"));
        assert_eq!(recent.0.len(), 16);
        assert!(key(Path::new("."), &json!({"registry":"other"}), "x").is_none());
    }
}
