//! An operator-approved application index and immutable signed release objects.
use fastgentic_kernel::{Kernel, artifact::Manifest};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

const MAX_VERSIONS: usize = 16;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    schema: u32,
    state_schema_version: u32,
    revision: u64,
    routes: BTreeMap<String, Selection>,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Selection {
    active: String,
    retained: BTreeSet<String>,
    release_digests: BTreeMap<String, String>,
}

#[derive(Default)]
struct Current {
    revision: u64,
    digest: String,
    retained: BTreeMap<String, BTreeSet<String>>,
    release_digests: BTreeMap<String, BTreeMap<String, String>>,
    rejected: Option<(String, Instant)>,
    retained_bytes: usize,
}

pub(super) struct Registry {
    directory: PathBuf,
    baselines: BTreeMap<String, Manifest>,
    current: Mutex<Current>,
}

impl Registry {
    pub(super) fn new(directory: PathBuf, baselines: BTreeMap<String, Manifest>) -> Self {
        Self {
            directory,
            baselines,
            current: Mutex::new(Current::default()),
        }
    }

    pub(super) async fn refresh(&self, kernel: &Kernel, audit: bool) -> Result<(), String> {
        let Ok(mut current) = self.current.try_lock() else {
            return Ok(());
        };
        let bytes = approved_index(&self.directory)?;
        let digest = fastgentic_kernel::artifact::digest(&bytes);
        if current.rejected.as_ref().is_some_and(|(rejected, at)| {
            rejected == &digest && at.elapsed() < Duration::from_secs(2)
        }) {
            return Ok(());
        }
        let result = self.apply(kernel, &mut current, &bytes, audit).await;
        if result.is_err() {
            current.rejected = Some((digest, Instant::now()));
        }
        result
    }

    pub(super) async fn validate_update(
        &self,
        kernel: &Kernel,
        expected_revision: u64,
        candidate: &[u8],
    ) -> Result<u64, String> {
        let mut current = self.current.lock().await;
        if current.revision != expected_revision {
            return Err("application registry revision conflict".into());
        }
        let next = expected_revision
            .checked_add(1)
            .ok_or("application index revision exhausted")?;
        let snapshot: Snapshot =
            serde_json::from_slice(candidate).map_err(|_| "invalid application index")?;
        if snapshot.revision != next {
            return Err("application index must advance by one revision".into());
        }
        self.apply(kernel, &mut current, candidate, false).await?;
        Ok(next)
    }

