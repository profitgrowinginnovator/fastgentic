use super::invalid;
use std::{fs, io, path::PathBuf};
pub fn cache_directory(name: &str) -> io::Result<PathBuf> {
    #[cfg(unix)]
    let path = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::home_dir().map(|p| p.join(".cache")))
        .ok_or_else(|| invalid("set XDG_CACHE_HOME to a private absolute directory"))?
        .join(name);
    #[cfg(windows)]
    let path = PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| invalid("LOCALAPPDATA unavailable"))?,
    )
    .join(name)
    .join("Cache");
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(&path)?;
    let metadata = path.symlink_metadata()?;
    if !metadata.is_dir() {
        return Err(invalid("expected a private cache directory"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.uid() != rustix::process::geteuid().as_raw() || metadata.mode() & 0o077 != 0 {
            return Err(invalid(
                "secure the Fastgentic cache directory with mode 0700",
            ));
        }
    }
    Ok(path)
}
