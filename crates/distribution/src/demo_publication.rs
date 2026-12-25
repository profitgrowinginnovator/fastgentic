//! Native publication of bounded, content-addressed public demo snapshots.
use super::*;
use crate::qualification::cancellation::Cancellation;
use flate2::{Compression, write::GzEncoder};
use std::{
    io::Write,
    time::{SystemTime, UNIX_EPOCH},
};

fn safe(path: &str) -> Result<()> {
    if path.is_empty()
        || path.len() > 240
        || path.split('/').count() > 64
        || !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_./-+".contains(&b))
        || path.split('/').any(|p| p.is_empty() || p.starts_with('.'))
    {
        return Err("unsafe public artifact path".into());
    }
    Ok(())
}
fn credential_material(bytes: &[u8]) -> bool {
    for marker in [
        concat!("-----BEGIN ", "PRIVATE KEY-----").as_bytes(),
        concat!("-----BEGIN ", "RSA PRIVATE KEY-----").as_bytes(),
        concat!("-----BEGIN ", "EC PRIVATE KEY-----").as_bytes(),
        concat!("-----BEGIN ", "ENCRYPTED PRIVATE KEY-----").as_bytes(),
        b"MINISIGN_SECRET_KEY=",
    ] {
        for start in memchr::memmem::find_iter(bytes, marker) {
            let tail = &bytes[start + marker.len()..];
            let count = tail
                .iter()
                .skip_while(|b| matches!(**b, b'\r' | b'\n'))
                .take_while(|b| b.is_ascii_alphanumeric() || b"+/=\r\n".contains(b))
                .filter(|b| !b"\r\n".contains(b))
                .count();
            if count >= 40 {
                return true;
            }
        }
    }
    false
}
fn transfer(
    source: &Path,
    output: &mut impl Write,
    limit: u64,
    cancel: &Cancellation,
) -> Result<(String, u64, bool)> {
    let mut input = fs::File::open(source)?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 65536];
    let mut carry = Vec::new();
    let mut total = 0u64;
    let executable = false;
    loop {
        cancel.check("public artifact scan")?;
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        if total == 0 && payload::native(&buffer[..n]) {
            return Err("native executable or script in portable demo".into());
        }
        total = total
            .checked_add(n as u64)
            .ok_or("artifact byte overflow")?;
        if total > limit {
            return Err("public artifact exceeds its byte limit".into());
        }
        carry.extend_from_slice(&buffer[..n]);
        if credential_material(&carry) {
            return Err("private credential material is forbidden in public artifacts".into());
        }
        if carry.len() > 8192 {
            carry.drain(..carry.len() - 8192);
        }
        digest.update(&buffer[..n]);
        output.write_all(&buffer[..n])?;
    }
    if total == 0 {
        return Err("empty public artifact".into());
    }
    Ok((hex::encode(digest.finalize()), total, executable))
}
fn collect(
    root: &Path,
    dir: &Path,
    objects: &Path,
    inventory: &mut Vec<Value>,
    cancel: &Cancellation,
) -> Result<()> {
    walk(root, dir, Some(objects), inventory, cancel, &mut 0)
}
fn walk(
    root: &Path,
    dir: &Path,
    objects: Option<&Path>,
    inventory: &mut Vec<Value>,
    cancel: &Cancellation,
    visited: &mut usize,
) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?
        .take(4097)
        .collect::<std::result::Result<_, _>>()?;
    if entries.len() > 4096 {
        return Err("public directory exceeds its entry bound".into());
    }
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        *visited += 1;
        if *visited > 16384 {
            return Err("public directory tree exceeds its entry bound".into());
        }
        let file = entry.path();
        let path = file
            .strip_prefix(root)?
            .to_str()
            .ok_or("artifact path must be UTF-8")?
            .replace('\\', "/");
        safe(&path)?;
        if !payload::data_path(&path) {
            return Err("forbidden portable demo path".into());
        }
        if path
            .split('/')
            .any(|p| p == "credentials" || p == "development.pem" || p.ends_with(".pk8"))
        {
            return Err("private credential path is forbidden".into());
        }
        let metadata = file.symlink_metadata()?;
        if metadata.is_dir() {
            walk(root, &file, objects, inventory, cancel, visited)?;
            continue;
        }
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > 1 << 30 {
            return Err("unsupported public artifact type or size".into());
        }
        if inventory.len() >= 4096 {
            return Err("public artifact inventory exceeds 4096 files".into());
        }
        let Some(objects) = objects else {
            let (digest, size, executable) = transfer(&file, &mut io::sink(), 1 << 30, cancel)?;
            if size != metadata.len() {
                return Err("public artifact changed during inspection".into());
            }
            inventory
                .push(json!({"path":path,"sha256":digest,"bytes":size,"executable":executable}));
            let total = inventory.iter().try_fold(0u64, |sum, item| {
                sum.checked_add(item["bytes"].as_u64().ok_or("invalid inspected size")?)
                    .ok_or("inspection size overflow")
            })?;
            if total > 8 << 30 {
                return Err("public upload exceeds 8 GiB".into());
            }
            continue;
        };
        let mut output = tempfile::NamedTempFile::new_in(objects)?;
        let (digest, size, executable, transport) = if metadata.len() > 16 << 20 {
            let mut encoder = GzEncoder::new(output.as_file_mut(), Compression::best());
            let (digest, size, executable) = transfer(&file, &mut encoder, 1 << 30, cancel)?;
            encoder.finish()?;
            output.as_file().sync_all()?;
            let encoded = output.as_file().metadata()?.len();
            if encoded > 100 << 20 {
                return Err("compressed public artifact exceeds GitHub's file limit".into());
            }
            let transport =
                json!({"encoding":"gzip","sha256":hash(output.path())?,"bytes":encoded});
            (digest, size, executable, Some(transport))
        } else {
            let (digest, size, executable) =
                transfer(&file, output.as_file_mut(), 1 << 30, cancel)?;
            (digest, size, executable, None)
        };
        if size != metadata.len() {
            return Err("public artifact changed during collection".into());
        }
        let mut item = json!({"path":path,"sha256":digest,"bytes":size,"executable":executable});
        let identity = if let Some(transport) = transport {
            let digest = transport["sha256"]
                .as_str()
                .ok_or("invalid transport digest")?
                .to_owned();
            item["transport"] = transport;
            digest
        } else {
            digest
        };
        let destination = objects.join(&identity);
        match output.persist_noclobber(&destination) {
            Ok(_) => {}
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
                if hash(&destination)? != identity {
                    return Err("existing immutable public object is corrupt".into());
                }
            }
            Err(error) => return Err(error.error.into()),
        }
        inventory.push(item);
        for encoded in [false, true] {
            let bytes = inventory.iter().try_fold(0u64, |sum, item| {
                let value = if encoded {
                    item.get("transport")
                        .map_or(&item["bytes"], |t| &t["bytes"])
                } else {
                    &item["bytes"]
                };
                sum.checked_add(value.as_u64().ok_or("invalid artifact size")?)
                    .ok_or("artifact size overflow")
            })?;
            if bytes > 8 << 30 {
                return Err("public artifact snapshot exceeds 8 GiB".into());
            }
        }
    }
    Ok(())
}
fn snapshot(
    root: &Path,
    packages: &Path,
    stage: &Path,
    sequence: u64,
    cancel: &Cancellation,
    sign: impl Fn(&Path, &Path) -> Result<()>,
) -> Result<(String, Vec<String>)> {
    let controller = fingerprints::current_commit(root)?;
    let external = independent_origin::selected()?;
    let (publisher, commit) = external.as_ref().map_or((REPO, controller.clone()), |o| {
        (o.repository.as_str(), o.commit.clone())
    });
    let source = fingerprints::fingerprint_at(root, fingerprints::Group::Source, &controller)?;
    let stamp_path = packages.join("SOURCE-INPUTS.json");
    let metadata = stamp_path.symlink_metadata()?;
    if !metadata.is_file() || metadata.len() > 1 << 20 {
        return Err("unsafe public source stamp object".into());
    }
    let stamp = read(stamp_path)?;
    let provenance=match stamp["schema_version"].as_u64() {
        Some(1) if external.is_none() && build_provenance::selected().is_none() && stamp["source_inputs_sha256"]==source=>None,
        Some(2)=>{
            let current=fingerprints::identities(root)?;
            let build=receipt_verification::verify_build(root,packages,&current,cancel)?;
            let receipts:receipts::Sealed=build_provenance::json_file(&packages.join("QUALIFIED.json"))?;
            Some((build,current,receipts))
        }
        _=>return Err("public packages differ from this source snapshot; rebuild rather than restamp old bytes".into()),
    };
    let catalog = build_provenance::catalog(root)?;
    if catalog["schema_version"] != 1 {
        return Err("unsupported public demo catalog".into());
    }
    let platform = "portable";
    let entries = catalog["demos"]
        .as_array()
        .ok_or("missing public demo catalog")?;
    if entries.is_empty() || entries.len() > 64 {
        return Err("invalid public demo catalog size".into());
    }
    fs::create_dir_all(stage.join("objects"))?;
    let mut names = BTreeSet::new();
    for entry in entries {
        let name = entry["id"].as_str().ok_or("missing demo identity")?;
        if name.len() > 64
            || !name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            || !name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || !names.insert(name.to_owned())
        {
            return Err("invalid or duplicate demo identity".into());
        }
        let manifest = entry["manifest"].as_str().ok_or("missing demo manifest")?;
        safe(manifest)?;
        let manifest_path = root.join(manifest);
        if !manifest_path.symlink_metadata()?.is_file()
            || !manifest_path.canonicalize()?.starts_with(root)
            || fs::metadata(&manifest_path)?.len() > 1 << 20
        {
            return Err("unsupported public demo manifest".into());
        }
        let bytes = fs::read(&manifest_path)?;
        let spec = build_provenance::launch(&manifest_path)?;
        if spec["schema_version"] != 1
            || spec["id"] != name
            || !spec["platforms"]
                .as_array()
                .is_some_and(|values| values.contains(&json!(platform)))
        {
            return Err("manifest does not support this native build".into());
        }
        let package = packages.join(name);
        if !package.symlink_metadata()?.is_dir() {
            return Err("public package must be a real directory".into());
        }
        let mut inventory = Vec::new();
        collect(
            &package,
            &package,
            &stage.join("objects"),
            &mut inventory,
            cancel,
        )?;
        let descriptor: Value = serde_json::from_slice(&bytes)?;
        if descriptor["schema_version"] == 2 {
            let app = &descriptor["application"];
            if inventory.iter().any(|a| a["executable"] != false)
                || !inventory.iter().any(|a| {
                    a["path"].as_str().is_some_and(|path| {
                        app["source"] == format!("./{path}")
                            && path.ends_with(".wasm")
                            && (app["sha256"] == "publication" || app["sha256"] == a["sha256"])
                    })
                })
            {
                return Err("missing application or native portable artifact".into());
            }
        }
        if inventory.is_empty() {
            return Err("empty public snapshot".into());
        }
        let mut publication = json!({"schema_version":1,"repository":publisher,"commit":commit,"source_inputs_sha256":independent_origin::binding()?.unwrap_or_else(|| source.clone()),
            "manifest_path":manifest,"manifest_sha256":hex::encode(Sha256::digest(bytes)),"platform":platform,
            "sequence":sequence,"expires_unix":sequence.checked_add(14*86400).ok_or("publication expiry overflow")?,"artifacts":inventory});
        if let Some((build, current, sealed)) = &provenance {
            let envelope = sealed
                .receipts
                .get(name)
                .ok_or("missing signed journey receipt")?;
            let record = receipts::authenticate(envelope)?;
            record.live(receipts::now()?)?;
            record.bind(root, build, current)?;
            let receipt = serde_json::to_vec(envelope)?;
            let receipt_sha = hex::encode(Sha256::digest(&receipt));
            let object = stage.join("objects").join(&receipt_sha);
            if object.try_exists()? && hash(&object)? != receipt_sha {
                return Err("qualification receipt object collision".into());
            }
            fs::write(object, receipt)?;
            publication["schema_version"] = json!(2);
            publication["provenance"] = json!({"build_commit":build.build_commit,"build_source_inputs_sha256":build.source_inputs_sha256,
                "build_inputs_sha256":build.build_inputs_sha256,"qualification_inputs_sha256":record.qualification_inputs_sha256,"qualification_receipt_sha256":receipt_sha});
        }
        let metadata = serde_json::to_vec(&publication)?;
        if metadata.len() > 1 << 20 {
            return Err("public metadata exceeds 1 MiB".into());
        }
        let private = tempfile::tempdir()?;
        let message = private.path().join("metadata");
        let signature = private.path().join("signature");
        fs::write(&message, &metadata)?;
        sign(&message, &signature)?;
        let destination = stage.join(&commit).join(name);
        fs::create_dir_all(&destination)?;
        write(
            destination.join(format!("{platform}.json")),
            &json!({"metadata":String::from_utf8(metadata)?,"signature":fs::read_to_string(signature)?}),
        )?;
        copy(
            destination.join(format!("{platform}.json")),
            stage.join("latest").join(manifest),
        )?;
        println!(
            "{}",
            json!({"stage":"public-snapshot-signed","demo":name,"commit":commit,"artifacts":inventory.len()})
        );
    }
    if fingerprints::current_commit(root)? != controller
        || fingerprints::fingerprint_at(root, fingerprints::Group::Source, &controller)? != source
    {
        return Err("source changed during publication construction".into());
    }
    Ok((commit, names.into_iter().collect()))
}

