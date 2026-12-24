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
        self.existing_child(name)
    }
    pub fn existing_child(&self, name: &str) -> Result<Self, Error> {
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
            #[cfg(test)]
            crash_tests::checkpoint("file-synced");
            rustix::fs::renameat(&self.0, &temp, &self.0, name).map_err(|_| Error::Io)?;
            #[cfg(test)]
            crash_tests::checkpoint("renamed");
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

#[cfg(test)]
mod crash_tests {
    use crate::{Error, LocalSecrets};
    use fastgentic_provider_contracts::{
        Scope,
        value_secrets::{AdminGrant, AdminOperation, RuntimeGrant},
    };
    use std::{
        cell::Cell,
        io::{BufRead, Read, Write},
        process::{Child, Command, Stdio},
        time::Duration,
    };
    thread_local! { static STAGE: Cell<Option<&'static str>> = const { Cell::new(None) }; }

    // This barrier is compiled only into the unit-test executable. There is no
    // environment-controlled fault point in the CLI/library production build.
    pub(super) fn checkpoint(stage: &'static str) {
        if STAGE.get() == Some(stage) {
            println!("replacement-checkpoint");
            std::io::stdout().flush().unwrap();
            std::io::stdin().read_exact(&mut [0]).unwrap();
        }
    }
    fn scope() -> Scope {
        Scope {
            project: "fixture".into(),
            environment: "local".into(),
            application: "review".into(),
            tenant: "firm".into(),
        }
    }
    fn admin() -> AdminGrant {
        AdminGrant {
            actor: "operator".into(),
            scope: scope(),
            names: ["model-key".into(), "other-key".into()].into(),
            operations: [AdminOperation::Add, AdminOperation::Update].into(),
        }
    }
    fn runtime() -> RuntimeGrant {
        RuntimeGrant {
            actor: "worker".into(),
            scope: scope(),
            handles: ["model-key".into(), "other-key".into()].into(),
        }
    }
    struct Process(Child);
    impl Drop for Process {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    #[test]
    #[ignore = "private subprocess entrypoint for the interrupted-write test"]
    fn replacement_child() {
        let Some(project) = std::env::var_os("FASTGENTIC_TEST_CRASH_PROJECT") else {
            return;
        };
        let stage = match std::env::var("FASTGENTIC_TEST_CRASH_STAGE")
            .unwrap()
            .as_str()
        {
            "file-synced" => "file-synced",
            "renamed" => "renamed",
            _ => panic!("invalid test checkpoint"),
        };
        let store =
            LocalSecrets::open_development(std::path::Path::new(&project), scope()).unwrap();
        STAGE.set(Some(stage));
        store
            .mutate(
                &admin(),
                "operator",
                "model-key",
                AdminOperation::Update,
                Some(1),
                Some("new fixture".into()),
            )
            .unwrap();
        panic!("parent must terminate the child at its checkpoint");
    }
    #[test]
    fn killed_writers_preserve_atomic_versions_and_release_the_private_lock() {
        use std::os::unix::fs::PermissionsExt;
        for stage in ["file-synced", "renamed"] {
            let project = tempfile::tempdir().unwrap();
            let store = LocalSecrets::open_development(project.path(), scope()).unwrap();
            for (name, value) in [
                ("model-key", "old fixture"),
                ("other-key", "preserve unrelated fixture"),
            ] {
                store
                    .mutate(
                        &admin(),
                        "operator",
                        name,
                        AdminOperation::Add,
                        None,
                        Some(value.into()),
                    )
                    .unwrap();
            }
            assert_eq!(
                store
                    .resolve(&runtime(), "worker", "model-key")
                    .unwrap()
                    .into_inner(),
                "old fixture"
            );
            let mut child = Process(
                Command::new(std::env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "private_fs::crash_tests::replacement_child",
                        "--ignored",
                        "--nocapture",
                    ])
                    .env("FASTGENTIC_TEST_CRASH_PROJECT", project.path())
                    .env("FASTGENTIC_TEST_CRASH_STAGE", stage)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap(),
            );
            let pipe = child.0.stdout.take().unwrap();
            let (send, receive) = std::sync::mpsc::sync_channel(1);
            let reader = std::thread::spawn(move || {
                let mut input = std::io::BufReader::new(pipe.take(8192));
                let mut line = String::new();
                while input.read_line(&mut line).unwrap() > 0 {
                    if line.contains("replacement-checkpoint") {
                        let _ = send.send(());
                        return;
                    }
                    line.clear();
                }
            });
            receive
                .recv_timeout(Duration::from_secs(10))
                .expect("writer did not reach its bounded crash checkpoint");
            // Even a warm cache must not bypass the writer's existing lock.
            assert!(matches!(
                store.resolve(&runtime(), "worker", "model-key"),
                Err(Error::Busy)
            ));
            child.0.kill().unwrap();
            assert!(!child.0.wait().unwrap().success());
            reader.join().unwrap();
            let expected = if stage == "file-synced" {
                "old fixture"
            } else {
                "new fixture"
            };
            let version = if stage == "file-synced" { 1 } else { 2 };
            assert_eq!(
                store
                    .resolve(&runtime(), "worker", "model-key")
                    .unwrap()
                    .into_inner(),
                expected
            );
            let reopened = LocalSecrets::open_development(project.path(), scope()).unwrap();
            assert_eq!(
                reopened
                    .resolve(&runtime(), "worker", "model-key")
                    .unwrap()
                    .into_inner(),
                expected
            );
            assert_eq!(
                reopened
                    .resolve(&runtime(), "worker", "other-key")
                    .unwrap()
                    .into_inner(),
                "preserve unrelated fixture"
            );
            assert_eq!(
                reopened
                    .mutate(
                        &admin(),
                        "operator",
                        "model-key",
                        AdminOperation::Update,
                        Some(version),
                        Some("recovered fixture".into())
                    )
                    .unwrap()
                    .version,
                version + 1
            );
            let directory = project
                .path()
                .join(".fastgentic/local-values/fixture/local/review/firm");
            for entry in std::fs::read_dir(directory).unwrap() {
                let entry = entry.unwrap();
                assert_eq!(
                    entry.metadata().unwrap().permissions().mode() & 0o777,
                    0o600
                );
            }
        }
    }
}
