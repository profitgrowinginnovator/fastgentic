//! Read fresh workload assertions from a protected, operator-owned projection.
//! Atomic symlink rotations are allowed only within the explicitly bound root.
use crate::Error;
use std::path::Path;
#[cfg(unix)]
use std::{
    io::Read,
    path::{Component, PathBuf},
};
use zeroize::Zeroizing;

#[cfg(unix)]
pub struct ProjectedAssertion {
    root: PathBuf,
    relative: PathBuf,
}
#[cfg(not(unix))]
pub struct ProjectedAssertion;
impl ProjectedAssertion {
    #[cfg(unix)]
    pub fn new(root: &Path, relative: &Path) -> Result<Self, Error> {
        if relative.as_os_str().is_empty()
            || relative
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(Error::InvalidInput);
        }
        let root = root.canonicalize().map_err(|_| Error::Unavailable)?;
        let metadata = std::fs::metadata(&root).map_err(|_| Error::Unavailable)?;
        if !metadata.is_dir() {
            return Err(Error::InvalidInput);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o022 != 0 {
                return Err(Error::Denied);
            }
        }
        Ok(Self {
            root,
            relative: relative.into(),
        })
    }
    /// No assertion cache or fallback. A revoked or invalid replacement reaches
    /// the real issuer/Vault validation path and cannot restore an older token.
    #[cfg(unix)]
    pub fn read(&self) -> Result<Zeroizing<String>, Error> {
        let path = self
            .root
            .join(&self.relative)
            .canonicalize()
            .map_err(|_| Error::Unavailable)?;
        if !path.starts_with(&self.root) {
            return Err(Error::Denied);
        }
        let before = std::fs::symlink_metadata(&path).map_err(|_| Error::Unavailable)?;
        if !before.is_file() {
            return Err(Error::Denied);
        }
        if before.len() > 16384 {
            return Err(Error::Exhausted);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if before.permissions().mode() & 0o077 != 0 {
                return Err(Error::Denied);
            }
        }
        let file = std::fs::File::open(&path).map_err(|_| Error::Unavailable)?;
        let opened = file.metadata().map_err(|_| Error::Unavailable)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if before.dev() != opened.dev()
                || before.ino() != opened.ino()
                || opened.mode() & 0o077 != 0
            {
                return Err(Error::Denied);
            }
        }
        let mut bytes = Zeroizing::new(Vec::new());
        file.take(16385)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Unavailable)?;
        if bytes.len() > 16384 {
            return Err(Error::Exhausted);
        }
        if bytes.last() == Some(&b'\n') {
            bytes.pop();
            if bytes.last() == Some(&b'\r') {
                bytes.pop();
            }
        }
        let value = std::str::from_utf8(&bytes).map_err(|_| Error::Authentication)?;
        if value.split('.').count() != 3
            || value.split('.').any(|part| {
                part.is_empty()
                    || !part
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
            })
        {
            return Err(Error::Authentication);
        }
        Ok(Zeroizing::new(value.to_owned()))
    }
    #[cfg(not(unix))]
    pub fn new(_root: &Path, _relative: &Path) -> Result<Self, Error> {
        Err(Error::UnsupportedPlatform)
    }
    #[cfg(not(unix))]
    pub fn read(&self) -> Result<Zeroizing<String>, Error> {
        Err(Error::UnsupportedPlatform)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};
    fn write(path: &Path, value: &str) {
        std::fs::write(path, value).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    #[test]
    fn real_projection_rotation_is_fresh_and_escape_or_unsafe_modes_fail_closed() {
        let root = tempfile::tempdir().unwrap();
        for version in ["one", "two"] {
            std::fs::create_dir(root.path().join(version)).unwrap();
            write(
                &root.path().join(version).join("token"),
                &format!("{version}.claims.signature"),
            );
        }
        symlink("one/token", root.path().join("token")).unwrap();
        let source = ProjectedAssertion::new(root.path(), Path::new("token")).unwrap();
        assert_eq!(source.read().unwrap().as_str(), "one.claims.signature");
        std::fs::remove_file(root.path().join("token")).unwrap();
        symlink("two/token", root.path().join("token")).unwrap();
        assert_eq!(source.read().unwrap().as_str(), "two.claims.signature");
        std::fs::set_permissions(
            root.path().join("two/token"),
            std::fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        assert!(matches!(source.read(), Err(Error::Denied)));
        write(&root.path().join("two/token"), "invalid replacement");
        assert!(matches!(source.read(), Err(Error::Authentication)));
        std::fs::remove_file(root.path().join("two/token")).unwrap();
        assert!(matches!(source.read(), Err(Error::Unavailable)));
        let outside = tempfile::tempdir().unwrap();
        write(&outside.path().join("token"), "outside.claims.signature");
        std::fs::remove_file(root.path().join("token")).unwrap();
        symlink(outside.path().join("token"), root.path().join("token")).unwrap();
        assert!(matches!(source.read(), Err(Error::Denied)));
        assert!(ProjectedAssertion::new(root.path(), Path::new("../token")).is_err());
    }
}
