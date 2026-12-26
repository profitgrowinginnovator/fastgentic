//! Additional constraints on signed permissions, never a source of authority.
use super::*;
use std::{fs::File, io::Read, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    request: String,
    original: String,
    extraction: String,
    #[serde(default, deserialize_with = "dispatch::required")]
    dispatch: Option<dispatch::Dispatch>,
}

#[derive(Clone, PartialEq)]
pub(super) struct Pair {
    original: String,
    extraction: String,
    dispatch: Option<dispatch::Dispatch>,
}

#[derive(Default)]
pub(super) struct Bindings(BTreeMap<String, Pair>);

impl<'de> Deserialize<'de> for Bindings {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let list = Vec::<Binding>::deserialize(d)?;
        let invalid = || serde::de::Error::custom("invalid evidence binding");
        if list.is_empty() {
            return Err(invalid());
        }
        let mut entries = BTreeMap::new();
        for b in list {
            if !hash(&b.request)
                || !hash(&b.original)
                || !hash(&b.extraction)
                || entries
                    .insert(
                        b.request,
                        Pair {
                            original: b.original,
                            extraction: b.extraction,
                            dispatch: b.dispatch,
                        },
                    )
                    .is_some()
            {
                return Err(invalid());
            }
        }
        Ok(Self(entries))
    }
}

impl Active {
    pub(super) fn valid_store(&self, root: Option<&Path>) -> bool {
        self.resources.values().all(|r| {
            r.evidence.0.is_empty()
                || (matches!(r.operation.as_str(), "invoke" | "consume" | "dispatch")
                    && (r.operation == "dispatch"
                        || r.evidence.0.values().all(|b| b.dispatch.is_none()))
                    && r.application.is_some()
                    && r.inputs.is_some()
                    && root.is_some_and(|p| p.is_absolute() && directory(p)))
        })
    }

    pub(super) fn evidence_for(&self, c: &Check, id: &str) -> Option<Option<Pair>> {
        let bindings = &self
            .resources
            .get(&(c.tenant.clone(), c.action.clone(), c.resource.clone()))?
            .evidence
            .0;
        if bindings.is_empty() {
            return Some(None);
        }
        if !valid(&c.execution) {
            return None;
        }
        let pair = bindings.get(id)?;
        let actor = self.actors.get(&(c.tenant.clone(), c.actor.clone()))?;
        if actor.kind == "agent" {
            let mut owner = c.clone();
            owner.actor.clone_from(&actor.delegator);
            if bindings.get(&request_digest(&owner))? != pair {
                return None;
            }
        }
        Some(Some(pair.clone()))
    }
}

fn directory(p: &Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| m.is_dir())
}

impl Pair {
    pub(super) fn matches_source(&self, original: &str, extraction: &str) -> bool {
        self.dispatch.is_none() && self.original == original && self.extraction == extraction
    }

    pub(super) fn verify(&self, root: &Path, tenant: &str, input_digest: &str) -> bool {
        let dir = root.join(digest(tenant.as_bytes()));
        if !directory(root)
            || !directory(&dir)
            || read_verified(&dir.join(&self.original), &self.original, 8 * 1024 * 1024).is_none()
        {
            return false;
        }
        let limit = if self.dispatch.is_some() {
            32768
        } else {
            8 * 1024 * 1024
        };
        let Some(data) = read_verified(&dir.join(&self.extraction), &self.extraction, limit) else {
            return false;
        };
        self.dispatch
            .as_ref()
            .is_none_or(|rule| rule.input_digest(&data).as_deref() == Some(input_digest))
    }
}

