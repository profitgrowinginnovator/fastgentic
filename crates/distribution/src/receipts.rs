//! Records emitted after real journeys and cleanup; no case or credential data.
use super::*;
use crate::{
    build_provenance::{self, BuildStamp},
    qualification::cancellation::Cancellation,
};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const KIND: &str = "fastgentic.demo-qualification.v1";
pub(super) const LIFETIME: u64 = 7 * 86400;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub independent_origin_sha256: Option<String>,
    pub repository: String,
    pub schema_version: u32,
    pub kind: String,
    pub passed: bool,
    pub demo: String,
    pub build_commit: String,
    pub build_source_inputs_sha256: String,
    pub build_inputs_sha256: String,
    pub qualification_commit: String,
    pub qualification_inputs_sha256: String,
    pub platform: String,
    pub manifest_sha256: String,
    pub artifact_sha256: String,
    pub tools_sha256: String,
    pub completed_unix: u64,
    pub expires_unix: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Envelope {
    pub metadata: String,
    pub signature: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum Candidate {
    Fresh { record: Box<Record> },
    Reused { envelope: Envelope },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sealed {
    pub schema_version: u32,
    pub receipts: BTreeMap<String, Envelope>,
}
pub(super) fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
impl Record {
    pub(super) fn shape(&self, target: &str) -> Result<()> {
        if self
            .independent_origin_sha256
            .as_ref()
            .is_some_and(|digest| !build_provenance::digest(digest))
            || self.repository != REPO
            || self.schema_version != 1
            || self.kind != KIND
            || !self.passed
            || self.platform != target
            || self.demo.is_empty()
            || self.demo.len() > 64
            || !self
                .demo
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || !build_provenance::commit(&self.build_commit)
            || !build_provenance::commit(&self.qualification_commit)
            || [
                &self.build_source_inputs_sha256,
                &self.build_inputs_sha256,
                &self.qualification_inputs_sha256,
                &self.manifest_sha256,
                &self.artifact_sha256,
                &self.tools_sha256,
            ]
            .iter()
            .any(|v| !build_provenance::digest(v))
            || self.completed_unix == 0
            || self.expires_unix.checked_sub(self.completed_unix) != Some(LIFETIME)
        {
            return Err("invalid qualification record contract".into());
        }
        Ok(())
    }
    pub(super) fn live(&self, current: u64) -> Result<()> {
        self.live_for(current, &build_provenance::platform())
    }
    pub(super) fn live_for(&self, current: u64, target: &str) -> Result<()> {
        self.shape(target)?;
        if self.completed_unix > current.saturating_add(300) || self.expires_unix <= current {
            return Err("qualification receipt is expired or from a future clock".into());
        }
        Ok(())
    }
    pub(super) fn bind(
        &self,
        repository: &Path,
        stamp: &BuildStamp,
        current: &Value,
    ) -> Result<()> {
        self.bind_runtime(repository, stamp)?;
        if self.qualification_inputs_sha256 != current["qualification_inputs_sha256"] {
            return Err("qualification assertions differ from current inputs".into());
        }
        self.bind_original_qualification(repository, current)
    }
    pub(super) fn bind_runtime(&self, repository: &Path, stamp: &BuildStamp) -> Result<()> {
        self.shape(&stamp.platform)?;
        let catalog = build_provenance::demos(repository)?;
        let manifest = catalog
            .get(&self.demo)
            .ok_or("qualification names an undeclared demo")?;
        if self.independent_origin_sha256 != stamp.independent_origin_sha256
            || self.build_commit != stamp.build_commit
            || self.build_source_inputs_sha256 != stamp.source_inputs_sha256
            || self.build_inputs_sha256 != stamp.build_inputs_sha256
            || stamp.artifacts.get(&self.demo) != Some(&self.artifact_sha256)
            || hash(&repository.join(manifest))? != self.manifest_sha256
        {
            return Err("qualification does not bind this original runtime and manifest".into());
        }
        Ok(())
    }
    pub(super) fn bind_original_qualification(
        &self,
        repository: &Path,
        current: &Value,
    ) -> Result<()> {
        run(Command::new("git")
            .args([
                "merge-base",
                "--is-ancestor",
                &self.qualification_commit,
                current["commit"].as_str().ok_or("missing current commit")?,
            ])
            .current_dir(repository)
            .env_remove("MINISIGN_SECRET_KEY"))?;
        if fingerprints::fingerprint_at(
            repository,
            fingerprints::Group::Qualification,
            &self.qualification_commit,
        )? != self.qualification_inputs_sha256
        {
            return Err("original qualification source identity differs from its commit".into());
        }
        Ok(())
    }
}
pub(super) fn authenticate(envelope: &Envelope) -> Result<Record> {
    authenticate_for(envelope, &build_provenance::platform())
}
pub(super) fn authenticate_for(envelope: &Envelope, target: &str) -> Result<Record> {
    signing::verify_metadata(envelope.metadata.as_bytes(), &envelope.signature)?;
    let record: Record = serde_json::from_str(&envelope.metadata)
        .map_err(|_| "invalid signed qualification record")?;
    record.shape(target)?;
    Ok(record)
}

pub(super) fn tools(repository: &Path, cancel: &Cancellation) -> Result<String> {
    fn executable(name: &str) -> Result<PathBuf> {
        let filename = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .map(|p| p.join(&filename))
            .find(|p| p.is_file())
            .ok_or_else(|| format!("missing qualification tool {name}").into())
            .and_then(|p| Ok(p.canonicalize()?))
    }
    let node = executable("node")?;
    let output = tempfile::NamedTempFile::new()?;
    source_build::execute(Command::new(&node).args(["-e",r#"const{createRequire}=require('node:module');const req=createRequire(process.cwd()+'/sdk/package.json');console.log(req('playwright').chromium.executablePath());"#]).current_dir(repository).stdout(output.reopen()?),"identify-browser-tools",60,cancel)?;
    if output.as_file().metadata()?.len() > 4096 {
        return Err("oversized browser executable identity".into());
    }
    let browser_executable = PathBuf::from(fs::read_to_string(output.path())?.trim());
    let browser = browser_executable
        .ancestors()
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("chromium-"))
        })
        .ok_or("unrecognized qualified Chromium installation")?
        .canonicalize()?;
    let cache = browser
        .parent()
        .ok_or("missing browser installation root")?;
    let mut files = BTreeMap::new();
    let mut count = 0;
    let mut bytes = 0u64;
    let entries = fs::read_dir(cache)?
        .take(65)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if entries.len() > 64 {
        return Err("browser tool cache exceeds its installation bound".into());
    }
    for entry in entries {
        let path = entry.path();
        let name = path
            .file_name()
            .ok_or("invalid browser tool")?
            .to_string_lossy();
        if name.starts_with("chromium-")
            || name.starts_with("chromium_headless_shell-")
            || name.starts_with("ffmpeg-")
        {
            if !path.symlink_metadata()?.is_dir() {
                return Err("browser tools must be real directories".into());
            }
            tree(
                cache, &path, &mut files, &mut count, &mut bytes, cancel, &path,
            )?;
        }
    }
    if files.is_empty() {
        return Err("empty browser tool identity".into());
    }
    let current = browser
        .file_name()
        .ok_or("missing current browser directory")?
        .to_string_lossy();
    if !files
        .keys()
        .any(|name| name.starts_with(&format!("{current}/")))
    {
        return Err("current browser executable was not covered by its identity".into());
    }
    let mut model_files = BTreeMap::new();
    if build_provenance::demo_tools(repository)?.models {
        let ollama = executable("ollama")?;
        // Ollama delegates inference to adjacent runners and dynamic libraries.
        // Hash the complete isolated pinned installation, not only its front binary.
        let model_root = ollama.parent().ok_or("missing isolated model tool root")?;
        let model_root = if cfg!(target_os = "linux")
            && model_root.ends_with("bin")
            && model_root
                .parent()
                .is_some_and(|dir| dir.join("lib/ollama").is_dir())
        {
            model_root.parent().ok_or("missing model root")?
        } else if model_root.join("llama-server").is_file() {
            model_root
        } else {
            return Err(
                "qualification requires the complete isolated pinned Ollama installation".into(),
            );
        };
        tree(
            model_root,
            model_root,
            &mut model_files,
            &mut count,
            &mut bytes,
            cancel,
            model_root,
        )?;
    }
    let mut identity =
        json!({"node":hash(&node)?,"ollama_files":model_files,"browser_files":files});
    if let Some(path) = std::env::var_os("FASTGENTIC_BIN") {
        identity["installed_cli"] = json!(hash(Path::new(&path))?);
    }
    if let Ok(name) = std::env::var("FASTGENTIC_RIG_DEMO")
        && let Some(route) = crate::rig::Route::for_demo(&name)?
    {
        identity["rig"] = route.identity();
    }
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(&identity)?)))
}
fn tree(
    root: &Path,
    directory: &Path,
    files: &mut BTreeMap<String, String>,
    count: &mut usize,
    bytes: &mut u64,
    cancel: &Cancellation,
    installation: &Path,
) -> Result<()> {
    cancel.check("qualification tool identity")?;
    for entry in fs::read_dir(directory)? {
        *count += 1;
        if *count > 65536 {
            return Err("browser identity tree exceeds its entry bound".into());
        }
        let path = entry?.path();
        let metadata = path.symlink_metadata()?;
        let name = path
            .strip_prefix(root)?
            .to_str()
            .ok_or("browser paths must be UTF-8")?
            .replace('\\', "/");
        if name.len() > 4096 || name.split('/').count() > 64 {
            return Err("browser tool path exceeds its bound".into());
        }
        if metadata.file_type().is_symlink() {
            if !path.canonicalize()?.starts_with(installation) {
                return Err("browser tool link escapes its installation".into());
            }
            files.insert(
                name,
                format!("link:{}", fs::read_link(path)?.to_string_lossy()),
            );
        } else if metadata.is_dir() {
            tree(root, &path, files, count, bytes, cancel, installation)?;
        } else if metadata.is_file() {
            *bytes = bytes
                .checked_add(metadata.len())
                .ok_or("browser tool byte overflow")?;
            if metadata.len() > 2 << 30 || *bytes > 4 << 30 {
                return Err("browser tool bytes exceed their bound".into());
            }
            files.insert(name, hash(&path)?);
        } else {
            return Err("unsupported browser identity object".into());
        }
    }
    Ok(())
}
pub(super) fn record(
    repository: &Path,
    packages: &Path,
    demo: &str,
    output: &Path,
    cancel: &Cancellation,
    before: &(Value, String),
) -> Result<()> {
    let current = fingerprints::identities(repository)?;
    if current != before.0 {
        return Err("source inputs changed during actual qualification".into());
    }
    let stamp = BuildStamp::load(packages)?;
    stamp.verify_origin(repository, &current)?;
    stamp.verify_bytes(repository, packages, cancel)?;
    let catalog = build_provenance::demos(repository)?;
    let manifest = catalog.get(demo).ok_or("undeclared qualified demo")?;
    let tools = tools(repository, cancel)?;
    if tools != before.1 {
        return Err("browser or model tools changed during actual qualification".into());
    }
    let completed = now()?;
    let record = Record {
        independent_origin_sha256: stamp.independent_origin_sha256.clone(),
        repository: REPO.to_owned(),
        schema_version: 1,
        kind: KIND.to_owned(),
        passed: true,
        demo: demo.to_owned(),
        build_commit: stamp.build_commit.clone(),
        build_source_inputs_sha256: stamp.source_inputs_sha256.clone(),
        build_inputs_sha256: stamp.build_inputs_sha256.clone(),
        qualification_commit: current["commit"]
            .as_str()
            .ok_or("missing qualification commit")?
            .to_owned(),
        qualification_inputs_sha256: current["qualification_inputs_sha256"]
            .as_str()
            .ok_or("missing qualification inputs")?
            .to_owned(),
        platform: build_provenance::platform(),
        manifest_sha256: hash(&repository.join(manifest))?,
        artifact_sha256: stamp
            .artifacts
            .get(demo)
            .ok_or("missing qualified runtime identity")?
            .clone(),
        tools_sha256: tools,
        completed_unix: completed,
        expires_unix: completed
            .checked_add(LIFETIME)
            .ok_or("qualification expiry overflow")?,
    };
    record.live(now()?)?;
    fs::create_dir_all(output)?;
    build_provenance::create_json(
        &output.join(format!("{demo}.json")),
        &Candidate::Fresh {
            record: Box::new(record),
        },
    )?;
    Ok(())
}