pub(super) fn publish(packages: &Path) -> Result<()> {
    let root = std::env::current_dir()?.canonicalize()?;
    let packages = packages.canonicalize()?;
    let cancel = Cancellation::install()?;
    let private = tempfile::Builder::new()
        .prefix("fastgentic-native-demo-publication-")
        .tempdir()?;
    let external = independent_origin::selected()?;
    if let Some(origin) = &external {
        origin.verify_live(&root, &cancel, true)?;
    }
    let publisher = external.as_ref().map_or(REPO, |o| o.repository.as_str());
    let stage = private.path().join("snapshot");
    let sequence = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let (commit, _) = snapshot(
        &root,
        &packages,
        &stage,
        sequence,
        &cancel,
        signing::metadata,
    )?;
    let checkout = private.path().join("branch");
    fs::create_dir(&checkout)?;
    let format = String::from_utf8(capture(
        Command::new("git")
            .args(["rev-parse", "--show-object-format"])
            .env_remove("MINISIGN_SECRET_KEY"),
    )?)?;
    let object_format = match external.as_ref().map(|o| o.commit.len()) {
        Some(40) => "sha1",
        Some(64) => "sha256",
        _ => format.trim(),
    };
    let authenticated = |args: &[&str]| {
        let mut git = Command::new("git");
        git.args([
            "-c",
            "credential.helper=",
            "-c",
            "credential.helper=!gh auth git-credential",
        ])
        .args(args)
        .current_dir(&checkout);
        git
    };
    let execute =
        |command: &mut Command, stage: &str| source_build::execute(command, stage, 600, &cancel);
    execute(
        Command::new("git")
            .args(["init", &format!("--object-format={object_format}")])
            .current_dir(&checkout),
        "initialize-publication-branch",
    )?;
    execute(
        Command::new("git")
            .args([
                "remote",
                "add",
                "origin",
                &format!("https://github.com/{publisher}.git"),
            ])
            .current_dir(&checkout),
        "configure-publication-origin",
    )?;
    // Fetch succeeds only for an existing branch; distinguish absence using a
    // read-only reference query, never overwrite a failed fetch with an orphan.
    let remote = private.path().join("remote-refs");
    execute(
        authenticated(&["ls-remote", "--heads", "origin", "demo-publications"])
            .stdout(fs::File::create(&remote)?),
        "inspect-publication-reference",
    )?;
    if fs::metadata(remote)?.len() > 0 {
        if external.is_some() {
            return Err("independent destination changed before publication".into());
        }
        execute(
            &mut authenticated(&["fetch", "--depth=1", "origin", "demo-publications"]),
            "fetch-publication-branch",
        )?;
        execute(
            &mut authenticated(&["switch", "-c", "demo-publications", "FETCH_HEAD"]),
            "checkout-publication-branch",
        )?;
    } else {
        execute(
            &mut authenticated(&["switch", "--orphan", "demo-publications"]),
            "initialize-first-publication",
        )?;
    }
    validate_checkout(&checkout, &checkout, &mut 0)?;
    // Existing content-addressed objects must be identical. A same-commit index
    // may refresh expiry, preserving the established version-1 protocol.
    for entry in fs::read_dir(stage.join("objects"))? {
        let source = entry?.path();
        let destination = checkout
            .join("objects")
            .join(source.file_name().ok_or("invalid object")?);
        if destination.try_exists()? && hash(&destination)? != hash(&source)? {
            return Err("public immutable object collision".into());
        }
    }
    copy(stage.join("objects"), checkout.join("objects"))?;
    copy(stage.join(&commit), checkout.join(&commit))?;
    copy(stage.join("latest"), checkout.join("latest"))?;
    execute(
        &mut authenticated(&["add", "objects", "latest", &commit]),
        "stage-publication-objects",
    )?;
    execute(
        &mut authenticated(&[
            "-c",
            "user.name=Fastgentic release",
            "-c",
            "user.email=release@fastgentic.invalid",
            "commit",
            "-m",
            &format!("Publish authenticated demo snapshots {sequence}"),
        ]),
        "commit-publication-objects",
    )?;
    if let Some(origin) = &external {
        origin.verify_live(&root, &cancel, true)?;
    }
    execute(
        &mut authenticated(&["push", "origin", "HEAD:refs/heads/demo-publications"]),
        "append-publication-objects",
    )?;
    Ok(())
}