    async fn apply(
        &self,
        kernel: &Kernel,
        current: &mut Current,
        bytes: &[u8],
        audit: bool,
    ) -> Result<(), String> {
        let digest = fastgentic_kernel::artifact::digest(bytes);
        if digest == current.digest {
            return Ok(());
        }
        let snapshot: Snapshot =
            serde_json::from_slice(bytes).map_err(|_| "invalid application index")?;
        if snapshot.schema != 1
            || snapshot.state_schema_version != fastgentic_contracts::health::STATE_SCHEMA_VERSION
            || snapshot.revision <= current.revision
            || snapshot.routes.len() > self.baselines.len()
            || current
                .retained
                .keys()
                .any(|route| !snapshot.routes.contains_key(route))
        {
            return Err("invalid application index revision".into());
        }

        for (route, selection) in &snapshot.routes {
            let baseline = self
                .baselines
                .get(route)
                .ok_or("unknown application route")?;
            if self.baselines.iter().any(|(peer, manifest)| {
                manifest.tenant == baseline.tenant
                    && manifest.sha256 == baseline.sha256
                    && snapshot.routes.get(peer).is_none_or(|other| {
                        other.active != selection.active || other.retained != selection.retained
                    })
            }) {
                return Err("all routes from one application must activate together".into());
            }
        }

        let mut changes = Vec::new();
        let mut prepared = Vec::new();
        let mut retained_bytes = current.retained_bytes;
        let mut retain = BTreeMap::new();
        let mut release_digests = BTreeMap::new();
        for (route, selection) in snapshot.routes {
            let baseline = self
                .baselines
                .get(&route)
                .ok_or("unknown application route")?;
            let retained = selection.retained;
            let hashes = selection.release_digests;
            if retained.len() > MAX_VERSIONS
                || !retained.contains(&selection.active)
                || !retained.contains(&baseline.sha256)
                || current
                    .retained
                    .get(&route)
                    .is_some_and(|prior| !prior.is_subset(&retained))
                || retained.iter().any(|digest| !valid_digest(digest))
                || hashes.len() + 1 != retained.len()
                || hashes.iter().any(|(artifact, envelope)| {
                    artifact == &baseline.sha256
                        || !retained.contains(artifact)
                        || !valid_digest(envelope)
                })
                || current.release_digests.get(&route).is_some_and(|prior| {
                    prior
                        .iter()
                        .any(|(artifact, envelope)| hashes.get(artifact) != Some(envelope))
                })
            {
                return Err("invalid application retention".into());
            }
            for expected in &retained {
                if expected == &baseline.sha256
                    || current
                        .retained
                        .get(&route)
                        .is_some_and(|prior| prior.contains(expected))
                {
                    continue;
                }
                let directory = self.directory.join("objects").join(expected);
                let component = read(&directory.join("application.wasm"), 32 * 1024 * 1024)?;
                retained_bytes += component.len();
                if retained_bytes > 128 * 1024 * 1024 {
                    return Err("application registry exceeds activation budget".into());
                }
                if fastgentic_kernel::artifact::digest(&component) != *expected {
                    return Err("application registry digest mismatch".into());
                }
                let route_key = fastgentic_kernel::artifact::digest(route.as_bytes());
                let envelope_digest = &hashes[expected];
                let release = read(
                    &directory.join(format!("{route_key}-{envelope_digest}.json")),
                    65_536,
                )?;
                if fastgentic_kernel::artifact::digest(&release) != *envelope_digest {
                    return Err("application release envelope digest mismatch".into());
                }
                if current.revision == 0 && expected != &selection.active {
                    let (_, trusted) = kernel
                        .inspect_application_metadata(&component, &release)
                        .await
                        .map_err(|error| error.to_string())?;
                    if !trusted {
                        continue;
                    }
                }
                prepared.push(
                    kernel
                        .stage_application_in_batch(
                            route.clone(),
                            component,
                            release,
                            baseline,
                            &prepared,
                        )
                        .await
                        .map_err(|error| error.to_string())?,
                );
            }
            changes.push((route.clone(), baseline.clone(), selection.active));
            release_digests.insert(route.clone(), hashes);
            retain.insert(route, retained);
        }
        kernel
            .activate_applications(&changes, prepared)
            .await
            .map_err(|error| error.to_string())?;
        *current = Current {
            revision: snapshot.revision,
            digest,
            retained: retain,
            release_digests,
            rejected: None,
            retained_bytes,
        };
        if audit {
            eprintln!(
                "{}",
                serde_json::json!({
                    "event": "application-registry-activated",
                    "revision": snapshot.revision,
                    "routes": changes.len()
                })
            );
        }
        Ok(())
    }
}

fn valid_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn approved_index(directory: &Path) -> Result<Vec<u8>, String> {
    let approvals = directory.join("approved");
    let files = match std::fs::read_dir(&approvals) {
        Ok(files) => files,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return read(&directory.join("active.json"), 65_536);
        }
        Err(_) => return Err("cannot read application activation history".into()),
    };
    let mut latest = None;
    for (count, file) in files.enumerate() {
        if count >= 256 {
            return Err("application activation history exceeds limit".into());
        }
        let file = file.map_err(|_| "cannot read application activation record")?;
        let name = file.file_name();
        let Some(revision) = name
            .to_str()
            .and_then(|name| name.strip_suffix(".json"))
            .filter(|name| name.len() == 20 && name.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|name| name.parse::<u64>().ok())
        else {
            continue;
        };
        if !file
            .file_type()
            .map_err(|_| "invalid application activation record")?
            .is_file()
        {
            return Err("invalid application activation record".into());
        }
        if latest.as_ref().is_none_or(|(prior, _)| revision > *prior) {
            latest = Some((revision, file.path()));
        }
    }
    if let Some((revision, path)) = latest {
        let bytes = read(&path, 65_536)?;
        let snapshot: Snapshot =
            serde_json::from_slice(&bytes).map_err(|_| "invalid approved application index")?;
        if snapshot.revision != revision {
            return Err("application approval revision mismatch".into());
        }
        Ok(bytes)
    } else {
        read(&directory.join("active.json"), 65_536)
    }
}

fn read(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    #[cfg(unix)]
    let file = {
        use rustix::fs::{Mode, OFlags, open};
        let descriptor = open(
            path,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| "cannot open application registry file")?;
        std::fs::File::from(descriptor)
    };
    #[cfg(not(unix))]
    let file = {
        if !path
            .symlink_metadata()
            .is_ok_and(|metadata| metadata.is_file())
        {
            return Err("invalid application registry file".into());
        }
        std::fs::File::open(path).map_err(|_| "cannot open application registry file")?
    };
    if !file
        .metadata()
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() <= limit)
    {
        return Err("invalid application registry file".into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read application registry file")?;
    if bytes.len() as u64 > limit {
        return Err("application registry file exceeds limit".into());
    }
    Ok(bytes)
}
