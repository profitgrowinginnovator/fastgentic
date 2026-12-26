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
    profile.open_pinned(dir).map_err(|_| Error::Denied)
}

pub fn pinned_workspace(dir: &Path, workspace: &Path, web: &Path) -> Result<Arc<dyn AccessPolicy>> {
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
    profile.open_pinned(dir).map_err(|_| Error::Denied)
}
