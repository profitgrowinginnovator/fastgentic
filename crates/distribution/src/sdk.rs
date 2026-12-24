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
                let seed = serde_json::from_slice(&fs::read(src)?)?;
                crate::record_seed::create(&seed, &dst)?;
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

// Snapshot the new source build before exercising its signed profiles. The
// archive verifier still checks every byte against this independent snapshot.
pub(super) fn candidate(manifest: &Path) -> Result<()> {
    let mut inputs = read(manifest)?;
    let files = inputs["files"].as_object_mut().ok_or("missing files")?;
    let root = fs::canonicalize(".")?;
    let template = relative(
        files
            .get("profile.json")
            .and_then(Value::as_str)
            .ok_or("missing SDK profile")?,
    )?
    .canonicalize()?;
    if !template.starts_with(&root) || !template.is_file() {
        return Err("SDK template outside checkout".into());
    }
    let mut profile = read(template)?;
    let mut bindings = BTreeMap::new();
    for (name, source) in files.clone() {
        if !name.starts_with("components/") {
            continue;
        }
        let path = relative(source.as_str().ok_or("missing SDK source")?)?.canonicalize()?;
        if !path.starts_with(root.join("target")) || !path.is_file() {
            return Err("SDK fixture outside build".into());
        }
        let digest = hash(&path)?;
        files.remove(&name);
        if files
            .insert(format!("components/{digest}.wasm"), source)
            .is_some()
        {
            return Err("duplicate candidate component".into());
        }
        bindings.insert(name, digest);
    }
    rebind(&mut profile, &bindings)?;
    let dir = Path::new("target/sdk-candidate");
    fs::create_dir(dir)?;
    fs::write(
        dir.join("profile.json"),
        serde_json::to_vec_pretty(&profile)?,
    )?;
    files.insert(
        "profile.json".into(),
        json!("target/sdk-candidate/profile.json"),
    );
    fs::write(dir.join("bundle.json"), serde_json::to_vec_pretty(&inputs)?)?;
    Ok(())
}

fn rebind(profile: &mut Value, bindings: &BTreeMap<String, String>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for config in profile["profiles"]
        .as_object_mut()
        .ok_or("missing profiles")?
        .values_mut()
    {
        for route in config["routes"]
            .as_object_mut()
            .ok_or("missing routes")?
            .values_mut()
        {
            let old = route["manifest"]["sha256"]
                .as_str()
                .ok_or("missing old pin")?;
            let name = format!("components/{old}.wasm");
            if !build_provenance::digest(old)
                || route["component"] != name
                || route.get("signature").is_some()
            {
                return Err("expected a consistent unsigned SDK template".into());
            }
            let digest = bindings.get(&name).ok_or("unknown component")?;
            seen.insert(name);
            route["component"] = json!(format!("components/{digest}.wasm"));
            route["manifest"]["sha256"] = json!(digest);
        }
    }
    if seen.is_empty() || seen.len() != bindings.len() {
        return Err("SDK template component mismatch".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packaged_seed_survives_reopen_and_never_executes_sql_input() -> Result<()> {
        let tmp = tempfile::tempdir_in(".")?;
        let base = tmp.path().canonicalize()?;
        let relative = base.strip_prefix(fs::canonicalize(".")?)?;
        write(base.join("profile.json"), &json!({"profiles":{}}))?;
        fs::write(
            base.join("seed.json"),
            include_bytes!("../../../examples/embedded-react/release/seed.json"),
        )?;
        let manifest = base.join("bundle.json");
        write(
            &manifest,
            &json!({"files":{"profile.json":relative.join("profile.json")},
            "databases":{"seed/sql/business.sqlite":relative.join("seed.json")}}),
        )?;
        let archive = base.join("sdk.tar.gz");
        package(&manifest, &archive)?;
        tar::Archive::new(flate2::read::GzDecoder::new(fs::File::open(&archive)?)).unpack(&base)?;
        for _ in 0..2 {
            let db = rusqlite::Connection::open_with_flags(
                base.join("fastgentic-sdk/seed/sql/business.sqlite"),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            let row: (String, String, String) = db.query_row(
                include_str!("../../../examples/network/read_node.sql"),
                ["edge-a"],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            assert_eq!(row, ("edge-a".into(), "down".into(), "field-tech".into()));
        }
        fs::write(
            base.join("seed.json"),
            include_bytes!("../../../examples/embedded-react/release/seed.sql"),
        )?;
        let before = hash(&archive)?;
        assert!(package(&manifest, &archive).is_err());
        assert_eq!(hash(&archive)?, before);
        Ok(())
    }

    #[test]
    fn candidate_preserves_grants_and_rejects_mismatched_template() -> Result<()> {
        let old = "a".repeat(64);
        let name = format!("components/{old}.wasm");
        let inputs = BTreeMap::from([(name.clone(), "b".repeat(64))]);
        let mut profile = json!({"profiles":{"demo":{"routes":{"echo":{"component":name,"manifest":{"sha256":old,"max_grants":["one"]}}}}}});
        rebind(&mut profile, &inputs)?;
        let route = &mut profile["profiles"]["demo"]["routes"]["echo"];
        assert_eq!(route["manifest"]["max_grants"], json!(["one"]));
        assert_eq!(route["manifest"]["sha256"], "b".repeat(64));
        route["component"] = json!(name);
        assert!(rebind(&mut profile, &inputs).is_err());
        Ok(())
    }
}
