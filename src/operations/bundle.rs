use super::*;
use ed25519_dalek::{Signature, VerifyingKey, pkcs8::DecodePublicKey};
use std::io::Read;
const MANIFEST: &str = "application/vnd.oci.image.manifest.v1+json";
const RIG: &str = "rig-adapter";
const NATIVE: &str = "application/vnd.fastgentic.release.rig-adapter.v1";
const CONFIG: &str = "application/vnd.fastgentic.release.config.v1+json";
const LAYER: &str = "application/vnd.fastgentic.release.file.v1";
const TITLE: &str = "org.opencontainers.image.title";
const SIGNATURE: &str = "org.fastgentic.ed25519";
const MAX: u64 = 64 << 20;
fn limited(path: &Path, max: u64) -> Result<Vec<u8>> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() > max {
        return Err("invalid or oversized package file".into());
    }
    let mut data = Vec::new();
    fs::File::open(path)?.take(max + 1).read_to_end(&mut data)?;
    if data.len() as u64 > max {
        return Err("package file grew during read".into());
    }
    Ok(data)
}
fn filename(name: &str) -> Result<&str> {
    if name.len() > 96
        || !name
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    {
        return Err("invalid package filename".into());
    }
    Ok(name)
}
fn blob(dir: &Path, bytes: &[u8], kind: &str) -> Result<Value> {
    let hash = fastgentic_kernel::artifact::digest(bytes);
    fs::write(dir.join(&hash), bytes)?;
    Ok(json!({"digest":format!("sha256:{hash}"),"size":bytes.len(),"mediaType":kind}))
}
pub(super) fn build(
    source: &Path,
    output: &Path,
    key: &SigningKey,
    adapter: Option<&Path>,
) -> Result<String> {
    if output.try_exists()? {
        return Err("output already exists".into());
    }
    let stage = tempfile::tempdir_in(output.parent().ok_or("missing output parent")?)?;
    let layout = stage.path().join("oci");
    let blobs = layout.join("blobs/sha256");
    fs::create_dir_all(&blobs)?;
    let mut entries = fs::read_dir(source)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name());
    if entries.len() + usize::from(adapter.is_some()) > 64 {
        return Err("package exceeds budget".into());
    }
    let mut total = 0;
    let mut layers = Vec::new();
    for entry in entries {
        let n = entry.file_name();
        let name = filename(n.to_str().ok_or("invalid package filename")?)?;
        let bytes = limited(&entry.path(), MAX)?;
        total += bytes.len();
        if total > 256 << 20 {
            return Err("package exceeds budget".into());
        }
        let mut layer = blob(&blobs, &bytes, LAYER)?;
        layer["annotations"] = json!({TITLE:name});
        layers.push(layer);
    }
    if let Some(path) = adapter {
        if source.join(RIG).try_exists()? {
            return Err("duplicate adapter in package".into());
        }
        let bytes = limited(path, MAX)?;
        if bytes.is_empty() || total + bytes.len() > 256 << 20 {
            return Err("invalid adapter or package exceeds budget".into());
        }
        let mut layer = blob(&blobs, &bytes, NATIVE)?;
        layer["annotations"] = json!({TITLE:RIG});
        layers.push(layer);
    }
    let mut manifest = json!({"schemaVersion":2,"mediaType":MANIFEST,"config":blob(&blobs,b"{}",CONFIG)?,"layers":layers});
    manifest["annotations"] =
        json!({SIGNATURE:hex::encode(key.sign(&serde_json::to_vec(&manifest)?).to_bytes())});
    let bytes = serde_json::to_vec(&manifest)?;
    let mut desc = blob(&blobs, &bytes, MANIFEST)?;
    desc["annotations"] = json!({"org.opencontainers.image.ref.name":"release"});
    fs::write(
        layout.join("index.json"),
        serde_json::to_vec(&json!({"schemaVersion":2,"manifests":[desc]}))?,
    )?;
    fs::write(
        layout.join("oci-layout"),
        br#"{"imageLayoutVersion":"1.0.0"}"#,
    )?;
    publish_directory(&layout, output)?;
    Ok(fastgentic_kernel::artifact::digest(&bytes))
}
fn content(layout: &Path, desc: &Value, kind: &str, max: u64) -> Result<Vec<u8>> {
    let sha = string(desc, "digest")?
        .strip_prefix("sha256:")
        .filter(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or("invalid digest")?;
    let size = desc["size"]
        .as_u64()
        .filter(|s| *s <= max)
        .ok_or("invalid package size")?;
    if desc["mediaType"] != kind {
        return Err("incompatible package descriptor".into());
    }
    let bytes = limited(&layout.join("blobs/sha256").join(sha), size)?;
    if bytes.len() as u64 != size || fastgentic_kernel::artifact::digest(&bytes) != sha {
        return Err("OCI blob digest or size mismatch".into());
    }
    Ok(bytes)
}
pub(super) fn install(layout: &Path, releases: &Path, key: &Path) -> Result<Value> {
    let parse = |name, limit| -> Result<Value> {
        Ok(serde_json::from_slice(&limited(
            &layout.join(name),
            limit,
        )?)?)
    };
    if parse("oci-layout", 256)? != json!({"imageLayoutVersion":"1.0.0"}) {
        return Err("unsupported OCI layout".into());
    }
    let index = parse("index.json", 8192)?;
    if index["schemaVersion"] != 2 || index["manifests"].as_array().is_none_or(|m| m.len() != 1) {
        return Err("expected one manifest".into());
    }
    let bytes = content(layout, &index["manifests"][0], MANIFEST, 65536)?;
    let hash = fastgentic_kernel::artifact::digest(&bytes);
    let mut manifest: Value = serde_json::from_slice(&bytes)?;
    let annotations = manifest
        .as_object_mut()
        .and_then(|o| o.remove("annotations"))
        .ok_or("missing signature")?;
    if annotations.as_object().is_none_or(|a| a.len() != 1) {
        return Err("invalid signature envelope".into());
    }
    let sig = Signature::from_slice(&hex::decode(string(&annotations, SIGNATURE)?)?)?;
    VerifyingKey::from_public_key_pem(&fs::read_to_string(key)?)?
        .verify_strict(&serde_json::to_vec(&manifest)?, &sig)?;
    if manifest["schemaVersion"] != 2
        || manifest["mediaType"] != MANIFEST
        || content(layout, &manifest["config"], CONFIG, 64)? != b"{}"
    {
        return Err("unsupported release".into());
    }
    fs::create_dir_all(releases)?;
    let stage = tempfile::tempdir_in(releases)?;
    let mut total = 0;
    let mut executables = vec!["fastgentic-host"];
    let mut names = std::collections::BTreeSet::new();
    for layer in manifest["layers"]
        .as_array()
        .filter(|v| v.len() <= 64)
        .ok_or("invalid layers")?
    {
        let name = filename(string(&layer["annotations"], TITLE)?)?;
        // A flat file with the same name is data. Only the explicit signed
        // media type and fixed filename jointly permit native execution.
        let kind = if layer["mediaType"] == NATIVE {
            if name != RIG || !cfg!(unix) || layer["size"] == 0 {
                return Err("unsupported native adapter".into());
            }
            executables.push(RIG);
            NATIVE
        } else {
            LAYER
        };
        let data = content(layout, layer, kind, MAX)?;
        total += data.len();
        if total > 256 << 20 || !names.insert(name) {
            return Err("duplicate file or package exceeds budget".into());
        }
        fs::File::create_new(stage.path().join(name))?.write_all(&data)?;
    }
    for name in [
        "fastgentic-host",
        "deployment.json",
        "application.wasm",
        "infrastructure.wasm",
    ] {
        if !names.contains(name) {
            return Err(format!("missing {name}").into());
        }
    }
    #[cfg(unix)]
    for name in &executables {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(stage.path().join(name), fs::Permissions::from_mode(0o755))?;
    }
    let dest = releases.join(&hash);
    if let Err(e) = fs::rename(stage.path(), &dest) {
        if !dest.symlink_metadata().is_ok_and(|s| s.is_dir()) {
            return Err(e.into());
        }
        if fs::read_dir(&dest)?.count() != names.len() {
            return Err("installed release differs from signed content".into());
        }
        for n in names {
            if limited(&dest.join(n), MAX)? != limited(&stage.path().join(n), MAX)? {
                return Err("installed release differs from signed content".into());
            }
        }
        #[cfg(unix)]
        for name in &executables {
            use std::os::unix::fs::PermissionsExt;
            if fs::metadata(dest.join(name))?.permissions().mode() & 0o111 == 0 {
                return Err("installed native tool lacks execute permission".into());
            }
        }
    }
    Ok(json!({"release":dest,"manifest":hash}))
}
pub(super) async fn package(
    lib: &Path,
    config: &Value,
    artifact: &Path,
    out: &Path,
    adapter: Option<&Path>,
) -> Result<Value> {
    if config.get("record_template").is_some() {
        return Err("local record templates require site provisioning before packaging".into());
    }
    let artifact = artifact.canonicalize()?;
    let output = std::path::absolute(out)?;
    let tmp = tempfile::tempdir()?;
    let folder = tmp.path().canonicalize()?;
    let (dep, canonical) =
        super::local::deployment(lib, config, &artifact, &folder.join("state"), &folder).await?;
    let mut cfg = read(dep)?;
    let assets = folder.join("assets");
    fs::create_dir(&assets)?;
    fs::copy(&artifact, assets.join("application.wasm"))?;
    fs::copy(
        string(config, "infrastructure")?,
        assets.join("infrastructure.wasm"),
    )?;
    fs::copy(tool(lib, "fastgentic-host"), assets.join("fastgentic-host"))?;
    let statements =
        if cfg["routes"].get("sql").is_some() && cfg["routes"]["sql"]["infrastructure"] == true {
            let canonical = canonical.ok_or("missing verified application definition")?;
            Some(seed::package(
                &assets,
                &serde_json::from_slice(&canonical)?,
                config,
            )?)
        } else {
            None
        };
    for (route, r) in cfg["routes"].as_object_mut().ok_or("invalid routes")? {
        let sig = format!("{}.release.json", id(route)?);
        let component = string(r, "component")?;
        let release = Path::new(string(r, "release")?);
        crate::definition(
            Path::new(component),
            Path::new(".fastgentic/trust.json"),
            Some(release),
        )
        .await?;
        fs::copy(release, assets.join(&sig))?;
        r["component"] = json!(if r["infrastructure"] == true {
            "infrastructure.wasm"
        } else {
            "application.wasm"
        });
        r["release"] = json!(sig);
        if let Some(mounts) = r.get_mut("files").and_then(Value::as_array_mut) {
            for mount in mounts {
                mount["path"] = match (
                    route.as_str(),
                    mount["guest_path"].as_str(),
                    mount["read_only"].as_bool(),
                ) {
                    ("execution-store", Some("/data"), Some(false)) => json!("../../state"),
                    ("sql", Some("/data"), Some(false)) => json!("../../records"),
                    ("sql", Some("/statements"), Some(true)) => {
                        json!(statements.as_deref().ok_or("missing SQL statements")?)
                    }
                    _ => return Err("unsupported local package mount".into()),
                };
            }
        }
    }
    write(assets.join("deployment.json"), &cfg)?;
    let key = SigningKey::from_pkcs8_pem(&fs::read_to_string(".fastgentic/development.pem")?)?;
    let digest = build(&assets, &output, &key, adapter)?;
    Ok(json!({"layout":output,"manifest":digest,"profile":"local"}))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use ed25519_dalek::pkcs8::EncodePublicKey;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn only_signed_adapter_layer_is_executable_and_reinstall_checks_it() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("assets");
        fs::create_dir(&source)?;
        for name in [
            "fastgentic-host",
            "deployment.json",
            "application.wasm",
            "infrastructure.wasm",
        ] {
            fs::write(source.join(name), name)?;
        }
        let key = SigningKey::from_bytes(&[11; 32]);
        let trust = dir.path().join("trust.pem");
        fs::write(
            &trust,
            key.verifying_key()
                .to_public_key_pem(ed25519_dalek::pkcs8::spki::der::pem::LineEnding::LF)?,
        )?;
        let bin = dir.path().join("fixture");
        fs::write(&bin, b"non-executed test bytes")?;
        let signed = dir.path().join("signed");
        let releases = dir.path().join("releases");
        let hash = build(&source, &signed, &key, Some(&bin))?;
        let installed = releases.join(hash).join(RIG);
        install(&signed, &releases, &trust)?;
        assert_eq!(fs::read(&installed)?, fs::read(&bin)?);
        assert_eq!(
            fs::metadata(&installed)?.permissions().mode() & 0o777,
            0o755
        );
        install(&signed, &releases, &trust)?;
        fs::set_permissions(&installed, fs::Permissions::from_mode(0o644))?;
        assert!(install(&signed, &releases, &trust).is_err());
        fs::write(source.join(RIG), b"data")?;
        let data = dir.path().join("plain");
        assert!(build(&source, &data, &key, Some(&bin)).is_err());
        let hash = build(&source, &data, &key, None)?;
        install(&data, &releases, &trust)?;
        assert_eq!(
            fs::metadata(releases.join(hash).join(RIG))?
                .permissions()
                .mode()
                & 0o111,
            0
        );
        let layer = signed.join("blobs/sha256").join(digest(&bin)?);
        fs::write(layer, b"changed")?;
        assert!(install(&signed, &dir.path().join("other"), &trust).is_err());
        Ok(())
    }
}
