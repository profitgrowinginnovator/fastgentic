//! Immutable GitHub snapshots, authenticated publications and isolated native demo sessions.
//! No repository-controlled shell commands or archive extraction.
mod bindings;
mod discovery;
mod model;
mod payload;
mod protocol;
mod rig;
mod settings;
mod setup;
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use clap::Subcommand;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{SystemTime, UNIX_EPOCH},
};

const LIMIT: u64 = 8 * 1024 * 1024 * 1024;
const METADATA_LIMIT: u64 = 1024 * 1024;
const ROOT: &str = include_str!("../../scripts/binstall/release.pub");

#[derive(Subcommand, Serialize)]
pub(crate) enum DemoAction {
    /// Check a local demo manifest against this CLI without downloading or running it.
    CheckManifest { manifest: PathBuf },
    /// Inspect deployment requirements from authenticated application WASM.
    Describe { source: String },
    /// Prepare a signed local mirror, GitHub source or cache:ID@INSTALLATION_DIGEST.
    Prepare {
        source: String,
        #[arg(long)]
        yes: bool,
        #[arg(long, default_value_t=LIMIT)]
        max_download_bytes: u64,
        #[command(flatten)]
        options: settings::Options,
    },
    /// Launch an installed demo or a private local webchat profile.
    Run {
        demo: String,
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        resume: Option<String>,
        #[arg(long)]
        no_open: bool,
        /// Treat DEMO as a private local SDK profile and serve these webchat assets on loopback.
        #[arg(long, value_name = "WEB_ASSETS", conflicts_with_all = ["version", "resume"])]
        local_webchat: Option<PathBuf>,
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
    /// List the operations declared by a prepared demo.
    Actions { demo: String },
    /// Invoke one authenticated demo operation with JSON input; no shell/argv hooks.
    Action {
        demo: String,
        session: String,
        action: String,
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        output: Option<PathBuf>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    requires: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    setup: Option<setup::ModelSetup>,
    #[serde(default)]
    private_ports: Vec<String>,
    #[serde(default)]
    actions: Vec<DemoOperation>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DemoOperation {
    id: String,
    artifact: String,
    description: String,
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
    Installed,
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
    #[serde(default)]
    manifest: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Artifact {
    path: String,
    sha256: String,
    bytes: u64,
    executable: bool,
    #[serde(default)]
    transport: Option<Transport>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Transport {
    encoding: Encoding,
    sha256: String,
    bytes: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Encoding {
    Gzip,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Publication {
    schema_version: u32,
    repository: String,
    commit: String,
    manifest_path: String,
    source_inputs_sha256: String,
    manifest_sha256: String,
    platform: String,
    sequence: u64,
    expires_unix: u64,
    artifacts: Vec<Artifact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provenance: Option<BuildProvenance>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildProvenance {
    build_commit: String,
    build_source_inputs_sha256: String,
    build_inputs_sha256: String,
    qualification_inputs_sha256: String,
    qualification_receipt_sha256: String,
}

impl Publication {
    fn validate_provenance(&self) -> Result<()> {
        match (self.schema_version, &self.provenance) {
            (1, None) => Ok(()),
            (2, Some(provenance)) => {
                if ![40, 64].contains(&provenance.build_commit.len())
                    || !pin(&provenance.build_commit)
                    || [
                        &provenance.build_source_inputs_sha256,
                        &provenance.build_inputs_sha256,
                        &provenance.qualification_inputs_sha256,
                        &provenance.qualification_receipt_sha256,
                    ]
                    .iter()
                    .any(|digest| digest.len() != 64 || !pin(digest))
                {
                    return Err(
                        "incomplete authenticated build and qualification provenance".into(),
                    );
                }
                Ok(())
            }
            _ => Err("unsupported publication provenance".into()),
        }
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    input_generation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    runtime_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rig_sha256: Option<String>,
    id: String,
    installation: String,
    commit: String,
    #[serde(default)]
    source: String,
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
        .all(|b| b.is_ascii_alphanumeric() || b"/-_.+".contains(&b))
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
    fn portable(&self) -> bool {
        self.platforms == ["portable"]
    }
    fn index(&self) -> String {
        if self.portable() {
            "portable".into()
        } else {
            platform()
        }
    }
    fn validate_for_host(&self) -> Result<()> {
        self.validate()?;
        if !self.portable() && !self.platforms.contains(&platform()) {
            return Err(format!("demo is not qualified for {}", platform()).into());
        }
        Ok(())
    }
    fn validate(&self) -> Result<()> {
        if self.schema_version != 1 {
            return Err("unsupported demo schema".into());
        }
        id(&self.id)?;
        if !self.requires.is_empty() && self.requires != ["record-migrations"] {
            return Err("unsupported or duplicate demo runtime requirement".into());
        }
        if let Some(setup) = &self.setup {
            setup.validate(self)?;
        }
        if matches!(self.id.to_ascii_lowercase().as_str(), "objects" | "models") {
            return Err("demo ID conflicts with a reserved cache namespace".into());
        }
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
        if self.portable() && !self.actions.is_empty() {
            return Err("portable demos cannot launch executable actions".into());
        }
        let mut seen = BTreeSet::new();
        for service in &self.services {
            id(&service.id)?;
            safe_path(&service.artifact)?;
            if matches!(service.kind, Kind::Installed) != self.portable()
                || (self.portable() && service.artifact != "fastgentic")
            {
                return Err("portable services must use installed Fastgentic".into());
            }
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
        if self.private_ports.len() > 128 {
            return Err("too many private service ports".into());
        }
        for port in &self.private_ports {
            id(port)?;
            if !seen.insert(port.clone()) {
                return Err("duplicate service/private port identity".into());
            }
        }
        if self.actions.len() > 32 {
            return Err("too many demo actions".into());
        }
        let mut actions = BTreeSet::new();
        for action in &self.actions {
            id(&action.id)?;
            safe_path(&action.artifact)?;
            if action.description.len() > 2048 || !actions.insert(&action.id) {
                return Err("invalid demo action".into());
            }
        }
        for model in &self.models {
            if let Some(path) = &model.manifest {
                safe_path(path)?;
            }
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
    publication.validate_provenance()?;
    if publication.sequence == 0 {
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
fn home_path() -> Result<PathBuf> {
    let root = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .ok_or("cannot locate private user home")?;
    let parent = PathBuf::from(root).join(if option_env!("FASTGENTIC_DEV_VERSION").is_some() {
        ".fastgentic-dev"
    } else {
        ".fastgentic"
    });
    Ok(parent.join("demos"))
}
fn home() -> Result<PathBuf> {
    let root = home_path()?;
    private_dir(root.parent().ok_or("invalid home")?)?;
    private_dir(&root)?;
    Ok(root)
}
pub(super) fn private_dir(p: &Path) -> Result<()> {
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
    validate_private_dir(p)
}
pub(super) fn validate_private_dir(p: &Path) -> Result<()> {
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
pub(super) fn atomic(p: &Path, data: &[u8]) -> Result<()> {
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
    let response = client
        .get(url)
        .send()
        .await
        .map_err(reqwest::Error::without_url)?;
    if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
        || response.status() == reqwest::StatusCode::FORBIDDEN
            && response
                .headers()
                .get("x-ratelimit-remaining")
                .is_some_and(|v| v == "0")
    {
        return Err("GitHub rate limit reached; retry after its reset or run an already prepared version offline".into());
    }
    let mut response = response
        .error_for_status()
        .map_err(reqwest::Error::without_url)?;
    if response.content_length().is_some_and(|n| n > limit) {
        return Err("download exceeds declared size limit".into());
    }
    let mut data = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(reqwest::Error::without_url)?
    {
        if (data.len() as u64).saturating_add(chunk.len() as u64) > limit {
            return Err("download exceeds declared size limit".into());
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}
fn bind(publication: &Publication, source: &Source, commit: &str, manifest: &[u8]) -> Result<()> {
    if publication.source_inputs_sha256.len() != 64 || !pin(&publication.source_inputs_sha256) {
        return Err("publication lacks authenticated source-input provenance".into());
    }
    if publication.repository != source.repository
        || publication.commit != commit
        || publication.manifest_path != source.path
        || publication.manifest_sha256 != hash(manifest)
        || publication.platform
            != if discovery::descriptor(manifest)?.is_some() {
                "portable".to_string()
            } else {
                serde_json::from_slice::<Manifest>(manifest)?.index()
            }
    {
        return Err(
            "publication does not bind this exact source snapshot, manifest and platform".into(),
        );
    }
    let mut paths = BTreeSet::new();
    let mut size = 0u64;
    let mut encoded = 0u64;
    for artifact in &publication.artifacts {
        safe_path(&artifact.path)?;
        if publication.platform == "portable"
            && (artifact.executable || !payload::data_path(&artifact.path))
        {
            return Err("native artifact in portable publication".into());
        }
        if !paths.insert(&artifact.path)
            || artifact.sha256.len() != 64
            || !pin(&artifact.sha256)
            || artifact.bytes == 0
        {
            return Err("invalid artifact inventory".into());
        }
        if let Some(transport) = &artifact.transport
            && (transport.sha256.len() != 64
                || !pin(&transport.sha256)
                || transport.bytes == 0
                || transport.bytes > LIMIT)
        {
            return Err("invalid authenticated artifact transport".into());
        }
        encoded = encoded
            .checked_add(
                artifact
                    .transport
                    .as_ref()
                    .map_or(artifact.bytes, |t| t.bytes),
            )
            .ok_or("transport size overflow")?;
        size = size
            .checked_add(artifact.bytes)
            .ok_or("artifact size overflow")?;
    }
    if publication.artifacts.is_empty()
        || publication.artifacts.len() > 4096
        || size > LIMIT
        || encoded > LIMIT
    {
        return Err("publication exceeds supported resource limits".into());
    }
    Ok(())
}
fn check_identity(demo: &Path, version: &str, install: &Installation) -> Result<()> {
    if demo.file_name().and_then(|n| n.to_str()) != Some(&install.manifest.id)
        || hash(install.envelope.metadata.as_bytes()) != version
    {
        return Err("demo or snapshot digest does not match the requested installation".into());
    }
    Ok(())
}
fn validate_tree_with(tree: &Path, install: &Installation, key: &str) -> Result<()> {
    let publication = authenticate(&install.envelope, key)?;
    let source = Source::parse(&install.source)?;
    bind(
        &publication,
        &source,
        &install.commit,
        install.manifest_bytes.as_bytes(),
    )?;
    if serde_json::to_value(&publication)? != serde_json::to_value(&install.publication)?
        || match discovery::descriptor(install.manifest_bytes.as_bytes())? {
            Some(d) => !d.matches(&install.manifest)?,
            None => {
                serde_json::to_value(serde_json::from_str::<Manifest>(&install.manifest_bytes)?)?
                    != serde_json::to_value(&install.manifest)?
            }
        }
    {
        return Err("installation record differs from authenticated publication".into());
    }
    install.manifest.validate()?;
    if !install.manifest.portable() {
        let pinned_runtime = publication
            .artifacts
            .iter()
            .find(|a| a.path == "bin/fastgentic" && a.executable)
            .ok_or("publication lacks a pinned CLI runtime")?;
        if pinned_runtime.sha256 != install.cli_sha256 {
            return Err("CLI runtime pin differs from authenticated inventory".into());
        }
    }
    for artifact in &install.publication.artifacts {
        let p = tree.join("files").join(&artifact.path);
        let m = p.symlink_metadata()?;
        if install.manifest.portable() {
            let mut header = [0; 8];
            let n = std::io::Read::read(&mut fs::File::open(&p)?, &mut header)?;
            if payload::native(&header[..n]) {
                return Err("native content in portable demo".into());
            }
        }
        if artifact.executable {
            native_executable(&p)?;
        }
        if !m.is_file() || m.len() != artifact.bytes || digest(&p)? != artifact.sha256 {
            return Err(format!(
                "missing or corrupt pinned artifact {}; repeat prepare at {}",
                artifact.path, install.commit
            )
            .into());
        }
    }
    if !install.manifest.portable() && digest(tree.join("runtime"))? != install.cli_sha256 {
        return Err("pinned CLI runtime missing or corrupt; restore original installation".into());
    }
    Ok(())
}
async fn prepare(
    root: &Path,
    source_text: &str,
    yes: bool,
    interactive: bool,
    max_download_bytes: u64,
    options: &settings::Options,
) -> Result<Value> {
    prepare_using(
        root,
        source_text,
        yes,
        max_download_bytes,
        &SnapshotTransport {
            interactive,
            client: client()?,
            api: "https://api.github.com",
            raw: "https://raw.githubusercontent.com",
            key: ROOT,
        },
        options,
    )
    .await
}
// Only the native entrypoint above selects production transports/trust. No manifest,
// user flag or environment variable may override these roots.
struct SnapshotTransport<'a> {
    interactive: bool,
    client: reqwest::Client,
    api: &'a str,
    raw: &'a str,
    key: &'a str,
}
#[cfg(test)]
async fn prepare_with(
    root: &Path,
    source: &str,
    yes: bool,
    budget: u64,
    t: &SnapshotTransport<'_>,
) -> Result<Value> {
    prepare_using(root, source, yes, budget, t, &settings::Options::default()).await
}
async fn prepare_using(
    root: &Path,
    source_text: &str,
    yes: bool,
    max_download_bytes: u64,
    transport: &SnapshotTransport<'_>,
    options: &settings::Options,
) -> Result<Value> {
    let client = &transport.client;
    let mut canonical = None;
    let mut local = None;
    let offline = source_text.strip_prefix("cache:");
    let (source, commit, manifest_bytes, envelope_bytes) = if let Some(pin_text) = offline {
        let (name, version) = pin_text
            .split_once('@')
            .ok_or("expected cache:ID@INSTALLATION_DIGEST")?;
        id(name)?;
        if !pin(version) || version.len() != 64 {
            return Err("expected pinned cache version".into());
        }
        let demo = root.join(name);
        let tree = demo.join("versions").join(version);
        let installed: Installation = serde_json::from_slice(&discovery::local_bytes(
            &tree,
            "installation.json",
            8 * METADATA_LIMIT,
        )?)?;
        check_identity(&demo, version, &installed)?;
        validate_tree_with(&tree, &installed, transport.key)?;
        if discovery::descriptor(installed.manifest_bytes.as_bytes())?.is_none() {
            return Err("offline prepare requires a version 2 application".into());
        }
        let text = format!(
            "github:{}@{}:{}",
            installed.publication.repository, installed.commit, installed.publication.manifest_path
        );
        let source = Source::parse(&text)?;
        canonical = Some(text);
        local = Some(tree.join("files"));
        (
            source,
            installed.commit,
            installed.manifest_bytes.into_bytes(),
            serde_json::to_vec(&installed.envelope)?,
        )
    } else if !source_text.starts_with("github:") && !source_text.starts_with("https://github.com/")
    {
        let file = Path::new(source_text);
        let base = file
            .parent()
            .ok_or("missing local publication directory")?
            .join(".")
            .canonicalize()?;
        let name = file
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("invalid local manifest name")?;
        let raw = discovery::local_bytes(&base, name, METADATA_LIMIT)?;
        let packet =
            discovery::local_bytes(&base, &format!("{name}.publication.json"), METADATA_LIMIT)?;
        let publication = verify(&serde_json::from_slice(&packet)?, transport.key)?;
        if !pin(&publication.commit) || publication.platform != "portable" {
            return Err("local mirror requires a portable signed release".into());
        }
        let text = format!(
            "github:{}@published:{}",
            publication.repository, publication.manifest_path
        );
        let source = Source::parse(&text)?;
        canonical = Some(text);
        local = Some(base);
        (source, publication.commit, raw, packet)
    } else {
        let source = Source::parse(source_text)?;
        // A moving example index is untrusted until its envelope binds the exact source.
        let latest = if source.reference == "published" {
            let url = format!(
                "{}/{}/demo-publications/latest/{}",
                transport.raw, source.repository, source.path
            );
            let bytes = bytes(client, &url, METADATA_LIMIT).await?;
            let publication = verify(&serde_json::from_slice(&bytes)?, transport.key)?;
            if !pin(&publication.commit)
                || publication.platform != "portable"
                || publication.repository != source.repository
                || publication.manifest_path != source.path
            {
                return Err("published example does not match the requested source".into());
            }
            Some((publication.commit, bytes))
        } else {
            None
        };
        let commit = if let Some((commit, _)) = &latest {
            commit.clone()
        } else if pin(&source.reference) {
            source.reference.clone()
        } else {
            let url = format!(
                "{}/repos/{}/commits?sha={}&per_page=1",
                transport.api, source.repository, source.reference
            );
            let value: Value = serde_json::from_slice(&bytes(client, &url, METADATA_LIMIT).await?)?;
            let commit = string(&value[0], "sha")?;
            if !pin(commit) {
                return Err("GitHub returned an invalid commit".into());
            }
            commit.to_owned()
        };
        let raw = format!("{}/{}/{commit}", transport.raw, source.repository);
        let manifest_bytes =
            bytes(client, &format!("{raw}/{}", source.path), METADATA_LIMIT).await?;
        let (name, index) = if let Some(d) = discovery::descriptor(&manifest_bytes)? {
            (d.id, "portable".to_string())
        } else {
            let manifest: Manifest = serde_json::from_slice(&manifest_bytes)?;
            manifest.validate_for_host()?;
            (manifest.id.clone(), manifest.index())
        };
        let metadata_url = format!(
            "{}/{}/demo-publications/{commit}/{}/{}.json",
            transport.raw, source.repository, name, index
        );
        // The publication branch is merely a transport. Only the provisioned key authenticates it.
        let envelope_bytes = if let Some((_, bytes)) = latest {
            bytes
        } else {
            bytes(client,&metadata_url,METADATA_LIMIT).await.map_err(|error|{
        if error.downcast_ref::<reqwest::Error>().and_then(reqwest::Error::status)==Some(reqwest::StatusCode::NOT_FOUND){format!("artifacts not yet available for {commit}; previous install retained; select a published pinned commit or retry after publication")}
        else{format!("cannot obtain authenticated publication for {commit}: {error}; previous install retained; retry when GitHub is reachable or run an already prepared version offline")}
    })?
        };
        (source, commit, manifest_bytes, envelope_bytes)
    };
    let source_text = canonical.as_deref().unwrap_or(source_text);
    let envelope: Envelope = serde_json::from_slice(&envelope_bytes)?;
    let publication = verify(&envelope, transport.key)?;
    bind(&publication, &source, &commit, &manifest_bytes)?;
    let descriptor = discovery::descriptor(&manifest_bytes)?;
    let legacy = descriptor.is_none();
    // Keep verified components private until consent and activation. Inspection
    // and validation drop the staging tree without touching installed data.
    let staging = tempfile::tempdir()?;
    let (manifest, requirements, scope, components) = if let Some(d) = descriptor {
        discovery::inspect(
            d,
            &publication,
            local.as_deref(),
            transport,
            max_download_bytes,
            options.validate_only,
            staging.path(),
        )
        .await?
    } else {
        (
            serde_json::from_slice::<Manifest>(&manifest_bytes)?,
            settings::Requirements::default(),
            None,
            discovery::Components::default(),
        )
    };
    manifest.validate_for_host()?;
    if legacy
        && (options.describe
            || options.settings.is_some()
            || options.validate_only
            || options.write_template.is_some())
    {
        return Err(
            "this legacy snapshot has no WASM deployment contract; select a version 2 release"
                .into(),
        );
    }
    if options.describe {
        return Ok(
            json!({"schema_version":2,"application":manifest.id,"version":manifest.version,"commit":commit,"components":components,"requirements":requirements,"settings_schema":requirements.schema(),"scope":scope,"requires":manifest.requires,"installation":hash(envelope.metadata.as_bytes()),"models":manifest.models}),
        );
    }
    if let Some(path) = &options.write_template {
        requirements.write_template(path)?;
        return Ok(json!({"template":path,"demo":manifest.id}));
    }
    let answers = requirements
        .answers(options, transport.interactive && !yes)
        .await?;
    let references = answers.check_references(options, scope.as_ref())?;
    let declared_route = if let Some(scope) = scope.as_ref() {
        let mut projects = BTreeMap::new();
        for key in answers.secrets.keys() {
            let handle = references
                .get(key)
                .and_then(|v| v["handle"].as_str())
                .unwrap_or(key);
            projects.insert(key.clone(), (PathBuf::new(), handle.to_owned()));
        }
        setup::declared_route(&manifest, scope, &answers.config, &projects)?
    } else {
        None
    };
    for model in &manifest.models {
        if let Some(path) = &model.manifest
            && !publication.artifacts.iter().any(|a| {
                a.path == *path
                    && a.sha256 == model.sha256
                    && !a.executable
                    && a.bytes <= METADATA_LIMIT
            })
        {
            return Err(
                "pinned model metadata absent from authenticated artifact inventory".into(),
            );
        }
    }
    if options.validate_only {
        return Ok(json!({"valid":true,"demo":manifest.id,"version":manifest.version}));
    }
    let demo = root.join(&manifest.id);
    private_dir(&demo)?;
    let _lock = lock_file(
        &demo.join("prepare.lock"),
        "another prepare is active for this demo; retry",
    )?;
    let version = hash(envelope.metadata.as_bytes());
    let high_water = demo.join("sequence");
    if !pin(&source.reference)
        && high_water.try_exists()?
        && fs::read_to_string(&high_water)?.parse::<u64>()? > publication.sequence
    {
        return Err("signed publication rollback detected; explicitly select a pinned commit to use an old version".into());
    }
    let plan = if legacy {
        setup::Plan::choose(&manifest, &demo, &version, transport.interactive && !yes)?
    } else {
        setup::Plan::declared(declared_route)
    };
    let local_models = if plan.hosted() {
        &[][..]
    } else {
        manifest.models.as_slice()
    };
    let declared: u64 = publication
        .artifacts
        .iter()
        .map(|a| a.transport.as_ref().map_or(a.bytes, |t| t.bytes))
        .sum::<u64>()
        .saturating_add(local_models.iter().map(|m| m.bytes).sum::<u64>());
    if declared > max_download_bytes {
        return Err(format!("declared download budget {declared} exceeds configured limit {max_download_bytes}; previous installation retained").into());
    }
    let versions = demo.join("versions");
    private_dir(&versions)?;
    let destination = versions.join(&version);
    if destination.try_exists()? {
        let installed: Installation =
            serde_json::from_slice(&fs::read(destination.join("installation.json"))?)?;
        check_identity(&demo, &version, &installed)?;
        validate_tree_with(&destination, &installed, transport.key)?;
        if !legacy {
            components
                .check_profile(&destination.join("files"), &installed)
                .await?;
        }
        if let Err(error) = model_collection(root, local_models) {
            if offline.is_some() {
                return Err(error);
            }
            confirm_download(local_models, options, yes).await?;
            prepare_models(root, local_models, Some(&destination.join("files"))).await?;
        }
        plan.finish(&manifest, &destination.join("files")).await?;
        if !pin(&source.reference) {
            advance_sequence(&high_water, publication.sequence)?;
        }
        let active = demo.join("active");
        let current = active.try_exists()? && fs::read(&active)? == version.as_bytes();
        // A reprepare of the active release commits at the generation rename.
        // Never perform a second fallible pointer update after that commit.
        answers.persist(&demo, &version, scope.as_ref(), &references)?;
        if !current {
            atomic(&active, version.as_bytes())?;
        }
        return Ok(
            json!({"demo":manifest.id,"commit":commit,"version":version,"cache":"verified","next":format!("fastgentic demo run {}",manifest.id)}),
        );
    }
    if offline.is_some() {
        return Err("pinned offline installation disappeared".into());
    }
    let total: u64 = publication.artifacts.iter().map(|a| a.bytes).sum();
    let models: u64 = local_models.iter().map(|m| m.bytes).sum();
    let encoded: u64 = publication
        .artifacts
        .iter()
        .map(|a| a.transport.as_ref().map_or(a.bytes, |t| t.bytes))
        .sum();
    #[cfg(unix)]
    {
        let disk = rustix::fs::statvfs(root)?;
        let available = (disk.f_bavail as u64).saturating_mul(disk.f_frsize as u64);
        let needed = total
            .saturating_mul(2)
            .saturating_add(encoded)
            .saturating_add(models)
            .saturating_add(256 * 1024 * 1024);
        if available < needed {
            return Err(format!("insufficient disk space: need up to {needed} bytes, available {available}; previous installation retained").into());
        }
    }
    eprintln!(
        "Prepare {} at {commit}: artifacts {total} installed bytes / {encoded} transport bytes; pinned external models {models} bytes",
        manifest.id
    );
    confirm_download(local_models, options, yes).await?;
    let cache = root.join("objects");
    private_dir(&cache)?;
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
            let staged = staging.path().join(&artifact.sha256);
            if staged.try_exists()? {
                if fs::metadata(&staged)?.len() != artifact.bytes
                    || digest(&staged)? != artifact.sha256
                {
                    return Err("staged component digest mismatch".into());
                }
                let mut object = tempfile::NamedTempFile::new_in(&cache)?;
                std::io::copy(&mut fs::File::open(staged)?, &mut object)?;
                object.as_file().sync_all()?;
                object.persist(&cached)?;
            } else if let Some(base) = &local {
                let bytes =
                    discovery::local_bytes(base, &artifact.path, artifact.bytes.min(128 << 20))?;
                if bytes.len() as u64 != artifact.bytes || hash(&bytes) != artifact.sha256 {
                    return Err("invalid local artifact".into());
                }
                atomic(&cached, &bytes)?;
            } else {
                fetch_artifact(
                    client,
                    transport.raw,
                    &source.repository,
                    &cache,
                    &cached,
                    artifact,
                )
                .await?;
            }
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
    prepare_models(root, local_models, Some(&temp.path().join("files"))).await?;
    for service in &manifest.services {
        if (!manifest.portable()
            && !publication
                .artifacts
                .iter()
                .any(|a| a.path == service.artifact && a.executable))
            || !publication
                .artifacts
                .iter()
                .any(|a| a.path == service.config && !a.executable)
        {
            return Err("service executable/config absent from authenticated inventory".into());
        }
    }
    for action in &manifest.actions {
        if !publication
            .artifacts
            .iter()
            .any(|a| a.path == action.artifact && a.executable)
        {
            return Err("declared demo action lacks an authenticated native executable".into());
        }
    }
    let cli_sha256 = if manifest.portable() {
        digest(std::env::current_exe()?)?
    } else {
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
        cli_sha256
    };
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
    validate_tree_with(temp.path(), &install, transport.key)?;
    if !legacy {
        components
            .check_profile(&temp.path().join("files"), &install)
            .await?;
    }
    plan.finish(&install.manifest, &temp.path().join("files"))
        .await?;
    publish_directory(temp.path(), &destination)?;
    answers.persist(&demo, &version, scope.as_ref(), &references)?;
    if !pin(&install.requested_ref) {
        advance_sequence(&high_water, install.publication.sequence)?;
    }
    atomic(&demo.join("active"), version.as_bytes())?;
    Ok(
        json!({"demo":install.manifest.id,"commit":commit,"version":version,"artifact_bytes":total,"transport_bytes":encoded,"next":format!("fastgentic demo run {}",install.manifest.id)}),
    )
}
async fn confirm_download(
    local_models: &[Model],
    options: &settings::Options,
    yes: bool,
) -> Result<()> {
    for model in local_models {
        eprintln!(
            "Model {}: {} bytes, licence {}, prerequisite {}",
            model.name, model.bytes, model.licence, model.prerequisite
        );
    }
    if !yes {
        if options.non_interactive || options.settings.as_deref() == Some(Path::new("-")) {
            return Err("download consent requires --yes".into());
        }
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
    for model in local_models {
        if !tokio::time::timeout(
            Duration::from_secs(10),
            Command::new("ollama")
                .arg("--version")
                .kill_on_drop(true)
                .output(),
        )
        .await
        .is_ok_and(|result| result.is_ok_and(|o| o.status.success()))
        {
            return Err(format!(
                "{} requires Ollama: install it from https://ollama.com before preparation",
                model.name
            )
            .into());
        }
    }
    Ok(())
}
fn advance_sequence(path: &Path, sequence: u64) -> Result<()> {
    let old = if path.try_exists()? {
        fs::read_to_string(path)?.parse::<u64>()?
    } else {
        0
    };
    atomic(path, old.max(sequence).to_string().as_bytes())
}
fn random_id() -> Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    Ok(hex::encode(bytes))
}
fn installed(demo: &Path, selected: Option<&str>) -> Result<(String, PathBuf, Installation)> {
    installed_with(demo, selected, ROOT)
}
fn installed_with(
    demo: &Path,
    selected: Option<&str>,
    key: &str,
) -> Result<(String, PathBuf, Installation)> {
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
    check_identity(demo, &version, &installation)?;
    validate_tree_with(&tree, &installation, key)?;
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
fn reserve_loopback(leases: &Path, requested: u16) -> Result<(std::net::TcpListener, fs::File)> {
    const BUSY: &str = "port is leased by another Fastgentic session";
    for _ in 0..128 {
        let listener = std::net::TcpListener::bind(("127.0.0.1", requested))?;
        let port = listener.local_addr()?.port();
        match lock_file(&leases.join(format!("{port}.lock")), BUSY) {
            Ok(lease) => return Ok((listener, lease)),
            Err(error) if requested == 0 && error.to_string() == BUSY => continue,
            Err(error) => return Err(error),
        }
    }
    Err("unable to allocate an unleased loopback port; existing services were not stopped".into())
}

fn participant(actor: &str) -> bool {
    id(actor).is_ok()
        && !matches!(
            actor.to_ascii_lowercase().as_str(),
            "operator" | "gateway-operator" | "gateway_operator"
        )
}

pub(super) fn is_demo_participant(name: &str, profile: &Value, identities: &Value) -> bool {
    let Some(default) = profile["actor"].as_str() else {
        return false;
    };
    let Some(subject) = identities[name]["actor"].as_str() else {
        return false;
    };
    participant(name)
        && participant(subject)
        && name != default
        && subject != default
        && identities[default]["actor"]
            .as_str()
            .is_some_and(|operator| operator != subject)
}

fn workspace_metadata(root: &Path, path: &Path, max: u64) -> Option<Value> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file()
        || meta.len() > max
        || !path
            .canonicalize()
            .ok()?
            .starts_with(root.canonicalize().ok()?)
    {
        return None;
    }
    read(path).ok()
}

fn installed_participants(dir: &Path, service: &str, config: &Path) -> Option<Vec<Participant>> {
    let NativeConfig::WorkspaceHttp {
        profile,
        principals: Some(file),
        ..
    } = serde_json::from_slice(&fs::read(config).ok()?).ok()?
    else {
        return None;
    };
    let workspace = dir.join("workspace");
    let path = workspace.join(safe_path(&file).ok()?);
    let values = workspace_metadata(&workspace, &path, 8192)?;
    let entries = values.as_object()?;
    if entries.is_empty() || entries.len() > 32 {
        return None;
    }

    let source = workspace.join(safe_path(&profile).ok()?);
    let profile = workspace_metadata(&workspace, &source.join("profile.json"), METADATA_LIMIT)?;
    let deployment = safe_path(profile["workspace_deployment"].as_str()?).ok()?;
    let binding = workspace_metadata(&workspace, &source.join(deployment), METADATA_LIMIT)?;
    let credentials = dir.join("credentials");
    validate_private_dir(&credentials).ok()?;
    let roles = credentials.join(id(service).ok()?);
    validate_private_dir(&roles).ok()?;
    Some(participants(
        &profile,
        &binding["identities"],
        &roles,
        false,
        entries.iter().map(|(actor, digest)| {
            (
                actor.clone(),
                digest.as_str().unwrap_or_default().to_string(),
            )
        }),
    ))
}

fn checked_invite(path: &Path, digest: &str) -> Option<String> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() != 64 {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.mode() & 0o077 != 0 || meta.uid() != rustix::process::getuid().as_raw() {
            return None;
        }
    }
    let code = fs::read_to_string(path).ok()?;
    if code.len() != 64
        || !code.bytes().all(|b| b.is_ascii_hexdigit())
        || hash(format!("Bearer {code}").as_bytes()) != digest
    {
        return None;
    }
    Some(code)
}

pub(super) struct Participant {
    pub(super) name: String,
    code: String,
}

pub(super) fn participants(
    profile: &Value,
    identities: &Value,
    root: &Path,
    local: bool,
    entries: impl Iterator<Item = (String, String)>,
) -> Vec<Participant> {
    if validate_private_dir(root).is_err() {
        return vec![];
    }
    let mut seen = BTreeSet::new();
    let mut mapped = BTreeSet::new();
    let mut people = Vec::new();
    for (name, digest) in entries {
        if !is_demo_participant(&name, profile, identities)
            || !mapped.insert(
                identities[&name]["actor"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            )
            || !seen.insert(digest.clone())
            || people.len() >= 32
        {
            return vec![];
        }
        let code = if local {
            let folder = root.join("invitations");
            validate_private_dir(&folder)
                .ok()
                .and_then(|_| checked_invite(&folder.join(&name), &digest))
                .or_else(|| checked_invite(&root.join("invitation"), &digest))
        } else {
            checked_invite(&root.join(&name), &digest)
        };
        let Some(code) = code else { return vec![] };
        people.push(Participant { name, code });
    }
    people.sort_by(|a, b| a.name.cmp(&b.name));
    people
}

pub(super) async fn open_participants(
    url: &str,
    people: &[Participant],
    tickets: &BTreeMap<String, String>,
    no_open: bool,
) {
    launch_participants(url, people, tickets, no_open, open_browser).await;
}

async fn launch_participants(
    url: &str,
    people: &[Participant],
    tickets: &BTreeMap<String, String>,
    no_open: bool,
    opener: impl AsyncFn(&str, bool) -> bool,
) {
    // Only the canonical origin of the local IPv4 listener may receive tickets.
    let Some(port) = url
        .strip_prefix("http://127.0.0.1:")
        .and_then(|port| port.parse::<u16>().ok())
    else {
        return;
    };
    if port == 0 || url != format!("http://127.0.0.1:{port}") {
        return;
    }
    for person in people {
        eprintln!("{} · Invite code: {}", person.name, person.code);
    }
    if no_open {
        return;
    }
    if people.is_empty()
        || !people.iter().all(|p| {
            tickets
                .get(&p.name)
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        })
    {
        opener(url, false).await;
        return;
    }
    for person in people {
        let ticket = &tickets[&person.name];
        if open_handoff(url, ticket, &opener).await.is_err() {
            eprintln!(
                "Could not open {}. Open the local URL and use the displayed code.",
                person.name
            );
        }
    }
}

async fn open_handoff(
    url: &str,
    ticket: &str,
    opener: &impl AsyncFn(&str, bool) -> bool,
) -> Result<()> {
    // No bearer material in process arguments. The OS opens a private
    // temporary redirect document. The fragment stays off the HTTP wire.
    let mut file = tempfile::Builder::new().suffix(".html").tempfile()?;
    use std::io::Write;
    write!(
        file,
        "<meta name=referrer content=no-referrer><meta http-equiv=refresh content=\"0;url={url}/#fastgentic-launch={ticket}\">"
    )?;
    file.flush()?;
    let path = file.into_temp_path();
    let file_url = reqwest::Url::from_file_path(&path).map_err(|_| "invalid local launch path")?;
    if !opener(file_url.as_str(), false).await {
        return Err("browser unavailable".into());
    }
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        drop(path);
    });
    Ok(())
}

pub(super) async fn open_browser(url: &str, no_open: bool) -> bool {
    if no_open {
        return false;
    }
    #[cfg(target_os = "macos")]
    let mut opener = Command::new("/usr/bin/open");
    #[cfg(target_os = "windows")]
    let mut opener = Command::new("explorer.exe");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut opener = Command::new("xdg-open");
    tokio::time::timeout(
        Duration::from_secs(5),
        opener
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .status(),
    )
    .await
    .is_ok_and(|out| out.is_ok_and(|s| s.success()))
}
fn select_session(
    demo: &Path,
    version: Option<&str>,
    resume: Option<&str>,
    key: &str,
) -> Result<(Session, PathBuf, PathBuf, Installation)> {
    let sessions = demo.join("sessions");
    private_dir(&sessions)?;
    if let Some(session_id) = resume {
        if session_id.len() != 32 || !session_id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid session ID".into());
        }
        let dir = sessions.join(session_id);
        validate_private_dir(&dir)?;
        let session: Session = serde_json::from_slice(&fs::read(dir.join("session.json"))?)?;
        if session.id != session_id || !pin(&session.commit) {
            return Err("retained session identity or commit pin is invalid".into());
        }
        if version.is_some_and(|v| v != session.installation) {
            return Err("resume cannot change pinned runtime or artifacts".into());
        }
        let (_, tree, install) = installed_with(demo, Some(&session.installation), key).map_err(|error| {
            let restore = Source::parse(&session.source).map(|s| format!("fastgentic demo prepare github:{}@{}:{}", s.repository, session.commit, s.path))
                .unwrap_or_else(|_| format!("restore original installation {} from backup", session.installation));
            format!("cannot resume original session {session_id}: {error}; {restore}; never select a newer version for this case")
        })?;
        if install.commit != session.commit {
            return Err("session commit mismatch".into());
        }
        Ok((session, dir, tree, install))
    } else {
        let (version, tree, install) = installed_with(demo, version, key)?;
        let session_id = random_id()?;
        let dir = sessions.join(&session_id);
        private_dir(&dir)?;
        let session = Session {
            input_generation: None,
            runtime_sha256: None,
            rig_sha256: None,
            id: session_id,
            installation: version,
            commit: install.commit.clone(),
            source: install.source.clone(),
            ports: Default::default(),
        };
        Ok((session, dir, tree, install))
    }
}
async fn run(
    root: &Path,
    name: &str,
    version: Option<&str>,
    resume: Option<&str>,
    no_open: bool,
    show: bool,
) -> Result<Value> {
    id(name)?;
    let demo = root.join(name);
    private_dir(&demo)?;
    let (session, dir, tree, install) = select_session(&demo, version, resume, ROOT)?;
    let _lock = lock_file(
        &dir.join("run.lock"),
        "session is already running; choose a new session",
    )?;
    let mut session = session;
    let runtime = if install.manifest.portable() {
        let current = std::env::current_exe()?;
        let inventory = installed_lib()?
            .parent()
            .and_then(Path::parent)
            .ok_or("missing runtime root")?
            .join("inventory.json");
        let sha = digest(inventory)?;
        if resume.is_some() && session.runtime_sha256.as_ref() != Some(&sha) {
            return Err("session was created with a different Fastgentic runtime; restore that installation to resume or start a fresh session".into());
        }
        session.runtime_sha256 = Some(sha);
        current
    } else {
        tree.join("runtime")
    };
    let inputs = bindings::resolve(
        &install,
        &demo,
        &session.installation,
        session.input_generation.as_deref(),
    )?;
    if resume.is_some() && session.input_generation != inputs.generation {
        return Err("session missing input generation".into());
    }
    // Pin even an empty list. The session factory must never introduce
    // migrations through aliases, substitutions or edits on resume.
    let migration_pin = if inputs.generation.is_some() {
        let profile =
            discovery::Components::profile_template(&tree.join("files"), &install).await?;
        Some(super::sdk_server::migration_pin(&profile)?)
    } else {
        None
    };
    session.input_generation = inputs.generation;
    let route = inputs.route;
    if let Some(route) = &route {
        model::authority(&route.url)?;
        route.validate_services(&tree.join("files"), &json!(install.manifest.services))?;
    }
    let identity = route
        .as_ref()
        .map(|r| hash(r.identity().to_string().as_bytes()));
    if resume.is_some() && session.rig_sha256 != identity {
        return Err("cannot change the model deployment of a retained session".into());
    }
    session.rig_sha256 = identity;
    // Some protocol listeners bind only for an individual request. Keep an
    // advisory lease while their TCP reservation is released, so another demo
    // cannot allocate the same dormant endpoint. Never stop an unrelated owner.
    let lease_directory = root.join(".port-leases");
    private_dir(&lease_directory)?;
    let mut port_leases = Vec::new();
    let mut listeners = Vec::new();
    for service in &install.manifest.services {
        let requested = if resume.is_some() {
            *session
                .ports
                .get(&service.id)
                .ok_or("original session port record missing")?
        } else {
            0
        };
        let (listener, lease) = reserve_loopback(&lease_directory, requested).map_err(|e|format!("cannot reserve owned service port {requested}: {e}; no existing service was stopped"))?;
        port_leases.push(lease);
        session
            .ports
            .insert(service.id.clone(), listener.local_addr()?.port());
        listeners.push(listener);
    }
    let mut private_reservations = vec![];
    for name in &install.manifest.private_ports {
        let requested = if resume.is_some() {
            *session
                .ports
                .get(name)
                .ok_or("original private port record missing")?
        } else {
            0
        };
        let (listener, lease) = reserve_loopback(&lease_directory, requested).map_err(|e| {
            format!("cannot reserve private port {requested}: {e}; retained session unchanged")
        })?;
        port_leases.push(lease);
        session
            .ports
            .insert(name.clone(), listener.local_addr()?.port());
        private_reservations.push(listener);
    }
    atomic(
        &dir.join("session.json"),
        &serde_json::to_vec_pretty(&session)?,
    )?;
    eprintln!(
        "Running {name} commit {} in a private case. Use demo sessions to inspect retained cases. Prepare again to check for updates.",
        install.commit
    );
    drop(private_reservations);
    let models = if route.is_some() {
        &[][..]
    } else {
        install.manifest.models.as_slice()
    };
    // Only the installed workspace factory can run without model access.
    // Overlap its local staging with full model verification. Preserve the
    // original ordering on resume and for independently packaged services.
    let stage_first = if resume.is_none()
        && !models.is_empty()
        && install.manifest.portable()
        && let Some(first) = install.manifest.services.first()
        && !first.frontend
    {
        read(tree.join("files").join(&first.config))?["kind"] == "workspace-factory"
    } else {
        false
    };
    let mut model_cache = if stage_first {
        None
    } else {
        model_collection(root, models)?
    };
    let ollama = if models.is_empty() {
        None
    } else {
        Some(external_ollama()?)
    };
    let mut owned = Owned(Vec::new());
    // Compile functions in parallel without sizing each service's pool to
    // the full host on high-core runners or oversubscribing small containers.
    let compiler_threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get().min(6))
        .to_string();
    let stop = tokio::signal::ctrl_c();
    tokio::pin!(stop);
    for (service, listener) in install.manifest.services.iter().zip(listeners) {
        if route.as_ref().is_some_and(|r| r.server == service.id) {
            continue;
        }
        let ready = dir.join(format!("{}.ready.json", service.id));
        if ready.try_exists()? {
            fs::remove_file(&ready)?;
        }
        // Old pinned service binaries ignore this optional private handoff directory.
        // Its existence never grants a role. The child revalidates the actual files.
        let tabs = ready.with_extension("tabs");
        if tabs.try_exists()? {
            validate_private_dir(&tabs)?;
            let stale = tabs.join("links.json");
            if stale.try_exists()? {
                fs::remove_file(stale)?;
            }
            fs::remove_dir(&tabs)?;
        }
        let handoff = if service.frontend && show && !no_open {
            private_dir(&tabs)?;
            Some(tabs)
        } else {
            None
        };
        let config = dir.join(format!("{}.launch.json", service.id));
        atomic(
            &config,
            &serde_json::to_vec(
                &json!({"schema_version":1,"session":dir,"assets":tree.join("files"),"config":tree.join("files").join(&service.config),"runtime":runtime,"ports":session.ports,"service":service.id,"ready_file":ready,"model_cache":model_cache,"ollama":ollama,"models":install.manifest.models,"configuration":inputs.config,"migration_pin":migration_pin}),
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
        let mut command = Command::new(if install.manifest.portable() {
            runtime.clone()
        } else {
            tree.join("files").join(&service.artifact)
        });
        command
            .arg("demo-service")
            .arg(&config)
            .current_dir(&dir)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .kill_on_drop(true);
        if install.manifest.portable() {
            command.env("RAYON_NUM_THREADS", &compiler_threads);
        }
        if let Some(route) = &route
            && read(tree.join("files").join(&service.config))?["kind"] == "model-adapter"
        {
            setup::forward(&mut command, name, route);
        }
        // No credential values or arbitrary environment are forwarded.
        drop(listener);
        #[cfg(unix)]
        command.process_group(0);
        let child = command.spawn()?;
        let pid = child.id().ok_or("worker has no process ID")?;
        owned.0.push((pid, child));
        let deadline = tokio::time::Instant::now() + Duration::from_secs(service.readiness_seconds);
        if stage_first && owned.0.len() == 1 {
            // No listener or model consumer is started on a verification
            // failure. Owned tears down the private staging process.
            model_cache = model_collection(root, models)?;
        }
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
                    "service {} exited before readiness; the private case was retained",
                    service.id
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
            if show {
                let config = tree.join("files").join(&service.config);
                if let Some(people) = installed_participants(&dir, &service.id, &config) {
                    let links = handoff
                        .as_ref()
                        .and_then(|folder| {
                            let file = folder.join("links.json");
                            let value = workspace_metadata(folder, &file, 8192)?;
                            let _ = fs::remove_file(file);
                            let _ = fs::remove_dir(folder);
                            serde_json::from_value(value).ok()
                        })
                        .unwrap_or_default();
                    open_participants(&url, &people, &links, no_open).await;
                    continue;
                }
            }
            open_browser(&url, no_open).await;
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
fn check_manifest(path: &Path) -> Result<Value> {
    use std::io::Read;
    if !path.symlink_metadata()?.is_file() {
        return Err("expected a regular demo manifest file".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(METADATA_LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > METADATA_LIMIT {
        return Err("demo manifest exceeds metadata limit".into());
    }
    if let Some(d) = discovery::descriptor(&bytes)? {
        return Ok(json!({"demo":d.id,"schema_version":2,"requires_inspection":true}));
    }
    let manifest: Manifest = serde_json::from_slice(&bytes)?;
    manifest.validate_for_host()?;
    Ok(json!({"demo":manifest.id,"compatible":true}))
}

fn private_output(human: bool, terminals: [bool; 3]) -> bool {
    human && terminals.into_iter().all(|tty| tty)
}

pub(super) async fn operate(action: &DemoAction, human_output: bool) -> Result<Value> {
    use std::io::IsTerminal;
    let show = private_output(
        human_output,
        [
            std::io::stdin().is_terminal(),
            std::io::stdout().is_terminal(),
            std::io::stderr().is_terminal(),
        ],
    );
    if let DemoAction::Run {
        demo,
        local_webchat: Some(web),
        no_open,
        ..
    } = action
    {
        let source = Path::new(demo);
        validate_private_dir(source)?;
        if !web.join("index.html").is_file() || !web.join("app.js").is_file() {
            return Err("expected built webchat assets".into());
        }
        let private = tempfile::tempdir()?;
        super::sdk_server::serve(
            source,
            0,
            &private.path().join("operator"),
            Some(web),
            None,
            Some(&source.join("principals.json")),
            super::sdk_server::Startup::LocalDemo {
                show,
                no_open: *no_open,
            },
        )
        .await?;
        return Ok(Value::Null);
    }
    if let DemoAction::CheckManifest { manifest } = action {
        return check_manifest(manifest);
    }
    if let DemoAction::Describe { source } = action {
        return prepare(
            &home_path()?,
            source,
            false,
            false,
            LIMIT,
            &settings::Options {
                describe: true,
                ..Default::default()
            },
        )
        .await;
    }
    let root = if matches!(action,DemoAction::Prepare{options,..} if options.validate_only || options.write_template.is_some())
    {
        home_path()?
    } else {
        home()?
    };
    match action {
        DemoAction::Describe { .. } | DemoAction::CheckManifest { .. } => unreachable!(),
        DemoAction::Prepare {
            source,
            yes,
            max_download_bytes,
            options,
        } => {
            prepare(
                &root,
                source,
                *yes,
                show && !options.non_interactive,
                *max_download_bytes,
                options,
            )
            .await
        }
        DemoAction::Run {
            demo,
            version,
            resume,
            no_open,
            local_webchat: _,
        } => {
            run(
                &root,
                demo,
                version.as_deref(),
                resume.as_deref(),
                *no_open,
                show,
            )
            .await
        }
        DemoAction::Doctor { demo, version } => {
            id(demo)?;
            let (version, tree, installation) = installed(&root.join(demo), version.as_deref())?;
            let route = bindings::resolve(&installation, &root.join(demo), &version, None)?.route;
            let models = if let Some(route) = &route {
                model::authority(&route.url)?;
                route.validate_services(
                    &tree.join("files"),
                    &json!(installation.manifest.services),
                )?;
                &[][..]
            } else {
                installation.manifest.models.as_slice()
            };
            let model_status = model_collection(&root, models);
            let model_error = model_status.as_ref().err().map(ToString::to_string);
            let prerequisite = if models.is_empty() {
                None
            } else {
                external_ollama().ok()
            };
            let ready = model_error.is_none() && (models.is_empty() || prerequisite.is_some());
            Ok(
                json!({"demo":demo,"version":version,"commit":installation.commit,"requested_ref":installation.requested_ref,"verified":model_error.is_none(),"ready":ready,"artifacts_verified":true,"installation":tree,"models":models,"external_rig_configured":route.is_some(),"model_error":model_error,"ollama":prerequisite,"network":"not accessed","warmup":"unavailable; source WASM only; no untrusted precompiled modules"}),
            )
        }
        DemoAction::Actions { demo } => {
            id(demo)?;
            let (_, _, install) = installed(&root.join(demo), None)?;
            Ok(json!(install.manifest.actions))
        }
        DemoAction::Action {
            demo,
            session,
            action,
            input,
            output,
        } => {
            id(demo)?;
            id(action)?;
            if session.len() != 32 || !session.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("invalid session ID".into());
            }
            let dir = root.join(demo).join("sessions").join(session);
            validate_private_dir(&dir)?;
            let record: Session = serde_json::from_slice(&fs::read(dir.join("session.json"))?)?;
            let (_, tree, install) = installed(&root.join(demo), Some(&record.installation))?;
            if record.commit != install.commit {
                return Err("session commit differs from its original installation".into());
            }
            let operation = install
                .manifest
                .actions
                .iter()
                .find(|a| a.id == *action)
                .ok_or("action not declared by this pinned demo version")?;
            if !install
                .publication
                .artifacts
                .iter()
                .any(|a| a.path == operation.artifact && a.executable)
            {
                return Err("action executable missing from authenticated inventory".into());
            }
            if fs::metadata(input)?.len() > 1024 * 1024 {
                return Err("demo action input exceeds 1 MiB budget".into());
            }
            let data = read(input)?;
            let _lock = lock_file(
                &dir.join("action.lock"),
                "another demo action is active; retry",
            )?;
            let temp = tempfile::tempdir_in(&dir)?;
            let result = temp.path().join("result.json");
            let descriptor = temp.path().join("action.json");
            write(
                &descriptor,
                &json!({"schema_version":1,"session":dir,"assets":tree.join("files"),"runtime":tree.join("runtime"),"action":action,"input":data,"output":result,"ports":record.ports}),
            )?;
            let mut command = Command::new(tree.join("files").join(&operation.artifact));
            command
                .arg("demo-action")
                .arg(&descriptor)
                .current_dir(&dir)
                .env_clear()
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            #[cfg(unix)]
            command.process_group(0);
            let child = command.spawn()?;
            let pid = child.id().ok_or("action worker has no process ID")?;
            let mut owned = Owned(vec![(pid, child)]);
            let status = tokio::select! {
                value = tokio::time::timeout(Duration::from_secs(240), owned.0[0].1.wait()) => value??,
                signal = tokio::signal::ctrl_c() => { signal?; owned.stop().await; return Err("demo action cancelled; retained case state".into()); }
            };
            owned.stop().await;
            if !status.success() {
                return Err(
                    "demo action rejected; inspect the current case, role and signed evidence"
                        .into(),
                );
            }
            if fs::metadata(&result)?.len() > 1024 * 1024 {
                return Err("demo action response exceeds budget".into());
            }
            let data = read(&result)?;
            if let Some(output) = output {
                let mut options = fs::OpenOptions::new();
                options.create_new(true).write(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                let mut file = options.open(output)?;
                file.write_all(&serde_json::to_vec_pretty(&data)?)?;
                file.sync_all()?;
                Ok(json!({"output":output,"session":session,"commit":record.commit}))
            } else {
                Ok(data)
            }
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
                        let record = entry.path().join("session.json");
                        // A cancelled startup can retain an empty private directory.
                        // Preserve it without hiding other valid durable cases.
                        if record.try_exists()? {
                            sessions.push(read(record)?);
                        }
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
    fn runtime_requirements_fail_closed_before_download() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("demo.json");
        let mut spec: Value =
            serde_json::from_str(include_str!("../../docs/demos/manifest.template.json")).unwrap();
        spec["services"][0]["kind"] = json!("native-worker");
        spec["services"][0]["artifact"] = json!("bin/fastgentic");
        spec["requires"] = json!(["record-migrations"]);
        spec["platforms"] = json!([if platform() == "macos-aarch64" {
            "linux-x86_64"
        } else {
            "macos-aarch64"
        }]);
        fs::write(&path, spec.to_string()).unwrap();
        assert!(
            check_manifest(&path)
                .unwrap_err()
                .to_string()
                .contains("not qualified")
        );
        spec["platforms"] = json!([platform()]);
        fs::write(&path, spec.to_string()).unwrap();
        assert_eq!(check_manifest(&path).unwrap()["compatible"], true);
        for invalid in [
            json!(["future"]),
            json!(["record-migrations", "record-migrations"]),
        ] {
            spec["requires"] = invalid;
            fs::write(&path, spec.to_string()).unwrap();
            assert!(check_manifest(&path).is_err());
        }
        fs::write(&path, vec![b' '; METADATA_LIMIT as usize + 1]).unwrap();
        assert!(check_manifest(&path).is_err());
    }
    #[tokio::test]
    async fn unknown_resume_does_not_create_a_broken_case_record() {
        let root = tempfile::tempdir().unwrap();
        let unknown = "0".repeat(32);
        assert!(
            run(root.path(), "network", None, Some(&unknown), true, false)
                .await
                .is_err()
        );
        assert!(!root.path().join("network/sessions").join(unknown).exists());
    }
    #[tokio::test]
    async fn private_launch_rejects_redirects_and_cleans_up_blocked_tabs() {
        for mask in 0u8..16 {
            assert_eq!(
                private_output(mask & 8 != 0, [mask & 4 != 0, mask & 2 != 0, mask & 1 != 0]),
                mask == 15
            );
        }
        let people = ["a", "b"].map(|name| Participant {
            name: name.into(),
            code: "private-code".into(),
        });
        let links = BTreeMap::from([("a".into(), "a".repeat(64)), ("b".into(), "b".repeat(64))]);
        let origin = "http://127.0.0.1:12345";
        let files = std::cell::RefCell::new(Vec::new());
        let blocked = async |url: &str, _: bool| {
            let path = reqwest::Url::parse(url).unwrap().to_file_path().unwrap();
            let doc = fs::read_to_string(&path).unwrap();
            assert!(doc.contains("content=no-referrer"));
            assert!(doc.contains(&format!("url={origin}/#fastgentic-launch=")));
            assert!(!doc.contains("private-code"));
            assert!(!links.values().any(|ticket| url.contains(ticket)));
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
            }
            files.borrow_mut().push(path);
            false
        };
        for bad in [
            "https://example.org",
            "http://127.0.0.1:0",
            "http://127.0.0.1:80@invalid.example",
            "http://127.0.0.1:80/?next=away",
            "http://127.0.0.1:80#fragment",
        ] {
            launch_participants(bad, &people, &links, false, &blocked).await;
        }
        launch_participants(origin, &people, &links, true, &blocked).await;
        assert!(files.borrow().is_empty());
        launch_participants(origin, &people, &links, false, blocked).await;
        assert_eq!(files.borrow().len(), 2);
        assert!(files.borrow().iter().all(|p| !p.exists()));
    }

    #[test]
    fn webchat_invites_require_distinct_matching_private_participants() {
        for actor in [
            "operator",
            "gateway-operator",
            "GATEWAY_OPERATOR",
            "Operator",
            "../name",
        ] {
            assert!(!participant(actor));
        }
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let workspace = dir.join("workspace");
        private_dir(&workspace).unwrap();
        let config = dir.join("service.json");
        write(&config,&json!({"kind":"workspace-http","profile":"profile","web":"web","libexec":"runtime","principals":"principals.json","credentials":"participants"})).unwrap();
        let participant = dir.join("credentials").join("desk");
        private_dir(&participant).unwrap();
        let code = "a".repeat(64);
        let digest = hash(format!("Bearer {code}").as_bytes());
        let principals = workspace.join("principals.json");
        write(&principals, &json!({"alex":digest})).unwrap();
        let profile = workspace.join("profile");
        private_dir(&profile).unwrap();
        write(
            profile.join("profile.json"),
            &json!({"actor":"owner","workspace_deployment":"deployment.json"}),
        )
        .unwrap();
        for subject in ["operator", "gateway-operator", "owner", "service"] {
            write(
                profile.join("deployment.json"),
                &json!({"identities":{"owner":{"actor":"service"},"alex":{"actor":subject}}}),
            )
            .unwrap();
            assert!(installed_participants(dir, "desk", &config).is_none_or(|p| p.is_empty()));
        }
        write(
            profile.join("deployment.json"),
            &json!({"identities":{"owner":{"actor":"service"},"alex":{"actor":"alex"}}}),
        )
        .unwrap();
        let path = participant.join("alex");
        let expected = digest.clone();
        assert_eq!(path, participant.join("alex"));
        assert!(checked_invite(&path, &expected).is_none());
        atomic(&path, code.as_bytes()).unwrap();
        assert_eq!(
            installed_participants(dir, "desk", &config).unwrap()[0].name,
            "alex"
        );
        assert_eq!(
            checked_invite(&path, &expected).as_deref(),
            Some(code.as_str())
        );
        assert!(checked_invite(&path, &hash(code.as_bytes())).is_none());
        atomic(&path, "z".repeat(64).as_bytes()).unwrap();
        assert!(checked_invite(&path, &expected).is_none());
        for entries in [
            json!({"alex":digest,"robin":digest}),
            json!({"gateway-operator":digest}),
            json!({"operator":digest}),
            json!({"../alex":digest}),
        ] {
            write(&principals, &entries).unwrap();
            assert!(installed_participants(dir, "desk", &config).is_none_or(|p| p.is_empty()));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::{PermissionsExt, symlink};
            atomic(&path, code.as_bytes()).unwrap();
            let link = participant.join("link");
            symlink(&path, &link).unwrap();
            assert!(checked_invite(&link, &digest).is_none());
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
            assert!(checked_invite(&path, &digest).is_none());
        }
    }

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
            source_inputs_sha256: "1".repeat(64),
            manifest_path: "demo.json".into(),
            manifest_sha256: "b".repeat(64),
            platform: platform(),
            sequence: 1,
            expires_unix: now().unwrap() + 3600,
            artifacts: vec![],
            provenance: None,
        })
        .unwrap();
        let mut sig = b"Ed12345678".to_vec();
        sig.extend(key.sign(message.as_bytes()).to_bytes());
        let mut envelope = Envelope {
            metadata: message,
            signature: format!("untrusted comment: test\n{}", STANDARD.encode(sig)),
        };
        assert!(verify(&envelope, &root).is_ok());
        let legacy = envelope.clone();
        let mut publication: Publication = serde_json::from_str(&legacy.metadata).unwrap();
        assert!(!legacy.metadata.contains("provenance"));
        publication.schema_version = 2;
        publication.provenance = Some(BuildProvenance {
            build_commit: "c".repeat(40),
            build_source_inputs_sha256: "d".repeat(64),
            build_inputs_sha256: "e".repeat(64),
            qualification_inputs_sha256: "f".repeat(64),
            qualification_receipt_sha256: "2".repeat(64),
        });
        let signed = |publication: &Publication| {
            let metadata = serde_json::to_string(publication).unwrap();
            let mut signature = b"Ed12345678".to_vec();
            signature.extend(key.sign(metadata.as_bytes()).to_bytes());
            Envelope {
                metadata,
                signature: format!("untrusted comment: test\n{}", STANDARD.encode(signature)),
            }
        };
        let mut modern = signed(&publication);
        assert!(verify(&modern, &root).is_ok());
        modern.metadata = modern.metadata.replace(&"c".repeat(40), &"a".repeat(40));
        assert!(verify(&modern, &root).is_err());
        publication
            .provenance
            .as_mut()
            .unwrap()
            .qualification_receipt_sha256
            .clear();
        assert!(verify(&signed(&publication), &root).is_err());
        publication.provenance = None;
        assert!(verify(&signed(&publication), &root).is_err());
        publication.schema_version = 3;
        assert!(verify(&signed(&publication), &root).is_err());
        assert!(verify(&legacy, &root).is_ok());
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
        assert!(safe_path("notices/toml_edit-0.25.21+spec-1.1.0/LICENSE-MIT").is_ok());
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Launch {
    #[serde(default)]
    migration_pin: Option<String>,
    #[serde(default)]
    configuration: BTreeMap<String, Value>,
    schema_version: u32,
    session: PathBuf,
    assets: PathBuf,
    config: PathBuf,
    runtime: PathBuf,
    ports: std::collections::BTreeMap<String, u16>,
    service: String,
    ready_file: PathBuf,
    #[serde(default)]
    model_cache: Option<PathBuf>,
    #[serde(default)]
    ollama: Option<PathBuf>,
    #[serde(default)]
    models: Vec<Model>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum NativeConfig {
    ProtocolReceiver(protocol::Receiver),
    ModelAdapter {
        settings: String,
        server: String,
    },
    Ollama {
        models: Vec<String>,
    },
    WorkspaceHttp {
        profile: String,
        web: String,
        libexec: String,
        principals: Option<String>,
        credentials: String,
    },
    WorkspaceFactory {
        recipe: String,
    },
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
        NativeConfig::ModelAdapter { settings, server } => {
            model::serve(&launch, port, &settings, &server).await
        }
        NativeConfig::ProtocolReceiver(receiver) => protocol::serve(&launch, port, receiver).await,
        NativeConfig::Ollama { models } => {
            if models.is_empty()
                || !models
                    .iter()
                    .all(|n| launch.models.iter().any(|m| m.name == *n))
            {
                return Err("model service requests an unpinned model".into());
            }
            let executable = launch
                .ollama
                .ok_or("install Ollama before running this demo")?;
            let cache = launch
                .model_cache
                .ok_or("prepared pinned model collection missing")?;
            let private = launch
                .session
                .join(format!("{}-model-home", launch.service));
            private_dir(&private)?;
            let mut child = Command::new(executable)
                .arg("serve")
                .env_clear()
                .env("HOME", &private)
                .env("PATH", "/usr/bin:/bin")
                .env("OLLAMA_MODELS", &cache)
                .env("OLLAMA_HOST", format!("127.0.0.1:{port}"))
                .env("OLLAMA_NO_CLOUD", "1")
                .env("OLLAMA_NUM_PARALLEL", "1")
                .env("OLLAMA_MAX_LOADED_MODELS", "2")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn()?;
            let client = reqwest::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(2))
                .build()?;
            for attempt in 0..300 {
                if child.try_wait()?.is_some() {
                    return Err("owned Ollama model service exited".into());
                }
                let matches = async {
                    let tags: Value = client
                        .get(format!("http://127.0.0.1:{port}/api/tags"))
                        .send()
                        .await?
                        .error_for_status()?
                        .json()
                        .await?;
                    Ok::<_, Failure>(models.iter().all(|name| {
                        launch
                            .models
                            .iter()
                            .find(|m| m.name == *name)
                            .is_some_and(|m| {
                                tags["models"].as_array().is_some_and(|tags| {
                                    tags.iter()
                                        .any(|t| t["name"] == m.name && t["digest"] == m.sha256)
                                })
                            })
                    }))
                }
                .await
                .unwrap_or(false);
                if matches {
                    atomic(
                        &launch.ready_file,
                        &serde_json::to_vec(
                            &json!({"ready":true,"port":port,"model_digests_verified":true}),
                        )?,
                    )?;
                    break;
                }
                if attempt == 299 {
                    return Err(
                        "Ollama did not expose the exact pinned models before readiness deadline"
                            .into(),
                    );
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            tokio::select! {signal=tokio::signal::ctrl_c()=>{signal?;let _=child.start_kill();let _=child.wait().await;Ok(())},status=child.wait()=>{status?;Err("owned model service exited unexpectedly".into())}}
        }
        NativeConfig::WorkspaceHttp {
            profile,
            web,
            libexec,
            principals,
            credentials,
        } => {
            let workspace = launch.session.join("workspace");
            let profile = workspace.join(safe_path(&profile)?);
            let web = workspace.join(safe_path(&web)?);
            safe_path(&libexec)?;
            let principals = principals
                .map(|path| safe_path(&path).map(|path| workspace.join(path)))
                .transpose()?;
            let credentials = workspace.join(safe_path(&credentials)?);
            let public = launch.session.join("credentials");
            private_dir(&public)?;
            let public = public.join(&launch.service);
            private_dir(&public)?;
            for entry in fs::read_dir(credentials)? {
                let entry = entry?;
                if !entry.file_type()?.is_file() {
                    return Err("unexpected private credential member".into());
                }
                let name = entry.file_name();
                let name = name.to_str().ok_or("invalid credential name")?;
                if name.ends_with(".pk8") {
                    continue;
                }
                id(name)?;
                let bytes = fs::read(entry.path())?;
                if bytes.len() != 64 || !bytes.iter().all(u8::is_ascii_hexdigit) {
                    return Err("unexpected participant credential encoding".into());
                }
                atomic(&public.join(name), &bytes)?;
            }
            let token = public.join("gateway-operator");
            if token.try_exists()? {
                fs::remove_file(&token)?;
            }
            let serve = super::sdk_server::serve(
                &profile,
                port,
                &token,
                Some(&web),
                None,
                principals.as_deref(),
                super::sdk_server::Startup::InstalledDemo {
                    migration_pin: launch.migration_pin.clone(),
                    credentials: public.clone(),
                    tabs: launch.ready_file.with_extension("tabs"),
                },
            );
            let ready = async {
                let client = reqwest::Client::builder()
                    .no_proxy()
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
        NativeConfig::WorkspaceFactory { recipe } => {
            super::demo_factory::materialize(
                &launch.assets,
                &launch.assets.join(safe_path(&recipe)?),
                &launch.session,
                &launch.ports,
                &launch.configuration,
            )
            .await?;
            atomic(
                &launch.ready_file,
                &serde_json::to_vec(&json!({"ready":true,"port":port}))?,
            )?;
            tokio::signal::ctrl_c().await?;
            Ok(())
        }
        NativeConfig::SdkHttp {
            profile,
            web,
            libexec,
        } => {
            let profile = launch.assets.join(safe_path(&profile)?);
            let web = launch.assets.join(safe_path(&web)?);
            safe_path(&libexec)?;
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
                &profile,
                port,
                &token,
                Some(&web),
                Some(&state),
                None,
                super::sdk_server::Startup::Standalone,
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
        let mut response = request
            .send()
            .await
            .map_err(reqwest::Error::without_url)?
            .error_for_status()
            .map_err(reqwest::Error::without_url)?;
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
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(reqwest::Error::without_url)?
        {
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

async fn prepare_models(root: &Path, models: &[Model], assets: Option<&Path>) -> Result<()> {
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
            let data = if let Some(path) = &model.manifest {
                let source = assets
                    .ok_or("authenticated model metadata directory missing")?
                    .join(safe_path(path)?);
                if fs::metadata(&source)?.len() > METADATA_LIMIT {
                    return Err("model metadata exceeds budget".into());
                }
                fs::read(source)?
            } else {
                let url = format!("https://registry.ollama.ai/v2/library/{name}/manifests/{tag}");
                bytes(&client, &url, METADATA_LIMIT).await?
            };
            if hash(&data) != model.sha256 {
                return Err("registry tag no longer supplies the pinned model manifest; restore the verified original model cache or request a publisher update; previous installation retained".into());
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
                        transport: None,
                    },
                )
                .await?;
            }
            let out = blobs.join(format!("sha256-{sha}"));
            if !out.try_exists()? || digest(&out)? != sha {
                if out.try_exists()? {
                    fs::remove_file(&out)?;
                }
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
            transport: None,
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
        let before = include_bytes!("../../examples/network/launch.json");
        let mut updated: Value = serde_json::from_slice(before).unwrap();
        updated["description"] = json!("Updated snapshot of the same demo");
        let after = serde_json::to_vec(&updated).unwrap();
        let mut publication = Publication {
            schema_version: 1,
            repository: source.repository.clone(),
            commit: "a".repeat(64),
            source_inputs_sha256: "1".repeat(64),
            manifest_path: source.path.clone(),
            manifest_sha256: hash(before),
            platform: serde_json::from_slice::<Manifest>(before).unwrap().index(),
            sequence: 1,
            expires_unix: u64::MAX,
            artifacts: vec![Artifact {
                path: "web/app.js".into(),
                sha256: hash(before),
                bytes: before.len() as u64,
                executable: false,
                transport: None,
            }],
            provenance: None,
        };
        assert!(bind(&publication, &source, &"a".repeat(64), before).is_ok());
        assert!(bind(&publication, &source, &"b".repeat(64), before).is_err());
        assert!(bind(&publication, &source, &"a".repeat(64), &after).is_err());
        publication.commit = "b".repeat(64);
        publication.manifest_sha256 = hash(&after);
        assert!(bind(&publication, &source, &"b".repeat(64), &after).is_ok());
        publication.platform = if publication.platform == "portable" {
            platform()
        } else {
            "portable".into()
        };
        assert!(bind(&publication, &source, &"b".repeat(64), &after).is_err());
    }
    #[test]
    fn manifests_reject_unknown_execution_and_cyclic_services() {
        let valid = include_str!("../../examples/network/launch.json");
        let manifest: Manifest = serde_json::from_str(valid).unwrap();
        manifest.validate().unwrap();
        let mut invalid: Value = serde_json::from_str(valid).unwrap();
        invalid["services"][0]["command"] = json!("sh -c arbitrary");
        assert!(serde_json::from_value::<Manifest>(invalid).is_err());
        let mut cyclic = manifest.clone();
        cyclic.services[0].depends_on = vec!["website".into()];
        assert!(cyclic.validate().is_err());
        let unknown = valid.replace(
            if manifest.portable() {
                "installed"
            } else {
                "native-worker"
            },
            "shell",
        );
        assert!(serde_json::from_str::<Manifest>(&unknown).is_err());
        for real in [
            include_str!("../../examples/house-buying/launch.json"),
            include_str!("../../examples/travel/launch.json"),
            include_str!("../../examples/explorer/demo.json"),
            include_str!("../../tests/fixtures/invoice-v1/demo.json"),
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

fn external_ollama() -> Result<PathBuf> {
    let path = std::env::var_os("PATH").ok_or(
        "Ollama is required; install it from https://ollama.com and open a fresh terminal",
    )?;
    for root in std::env::split_paths(&path) {
        let candidate = root.join(format!("ollama{}", std::env::consts::EXE_SUFFIX));
        if candidate.is_file() {
            return Ok(candidate.canonicalize()?);
        }
    }
    Err("Ollama is required; install it from https://ollama.com and open a fresh terminal".into())
}
fn model_collection(root: &Path, models: &[Model]) -> Result<Option<PathBuf>> {
    if models.is_empty() {
        return Ok(None);
    }
    let identity = hash(&serde_json::to_vec(
        &models
            .iter()
            .map(|m| (&m.name, &m.sha256))
            .collect::<Vec<_>>(),
    )?);
    let sets = root.join("models/sets");
    private_dir(&sets)?;
    let collection = sets.join(identity);
    private_dir(&collection)?;
    for model in models {
        let (name, tag) = model
            .name
            .split_once(':')
            .ok_or("invalid pinned model name")?;
        let model_dir = root.join("models").join(&model.sha256);
        let manifest = model_dir
            .join("manifests/registry.ollama.ai/library")
            .join(name)
            .join(tag);
        if digest(&manifest)? != model.sha256 {
            return Err(
                "pinned model manifest missing or corrupt; repeat prepare at original commit"
                    .into(),
            );
        }
        let spec = read(&manifest)?;
        let mut layers = vec![&spec["config"]];
        layers.extend(spec["layers"].as_array().ok_or("model layers missing")?);
        let blobs = collection.join("blobs");
        private_dir(&blobs)?;
        for layer in layers {
            let sha = string(layer, "digest")?
                .strip_prefix("sha256:")
                .filter(|s| s.len() == 64 && pin(s))
                .ok_or("invalid model layer digest")?;
            let source = model_dir.join("blobs").join(format!("sha256-{sha}"));
            if digest(&source)? != sha {
                return Err(
                    "pinned model bytes missing or corrupt; repeat prepare at original commit"
                        .into(),
                );
            }
            let target = blobs.join(format!("sha256-{sha}"));
            if !target.try_exists()? || digest(&target)? != sha {
                if target.try_exists()? {
                    fs::remove_file(&target)?;
                }
                fs::hard_link(source, target)?;
            }
        }
        let dest = collection
            .join("manifests/registry.ollama.ai/library")
            .join(name);
        private_dir(&dest)?;
        atomic(&dest.join(tag), &fs::read(manifest)?)?;
    }
    Ok(Some(collection))
}

async fn fetch_artifact(
    client: &reqwest::Client,
    raw: &str,
    repository: &str,
    cache: &Path,
    dest: &Path,
    artifact: &Artifact,
) -> Result<()> {
    if let Some(transport) = &artifact.transport {
        let packed = cache.join(&transport.sha256);
        let _lock = lock_file(
            &cache.join(format!("{}.lock", transport.sha256)),
            "shared compressed download active; retry",
        )?;
        if !packed.try_exists()?
            || fs::metadata(&packed)?.len() != transport.bytes
            || digest(&packed)? != transport.sha256
        {
            let url = format!(
                "{raw}/{repository}/demo-publications/objects/{}",
                transport.sha256
            );
            download(
                client,
                &url,
                &packed,
                &Artifact {
                    path: artifact.path.clone(),
                    sha256: transport.sha256.clone(),
                    bytes: transport.bytes,
                    executable: false,
                    transport: None,
                },
            )
            .await?;
        }
        unpack_gzip(&packed, dest, artifact)?;
    } else {
        let url = format!(
            "{raw}/{repository}/demo-publications/objects/{}",
            artifact.sha256
        );
        download(client, &url, dest, artifact).await?;
    }
    Ok(())
}
fn unpack_gzip(packed: &Path, dest: &Path, artifact: &Artifact) -> Result<()> {
    use std::io::Read;
    let input = fs::File::open(packed)?;
    let mut decoder = flate2::read::GzDecoder::new(input).take(
        artifact
            .bytes
            .checked_add(1)
            .ok_or("artifact size overflow")?,
    );
    let mut output = tempfile::NamedTempFile::new_in(dest.parent().ok_or("invalid object path")?)?;
    let mut sha = Sha256::new();
    let mut total = 0u64;
    let mut buffer = [0; 65536];
    loop {
        let n = decoder.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > artifact.bytes {
            return Err(
                "decompressed artifact exceeded authenticated size; previous install retained"
                    .into(),
            );
        }
        sha.update(&buffer[..n]);
        output.write_all(&buffer[..n])?;
    }
    if total != artifact.bytes || hex::encode(sha.finalize()) != artifact.sha256 {
        return Err(
            "decompressed artifact digest/length mismatch; previous install retained".into(),
        );
    }
    output.as_file().sync_all()?;
    output.persist(dest)?;
    Ok(())
}

fn native_executable(path: &Path) -> Result<()> {
    use std::io::Read;
    let mut magic = [0; 4];
    fs::File::open(path)?.read_exact(&mut magic)?;
    let native = match std::env::consts::OS {
        "macos" => matches!(
            magic,
            [0xcf, 0xfa, 0xed, 0xfe]
                | [0xfe, 0xed, 0xfa, 0xcf]
                | [0xca, 0xfe, 0xba, 0xbe]
                | [0xbe, 0xba, 0xfe, 0xca]
        ),
        "linux" => magic == [0x7f, b'E', b'L', b'F'],
        "windows" => magic[..2] == *b"MZ",
        _ => false,
    };
    if !native {
        return Err("published executable is not a native binary for this platform; shell/interpreter entrypoints are forbidden".into());
    }
    Ok(())
}

#[cfg(test)]
mod snapshot_protocol_tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn dormant_protocol_ports_remain_leased_until_the_owning_session_stops() {
        let directory = tempfile::tempdir().unwrap();
        let (socket, lease) = reserve_loopback(directory.path(), 0).unwrap();
        let port = socket.local_addr().unwrap().port();
        drop(socket); // A per-request receiver is not continuously listening.
        assert!(reserve_loopback(directory.path(), port).is_err());
        drop(lease);
        assert!(reserve_loopback(directory.path(), port).is_ok());
    }

    #[tokio::test]
    async fn authenticated_model_metadata_and_replaced_shared_objects_repair_stale_hardlinks() {
        tls();
        // Isolated byte-cache fixture; never advertised or executed as inference.
        let directory = tempfile::tempdir().unwrap();
        let storage = directory.path().join("storage");
        private_dir(&storage).unwrap();
        let objects = storage.join("objects");
        private_dir(&objects).unwrap();
        let assets = directory.path().join("assets");
        private_dir(&assets).unwrap();
        let config = b"{}";
        let weights = b"isolated cache fixture";
        let config_sha = hash(config);
        let weights_sha = hash(weights);
        fs::write(objects.join(&config_sha), config).unwrap();
        fs::write(objects.join(&weights_sha), weights).unwrap();
        let metadata = serde_json::to_vec(&json!({"config":{"digest":format!("sha256:{config_sha}"),"size":config.len()},"layers":[{"digest":format!("sha256:{weights_sha}"),"size":weights.len()}]})).unwrap();
        fs::write(assets.join("fixture.manifest"), &metadata).unwrap();
        let models = vec![Model {
            name: "fixture:1".into(),
            sha256: hash(&metadata),
            bytes: (metadata.len() + config.len() + weights.len()) as u64,
            licence: "isolated test bytes; no model inference".into(),
            prerequisite: "ollama".into(),
            manifest: Some("fixture.manifest".into()),
        }];
        prepare_models(&storage, &models, Some(&assets))
            .await
            .unwrap();
        let collection = model_collection(&storage, &models).unwrap().unwrap();
        let link = collection
            .join("blobs")
            .join(format!("sha256-{weights_sha}"));
        fs::write(&link, b"corrupt previous inode").unwrap();
        // A previously prepared collection must not authorize model startup
        // when its shared source has since changed.
        assert!(model_collection(&storage, &models).is_err());
        atomic(&objects.join(&weights_sha), weights).unwrap();
        prepare_models(&storage, &models, Some(&assets))
            .await
            .unwrap();
        model_collection(&storage, &models).unwrap();
        assert_eq!(digest(&link).unwrap(), weights_sha);
        fs::write(objects.join(&models[0].sha256), b"corrupt manifest").unwrap();
        fs::write(assets.join("fixture.manifest"), b"untrusted replacement").unwrap();
        assert!(
            prepare_models(&storage, &models, Some(&assets))
                .await
                .is_err()
        );
    }

    // A GitHub-protocol fixture, with an independently provisioned test publisher.
    // Real service execution is covered separately by the browser journeys.
    struct Publisher {
        key: SigningKey,
        files: BTreeMap<String, Vec<u8>>,
    }
    impl Publisher {
        fn snapshot(&mut self, commit: &str, frontend: &[u8], sequence: u64) {
            let mut spec: Value =
                serde_json::from_slice(include_bytes!("../../examples/network/launch.json"))
                    .unwrap();
            spec["platforms"] = json!(["portable"]);
            // Keep this single-service snapshot independent of the live demo topology.
            spec["services"] = json!([{
                "id": "website", "kind": "installed", "artifact": "fastgentic",
                "config": "services/network.json", "depends_on": [],
                "readiness_seconds": 120, "frontend": true
            }]);
            let manifest_bytes = serde_json::to_vec(&spec).unwrap();
            let manifest = manifest_bytes.as_slice();
            let files = [
                ("components/example.wasm", b"\0asm".as_slice(), false),
                ("services/network.json", b"{}".as_slice(), false),
                ("web/app.js", frontend, false),
            ];
            let artifacts = files
                .iter()
                .map(|(path, data, executable)| {
                    let sha = hash(data);
                    self.files.insert(
                        format!("/o/r/demo-publications/objects/{sha}"),
                        data.to_vec(),
                    );
                    Artifact {
                        path: (*path).into(),
                        sha256: sha,
                        bytes: data.len() as u64,
                        executable: *executable,
                        transport: None,
                    }
                })
                .collect();
            let metadata = serde_json::to_string(&Publication {
                schema_version: 1,
                repository: "o/r".into(),
                commit: commit.into(),
                source_inputs_sha256: "1".repeat(64),
                manifest_path: "demo.json".into(),
                manifest_sha256: hash(manifest),
                platform: "portable".into(),
                sequence,
                expires_unix: now().unwrap() + 3600,
                artifacts,
                provenance: None,
            })
            .unwrap();
            let mut signature = b"Ed12345678".to_vec();
            signature.extend(self.key.sign(metadata.as_bytes()).to_bytes());
            let envelope = Envelope {
                metadata,
                signature: format!("untrusted comment: fixture\n{}", STANDARD.encode(signature)),
            };
            self.files.insert(
                format!("/o/r/demo-publications/{commit}/network/portable.json"),
                serde_json::to_vec(&envelope).unwrap(),
            );
            self.files.insert(
                "/o/r/demo-publications/latest/demo.json".into(),
                serde_json::to_vec(&envelope).unwrap(),
            );
            self.files
                .insert(format!("/o/r/{commit}/demo.json"), manifest.to_vec());
            self.files.insert(
                "/repos/o/r/commits?sha=main&per_page=1".into(),
                serde_json::to_vec(&json!([{"sha":commit}])).unwrap(),
            );
        }
    }

    async fn serve_snapshot(
        publisher: Publisher,
    ) -> (
        Arc<Mutex<Publisher>>,
        Arc<Mutex<Vec<String>>>,
        String,
        tokio::task::JoinHandle<()>,
    ) {
        let state = Arc::new(Mutex::new(publisher));
        let requests = Arc::new(Mutex::new(Vec::<String>::new()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let data = Arc::clone(&state);
        let seen = Arc::clone(&requests);
        let server = tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = vec![];
                loop {
                    let mut buf = [0; 1024];
                    let n = stream.read(&mut buf).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    request.extend_from_slice(&buf[..n]);
                    if request.windows(4).any(|b| b == b"\r\n\r\n") {
                        break;
                    }
                }
                let text = String::from_utf8(request).unwrap();
                let path = text.split_whitespace().nth(1).unwrap().to_owned();
                seen.lock().unwrap().push(path.clone());
                let body = data.lock().unwrap().files.get(&path).cloned();
                let status = if body.is_some() {
                    "200 OK"
                } else {
                    "404 Not Found"
                };
                let body = body.unwrap_or_default();
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(head.as_bytes()).await.unwrap();
                stream.write_all(&body).await.unwrap();
            }
        });
        (state, requests, base, server)
    }
    pub(super) async fn serve_mirror(
        base: &Path,
        p: &Publication,
        envelope: &Envelope,
    ) -> (String, Arc<Mutex<Vec<String>>>, tokio::task::JoinHandle<()>) {
        let mut files = BTreeMap::new();
        let repo = &p.repository;
        files.insert(
            format!("/{repo}/demo-publications/latest/{}", p.manifest_path),
            serde_json::to_vec(envelope).unwrap(),
        );
        files.insert(
            format!("/{repo}/{}/{}", p.commit, p.manifest_path),
            fs::read(base.join(&p.manifest_path)).unwrap(),
        );
        for a in &p.artifacts {
            files.insert(
                format!("/{repo}/demo-publications/objects/{}", a.sha256),
                fs::read(base.join(&a.path)).unwrap(),
            );
        }
        let (_, requests, url, server) = serve_snapshot(Publisher {
            key: SigningKey::from_bytes(&[12; 32]),
            files,
        })
        .await;
        (url, requests, server)
    }

    #[tokio::test]
    async fn github_snapshot_cache_real_source_update_and_failed_upgrade_are_atomic() {
        tls();
        let key = SigningKey::from_bytes(&[91; 32]);
        let mut packet = b"Ed12345678".to_vec();
        packet.extend(key.verifying_key().as_bytes());
        let root_key = format!("untrusted comment: fixture\n{}", STANDARD.encode(packet));
        let source = tempfile::tempdir().unwrap();
        let source_file = source.path().join("app.js");
        fs::write(&source_file, "document.title = 'first real source';").unwrap();
        let first = "a".repeat(64);
        let second = "b".repeat(64);
        let missing = "c".repeat(64);
        let mut publisher = Publisher {
            key,
            files: BTreeMap::new(),
        };
        publisher.snapshot(&first, &fs::read(&source_file).unwrap(), 1);
        let (state, requests, base, server) = serve_snapshot(publisher).await;
        let transport = SnapshotTransport {
            interactive: false,
            client: reqwest::Client::builder().no_proxy().build().unwrap(),
            api: &base,
            raw: &base,
            key: &root_key,
        };
        let storage = tempfile::tempdir().unwrap();
        let root = storage.path().join("demos");
        private_dir(&root).unwrap();
        let input = "github:o/r@main:demo.json";
        let original = prepare_with(
            &root,
            "github:o/r@published:demo.json",
            true,
            LIMIT,
            &transport,
        )
        .await
        .unwrap();
        let pointer = root.join("network/active");
        let first_version = fs::read(&pointer).unwrap();
        let version_tree = root
            .join("network/versions")
            .join(std::str::from_utf8(&first_version).unwrap());
        assert!(!version_tree.join("runtime").exists());
        assert!(!version_tree.join("files/bin").exists());
        let objects = || {
            requests
                .lock()
                .unwrap()
                .iter()
                .filter(|p| p.contains("/objects/"))
                .count()
        };
        let downloads = objects();
        let repeated = prepare_with(&root, input, true, LIMIT, &transport)
            .await
            .unwrap();
        assert_eq!(repeated["cache"], "verified");
        assert_eq!(downloads, objects());
        let old_tree = root
            .join("network/versions")
            .join(original["version"].as_str().unwrap());
        let case = root.join("network/sessions/retained-case");
        private_dir(&case).unwrap();
        fs::write(
            case.join("case.json"),
            b"original task and private principal",
        )
        .unwrap();
        // Change an actual frontend source file, not just its manifest.
        fs::write(&source_file, "document.title = 'updated real source';").unwrap();
        state
            .lock()
            .unwrap()
            .snapshot(&second, &fs::read(&source_file).unwrap(), 2);
        let updated = prepare_with(&root, input, true, LIMIT, &transport)
            .await
            .unwrap();
        assert_eq!(updated["commit"], second);
        assert_ne!(first_version, fs::read(&pointer).unwrap());
        assert_eq!(
            objects(),
            downloads + 1,
            "unchanged native/config bytes must be shared"
        );
        assert_eq!(
            fs::read(old_tree.join("files/web/app.js")).unwrap(),
            b"document.title = 'first real source';"
        );
        assert_eq!(
            fs::read(case.join("case.json")).unwrap(),
            b"original task and private principal"
        );
        let active = fs::read(&pointer).unwrap();
        state.lock().unwrap().files.insert(
            "/repos/o/r/commits?sha=main&per_page=1".into(),
            serde_json::to_vec(&json!([{"sha":missing}])).unwrap(),
        );
        let protocol_manifest =
            state.lock().unwrap().files[&format!("/o/r/{second}/demo.json")].clone();
        state
            .lock()
            .unwrap()
            .files
            .insert(format!("/o/r/{missing}/demo.json"), protocol_manifest);
        let error = prepare_with(&root, input, true, LIMIT, &transport)
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains("artifacts not yet available"),
            "{error}"
        );
        assert_eq!(active, fs::read(&pointer).unwrap());
        state
            .lock()
            .unwrap()
            .snapshot(&missing, b"new source with unavailable object", 3);
        state.lock().unwrap().files.remove(&format!(
            "/o/r/demo-publications/objects/{}",
            hash(b"new source with unavailable object")
        ));
        assert!(
            prepare_with(&root, input, true, LIMIT, &transport)
                .await
                .is_err()
        );
        assert_eq!(active, fs::read(&pointer).unwrap());
        state
            .lock()
            .unwrap()
            .snapshot(&first, b"document.title = 'first real source';", 1);
        assert!(
            prepare_with(&root, input, true, LIMIT, &transport)
                .await
                .unwrap_err()
                .to_string()
                .contains("rollback")
        );
        assert_eq!(active, fs::read(&pointer).unwrap());
        let concurrent = "d".repeat(64);
        state
            .lock()
            .unwrap()
            .snapshot(&concurrent, b"document.title = 'concurrent update';", 4);
        let (left, right) = tokio::join!(
            prepare_with(&root, input, true, LIMIT, &transport),
            prepare_with(&root, input, true, LIMIT, &transport)
        );
        assert!(left.is_ok() || right.is_ok());
        for result in [&left, &right] {
            if let Err(error) = result {
                assert!(error.to_string().contains("another prepare is active"));
            }
        }
        let current: Installation = serde_json::from_slice(
            &fs::read(
                root.join("network/versions")
                    .join(String::from_utf8(fs::read(&pointer).unwrap()).unwrap())
                    .join("installation.json"),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(current.commit, concurrent);
        validate_tree_with(
            &root
                .join("network/versions")
                .join(String::from_utf8(fs::read(&pointer).unwrap()).unwrap()),
            &current,
            &root_key,
        )
        .unwrap();
        let installed: Installation =
            serde_json::from_slice(&fs::read(old_tree.join("installation.json")).unwrap()).unwrap();
        validate_tree_with(&old_tree, &installed, &root_key).unwrap();
        let identity = hash(installed.envelope.metadata.as_bytes());
        check_identity(&root.join("network"), &identity, &installed).unwrap();
        assert!(check_identity(&root.join("another"), &identity, &installed).is_err());
        assert!(check_identity(&root.join("network"), &"0".repeat(64), &installed).is_err());
        // Signed @published resolves independently. Branch references use the commits API.
        assert_eq!(
            requests
                .lock()
                .unwrap()
                .iter()
                .filter(|p| p.as_str() == "/o/r/demo-publications/latest/demo.json")
                .count(),
            1
        );
        assert_eq!(
            requests
                .lock()
                .unwrap()
                .iter()
                .filter(|p| p.starts_with("/repos/"))
                .count(),
            7
        );
        server.abort();
    }

    #[test]
    fn gzip_bombs_corruption_and_native_shell_substitution_preserve_previous_bytes() {
        let root = tempfile::tempdir().unwrap();
        let packed = root.path().join("packed");
        let dest = root.path().join("active-object");
        fs::write(&dest, b"previous verified bytes").unwrap();
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        encoder.write_all(&vec![b'x'; 1024 * 1024]).unwrap();
        fs::write(&packed, encoder.finish().unwrap()).unwrap();
        let mut artifact = Artifact {
            path: "bin/worker".into(),
            sha256: hash(b"x"),
            bytes: 1,
            executable: true,
            transport: None,
        };
        assert!(unpack_gzip(&packed, &dest, &artifact).is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"previous verified bytes");
        artifact.bytes = 1024 * 1024;
        assert!(unpack_gzip(&packed, &dest, &artifact).is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"previous verified bytes");
        artifact.sha256 = hash(&vec![b'x'; 1024 * 1024]);
        unpack_gzip(&packed, &dest, &artifact).unwrap();
        assert_eq!(digest(&dest).unwrap(), artifact.sha256);
        fs::write(&dest, b"#!/bin/sh\necho bypass").unwrap();
        assert!(native_executable(&dest).is_err());
    }
}
