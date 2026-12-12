//! Descriptor-relative, owner-only Unix development files. No unsafe Rust.
use super::Error;
use rustix::fs::{Mode, OFlags};
use std::{
    fs::File,
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
pub(super) struct Directory(File);
fn checked(file: File, directory: bool, private: bool) -> Result<File, Error> {
    let metadata = file.metadata()?;
    if metadata.uid() != rustix::process::getuid().as_raw()
        || metadata.is_dir() != directory
        || (!directory && !metadata.is_file())
        || (!directory && metadata.nlink() != 1)
        || metadata.mode() & if private { 0o077 } else { 0o022 } != 0
    {
        return Err(Error::Denied);
    }
    Ok(file)
}
impl Directory {
    pub fn development(project: &Path) -> Result<(Self, bool), Error> {
        let directory = Self::project(project)?
            .child(".fastgentic")?
            .child("local-values")?;
        let ignored = {
            let _lock = directory.lock()?;
            match directory.read(".gitignore", 8192)? {
                Some(bytes) => std::str::from_utf8(&bytes)
                    .is_ok_and(|text| text.lines().any(|line| line == "*")),
                None => {
                    directory.replace(".gitignore", b"*\n!.gitignore\n")?;
                    true
                }
            }
        };
        Ok((directory, ignored))
    }
    pub fn read_env<T: serde::de::DeserializeOwned>(
        &self,
        name: &str,
    ) -> Result<std::collections::BTreeMap<String, T>, Error> {
        let Some(bytes) = self.read(name, 1024 * 1024)? else {
            return Ok(std::collections::BTreeMap::new());
        };
        fastgentic_provider_contracts::env_codec::decode(&bytes).map_err(codec_error)
    }
    pub fn write_env<T: serde::Serialize>(
        &self,
        name: &str,
        records: &std::collections::BTreeMap<String, T>,
    ) -> Result<(), Error> {
        let bytes =
            fastgentic_provider_contracts::env_codec::encode(records).map_err(codec_error)?;
        self.replace(name, &bytes)
    }
    pub fn project(path: &Path) -> Result<Self, Error> {
        let path = path.canonicalize()?;
        let fd = rustix::fs::open(
            &path,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| Error::Denied)?;
        Ok(Self(checked(File::from(fd), true, false)?))
    }
    pub fn child(&self, name: &str) -> Result<Self, Error> {
        match rustix::fs::mkdirat(&self.0, name, Mode::from_bits_truncate(0o700)) {
            Ok(()) => {}
            Err(rustix::io::Errno::EXIST) => {}
            Err(_) => return Err(Error::Io),
        }
        let fd = rustix::fs::openat(
            &self.0,
            name,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| Error::Denied)?;
        Ok(Self(checked(File::from(fd), true, true)?))
    }
    pub fn lock(&self) -> Result<File, Error> {
        checked(self.0.try_clone()?, true, true)?;
        let fd = rustix::fs::openat(
            &self.0,
            "values.lock",
            OFlags::RDWR | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_bits_truncate(0o600),
        )
        .map_err(|_| Error::Denied)?;
        let file = checked(File::from(fd), false, true)?;
        let started = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(std::fs::TryLockError::WouldBlock)
                    if started.elapsed() < Duration::from_secs(2) =>
                {
                    std::thread::sleep(Duration::from_millis(10))
                }
                Err(std::fs::TryLockError::WouldBlock) => return Err(Error::Busy),
                Err(_) => return Err(Error::Io),
            }
        }
    }
    /// Checked identity for the atomic development file. Called under values.lock
    /// before every cache lookup; permissions and link ownership are never cached.
    pub fn stamp(&self, name: &str) -> Result<Option<[u64; 7]>, Error> {
        let fd = match rustix::fs::openat(
            &self.0,
            name,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(fd) => fd,
            Err(rustix::io::Errno::NOENT) => return Ok(None),
            Err(_) => return Err(Error::Denied),
        };
        let file = checked(File::from(fd), false, true)?;
        let m = file.metadata()?;
        if m.len() > 1024 * 1024 {
            return Err(Error::Corrupt);
        }
        Ok(Some([
            m.dev(),
            m.ino(),
            m.len(),
            m.ctime() as u64,
            m.ctime_nsec() as u64,
            m.mtime() as u64,
            m.mtime_nsec() as u64,
        ]))
    }
    pub fn read(&self, name: &str, limit: usize) -> Result<Option<Vec<u8>>, Error> {
        let fd = match rustix::fs::openat(
            &self.0,
            name,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(fd) => fd,
            Err(rustix::io::Errno::NOENT) => return Ok(None),
            Err(_) => return Err(Error::Denied),
        };
        let file = checked(File::from(fd), false, true)?;
        if file.metadata()?.len() > limit as u64 {
            return Err(Error::Corrupt);
        }
        let mut bytes = Vec::new();
        file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > limit {
            return Err(Error::Corrupt);
        }
        Ok(Some(bytes))
    }
    pub fn replace(&self, name: &str, bytes: &[u8]) -> Result<(), Error> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let temp = format!(
            ".values-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        );
        let fd = rustix::fs::openat(
            &self.0,
            &temp,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_bits_truncate(0o600),
        )
        .map_err(|_| Error::Io)?;
        let mut file = checked(File::from(fd), false, true)?;
        let outcome = (|| {
            file.write_all(bytes)?;
            file.sync_all()?;
            rustix::fs::renameat(&self.0, &temp, &self.0, name).map_err(|_| Error::Io)?;
            self.0.sync_all().map_err(|_| Error::CommitUncertain)?;
            Ok(())
        })();
        if outcome.is_err() {
            let _ = rustix::fs::unlinkat(&self.0, &temp, rustix::fs::AtFlags::empty());
        }
        outcome
    }
}

fn codec_error(error: fastgentic_provider_contracts::env_codec::Error) -> Error {
    match error {
        fastgentic_provider_contracts::env_codec::Error::InvalidData => Error::Corrupt,
        fastgentic_provider_contracts::env_codec::Error::Exhausted => Error::Exhausted,
    }
}
