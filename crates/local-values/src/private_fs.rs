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
