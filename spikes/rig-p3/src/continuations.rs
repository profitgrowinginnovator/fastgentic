//! Native-only versioned continuation custody. Public references contain no Rig
//! state. Every lookup reauthorizes; consuming a handle is atomic and permanent.
#[cfg(all(unix, feature = "decision-models"))]
const ADAPTER_FORMAT: &str = "rig-0.47.2@1";
#[cfg(all(unix, not(feature = "decision-models")))]
const ADAPTER_FORMAT: &str = "rig-0.44.0@1";
#[cfg(unix)]
use fastgentic_provider_contracts::model::Provider;
use fastgentic_provider_contracts::{
    Scope,
    model::{Capability, Grant, ModelError, Profile, protocol::ContinuationReference},
};
#[cfg(unix)]
use rig_core::serde::Deserialize;
use rig_core::serde::{Serialize, de::DeserializeOwned};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
#[cfg(unix)]
const LIMIT: usize = 65536;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Denied,
    Unavailable,
    Conflict,
    Corrupt,
    Exhausted,
    Unsupported,
    CommitUncertain,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "continuation rejected: {self:?}")
    }
}
impl std::error::Error for Error {}
#[cfg(unix)]
#[derive(Serialize, Deserialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
struct Entry<T> {
    schema_version: u32,
    adapter_format: String,
    actor: String,
    scope: Scope,
    profile: String,
    provider: Provider,
    model: String,
    endpoint_binding: String,
    expires_unix_ms: u64,
    payload: T,
}
pub struct Store {
    #[cfg(unix)]
    root: std::fs::File,
    _private: (),
}
fn now() -> Result<u64, Error> {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Error::Unavailable)?
            .as_millis(),
    )
    .map_err(|_| Error::Unavailable)
}
fn authorize(profile: &Profile, authority: (&Grant, &str, &Scope)) -> Result<(), Error> {
    profile
        .authorize(
            authority.0,
            authority.1,
            authority.2,
            Capability::Continuations,
        )
        .map_err(|_| Error::Denied)
}
impl Store {
    /// Root must already be a private, operator-owned directory. No fallback to
    /// a temporary/plain public directory occurs on unsupported platforms.
    pub fn open(path: &Path) -> Result<Self, Error> {
        #[cfg(unix)]
        {
            use rustix::fs::{Mode, OFlags};
            let fd = rustix::fs::open(
                path,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|_| Error::Denied)?;
            let root = std::fs::File::from(fd);
            private(&root, true)?;
            Ok(Self { root, _private: () })
        }
        #[cfg(not(unix))]
        {
            let _ = path;
            Err(Error::Unsupported)
        }
    }
    pub fn put<T: Serialize>(
        &self,
        profile: &Profile,
        authority: (&Grant, &str, &Scope),
        payload: T,
        ttl_ms: u32,
    ) -> Result<ContinuationReference, Error> {
        authorize(profile, authority)?;
        if !(1000..=300_000).contains(&ttl_ms) {
            return Err(Error::Denied);
        }
        #[cfg(unix)]
        {
            let _lock = self.lock()?;
            self.capacity(profile, authority.1)?;
            let expires_unix_ms = now()?
                .checked_add(u64::from(ttl_ms))
                .ok_or(Error::Exhausted)?;
            let entry = Entry {
                schema_version: 1,
                adapter_format: ADAPTER_FORMAT.into(),
                actor: authority.1.into(),
                scope: profile.scope.clone(),
                profile: profile.name.clone(),
                provider: profile.provider,
                model: profile.model.clone(),
                endpoint_binding: profile.endpoint_binding.clone(),
                expires_unix_ms,
                payload,
            };
            let bytes = zeroize::Zeroizing::new(
                rig_core::serde_json::to_vec(&entry).map_err(|_| Error::Corrupt)?,
            );
            if bytes.len() > LIMIT {
                return Err(Error::Exhausted);
            }
            let mut random = [0; 32];
            getrandom::fill(&mut random).map_err(|_| Error::Unavailable)?;
            let handle = hex::encode(random);
            let mut file = self.create(&format!("{handle}.json"))?;
            use std::io::Write;
            file.write_all(&bytes)
                .and_then(|()| file.sync_all())
                .and_then(|()| self.root.sync_all())
                .map_err(|_| Error::CommitUncertain)?;
            Ok(ContinuationReference {
                schema_version: 1,
                handle,
                scope: profile.scope.clone(),
                profile: profile.name.clone(),
                expires_unix_ms,
            })
        }
        #[cfg(not(unix))]
        {
            let _ = (payload, ttl_ms);
            Err(Error::Unsupported)
        }
    }
    /// The native validator checks pending IDs/result shapes before consumption.
    /// Invalid or foreign input never claims someone else's handle. Once claimed,
    /// an outage is not permission to resubmit the same provider turn.
    pub fn consume<T: DeserializeOwned>(
        &self,
        profile: &Profile,
        authority: (&Grant, &str, &Scope),
        reference: &ContinuationReference,
        validate: impl FnOnce(&T) -> Result<(), ModelError>,
    ) -> Result<T, Error> {
        authorize(profile, authority)?;
        reference
            .validate_binding(&profile.scope, &profile.name, now()?)
            .map_err(|_| Error::Denied)?;
        #[cfg(unix)]
        {
            use rustix::fs::{Mode, OFlags};
            use std::io::Read;
            let _lock = self.lock()?;
            let fd = rustix::fs::openat(
                &self.root,
                format!("{}.json", reference.handle),
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
                Mode::empty(),
            )
            .map_err(|_| Error::Denied)?;
            let file = std::fs::File::from(fd);
            private(&file, false)?;
            if file.metadata().map_err(|_| Error::Unavailable)?.len() > LIMIT as u64 {
                return Err(Error::Exhausted);
            }
            let mut bytes = zeroize::Zeroizing::new(Vec::new());
            file.take(LIMIT as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| Error::Unavailable)?;
            if bytes.len() > LIMIT {
                return Err(Error::Exhausted);
            }
            let entry: Entry<T> =
                rig_core::serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
            if entry.schema_version != 1
                || entry.adapter_format != ADAPTER_FORMAT
                || entry.actor != authority.1
                || entry.scope != profile.scope
                || entry.profile != profile.name
                || entry.provider != profile.provider
                || entry.model != profile.model
                || entry.endpoint_binding != profile.endpoint_binding
                || entry.expires_unix_ms != reference.expires_unix_ms
                || entry.expires_unix_ms <= now()?
            {
                return Err(Error::Denied);
            }
            validate(&entry.payload).map_err(|_| Error::Denied)?;
            let claim = self.create(&format!("{}.claim", reference.handle))?;
            claim
                .sync_all()
                .and_then(|()| self.root.sync_all())
                .map_err(|_| Error::CommitUncertain)?;
            Ok(entry.payload)
        }
        #[cfg(not(unix))]
        {
            let _ = (reference, validate);
            Err(Error::Unsupported)
        }
    }
    /// Check private storage before starting a charged provider operation.
    pub fn admit(&self, profile: &Profile, authority: (&Grant, &str, &Scope)) -> Result<(), Error> {
        authorize(profile, authority)?;
        #[cfg(unix)]
        {
            let _lock = self.lock()?;
            self.capacity(profile, authority.1)
        }
        #[cfg(not(unix))]
        {
            Err(Error::Unsupported)
        }
    }
    #[cfg(unix)]
    fn capacity(&self, profile: &Profile, actor: &str) -> Result<(), Error> {
        use rustix::fs::{AtFlags, Mode, OFlags};
        use std::io::Read;
        let current = now()?;
        let mut directory =
            rustix::fs::Dir::read_from(&self.root).map_err(|_| Error::Unavailable)?;
        let mut count = 0;
        let mut visited = 0;
        while let Some(entry) = directory.read() {
            visited += 1;
            if visited > 1024 {
                return Err(Error::Exhausted);
            }
            let entry = entry.map_err(|_| Error::Unavailable)?;
            let bytes = entry.file_name().to_bytes();
            if !bytes.ends_with(b".json") {
                continue;
            }
            count += 1;
            if bytes.len() != 69
                || !bytes[..64]
                    .iter()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
            {
                continue;
            }
            let file = match rustix::fs::openat(
                &self.root,
                entry.file_name(),
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
                Mode::empty(),
            ) {
                Ok(fd) => std::fs::File::from(fd),
                Err(_) => continue,
            };
            if private(&file, false).is_err()
                || file.metadata().map_err(|_| Error::Unavailable)?.len() > LIMIT as u64
            {
                continue;
            }
            let mut data = zeroize::Zeroizing::new(Vec::new());
            if file.take(LIMIT as u64 + 1).read_to_end(&mut data).is_err() || data.len() > LIMIT {
                continue;
            }
            let Ok(record) =
                rig_core::serde_json::from_slice::<Entry<rig_core::serde_json::Value>>(&data)
            else {
                continue;
            };
            if record.schema_version != 1
                || record.adapter_format != ADAPTER_FORMAT
                || record.actor != actor
                || record.scope != profile.scope
                || record.profile != profile.name
                || record.expires_unix_ms > current
            {
                continue;
            }
            rustix::fs::unlinkat(&self.root, entry.file_name(), AtFlags::empty())
                .map_err(|_| Error::CommitUncertain)?;
            let handle = std::str::from_utf8(&bytes[..64]).map_err(|_| Error::Corrupt)?;
            match rustix::fs::unlinkat(&self.root, format!("{handle}.claim"), AtFlags::empty()) {
                Ok(()) => {}
                Err(error) if error == rustix::io::Errno::NOENT => {}
                Err(_) => return Err(Error::CommitUncertain),
            }
            count -= 1;
        }
        self.root.sync_all().map_err(|_| Error::CommitUncertain)?;
        if count >= 256 {
            Err(Error::Exhausted)
        } else {
            Ok(())
        }
    }
    #[cfg(unix)]
    fn create(&self, name: &str) -> Result<std::fs::File, Error> {
        use rustix::fs::{Mode, OFlags};
        let fd = rustix::fs::openat(
            &self.root,
            name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )
        .map_err(|error| {
            if error == rustix::io::Errno::EXIST {
                Error::Conflict
            } else {
                Error::Unavailable
            }
        })?;
        let file = std::fs::File::from(fd);
        private(&file, false)?;
        Ok(file)
    }
    #[cfg(unix)]
    fn lock(&self) -> Result<std::fs::File, Error> {
        use rustix::fs::{FlockOperation, Mode, OFlags};
        private(&self.root, true)?;
        let fd = rustix::fs::openat(
            &self.root,
            "store.lock",
            OFlags::RDWR | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )
        .map_err(|_| Error::Unavailable)?;
        let file = std::fs::File::from(fd);
        private(&file, false)?;
        rustix::fs::flock(&file, FlockOperation::NonBlockingLockExclusive)
            .map_err(|_| Error::Conflict)?;
        Ok(file)
    }
}
#[cfg(unix)]
fn private(file: &std::fs::File, directory: bool) -> Result<(), Error> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let metadata = file.metadata().map_err(|_| Error::Unavailable)?;
    if metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.permissions().mode() & 0o077 != 0
        || if directory {
            !metadata.is_dir()
        } else {
            !metadata.is_file()
        }
    {
        return Err(Error::Denied);
    }
    Ok(())
}
