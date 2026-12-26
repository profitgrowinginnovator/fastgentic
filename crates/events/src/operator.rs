//! One operator-selected policy for a resident workspace and its event consumers.
//! No application payload or browser input selects the directory.
use crate::{Error, Result};
use fastgentic_policy::{AccessPolicy, Profile};
use std::{fs::File, io::Read, path::Path, sync::Arc};

fn outside(dir: &Path, roots: &[&Path]) -> Result<()> {
    if !dir.is_absolute() || !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) || roots.is_empty() {
        return Err(Error::Denied);
    }
    let canonical = dir.canonicalize().map_err(|_| Error::Denied)?;
    for root in roots {
        let root = root.canonicalize().map_err(|_| Error::Denied)?;
        if canonical.starts_with(&root) || root.starts_with(&canonical) {
            return Err(Error::Denied);
        }
    }
    Ok(())
}

// Resolve grants relative to the same deployment copy used by ResidentHost.
// A read-only preopen can disclose evidence just as a writable one can change it.
fn isolate_mounts(profile: &Profile, floor: Option<&Path>, deployment: &Path) -> Result<()> {
    let mut bytes = Vec::new();
    File::open(deployment)
        .map_err(|_| Error::Denied)?
        .take(1_048_577)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Denied)?;
    if bytes.len() > 1_048_576 {
        return Err(Error::Denied);
    }
    let data: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| Error::Denied)?;
    let base = deployment.parent().ok_or(Error::Denied)?;
    let routes = data["routes"]
        .as_object()
        .filter(|r| r.len() <= 64)
        .ok_or(Error::Denied)?;
    for route in routes.values() {
        let Some(files) = route.get("files") else {
            continue;
        };
        for file in files
            .as_array()
            .filter(|f| f.len() <= 8)
            .ok_or(Error::Denied)?
        {
            let mount = base.join(file["path"].as_str().ok_or(Error::Denied)?);
            if let Some(dir) = floor {
                outside(dir, &[&mount])?;
            }
            if let Some(store) = profile.evidence_root() {
                outside(store, &[&mount])?;
            }
        }
    }
    Ok(())
}

pub fn unpinned_batch(profile: Profile, deployment: &Path) -> Result<Arc<dyn AccessPolicy>> {
    if let Some(store) = profile.evidence_root() {
        let path = deployment.canonicalize().map_err(|_| Error::Denied)?;
        outside(store, &[path.parent().ok_or(Error::Denied)?])?;
        isolate_mounts(&profile, None, deployment)?;
    }
    profile.open().map_err(|_| Error::Denied)
}

pub fn pinned_batch(
    profile: Profile,
    dir: &Path,
    deployment: &Path,
) -> Result<Arc<dyn AccessPolicy>> {
    let path = deployment.canonicalize().map_err(|_| Error::Denied)?;
    let roots = [path.parent().ok_or(Error::Denied)?];
    outside(dir, &roots)?;
    if let Some(store) = profile.evidence_root() {
        outside(store, &roots)?;
    }
    isolate_mounts(&profile, Some(dir), deployment)?;
    profile.open_pinned(dir).map_err(|_| Error::Denied)
}

pub fn pinned_workspace(
    dir: &Path,
    workspace: &Path,
    web: &Path,
    deployment: &Path,
) -> Result<Arc<dyn AccessPolicy>> {
    outside(dir, &[workspace, web])?;
    let path = dir.join("authorization.json");
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(Error::Denied);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|_| Error::Denied)?
        .take(262145)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Denied)?;
    if bytes.len() > 262144 {
        return Err(Error::Denied);
    }
    let profile: Profile = serde_json::from_slice(&bytes).map_err(|_| Error::Denied)?;
    if let Some(store) = profile.evidence_root() {
        outside(store, &[workspace, web])?;
    }
    isolate_mounts(&profile, Some(dir), deployment)?;
    profile.open_pinned(dir).map_err(|_| Error::Denied)
}