pub(super) fn inputs(
    repository: &Path,
    packages: &Path,
    cancel: &Cancellation,
) -> Result<(Value, String)> {
    let current = fingerprints::identities(repository)?;
    let stamp = BuildStamp::load(packages)?;
    stamp.verify_origin(repository, &current)?;
    stamp.verify_bytes(repository, packages, cancel)?;
    Ok((current, tools(repository, cancel)?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delegated_model_runners_and_libraries_are_part_of_tool_identity() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("tools");
        fs::create_dir(&root).unwrap();
        for name in ["ollama", "llama-server", "libllama.dylib"] {
            fs::write(root.join(name), name).unwrap();
        }
        let inventory = || -> Result<BTreeMap<String, String>> {
            let mut files = BTreeMap::new();
            tree(
                &root,
                &root,
                &mut files,
                &mut 0,
                &mut 0,
                &Cancellation::fixture(),
                &root,
            )?;
            Ok(files)
        };
        let original = inventory().unwrap();
        fs::write(root.join("libllama.dylib"), b"changed inference code").unwrap();
        let changed = inventory().unwrap();
        assert_eq!(original["ollama"], changed["ollama"]);
        assert_ne!(original, changed);
        #[cfg(unix)]
        {
            fs::write(temporary.path().join("outside"), b"unscoped runtime").unwrap();
            std::os::unix::fs::symlink(
                temporary.path().join("outside"),
                root.join("escaped-library"),
            )
            .unwrap();
            assert!(inventory().is_err());
        }
    }
    #[test]
    #[ignore = "requires actual installed Playwright Chromium resources and pinned Ollama on PATH"]
    fn actual_browser_and_model_tool_bytes_have_a_stable_identity() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let cancel = Cancellation::fixture();
        let first = tools(&root, &cancel).unwrap();
        let second = tools(&root, &cancel).unwrap();
        assert!(build_provenance::digest(&first));
        assert_eq!(first, second);
    }
}