pub(super) fn inspect_packages(packages: &Path, target: &str) -> Result<()> {
    let catalog = build_provenance::catalog(Path::new("."))?;
    inspect_catalog(packages, &catalog, target)
}

pub(super) fn artifact_identity(package: &Path, cancel: &Cancellation) -> Result<String> {
    if !package.symlink_metadata()?.is_dir() {
        return Err("artifact identity requires a real package directory".into());
    }
    let mut inventory = Vec::new();
    walk(package, package, None, &mut inventory, cancel, &mut 0)?;
    if inventory.is_empty() {
        return Err("empty artifact identity".into());
    }
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(&inventory)?)))
}
fn inspect_catalog(packages: &Path, catalog: &Value, target: &str) -> Result<()> {
    let cancel = Cancellation::install()?;
    let packages = packages.canonicalize()?;
    let entries = catalog["demos"]
        .as_array()
        .ok_or("missing public demo catalog")?;
    if catalog["schema_version"] != 1 || entries.is_empty() || entries.len() > 64 {
        return Err("invalid public demo catalog".into());
    }
    let mut allowed = BTreeSet::from(["SOURCE-INPUTS.json".to_owned()]);
    if packages.join("QUALIFIED.json").try_exists()? {
        allowed.insert("QUALIFIED.json".to_owned());
    }
    for entry in entries {
        let name = entry["id"].as_str().ok_or("missing demo identity")?;
        safe(name)?;
        if name.contains('/') || !allowed.insert(name.to_owned()) {
            return Err("invalid or duplicate public demo root".into());
        }
    }
    for entry in fs::read_dir(&packages)?.take(67) {
        let entry = entry?;
        if !allowed.remove(
            entry
                .file_name()
                .to_str()
                .ok_or("invalid public package name")?,
        ) {
            return Err("undeclared file or private directory in public upload root".into());
        }
    }
    if !allowed.is_empty() {
        return Err("public package upload is incomplete".into());
    }
    let stamp_path = packages.join("SOURCE-INPUTS.json");
    let metadata = stamp_path.symlink_metadata()?;
    if !metadata.is_file() || metadata.len() > 1 << 20 {
        return Err("unsafe public source stamp object".into());
    }
    let stamp = read(stamp_path)?;
    match stamp["schema_version"].as_u64() {
        Some(1)
            if stamp.as_object().is_some_and(|fields| fields.len() == 2)
                && stamp["source_inputs_sha256"]
                    .as_str()
                    .is_some_and(build_provenance::digest) => {}
        Some(2) => {
            let stamp = build_provenance::BuildStamp::load_for(&packages, target)?;
            let names: BTreeSet<_> = entries
                .iter()
                .filter_map(|entry| entry["id"].as_str())
                .collect();
            if stamp
                .artifacts
                .keys()
                .map(String::as_str)
                .collect::<BTreeSet<_>>()
                != names
            {
                return Err("build stamp contains undeclared artifact names".into());
            }
        }
        _ => return Err("unsupported or unsafe public source stamp".into()),
    }
    if packages.join("QUALIFIED.json").try_exists()? {
        let sealed: receipts::Sealed =
            build_provenance::json_file(&packages.join("QUALIFIED.json"))?;
        let names: BTreeSet<_> = entries
            .iter()
            .filter_map(|entry| entry["id"].as_str())
            .collect();
        if sealed.schema_version != 1
            || sealed
                .receipts
                .keys()
                .map(String::as_str)
                .collect::<BTreeSet<_>>()
                != names
        {
            return Err("invalid public qualification receipt collection".into());
        }
        for (name, envelope) in &sealed.receipts {
            if receipts::authenticate_for(envelope, target)?.demo != *name {
                return Err("qualification receipt names another public package".into());
            }
        }
    }
    for entry in entries {
        let package = packages.join(entry["id"].as_str().ok_or("missing demo identity")?);
        if !package.symlink_metadata()?.is_dir() {
            return Err("public demo root must be a real directory".into());
        }
        let mut inventory = Vec::new();
        walk(&package, &package, None, &mut inventory, &cancel, &mut 0)?;
        if inventory.is_empty() {
            return Err("empty public demo upload".into());
        }
    }
    println!(
        "{}",
        json!({"stage":"public-upload-inspection","passed":true,"demos":entries.len()})
    );
    Ok(())
}