// The operator mounts an immutable tree. Only validated lowercase digests
// are joined below it. No path comes from a guest or an invocation.
fn read_verified(path: &Path, pin: &str, limit: u64) -> Option<Vec<u8>> {
    let metadata = path.symlink_metadata().ok()?;
    if !metadata.is_file() || !(1..=limit).contains(&metadata.len()) {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.nlink() != 1 {
            return None;
        }
    }
    let file = File::open(path).ok()?;
    let current = file.metadata().ok()?;
    if !current.is_file() || current.len() != metadata.len() {
        return None;
    }
    let mut data = Vec::with_capacity(metadata.len() as usize + 1);
    file.take(metadata.len() + 1).read_to_end(&mut data).ok()?;
    (data.len() as u64 == metadata.len() && digest(&data) == pin).then_some(data)
}

// Operator-only ingestion. The engine and guest mounts remain read-only.
impl Engine {
    pub(super) fn stage_files(
        &self,
        check: &Check,
        original: &Path,
        extraction: &Path,
    ) -> Result<(), Invalid> {
        let active = self.active.read().map_err(|_| Invalid)?;
        let id = request_digest(check);
        if !active.decide(check, &id).is_some_and(|d| d.0) {
            return Err(Invalid);
        }
        let pair = active.evidence_for(check, &id).flatten().ok_or(Invalid)?;
        let root = self.evidence_root.as_deref().ok_or(Invalid)?;
        let dir = root.join(digest(check.tenant.as_bytes()));
        if !directory(root) || !directory(&dir) {
            return Err(Invalid);
        }
        let source = read_verified(original, &pair.original, 8 * 1024 * 1024).ok_or(Invalid)?;
        let text = read_verified(
            extraction,
            &pair.extraction,
            if pair.dispatch.is_some() {
                32768
            } else {
                8 * 1024 * 1024
            },
        )
        .ok_or(Invalid)?;
        if pair
            .dispatch
            .as_ref()
            .is_some_and(|rule| rule.input_digest(&text).as_deref() != Some(&check.input_digest))
        {
            return Err(Invalid);
        }
        let files = [
            (&pair.original, source.as_slice()),
            (&pair.extraction, text.as_slice()),
        ];
        // Reject corrupt or linked destinations before publishing either object.
        for (pin, data) in files {
            let path = dir.join(pin);
            match path.symlink_metadata() {
                Ok(_) if read_verified(&path, pin, data.len() as u64).is_some() => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                _ => return Err(Invalid),
            }
        }
        for (pin, data) in files {
            let path = dir.join(pin);
            if path.symlink_metadata().is_ok() {
                continue;
            }
            let mut opts = std::fs::OpenOptions::new();
            opts.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut f = opts.open(path).map_err(|_| Invalid)?;
            f.write_all(data)
                .and_then(|_| f.sync_all())
                .map_err(|_| Invalid)?;
        }
        #[cfg(unix)]
        File::open(&dir)
            .and_then(|d| d.sync_all())
            .map_err(|_| Invalid)?;
        drop(active);
        self.simulate(check).then_some(()).ok_or(Invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn file_bounds_and_tenant_partition() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(digest(b"a"));
        fs::create_dir(&dir).unwrap();
        let source = b"source";
        let pin = digest(source);
        let file = dir.join(&pin);
        let pair = Pair {
            original: pin.clone(),
            extraction: pin.clone(),
            dispatch: None,
        };
        fs::write(&file, source).unwrap();
        assert!(pair.verify(root.path(), "a", ""));
        assert!(!pair.verify(root.path(), "b", ""));
        #[cfg(unix)]
        {
            let alias = dir.join("copy");
            fs::hard_link(&file, &alias).unwrap();
            assert!(!pair.verify(root.path(), "a", ""));
            fs::remove_file(alias).unwrap();
        }
        let empty = dir.join(digest(b""));
        fs::write(&empty, []).unwrap();
        assert!(read_verified(&empty, &digest(b""), 8 * 1024 * 1024).is_none());
        let large = vec![0; 8 * 1024 * 1024 + 1];
        fs::write(&file, &large).unwrap();
        assert!(read_verified(&file, &digest(&large), 8 * 1024 * 1024).is_none());
    }
}
