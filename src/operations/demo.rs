//! Immutable GitHub snapshots, authenticated publications and isolated native demo sessions.
//! No repository-controlled shell commands or archive extraction.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use clap::Subcommand;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    time::{SystemTime, UNIX_EPOCH},
};

const LIMIT: u64 = 8 * 1024 * 1024 * 1024;
const METADATA_LIMIT: u64 = 1024 * 1024;
const ROOT: &str = include_str!("../../scripts/binstall/release.pub");

#[derive(Subcommand, Serialize)]
pub(crate) enum DemoAction {
    /// Resolve GitHub once and atomically prepare a verified snapshot.
    Prepare {
        source: String,
        #[arg(long)]
        yes: bool,
    },
    /// Launch an installed snapshot without accessing GitHub.
    Run {
        demo: String,
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        resume: Option<String>,
        #[arg(long)]
        no_open: bool,
    },
    /// Inspect prepared versions and prerequisite status without network access.
    Doctor {
        demo: String,
        #[arg(long)]
        version: Option<String>,
    },
    /// List installed immutable versions without checking GitHub.
    Versions { demo: String },
    /// Locate a private credential; --show requires an interactive terminal.
    Credentials {
        demo: String,
        session: String,
        #[arg(long, default_value = "website/operator")]
        role: String,
        #[arg(long)]
        show: bool,
    },
    /// List durable sessions and their immutable versions.
    Sessions { demo: String },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema_version: u32,
    id: String,
    version: String,
    description: String,
    platforms: Vec<String>,
    publication: String,
    services: Vec<Service>,
    models: Vec<Model>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Service {
    id: String,
    kind: Kind,
    artifact: String,
    config: String,
    depends_on: Vec<String>,
    readiness_seconds: u64,
    frontend: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Kind {
    NativeWorker,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Model {
    name: String,
    sha256: String,
    bytes: u64,
    licence: String,
    prerequisite: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Artifact {
    path: String,
    sha256: String,
    bytes: u64,
    executable: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Publication {
    schema_version: u32,
    repository: String,
    commit: String,
    manifest_path: String,
    manifest_sha256: String,
    platform: String,
    sequence: u64,
    expires_unix: u64,
    artifacts: Vec<Artifact>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    metadata: String,
    signature: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Installation {
    source: String,
    requested_ref: String,
    commit: String,
    manifest_sha256: String,
    cli_version: String,
    cli_sha256: String,
    manifest: Manifest,
    publication: Publication,
    envelope: Envelope,
    manifest_bytes: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Session {
    id: String,
    installation: String,
    commit: String,
    ports: std::collections::BTreeMap<String, u16>,
}
#[derive(Debug, PartialEq)]
struct Source {
    repository: String,
    reference: String,
    path: String,
}
fn safe_path(s: &str) -> Result<&str> {
    if s.len() > 240
        || s.is_empty()
        || s.contains(['\\', '%', ':', '\0'])
        || s.split('/')
            .any(|p| p.is_empty() || p == "." || p == ".." || p.starts_with('.'))
    {
        return Err("expected a safe relative artifact path".into());
    }
    if !s
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"/-_.".contains(&b))
    {
        return Err("invalid artifact path".into());
    }
    Ok(s)
}
fn pin(s: &str) -> bool {
    matches!(s.len(), 40 | 64)
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn digest(path: impl AsRef<Path>) -> Result<String> {
    use std::io::Read;
    let mut file = fs::File::open(path)?;
    let mut sha = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        sha.update(&buffer[..n]);
    }
    Ok(hex::encode(sha.finalize()))
}
fn hash(s: &[u8]) -> String {
    hex::encode(Sha256::digest(s))
}
fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
impl Source {
    fn parse(s: &str) -> Result<Self> {
        let expanded;
        let s = if let Some(tail) = s.strip_prefix("https://github.com/") {
            let (repo, rest) = tail
                .split_once("/blob/")
                .ok_or("expected GitHub /blob/REF/PATH URL")?;
            let (reference, path) = rest.split_once('/').ok_or("missing GitHub manifest path")?;
            expanded = format!("github:{repo}@{reference}:{path}");
            &expanded
        } else {
            s
        };
        let (repo, rest) = s
            .strip_prefix("github:")
            .ok_or("expected github:OWNER/REPOSITORY@REF:PATH")?
            .split_once('@')
            .ok_or("missing GitHub ref")?;
        let (reference, path) = rest.split_once(':').ok_or("missing manifest path")?;
        let names = repo.split('/').collect::<Vec<_>>();
        if names.len() != 2 {
            return Err("expected OWNER/REPOSITORY".into());
        }
        for name in names {
            id(name)?;
        }
        if reference.is_empty()
            || reference.len() > 128
            || reference
                .split('/')
                .any(|v| v.is_empty() || v == ".." || v == ".")
            || !reference
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/-_.".contains(&b))
        {
            return Err("invalid GitHub ref".into());
        }
        safe_path(path)?;
        Ok(Self {
            repository: repo.to_owned(),
            reference: reference.to_owned(),
            path: path.to_owned(),
        })
    }
}
impl Manifest {
    fn validate(&self) -> Result<()> {
        if self.schema_version != 1 {
            return Err("unsupported demo schema".into());
        }
        id(&self.id)?;
        if self.version.is_empty()
            || self.version.len() > 64
            || !self
                .version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
        {
            return Err("invalid demo version".into());
        }
        if self.publication != "demo-publications" {
            return Err("unsupported publication transport".into());
        }
        if self.description.len() > 4096
            || self.services.is_empty()
            || self.services.len() > 16
            || self.models.len() > 8
            || self.platforms.is_empty()
        {
            return Err("demo exceeds resource limits".into());
        }
        let mut seen = BTreeSet::new();
        for service in &self.services {
            id(&service.id)?;
            safe_path(&service.artifact)?;
            safe_path(&service.config)?;
            if !(1..=600).contains(&service.readiness_seconds)
                || !service.depends_on.iter().all(|d| seen.contains(d))
                || !seen.insert(service.id.clone())
            {
                return Err(
                    "services must have unique IDs, bounded readiness and ordered dependencies"
                        .into(),
                );
            }
        }
        for model in &self.models {
            if model.sha256.len() != 64
                || !pin(&model.sha256)
                || model.bytes == 0
                || model.bytes > LIMIT
                || model.licence.is_empty()
                || model.prerequisite != "ollama"
            {
                return Err("invalid pinned model or unsupported prerequisite".into());
            }
        }
        Ok(())
    }
}
fn authenticate(envelope: &Envelope, key: &str) -> Result<Publication> {
    // Legacy Minisign Ed25519 signatures are deliberately used for small metadata.
    // The native artifact bytes remain covered by hashes in this authenticated message.
    let public = STANDARD.decode(key.lines().nth(1).ok_or("missing provisioned public key")?)?;
    let signature = STANDARD.decode(
        envelope
            .signature
            .lines()
            .nth(1)
            .ok_or("missing Minisign signature packet")?,
    )?;
    if public.len() != 42
        || &public[..2] != b"Ed"
        || signature.len() != 74
        || &signature[..2] != b"Ed"
        || public[2..10] != signature[2..10]
    {
        return Err("untrusted or unsupported publication signature; use minisign -Sl".into());
    }
    let key = VerifyingKey::from_bytes(public[10..].try_into()?)?;
    key.verify_strict(
        envelope.metadata.as_bytes(),
        &Signature::from_slice(&signature[10..])?,
    )?;
    let publication: Publication = serde_json::from_str(&envelope.metadata)?;
    if publication.schema_version != 1 {
        return Err("unsupported publication".into());
    }
    Ok(publication)
}
fn verify(envelope: &Envelope, key: &str) -> Result<Publication> {
    let publication = authenticate(envelope, key)?;
    if publication.expires_unix <= now()? {
        return Err("expired publication; repeat prepare after publisher refresh".into());
    }
    Ok(publication)
}
fn home() -> Result<PathBuf> {
    let root = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .ok_or("cannot locate private user home")?;
    let parent = PathBuf::from(root).join(".fastgentic");
    private_dir(&parent)?;
    let root = parent.join("demos");
    private_dir(&root)?;
    Ok(root)
}
fn private_dir(p: &Path) -> Result<()> {
    if !p.try_exists()? {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(p)?;
    }
    if !p.symlink_metadata()?.is_dir() {
        return Err("demo storage must be a real directory".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let m = fs::metadata(p)?;
        if m.permissions().mode() & 0o077 != 0 || m.uid() != rustix::process::getuid().as_raw() {
            return Err("demo storage must be owned by the current user with mode 0700".into());
        }
    }
    Ok(())
}
fn atomic(p: &Path, data: &[u8]) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(p.parent().ok_or("invalid pointer")?)?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist(p)?;
    Ok(())
}
fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}
fn tls() {
    #[allow(deprecated)] // Preserve the qualified workspace TLS provider.
    let _ = rustls::crypto::ring::default_provider().install_default();
}
fn client() -> Result<reqwest::Client> {
    tls();
    Ok(reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(120))
        .user_agent("fastgentic-native-demo/1")
        .build()?)
}
async fn bytes(client: &reqwest::Client, url: &str, limit: u64) -> Result<Vec<u8>> {
    let mut response = client.get(url).send().await?.error_for_status()?;
    if response.content_length().is_some_and(|n| n > limit) {
        return Err("download exceeds declared size limit".into());
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if (data.len() as u64).saturating_add(chunk.len() as u64) > limit {
            return Err("download exceeds declared size limit".into());
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}
fn bind(publication: &Publication, source: &Source, commit: &str, manifest: &[u8]) -> Result<()> {
    if publication.repository != source.repository
        || publication.commit != commit
        || publication.manifest_path != source.path
        || publication.manifest_sha256 != hash(manifest)
        || publication.platform != platform()
    {
        return Err(
            "publication does not bind this exact source snapshot, manifest and platform".into(),
        );
    }
    let mut paths = BTreeSet::new();
    let mut size = 0u64;
    for artifact in &publication.artifacts {
        safe_path(&artifact.path)?;
        if !paths.insert(&artifact.path)
            || artifact.sha256.len() != 64
            || !pin(&artifact.sha256)
            || artifact.bytes == 0
        {
            return Err("invalid artifact inventory".into());
        }
        size = size
            .checked_add(artifact.bytes)
            .ok_or("artifact size overflow")?;
    }
    if publication.artifacts.is_empty() || publication.artifacts.len() > 4096 || size > LIMIT {
        return Err("publication exceeds supported resource limits".into());
    }
    Ok(())
}
fn validate_tree(tree: &Path, install: &Installation) -> Result<()> {
    let publication = authenticate(&install.envelope, ROOT)?;
    let source = Source::parse(&install.source)?;
    bind(
        &publication,
        &source,
        &install.commit,
        install.manifest_bytes.as_bytes(),
    )?;
    if serde_json::to_value(&publication)? != serde_json::to_value(&install.publication)?
        || serde_json::from_str::<Value>(&install.manifest_bytes)?
            != serde_json::to_value(&install.manifest)?
    {
        return Err("installation record differs from authenticated publication".into());
    }
    let pinned_runtime = publication
        .artifacts
        .iter()
        .find(|a| a.path == "bin/fastgentic" && a.executable)
        .ok_or("publication lacks a pinned CLI runtime")?;
    if pinned_runtime.sha256 != install.cli_sha256 {
        return Err("CLI runtime pin differs from authenticated inventory".into());
    }

    for artifact in &install.publication.artifacts {
        let p = tree.join("files").join(&artifact.path);
        let m = p.symlink_metadata()?;
        if !m.is_file() || m.len() != artifact.bytes || digest(&p)? != artifact.sha256 {
            return Err(format!(
                "missing or corrupt pinned artifact {}; repeat prepare at {}",
                artifact.path, install.commit
            )
            .into());
        }
    }
    if digest(tree.join("runtime"))? != install.cli_sha256 {
        return Err("pinned CLI runtime missing or corrupt; restore original installation".into());
    }
    Ok(())
}
async fn prepare(root: &Path, source_text: &str, yes: bool) -> Result<Value> {
    let source = Source::parse(source_text)?;
    let client = client()?;
    let commit = if pin(&source.reference) {
        source.reference.clone()
    } else {
        let url = format!(
            "https://api.github.com/repos/{}/commits/{}",
            source.repository, source.reference
        );
        let value: Value = serde_json::from_slice(&bytes(&client, &url, METADATA_LIMIT).await?)?;
        let commit = string(&value, "sha")?;
        if !pin(commit) {
            return Err("GitHub returned an invalid commit".into());
        }
        commit.to_owned()
    };
    let raw = format!(
        "https://raw.githubusercontent.com/{}/{commit}",
        source.repository
    );
    let manifest_bytes = bytes(&client, &format!("{raw}/{}", source.path), METADATA_LIMIT).await?;
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)?;
    manifest.validate()?;
    if !manifest.platforms.contains(&platform()) {
        return Err(format!("demo is not qualified for {}", platform()).into());
    }
    let metadata_url = format!(
        "https://raw.githubusercontent.com/{}/demo-publications/{commit}/{}/{}.json",
        source.repository,
        manifest.id,
        platform()
    );
    // The publication branch is merely a transport. Only the provisioned key authenticates it.
    let envelope_bytes=bytes(&client,&metadata_url,METADATA_LIMIT).await.map_err(|e|format!("artifacts not yet available for {commit}: {e}; previous install retained; select a published pinned commit or retry after publication"))?;
    let envelope: Envelope = serde_json::from_slice(&envelope_bytes)?;
    let publication = verify(&envelope, ROOT)?;
    bind(&publication, &source, &commit, &manifest_bytes)?;
    let demo = root.join(&manifest.id);
    private_dir(&demo)?;
    let _lock = lock_file(
        &demo.join("prepare.lock"),
        "another prepare is active for this demo; retry",
    )?;
    let versions = demo.join("versions");
    private_dir(&versions)?;
    let version = hash(envelope.metadata.as_bytes());
    let destination = versions.join(&version);
    let high_water = demo.join("sequence");
    if !pin(&source.reference)
        && high_water.try_exists()?
        && fs::read_to_string(&high_water)?.parse::<u64>()? > publication.sequence
    {
        return Err("signed publication rollback detected; explicitly select a pinned commit to use an old version".into());
    }
    if destination.try_exists()? {
        let installed: Installation =
            serde_json::from_slice(&fs::read(destination.join("installation.json"))?)?;
        validate_tree(&destination, &installed)?;
        atomic(&demo.join("active"), version.as_bytes())?;
        return Ok(
            json!({"demo":manifest.id,"commit":commit,"version":version,"cache":"verified","next":format!("fastgentic demo run {}",manifest.id)}),
        );
    }
    let total: u64 = publication.artifacts.iter().map(|a| a.bytes).sum();
    let models: u64 = manifest.models.iter().map(|m| m.bytes).sum();
    #[cfg(unix)]
    {
        let disk = rustix::fs::statvfs(root)?;
        let available = (disk.f_bavail as u64).saturating_mul(disk.f_frsize as u64);
        let needed = total
            .saturating_mul(2)
            .saturating_add(models)
            .saturating_add(256 * 1024 * 1024);
        if available < needed {
            return Err(format!("insufficient disk space: need up to {needed} bytes, available {available}; previous installation retained").into());
        }
    }
    eprintln!(
        "Prepare {} at {commit}: artifacts {total} bytes; pinned external models {models} bytes",
        manifest.id
    );
    for model in &manifest.models {
        eprintln!(
            "Model {}: {} bytes, licence {}, prerequisite {}",
            model.name, model.bytes, model.licence, model.prerequisite
        );
    }
    if !yes {
        use std::io::{IsTerminal, stdin};
        if !stdin().is_terminal() {
            return Err("download/licence consent required: review the reported sizes and licences, then pass --yes".into());
        }
        eprint!("Accept the listed licences and download? [y/N] ");
        let mut answer = String::new();
        stdin().read_line(&mut answer)?;
        if answer.trim() != "y" && answer.trim() != "yes" {
            return Err("preparation cancelled; previous install retained".into());
        }
    }
    for model in &manifest.models {
        if !Command::new("ollama")
            .arg("--version")
            .kill_on_drop(true)
            .output()
            .await
            .is_ok_and(|o| o.status.success())
        {
            return Err(format!(
                "{} requires Ollama: install it from https://ollama.com before preparation",
                model.name
            )
            .into());
        }
    }
    let cache = root.join("objects");
    private_dir(&cache)?;
    prepare_models(root, &manifest.models).await?;
    let temp = tempfile::tempdir_in(&versions)?;
    private_dir(&temp.path().join("files"))?;
    for artifact in &publication.artifacts {
        let cached = cache.join(&artifact.sha256);
        let _cache_lock = lock_file(
            &cache.join(format!("{}.lock", artifact.sha256)),
            "shared artifact download active; retry prepare",
        )?;
        if !cached.try_exists()?
            || fs::metadata(&cached)?.len() != artifact.bytes
            || digest(&cached)? != artifact.sha256
        {
            let url = format!(
                "https://raw.githubusercontent.com/{}/demo-publications/objects/{}",
                source.repository, artifact.sha256
            );
            download(&client, &url, &cached, artifact).await?;
        }
        let out = temp.path().join("files").join(&artifact.path);
        fs::create_dir_all(out.parent().ok_or("invalid artifact parent")?)?;
        fs::copy(&cached, &out)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(
                &out,
                fs::Permissions::from_mode(if artifact.executable { 0o500 } else { 0o400 }),
            )?;
        }
    }
    for service in &manifest.services {
        if !publication
            .artifacts
            .iter()
            .any(|a| a.path == service.artifact && a.executable)
            || !publication
                .artifacts
                .iter()
                .any(|a| a.path == service.config && !a.executable)
        {
            return Err("service executable/config absent from authenticated inventory".into());
        }
    }
    let runtime = publication
        .artifacts
        .iter()
        .find(|a| a.path == "bin/fastgentic" && a.executable)
        .ok_or("publication lacks pinned CLI runtime")?;
    let cli_sha256 = runtime.sha256.clone();
    fs::copy(
        temp.path().join("files/bin/fastgentic"),
        temp.path().join("runtime"),
    )?;
    let install = Installation {
        source: source_text.to_owned(),
        requested_ref: source.reference,
        commit: commit.clone(),
        manifest_sha256: hash(&manifest_bytes),
        cli_version: env!("CARGO_PKG_VERSION").to_owned(),
        cli_sha256,
        manifest,
        publication,
        envelope,
        manifest_bytes: String::from_utf8(manifest_bytes)?,
    };
    write(
        temp.path().join("installation.json"),
        &serde_json::to_value(&install)?,
    )?;
    validate_tree(temp.path(), &install)?;
    publish_directory(temp.path(), &destination)?;
    let old = fs::read_to_string(&high_water)
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    atomic(
        &high_water,
        old.max(install.publication.sequence).to_string().as_bytes(),
    )?;
    atomic(&demo.join("active"), version.as_bytes())?;
    Ok(
        json!({"demo":install.manifest.id,"commit":commit,"version":version,"download_bytes":total,"next":format!("fastgentic demo run {}",install.manifest.id)}),
    )
}
fn random_id() -> Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    Ok(hex::encode(bytes))
}
fn installed(demo: &Path, selected: Option<&str>) -> Result<(String, PathBuf, Installation)> {
    let version = match selected {
        Some(v) => v.to_owned(),
        None => fs::read_to_string(demo.join("active"))
            .map_err(|_| "demo not prepared; run fastgentic demo prepare first")?,
    };
    if version.len() != 64 || !pin(&version) {
        return Err("expected immutable installation digest".into());
    }
    let tree = demo.join("versions").join(&version);
    let installation: Installation =
        serde_json::from_slice(&fs::read(tree.join("installation.json"))?)?;
    validate_tree(&tree, &installation)?;
    Ok((version, tree, installation))
}
struct Owned(Vec<(u32, tokio::process::Child)>);
fn signal_owned(pid: u32, child: &mut tokio::process::Child, graceful: bool) {
    #[cfg(unix)]
    {
        if pid > 1
            && let Some(pid) = rustix::process::Pid::from_raw(pid as i32)
        {
            let _ = rustix::process::kill_process_group(
                pid,
                if graceful {
                    rustix::process::Signal::INT
                } else {
                    rustix::process::Signal::KILL
                },
            );
        }
    }
    #[cfg(not(unix))]
    let _ = (pid, graceful);
    if !graceful {
        let _ = child.start_kill();
    }
}
impl Owned {
    async fn stop(&mut self) {
        for (pid, child) in &mut self.0 {
            signal_owned(*pid, child, true);
        }
        for (pid, child) in &mut self.0 {
            if tokio::time::timeout(Duration::from_secs(5), child.wait())
                .await
                .is_err()
            {
                signal_owned(*pid, child, false);
                let _ = child.wait().await;
            }
        }
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        for (pid, child) in &mut self.0 {
            signal_owned(*pid, child, false);
        }
    }
}
async fn run(
    root: &Path,
    name: &str,
    version: Option<&str>,
    resume: Option<&str>,
    no_open: bool,
) -> Result<Value> {
    id(name)?;
    let demo = root.join(name);
    private_dir(&demo)?;
    let sessions = demo.join("sessions");
    private_dir(&sessions)?;
    let (session, dir, tree, install) = if let Some(session_id) = resume {
        if session_id.len() != 32 || !session_id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid session ID".into());
        }
        let dir = sessions.join(session_id);
        private_dir(&dir)?;
        let session: Session = serde_json::from_slice(&fs::read(dir.join("session.json"))?)?;
        if version.is_some_and(|v| v != session.installation) {
            return Err("resume cannot change pinned runtime or artifacts".into());
        }
        let (_, tree, install) = installed(&demo, Some(&session.installation))?;
        if install.commit != session.commit {
            return Err("session commit mismatch".into());
        }
        (session, dir, tree, install)
    } else {
        let (version, tree, install) = installed(&demo, version)?;
        let session_id = random_id()?;
        let dir = sessions.join(&session_id);
        private_dir(&dir)?;
        let session = Session {
            id: session_id,
            installation: version,
            commit: install.commit.clone(),
            ports: Default::default(),
        };
        (session, dir, tree, install)
    };
    let _lock = lock_file(
        &dir.join("run.lock"),
        "session is already running; choose a new session",
    )?;
    let mut session = session;
    let mut listeners = Vec::new();
    for service in &install.manifest.services {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
        session
            .ports
            .insert(service.id.clone(), listener.local_addr()?.port());
        listeners.push(listener);
    }
    atomic(
        &dir.join("session.json"),
        &serde_json::to_vec_pretty(&session)?,
    )?;
    eprintln!(
        "Running {name} commit {} in private session {}. Prepare again to check for updates.",
        install.commit, session.id
    );
    let mut owned = Owned(Vec::new());
    let stop = tokio::signal::ctrl_c();
    tokio::pin!(stop);
    for (service, listener) in install.manifest.services.iter().zip(listeners) {
        let ready = dir.join(format!("{}.ready.json", service.id));
        if ready.try_exists()? {
            fs::remove_file(&ready)?;
        }
        let config = dir.join(format!("{}.launch.json", service.id));
        atomic(
            &config,
            &serde_json::to_vec(
                &json!({"schema_version":1,"session":dir,"assets":tree.join("files"),"config":tree.join("files").join(&service.config),"runtime":tree.join("runtime"),"ports":session.ports,"service":service.id,"ready_file":ready}),
            )?,
        )?;
        let mut options = fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let log = options.open(dir.join(format!("{}.log", service.id)))?;
        let mut command = Command::new(tree.join("files").join(&service.artifact));
        command
            .arg("demo-service")
            .arg(&config)
            .current_dir(&dir)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .kill_on_drop(true);
        // Each worker receives only a private launch descriptor. No shell, inherited secrets,
        // arbitrary argv or repository lifecycle hooks are accepted.
        drop(listener);
        #[cfg(unix)]
        command.process_group(0);
        let child = command.spawn()?;
        let pid = child.id().ok_or("worker has no process ID")?;
        owned.0.push((pid, child));
        let deadline = tokio::time::Instant::now() + Duration::from_secs(service.readiness_seconds);
        loop {
            if owned
                .0
                .last_mut()
                .ok_or("worker missing")?
                .1
                .try_wait()?
                .is_some()
            {
                return Err(format!(
                    "service {} exited before readiness; retained session {}",
                    service.id, session.id
                )
                .into());
            }
            if ready.try_exists()? {
                let value = read(&ready)?;
                if value["ready"] == true && value["port"] == session.ports[&service.id] {
                    break;
                }
                return Err("invalid worker readiness record".into());
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(format!(
                    "service {} readiness timed out; session retained",
                    service.id
                )
                .into());
            }
            tokio::select! {signal=&mut stop=>{signal?;owned.stop().await;return Ok(json!({"stopped":true,"session":session.id}));},_=tokio::time::sleep(Duration::from_millis(100))=>{}}
        }
        if service.frontend {
            let url = format!("http://127.0.0.1:{}", session.ports[&service.id]);
            eprintln!("{url}");
            if !no_open {
                #[cfg(target_os = "macos")]
                {
                    let _ = Command::new("/usr/bin/open")
                        .arg(&url)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .kill_on_drop(true)
                        .status()
                        .await;
                }
            }
        }
    }
    loop {
        tokio::select! {signal=&mut stop=>{signal?;break;},_=tokio::time::sleep(Duration::from_millis(250))=>{
            for (_,child) in &mut owned.0 {if child.try_wait()?.is_some(){return Err("demo service exited; owned services stopped, durable session retained".into());}}
        }}
    }
    owned.stop().await;
    Ok(
        json!({"stopped":true,"session":session.id,"resume":format!("fastgentic demo run {name} --resume {}",session.id)}),
    )
}
pub(super) async fn operate(action: &DemoAction) -> Result<Value> {
    let root = home()?;
    match action {
        DemoAction::Prepare { source, yes } => prepare(&root, source, *yes).await,
        DemoAction::Run {
            demo,
            version,
            resume,
            no_open,
        } => run(&root, demo, version.as_deref(), resume.as_deref(), *no_open).await,
        DemoAction::Doctor { demo, version } => {
            id(demo)?;
            let (version, tree, installation) = installed(&root.join(demo), version.as_deref())?;
            Ok(
                json!({"demo":demo,"version":version,"commit":installation.commit,"requested_ref":installation.requested_ref,"verified":true,"installation":tree,"models":installation.manifest.models,"network":"not accessed","warmup":"unavailable; source WASM only; no untrusted precompiled modules"}),
            )
        }
        DemoAction::Versions { demo } => {
            id(demo)?;
            let path = root.join(demo).join("versions");
            let mut versions = vec![];
            if path.try_exists()? {
                for entry in fs::read_dir(path)? {
                    let entry = entry?;
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if !entry.file_type()?.is_dir() || name.len() != 64 || !pin(&name) {
                        continue;
                    }
                    let install: Installation =
                        serde_json::from_slice(&fs::read(entry.path().join("installation.json"))?)?;
                    authenticate(&install.envelope, ROOT)?;
                    versions.push(json!({"installation":name,"commit":install.commit,"demo_version":install.manifest.version,"artifact_verification":"run demo doctor --version INSTALLATION to rehash bytes"}));
                }
            }
            Ok(json!(versions))
        }
        DemoAction::Credentials {
            demo,
            session,
            role,
            show,
        } => {
            use std::io::IsTerminal;
            id(demo)?;
            if session.len() != 32 || !session.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("invalid session ID".into());
            }
            let path = root
                .join(demo)
                .join("sessions")
                .join(session)
                .join("credentials")
                .join(safe_path(role)?);
            let metadata = path.symlink_metadata()?;
            if !metadata.is_file() || metadata.len() > 4096 {
                return Err("invalid private credential file".into());
            }
            if *show {
                if !std::io::stdout().is_terminal() || !std::io::stdin().is_terminal() {
                    return Err("credential display requires a private interactive terminal; do not redirect it into shared logs".into());
                }
                println!("{}", fs::read_to_string(&path)?);
                Ok(Value::Null)
            } else {
                Ok(
                    json!({"credential_file":path,"display":"repeat with --show in a private terminal; never put credentials in URLs or shared logs"}),
                )
            }
        }
        DemoAction::Sessions { demo } => {
            id(demo)?;
            let path = root.join(demo).join("sessions");
            let mut sessions = vec![];
            if path.try_exists()? {
                for entry in fs::read_dir(path)? {
                    let entry = entry?;
                    if entry.file_type()?.is_dir() {
                        sessions.push(read(entry.path().join("session.json"))?);
                    }
                }
            }
            Ok(json!(sessions))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_refs_are_immutable_and_safe() {
        assert_eq!(
            Source::parse("github:owner/repo@feat/demo:examples/demo.json")
                .unwrap()
                .reference,
            "feat/demo"
        );
        assert_eq!(
            Source::parse("https://github.com/owner/repo/blob/main/examples/demo.json")
                .unwrap()
                .path,
            "examples/demo.json"
        );
        for bad in [
            "github:owner/repo@main:../secret",
            "github:owner/repo@main:/etc/passwd",
            "github:owner/repo@main:a%2fb",
            "github:owner/repo@../main:demo.json",
            "https://attacker.invalid/repo/blob/main/demo.json",
        ] {
            assert!(Source::parse(bad).is_err(), "{bad}");
        }
        assert!(pin(&"a".repeat(64)));
        assert!(pin(&"0".repeat(40)));
        assert!(!pin("main"));
    }
    #[test]
    fn signature_authenticates_exact_commit_and_inventory() {
        let key = SigningKey::from_bytes(&[42; 32]);
        let mut public = b"Ed12345678".to_vec();
        public.extend(key.verifying_key().as_bytes());
        let root = format!("untrusted comment: test\n{}", STANDARD.encode(public));
        let message = serde_json::to_string(&Publication {
            schema_version: 1,
            repository: "o/r".into(),
            commit: "a".repeat(64),
            manifest_path: "demo.json".into(),
            manifest_sha256: "b".repeat(64),
            platform: platform(),
            sequence: 1,
            expires_unix: now().unwrap() + 3600,
            artifacts: vec![],
        })
        .unwrap();
        let mut sig = b"Ed12345678".to_vec();
        sig.extend(key.sign(message.as_bytes()).to_bytes());
        let mut envelope = Envelope {
            metadata: message,
            signature: format!("untrusted comment: test\n{}", STANDARD.encode(sig)),
        };
        assert!(verify(&envelope, &root).is_ok());
        envelope.metadata = envelope.metadata.replace("o/r", "evil/repo");
        assert!(verify(&envelope, &root).is_err());
    }
    #[test]
    fn traversal_and_symlink_artifacts_are_rejected() {
        for bad in [
            "../x", "a/../b", "/x", "a//b", "a\\b", ".ssh/key", "a:stream", "a/./b",
        ] {
            assert!(safe_path(bad).is_err());
        }
        assert!(safe_path("web/assets/app-123.js").is_ok());
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Launch {
    schema_version: u32,
    session: PathBuf,
    assets: PathBuf,
    config: PathBuf,
    runtime: PathBuf,
    ports: std::collections::BTreeMap<String, u16>,
    service: String,
    ready_file: PathBuf,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum NativeConfig {
    SdkHttp {
        profile: String,
        web: String,
        libexec: String,
    },
}
pub(super) async fn service(descriptor: &Path) -> Result<()> {
    tls();
    let launch: Launch = serde_json::from_slice(&fs::read(descriptor)?)?;
    if launch.schema_version != 1
        || !launch.session.is_absolute()
        || !launch.assets.is_absolute()
        || !launch.runtime.is_absolute()
    {
        return Err("invalid private launch descriptor".into());
    }
    let config: NativeConfig = serde_json::from_slice(&fs::read(&launch.config)?)?;
    let port = *launch
        .ports
        .get(&launch.service)
        .ok_or("missing allocated service port")?;
    match config {
        NativeConfig::SdkHttp {
            profile,
            web,
            libexec,
        } => {
            let profile = launch.assets.join(safe_path(&profile)?);
            let web = launch.assets.join(safe_path(&web)?);
            let lib = launch.assets.join(safe_path(&libexec)?);
            let state = launch.session.join(format!("{}-state", launch.service));
            let credentials = launch.session.join("credentials");
            private_dir(&credentials)?;
            let credentials = credentials.join(&launch.service);
            private_dir(&credentials)?;
            let token = credentials.join("operator");
            if token.try_exists()? {
                fs::remove_file(&token)?;
            }
            let serve = super::sdk_server::serve(
                &lib,
                &profile,
                port,
                &token,
                Some(&web),
                Some(&state),
                None,
            );
            let ready = async {
                let client = reqwest::Client::builder()
                    .timeout(Duration::from_secs(2))
                    .build()?;
                loop {
                    if token.try_exists()?
                        && client
                            .get(format!("http://127.0.0.1:{port}/"))
                            .send()
                            .await
                            .is_ok_and(|r| r.status().is_success())
                    {
                        atomic(
                            &launch.ready_file,
                            &serde_json::to_vec(&json!({"ready":true,"port":port}))?,
                        )?;
                        std::future::pending::<()>().await;
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                #[allow(unreachable_code)]
                Ok::<(), Failure>(())
            };
            tokio::select! {result=serve=>result,result=ready=>result}
        }
    }
}

async fn download(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    artifact: &Artifact,
) -> Result<()> {
    use std::io::{Read, Seek, SeekFrom};
    let partial = dest.with_extension("partial");
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&partial)?;
    let mut offset = file.metadata()?.len();
    if offset > artifact.bytes {
        file.set_len(0)?;
        offset = 0;
    }
    if offset < artifact.bytes {
        let mut request = client.get(url);
        if offset > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        let mut response = request.send().await?.error_for_status()?;
        if offset > 0 {
            if response.status() == reqwest::StatusCode::PARTIAL_CONTENT {
                let expected = format!("bytes {offset}-");
                if !response
                    .headers()
                    .get(reqwest::header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| {
                        v.starts_with(&expected) && v.ends_with(&format!("/{}", artifact.bytes))
                    })
                {
                    return Err("invalid resumed download range".into());
                }
            } else if response.status() == reqwest::StatusCode::OK {
                file.set_len(0)?;
                offset = 0;
            } else {
                return Err("server does not support safe download resumption".into());
            }
        }
        file.seek(SeekFrom::Start(offset))?;
        while let Some(chunk) = response.chunk().await? {
            offset = offset
                .checked_add(chunk.len() as u64)
                .ok_or("download overflow")?;
            if offset > artifact.bytes {
                return Err("artifact exceeded authenticated size".into());
            }
            file.write_all(&chunk)?;
        }
        file.sync_all()?;
    }
    if offset != artifact.bytes {
        return Err("incomplete download retained for next prepare".into());
    }
    file.seek(SeekFrom::Start(0))?;
    let mut sha = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        sha.update(&buffer[..n]);
    }
    if hex::encode(sha.finalize()) != artifact.sha256 {
        drop(file);
        fs::remove_file(&partial)?;
        return Err(format!(
            "artifact digest mismatch: {}; corrupt partial removed; previous install retained",
            artifact.path
        )
        .into());
    }
    drop(file);
    fs::rename(partial, dest)?;
    Ok(())
}

async fn prepare_models(root: &Path, models: &[Model]) -> Result<()> {
    let objects = root.join("objects");
    private_dir(&objects)?;
    let model_root = root.join("models");
    private_dir(&model_root)?;
    // Artifact identity comes from the authenticated manifest and recursively hashed
    // OCI model layers. Redirects cannot substitute bytes with a different digest.
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::limited(3))
        .timeout(Duration::from_secs(600))
        .user_agent("fastgentic-native-demo/1")
        .build()?;
    for model in models {
        let (name, tag) = model
            .name
            .split_once(':')
            .ok_or("model requires NAME:TAG")?;
        id(name)?;
        if tag.is_empty()
            || !tag
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        {
            return Err("invalid pinned model tag".into());
        }
        let _lock = lock_file(
            &objects.join(format!("{}.lock", model.sha256)),
            "model preparation active; retry",
        )?;
        let manifest_path = objects.join(&model.sha256);
        if !manifest_path.try_exists()? || digest(&manifest_path)? != model.sha256 {
            let url = format!(
                "https://registry.ollama.ai/v2/library/{name}/manifests/sha256:{}",
                model.sha256
            );
            let data = bytes(&client, &url, METADATA_LIMIT).await?;
            if hash(&data) != model.sha256 {
                return Err("pinned model manifest digest mismatch".into());
            }
            atomic(&manifest_path, &data)?;
        }
        let data = fs::read(&manifest_path)?;
        let spec: Value = serde_json::from_slice(&data)?;
        let mut layers = vec![&spec["config"]];
        layers.extend(spec["layers"].as_array().ok_or("missing model layers")?);
        if layers.len() > 64 {
            return Err("too many model layers".into());
        }
        let mut size = data.len() as u64;
        let mut verified = vec![];
        for layer in layers {
            let digest = string(layer, "digest")?
                .strip_prefix("sha256:")
                .filter(|s| s.len() == 64 && pin(s))
                .ok_or("invalid pinned model layer digest")?;
            let bytes = layer["size"]
                .as_u64()
                .filter(|n| *n > 0 && *n <= LIMIT)
                .ok_or("invalid pinned model layer size")?;
            size = size.checked_add(bytes).ok_or("model size overflow")?;
            if size > model.bytes {
                return Err("model layer size exceeds authenticated download budget".into());
            }
            verified.push((digest.to_owned(), bytes));
        }
        if size != model.bytes {
            return Err("model size differs from authenticated manifest".into());
        }
        let directory = model_root.join(&model.sha256);
        private_dir(&directory)?;
        let blobs = directory.join("blobs");
        private_dir(&blobs)?;
        for (sha, length) in verified {
            let cached = objects.join(&sha);
            let _layer_lock = lock_file(
                &objects.join(format!("{sha}.lock")),
                "shared model layer download active; retry",
            )?;
            if !cached.try_exists()?
                || fs::metadata(&cached)?.len() != length
                || digest(&cached)? != sha
            {
                let url =
                    format!("https://registry.ollama.ai/v2/library/{name}/blobs/sha256:{sha}");
                download(
                    &client,
                    &url,
                    &cached,
                    &Artifact {
                        path: format!("model/{name}/{sha}"),
                        sha256: sha.clone(),
                        bytes: length,
                        executable: false,
                    },
                )
                .await?;
            }
            let out = blobs.join(format!("sha256-{sha}"));
            if !out.try_exists()? {
                fs::hard_link(&cached, &out)?;
            }
        }
        let manifests = directory
            .join("manifests/registry.ollama.ai/library")
            .join(name);
        private_dir(&manifests)?;
        atomic(&manifests.join(tag), &data)?;
    }
    Ok(())
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    #[tokio::test]
    async fn interrupted_download_resumes_and_corruption_never_activates() {
        tls();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = vec![0; 4096];
            let n = socket.read(&mut request).await.unwrap();
            assert!(
                String::from_utf8_lossy(&request[..n])
                    .to_lowercase()
                    .contains("range: bytes=3-")
            );
            socket.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 3-5/6\r\nContent-Length: 3\r\nConnection: close\r\n\r\ndef").await.unwrap();
        });
        let root = tempfile::tempdir().unwrap();
        let dest = root.path().join(hash(b"abcdef"));
        fs::write(dest.with_extension("partial"), b"abc").unwrap();
        let active = root.path().join("active");
        atomic(&active, b"previous").unwrap();
        let artifact = Artifact {
            path: "web/app.js".into(),
            sha256: hash(b"abcdef"),
            bytes: 6,
            executable: false,
        };
        download(
            &reqwest::Client::new(),
            &format!("http://{addr}/object"),
            &dest,
            &artifact,
        )
        .await
        .unwrap();
        server.await.unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"abcdef");
        assert_eq!(fs::read(&active).unwrap(), b"previous");
        let wrong = root.path().join("wrong");
        fs::write(wrong.with_extension("partial"), b"badbad").unwrap();
        assert!(
            download(
                &reqwest::Client::new(),
                "http://127.0.0.1:1",
                &wrong,
                &artifact
            )
            .await
            .is_err()
        );
        assert!(!wrong.try_exists().unwrap());
        assert!(!wrong.with_extension("partial").try_exists().unwrap());
        assert_eq!(fs::read(active).unwrap(), b"previous");
    }
    #[test]
    fn snapshot_binding_rejects_commit_and_manifest_mismatch() {
        let source = Source::parse("github:owner/repo@main:demo.json").unwrap();
        let before = b"{\"manifest\":1}";
        let after = b"{\"manifest\":2}";
        let mut publication = Publication {
            schema_version: 1,
            repository: source.repository.clone(),
            commit: "a".repeat(64),
            manifest_path: source.path.clone(),
            manifest_sha256: hash(before),
            platform: platform(),
            sequence: 1,
            expires_unix: u64::MAX,
            artifacts: vec![Artifact {
                path: "web/app.js".into(),
                sha256: hash(before),
                bytes: before.len() as u64,
                executable: false,
            }],
        };
        assert!(bind(&publication, &source, &"a".repeat(64), before).is_ok());
        assert!(bind(&publication, &source, &"b".repeat(64), before).is_err());
        assert!(bind(&publication, &source, &"a".repeat(64), after).is_err());
        publication.commit = "b".repeat(64);
        publication.manifest_sha256 = hash(after);
        assert!(bind(&publication, &source, &"b".repeat(64), after).is_ok());
    }
    #[test]
    fn manifests_reject_unknown_execution_and_cyclic_services() {
        let valid = include_str!("../../examples/network/demo.json");
        let manifest: Manifest = serde_json::from_str(valid).unwrap();
        manifest.validate().unwrap();
        let mut invalid: Value = serde_json::from_str(valid).unwrap();
        invalid["services"][0]["command"] = json!("sh -c arbitrary");
        assert!(serde_json::from_value::<Manifest>(invalid).is_err());
        let mut cyclic = manifest.clone();
        cyclic.services[0].depends_on = vec!["website".into()];
        assert!(cyclic.validate().is_err());
        let unknown = valid.replace("native-worker", "shell");
        assert!(serde_json::from_str::<Manifest>(&unknown).is_err());
        for real in [
            include_str!("../../examples/showcase/demo.json"),
            include_str!("../../examples/travel/demo.json"),
            include_str!("../../docs/demos/manifest.template.json"),
        ] {
            serde_json::from_str::<Manifest>(real)
                .unwrap()
                .validate()
                .unwrap();
        }
    }
    #[cfg(unix)]
    #[test]
    fn private_storage_rejects_symlinks_and_shared_directories() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root = tempfile::tempdir().unwrap();
        let private = root.path().join("private");
        private_dir(&private).unwrap();
        assert_eq!(
            fs::metadata(&private).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let link = root.path().join("alias");
        symlink(&private, &link).unwrap();
        assert!(private_dir(&link).is_err());
        fs::set_permissions(&private, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(private_dir(&private).is_err());
    }
}