fn validate_checkout(root: &Path, directory: &Path, count: &mut usize) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if directory == root && entry.file_name() == ".git" {
            continue;
        }
        *count += 1;
        if *count > 100000 {
            return Err("publication branch exceeds its tree bound".into());
        }
        let metadata = entry.path().symlink_metadata()?;
        if metadata.is_dir() {
            validate_checkout(root, &entry.path(), count)?;
        } else if !metadata.is_file() {
            return Err("publication branch contains an unsafe filesystem object".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an actual prepared public demo package; checks bytes without publishing"]
    fn actual_prepared_package_passes_streaming_public_inspection() {
        let package = PathBuf::from(
            std::env::var_os("FASTGENTIC_PUBLIC_PACKAGE").expect("set actual prepared package"),
        );
        let mut inventory = Vec::new();
        walk(
            &package,
            &package,
            None,
            &mut inventory,
            &Cancellation::fixture(),
            &mut 0,
        )
        .unwrap();
        assert!(!inventory.is_empty());
        assert!(inventory.iter().any(|item| {
            item["path"]
                .as_str()
                .is_some_and(|path| path.contains("toml_edit-0.25.21+spec-1.1.0"))
        }));
    }
    #[test]
    fn public_upload_root_cannot_include_an_undeclared_private_factory() {
        let temporary = tempfile::tempdir().unwrap();
        let catalog =
            read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/demos/catalog.json"))
                .unwrap();
        for entry in catalog["demos"].as_array().unwrap() {
            let dir = temporary.path().join(entry["id"].as_str().unwrap());
            fs::create_dir(&dir).unwrap();
            fs::write(dir.join("app.js"), b"console.log('public fixture');").unwrap();
        }
        write(
            temporary.path().join("SOURCE-INPUTS.json"),
            &json!({"schema_version":1,"source_inputs_sha256":"a".repeat(64)}),
        )
        .unwrap();
        inspect_catalog(temporary.path(), &catalog, &build_provenance::platform()).unwrap();
        fs::create_dir(temporary.path().join("private-factory")).unwrap();
        assert!(
            inspect_catalog(temporary.path(), &catalog, &build_provenance::platform()).is_err()
        );
        fs::remove_dir(temporary.path().join("private-factory")).unwrap();
        let first = catalog["demos"][0]["id"].as_str().unwrap();
        fs::write(
            temporary.path().join(first).join("app.js"),
            b"MINISIGN_SECRET_KEY=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        )
        .unwrap();
        assert!(
            inspect_catalog(temporary.path(), &catalog, &build_provenance::platform()).is_err()
        );
    }
    #[test]
    #[cfg(unix)]
    fn publication_inputs_and_branch_cannot_follow_symlinks() {
        let temporary = tempfile::tempdir().unwrap();
        let package = temporary.path().join("package");
        let objects = temporary.path().join("objects");
        fs::create_dir(&package).unwrap();
        fs::create_dir(&objects).unwrap();
        let outside = temporary.path().join("outside");
        fs::write(&outside, b"outside must remain unchanged").unwrap();
        std::os::unix::fs::symlink(&outside, package.join("alias")).unwrap();
        assert!(
            collect(
                &package,
                &package,
                &objects,
                &mut Vec::new(),
                &Cancellation::fixture()
            )
            .is_err()
        );
        assert!(validate_checkout(&package, &package, &mut 0).is_err());
        assert_eq!(fs::read(outside).unwrap(), b"outside must remain unchanged");
    }
    #[test]
    #[ignore = "requires native Minisign; uses disposable signing keys and no remote writes"]
    fn actual_signed_snapshot_preserves_legacy_metadata_and_raw_signature_contract() {
        use base64::{Engine, engine::general_purpose::STANDARD};
        use std::process::Stdio;
        let temporary = tempfile::tempdir().unwrap();
        let repository = temporary.path().join("repository");
        fs::create_dir_all(repository.join("scripts/demos")).unwrap();
        fs::create_dir(repository.join("examples")).unwrap();
        let repository = repository.canonicalize().unwrap();
        let git = |arguments: &[&str]| {
            run(Command::new("git")
                .args(arguments)
                .current_dir(&repository)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env(
                    "GIT_CONFIG_GLOBAL",
                    temporary.path().join("fixture-global-config"),
                )
                .env("GIT_CONFIG_COUNT", "0")
                .env_remove("MINISIGN_SECRET_KEY"))
            .unwrap()
        };
        git(&["init", "--object-format=sha256"]);
        fs::write(repository.join("Cargo.toml"), "fixture source input").unwrap();
        write(
            repository.join("scripts/demos/catalog.json"),
            &json!({"schema_version":1,"demos":[{"id":"fixture","manifest":"examples/demo.json"}]}),
        )
        .unwrap();
        let platform = "portable";
        write(
            repository.join("examples/demo.json"),
            &json!({"schema_version":1,"id":"fixture","platforms":[platform]}),
        )
        .unwrap();
        git(&["add", "."]);
        git(&[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@invalid",
            "commit",
            "-m",
            "fixture inputs",
        ]);
        let commit = fingerprints::current_commit(&repository).unwrap();
        let source =
            fingerprints::fingerprint_at(&repository, fingerprints::Group::Source, &commit)
                .unwrap();
        let packages = temporary.path().join("packages");
        fs::create_dir_all(packages.join("fixture")).unwrap();
        write(
            packages.join("SOURCE-INPUTS.json"),
            &json!({"schema_version":1,"source_inputs_sha256":source}),
        )
        .unwrap();
        fs::write(packages.join("fixture/runtime"), b"\0asm fixture component").unwrap();
        let key = temporary.path().join("key");
        let public = temporary.path().join("public");
        assert!(
            Command::new("minisign")
                .args(["-G", "-E", "-W", "-s"])
                .arg(&key)
                .arg("-p")
                .arg(&public)
                .stdout(Stdio::null())
                .status()
                .unwrap()
                .success()
        );
        let secret = fs::read(key).unwrap();
        let output = temporary.path().join("output");
        let sign = |message: &Path, signature: &Path| {
            signing::sign_verify_mode(message, signature, &secret, &public, true)
        };
        snapshot(
            &repository,
            &packages,
            &output,
            1800000000,
            &Cancellation::fixture(),
            sign,
        )
        .unwrap();
        let envelope = read(
            output
                .join(&commit)
                .join("fixture")
                .join(format!("{platform}.json")),
        )
        .unwrap();
        let metadata: Value = serde_json::from_str(envelope["metadata"].as_str().unwrap()).unwrap();
        assert_eq!(metadata["schema_version"], 1);
        assert_eq!(metadata["commit"], commit);
        assert_eq!(metadata["source_inputs_sha256"], source);
        assert_eq!(metadata["artifacts"][0]["executable"], false);
        let signature = STANDARD
            .decode(
                envelope["signature"]
                    .as_str()
                    .unwrap()
                    .lines()
                    .nth(1)
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(&signature[..2], b"Ed");
        assert!(
            !envelope.to_string().contains(
                std::str::from_utf8(&secret)
                    .unwrap()
                    .lines()
                    .nth(1)
                    .unwrap()
            )
        );
        fs::write(
            packages.join("fixture/private"),
            b"MINISIGN_SECRET_KEY=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        )
        .unwrap();
        assert!(
            snapshot(
                &repository,
                &packages,
                &temporary.path().join("rejected"),
                1800000001,
                &Cancellation::fixture(),
                sign
            )
            .is_err()
        );
    }
    #[test]
    fn private_material_and_unsafe_paths_are_rejected() {
        for path in ["../key", "/key", "a//b", "a/.secret", "a\\b"] {
            assert!(safe(path).is_err());
        }
        assert!(safe("web/assets/app-123.js").is_ok());
        assert!(safe("notices/toml_edit-0.25.21+spec-1.1.0/LICENSE-MIT").is_ok());
        assert!(credential_material(
            concat!(
                "-----BEGIN ",
                "PRIVATE KEY-----\nAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\n"
            )
            .as_bytes()
        ));
        assert!(credential_material(
            b"MINISIGN_SECRET_KEY=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
        ));
        assert!(!credential_material(
            concat!(
                "Template: -----BEGIN ",
                "PRIVATE KEY----- followed by a placeholder"
            )
            .as_bytes()
        ));
    }
    #[test]
    fn streaming_collection_binds_raw_and_compressed_bytes_and_cross_chunk_secrets() {
        let private = tempfile::tempdir().unwrap();
        let root = private.path().join("package");
        let objects = private.path().join("objects");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&objects).unwrap();
        fs::write(root.join("large"), vec![b'a'; (16 << 20) + 1]).unwrap();
        fs::write(root.join("small"), b"\x7fELFexample").unwrap();
        assert!(
            collect(
                &root,
                &root,
                &objects,
                &mut Vec::new(),
                &Cancellation::fixture()
            )
            .is_err()
        );
        fs::write(root.join("small"), b"\0asm example").unwrap();
        let mut inventory = Vec::new();
        let cancel = Cancellation::fixture();
        collect(&root, &root, &objects, &mut inventory, &cancel).unwrap();
        assert_eq!(inventory.len(), 2);
        let compressed =
            fs::read(objects.join(inventory[0]["transport"]["sha256"].as_str().unwrap())).unwrap();
        let mut decoder = flate2::read::GzDecoder::new(compressed.as_slice());
        let mut restored = Vec::new();
        decoder.read_to_end(&mut restored).unwrap();
        assert_eq!(
            hex::encode(Sha256::digest(&restored)),
            inventory[0]["sha256"]
        );
        assert_eq!(inventory[1]["executable"], false);
        let mut secret = vec![b'x'; 65520];
        secret.extend_from_slice(b"MINISIGN_SECRET_KEY=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
        fs::write(root.join("secret"), secret).unwrap();
        assert!(collect(&root, &root, &objects, &mut Vec::new(), &cancel).is_err());
    }
}
