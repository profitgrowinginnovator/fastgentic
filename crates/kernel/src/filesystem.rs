//! Generic exclusive-filesystem bootstrap policy, not a database implementation.
use crate::artifact::LoadError;
use serde::{Deserialize, Serialize};
use std::{fs::File, path::PathBuf, sync::Arc};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileGrant {
    pub scope: String,
    pub path: PathBuf,
    pub guest_path: String,
    pub read_only: bool,
}
#[cfg(windows)]
mod windows;

pub(crate) struct OwnedFiles {
    pub grants: Vec<FileGrant>,
    _locks: Vec<File>,
}
pub(crate) fn acquire(
    grants: Vec<FileGrant>,
    transport: Option<&crate::ProviderTransport>,
) -> Result<Option<Arc<OwnedFiles>>, LoadError> {
    if grants.is_empty() {
        return Ok(None);
    }
    if grants.len() > 8 {
        return Err(LoadError::Manifest);
    }
    let mut bindings = Vec::new();
    let mut locks = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    for mut grant in grants {
        let provider_file = grant.read_only
            && transport.is_some_and(|binding| binding.required_scopes.contains(&grant.scope));
        if (!grant.scope.starts_with("fs:") && !provider_file)
            || grant.scope.len() > 128
            || !grant.guest_path.starts_with('/')
            || grant.guest_path.contains("..")
            || !names.insert(grant.guest_path.clone())
        {
            return Err(LoadError::Manifest);
        }
        grant.path = grant.path.canonicalize().map_err(|_| LoadError::Resource)?;
        if !grant.path.is_dir() {
            return Err(LoadError::Resource);
        }
        // Hierarchical shared-ancestor/exclusive-leaf locks also exclude nested
        // preopens owned by another host. Nonblocking acquisition cannot deadlock.
        for ancestor in grant.path.ancestors().collect::<Vec<_>>().into_iter().rev() {
            #[cfg(windows)]
            windows::lock(ancestor, ancestor == grant.path, &mut locks)
                .map_err(|_| LoadError::Resource)?;
            #[cfg(not(windows))]
            {
                // Lock the directory itself so hosts with different temporary
                // directories still contend for the same filesystem object.
                let file = File::open(ancestor).map_err(|_| LoadError::Resource)?;
                if ancestor == grant.path {
                    file.try_lock().map_err(|_| LoadError::Resource)?;
                } else {
                    file.try_lock_shared().map_err(|_| LoadError::Resource)?;
                }
                locks.push(file);
            }
        }
        bindings.push(grant);
    }
    Ok(Some(Arc::new(OwnedFiles {
        grants: bindings,
        _locks: locks,
    })))
}
