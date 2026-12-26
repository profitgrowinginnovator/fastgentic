//! Operator-owned policy selection outside the replaceable application image.
use super::*;
use serde::Serialize;
use std::{
    fs::{self, File, OpenOptions},
    io::Read,
    path::Path,
};

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Selection {
    schema: u32,
    public_key: String,
    revision: u64,
    digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evidence_root_sha256: Option<String>,
}

impl Selection {
    fn from_engine(engine: &Engine) -> Result<Self, Invalid> {
        let active = engine.active.read().map_err(|_| Invalid)?;
        Ok(Self {
            schema: 1,
            public_key: hex::encode(engine.root.to_bytes()),
            revision: active.revision,
            digest: active.pin.clone(),
            evidence_root_sha256: engine
                .evidence_root
                .as_ref()
                .map(|path| digest(path.as_os_str().as_encoded_bytes())),
        })
    }

    fn read(dir: &Path) -> Result<Self, Invalid> {
        let file = dir.join("current.json");
        if !file.symlink_metadata().map_err(|_| Invalid)?.is_file() {
            return Err(Invalid);
        }
        let mut bytes = Vec::new();
        File::open(file)
            .map_err(|_| Invalid)?
            .take(1025)
            .read_to_end(&mut bytes)
            .map_err(|_| Invalid)?;
        if bytes.len() > 1024 {
            return Err(Invalid);
        }
        let selected: Self = serde_json::from_slice(&bytes).map_err(|_| Invalid)?;
        if selected.schema != 1
            || selected.revision == 0
            || !hash(&selected.digest)
            || selected
                .evidence_root_sha256
                .as_ref()
                .is_some_and(|v| !hash(v))
            || key(&selected.public_key).is_none()
        {
            return Err(Invalid);
        }
        Ok(selected)
    }
}

impl Profile {
    /// Stage exact signed evidence under the same lock used for policy rotation.
    pub fn stage_evidence(
        self,
        dir: &Path,
        check: &Check,
        original: &Path,
        extraction: &Path,
    ) -> Result<(), Invalid> {
        let (_lock, engine) = self.selected_engine(dir)?;
        engine.stage_files(check, original, extraction)
    }

    pub(super) fn selected_engine(self, dir: &Path) -> Result<(File, Engine), Invalid> {
        if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Err(Invalid);
        }
        let path = dir.join("install.lock");
        if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return Err(Invalid);
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|_| Invalid)?;
        lock.try_lock().map_err(|_| Invalid)?;
        let engine = self.engine()?;
        if Selection::read(dir)? != Selection::from_engine(&engine)? {
            return Err(Invalid);
        }
        Ok((lock, engine))
    }

    /// Startup is read-only. Even a newer package needs independent operator selection.
    pub fn open_pinned(self, dir: &Path) -> Result<Arc<dyn AccessPolicy>, Invalid> {
        let engine = self.engine()?;
        if Selection::read(dir)? != Selection::from_engine(&engine)? {
            return Err(Invalid);
        }
        Ok(Arc::new(engine))
    }

    /// The operator supplies a trusted profile and creates the state directory separately.
    /// Expected revision zero is only for the first installation.
    pub fn install_floor(self, dir: &Path, expected: u64) -> Result<u64, Invalid> {
        let candidate = Selection::from_engine(&self.engine()?)?;
        if !dir.symlink_metadata().map_err(|_| Invalid)?.is_dir() || candidate.revision <= expected
        {
            return Err(Invalid);
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("install.lock"))
            .map_err(|_| Invalid)?;
        lock.try_lock().map_err(|_| Invalid)?;
        let current = dir.join("current.json");
        if expected == 0 {
            if current.try_exists().map_err(|_| Invalid)? {
                return Err(Invalid);
            }
        } else {
            let prior = Selection::read(dir)?;
            if prior.public_key != candidate.public_key || prior.revision != expected {
                return Err(Invalid);
            }
        }
        // A partial file is never authoritative. Only the lock holder can replace it.
        let stage = dir.join("install.partial");
        if stage.try_exists().map_err(|_| Invalid)? {
            fs::remove_file(&stage).map_err(|_| Invalid)?;
        }
        let mut file = File::create_new(&stage).map_err(|_| Invalid)?;
        serde_json::to_writer(&mut file, &candidate).map_err(|_| Invalid)?;
        file.sync_all().map_err(|_| Invalid)?;
        drop(file);
        fs::rename(stage, current).map_err(|_| Invalid)?;
        #[cfg(unix)]
        File::open(dir)
            .and_then(|d| d.sync_all())
            .map_err(|_| Invalid)?;
        Ok(candidate.revision)
    }
}
