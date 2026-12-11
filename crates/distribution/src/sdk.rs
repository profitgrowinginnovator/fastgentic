use super::*;
use flate2::{Compression, write::GzEncoder};
use std::path::Component;

fn relative(path: &str) -> Result<&Path> {
    let p = Path::new(path);
    if path.is_empty()
        || !p
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err("SDK bundle paths must be relative".into());
    }
    Ok(p)
}

pub(super) fn package(manifest: &Path, archive: &Path) -> Result<()> {
    let inputs = read(manifest)?;
    let temp = tempfile::tempdir()?;
    let bundle = temp.path().join("fastgentic-sdk");
    let root = fs::canonicalize(".")?;
    for kind in ["files", "databases"] {
        for (name, source) in inputs[kind]
            .as_object()
            .ok_or("invalid SDK bundle manifest")?
        {
            let dst = bundle.join(relative(name)?);
            let src = relative(source.as_str().ok_or("invalid input")?)?.canonicalize()?;
            if !src.starts_with(&root) || !src.is_file() || dst.exists() {
                return Err(format!("invalid SDK bundle entry {name}").into());
            }
            fs::create_dir_all(dst.parent().ok_or("missing destination parent")?)?;
            if kind == "databases" {
                rusqlite::Connection::open(dst)?.execute_batch(&fs::read_to_string(src)?)?;
            } else {
                copy(src, dst)?;
            }
        }
    }
    let profile = read(bundle.join("profile.json"))?;
    for config in profile["profiles"]
        .as_object()
        .ok_or("missing SDK profiles")?
        .values()
    {
        for route in config["routes"]
            .as_object()
            .ok_or("missing SDK routes")?
            .values()
        {
            let expected = route["manifest"]["sha256"]
                .as_str()
                .ok_or("missing SDK component digest")?;
            let path = route["component"].as_str().ok_or("missing SDK component")?;
            if path != format!("components/{expected}.wasm")
                || hash(&bundle.join(relative(path)?))? != expected
            {
                return Err("SDK component does not match its qualified manifest".into());
            }
        }
    }
    let dest = std::path::absolute(archive)?;
    let parent = dest.parent().ok_or("missing archive directory")?;
    fs::create_dir_all(parent)?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    let gz = GzEncoder::new(staged.as_file_mut(), Compression::default());
    let mut tar = tar::Builder::new(gz);
    tar.append_dir_all("fastgentic-sdk", bundle)?;
    tar.into_inner()?.finish()?;
    staged.persist(dest)?;
    Ok(())
}
