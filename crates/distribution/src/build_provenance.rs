//! Original build identity is preserved when publisher-only commits reuse bytes.
use super::*;
use crate::qualification::cancellation::Cancellation;
use serde::{Deserialize, Serialize};
use std::io::Write;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BuildStamp {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub independent_origin_sha256: Option<String>,
    pub schema_version: u32,
    pub build_commit: String,
    pub source_inputs_sha256: String,
    pub build_inputs_sha256: String,
    pub platform: String,
    pub artifacts: BTreeMap<String, String>,
}
pub(super) fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}
pub(super) fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub(super) fn commit(value: &str) -> bool {
    [40, 64].contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
// Set once at command admission, before starting any workers. Every reader,
// including receipt verification and publication, uses the same scope.
static ONLY: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub(super) fn select(id: &str) -> Result<()> {
    if !demos(Path::new("."))?.contains_key(id) {
        return Err("unknown example".into());
    }
    ONLY.set(id.into())
        .map_err(|_| "example selection already fixed".into())
}
pub(super) fn selected() -> Option<&'static str> {
    ONLY.get().map(String::as_str)
}
fn scoped(mut catalog: Value, only: Option<&str>) -> Result<Value> {
    if let Some(id) = only {
        let entries = catalog["demos"]
            .as_array_mut()
            .ok_or("missing demo catalog")?;
        entries.retain(|entry| entry["id"].as_str() == Some(id));
        if entries.len() != 1 {
            return Err("unknown or duplicate example".into());
        }
    }
    Ok(catalog)
}
pub(super) fn catalog(repository: &Path) -> Result<Value> {
    scoped(
        read(repository.join("scripts/demos/catalog.json"))?,
        selected(),
    )
}
pub(super) fn demos(repository: &Path) -> Result<BTreeMap<String, String>> {
    let catalog = catalog(repository)?;
    let entries = catalog["demos"].as_array().ok_or("missing demo catalog")?;
    if catalog["schema_version"] != 1 || entries.is_empty() || entries.len() > 64 {
        return Err("invalid demo catalog".into());
    }
    let mut result = BTreeMap::new();
    for entry in entries {
        let name = entry["id"].as_str().ok_or("missing demo identity")?;
        if name.is_empty()
            || name.len() > 64
            || !name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err("invalid demo identity".into());
        }
        let manifest = entry["manifest"].as_str().ok_or("missing demo manifest")?;
        if Path::new(manifest).is_absolute()
            || manifest
                .split('/')
                .any(|part| part.is_empty() || part.starts_with('.'))
            || manifest.contains('\\')
        {
            return Err("unsafe demo manifest".into());
        }
        if result
            .insert(name.to_owned(), manifest.to_owned())
            .is_some()
        {
            return Err("duplicate demo identity".into());
        }
    }
    Ok(result)
}
#[derive(Serialize, Debug, Default, PartialEq)]
pub(super) struct DemoTools {
    pub models: bool,
    pub bun: bool,
}

/// Publisher inputs only. The installed CLI reads this plan from authenticated WASM.
pub(super) fn launch(path: &Path) -> Result<Value> {
    let descriptor: Value = json_file(path)?;
    if descriptor["schema_version"] != 2 {
        return Ok(descriptor);
    }
    let source = path.with_file_name("launch.json");
    if !source.symlink_metadata()?.is_file() {
        return Err("expected a launch definition".into());
    }
    let plan: Value = json_file(&source)?;
    if plan["schema_version"] != 1
        || plan["platforms"] != json!(["portable"])
        || plan["id"] != descriptor["id"]
        || plan["version"] != descriptor["version"]
    {
        return Err("incompatible descriptor and launch definition".into());
    }
    Ok(plan)
}

/// The aggregate gate keeps the union of all declared tool dependencies.
/// A missing or malformed declaration cannot silently disable a tool check.
pub(super) fn demo_tools(repository: &Path) -> Result<DemoTools> {
    let manifests = demos(repository)?;
    let entries = catalog(repository)?;
    let mut tools = DemoTools::default();
    for entry in entries["demos"].as_array().ok_or("missing catalogue")? {
        let id = entry["id"].as_str().ok_or("invalid demo ID")?;
        let manifest: Value =
            launch(&repository.join(manifests.get(id).ok_or("undeclared demo")?))?;
        tools.models |= !crate::rig::selected(id)
            && !manifest["models"]
                .as_array()
                .ok_or("invalid model declarations")?
                .is_empty();
        let args = entry["builder"]["arguments"]
            .as_array()
            .ok_or("invalid builder arguments")?;
        tools.bun |= args
            .iter()
            .any(|value| value == "$bun" || value == "$bun_license");
    }
    Ok(tools)
}

pub(super) fn json_file<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let metadata = path.symlink_metadata()?;
    if !metadata.is_file() || metadata.len() > 1 << 20 {
        return Err("unsupported provenance file type or size".into());
    }
    serde_json::from_slice(&fs::read(path)?).map_err(|_| "invalid provenance document".into())
}
pub(super) fn create_json(path: &Path, value: &impl Serialize) -> Result<()> {
    write_json(path, value, false)
}
pub(super) fn replace_json(path: &Path, value: &impl Serialize) -> Result<()> {
    if path.try_exists()? {
        let metadata = path.symlink_metadata()?;
        if !metadata.is_file() || metadata.len() > 1 << 20 {
            return Err("unsafe existing receipt file".into());
        }
    }
    write_json(path, value, true)
}
fn write_json(path: &Path, value: &impl Serialize, replace: bool) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    if bytes.len() > 1 << 20 {
        return Err("provenance document exceeds its bound".into());
    }
    let mut file =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("missing provenance parent")?)?;
    file.write_all(&bytes)?;
    file.write_all(b"\n")?;
    file.as_file().sync_all()?;
    if replace {
        file.persist(path).map_err(|error| error.error)?;
    } else {
        file.persist_noclobber(path).map_err(|error| error.error)?;
    }
    Ok(())
}
impl BuildStamp {
    pub(super) fn load(packages: &Path) -> Result<Self> {
        Self::load_for(packages, &platform())
    }
    pub(super) fn load_for(packages: &Path, target: &str) -> Result<Self> {
        let stamp: Self = json_file(&packages.join("SOURCE-INPUTS.json"))?;
        if stamp.schema_version != 2
            || !commit(&stamp.build_commit)
            || !digest(&stamp.source_inputs_sha256)
            || !digest(&stamp.build_inputs_sha256)
            || stamp.platform != target
            || stamp.artifacts.is_empty()
            || stamp.artifacts.len() > 64
            || stamp.artifacts.values().any(|value| !digest(value))
        {
            return Err("invalid original build provenance".into());
        }
        Ok(stamp)
    }
    pub(super) fn verify_bytes(
        &self,
        repository: &Path,
        packages: &Path,
        cancel: &Cancellation,
    ) -> Result<()> {
        let names = demos(repository)?;
        if names.keys().collect::<BTreeSet<_>>() != self.artifacts.keys().collect() {
            return Err("cached artifact inventory differs from current catalog".into());
        }
        for name in names.keys() {
            if demo_publication::artifact_identity(&packages.join(name), cancel)?
                != self.artifacts[name]
            {
                return Err("cached runtime bytes differ from original build inventory".into());
            }
        }
        Ok(())
    }
    pub(super) fn verify_origin(&self, repository: &Path, current: &Value) -> Result<()> {
        if self.independent_origin_sha256 != independent_origin::binding()?
            || (self.independent_origin_sha256.is_some() && self.build_commit != current["commit"])
        {
            return Err("independent origin or controller attempt mismatch".into());
        }
        if current["build_inputs_sha256"] != self.build_inputs_sha256 {
            return Err("cached build inputs differ from current runtime build".into());
        }
        run(Command::new("git")
            .args([
                "merge-base",
                "--is-ancestor",
                &self.build_commit,
                current["commit"]
                    .as_str()
                    .ok_or("missing publication commit")?,
            ])
            .current_dir(repository)
            .env_remove("MINISIGN_SECRET_KEY"))?;
        if fingerprints::fingerprint_at(
            repository,
            fingerprints::Group::Source,
            &self.build_commit,
        )? != self.source_inputs_sha256
            || fingerprints::fingerprint_at(
                repository,
                fingerprints::Group::Build,
                &self.build_commit,
            )? != self.build_inputs_sha256
        {
            return Err("original build source identity does not match its recorded commit".into());
        }
        Ok(())
    }
}
pub(super) fn record(packages: &Path, expected_inputs: Option<&Path>) -> Result<()> {
    let repository = std::env::current_dir()?.canonicalize()?;
    let packages = packages.canonicalize()?;
    let cancel = Cancellation::install()?;
    let expected: Option<Value> = expected_inputs.map(json_file).transpose()?;
    let before = fingerprints::identities(&repository)?;
    if expected.as_ref().is_some_and(|value| value != &before) {
        return Err("source changed since the actual build began".into());
    }
    record_at(&repository, &packages, &cancel, Some(&before))
}
fn record_at(
    repository: &Path,
    packages: &Path,
    cancel: &Cancellation,
    expected: Option<&Value>,
) -> Result<()> {
    let current = fingerprints::identities(repository)?;
    if expected.is_some_and(|value| value != &current) {
        return Err("source changed before original build recording".into());
    }
    let mut artifacts = BTreeMap::new();
    for name in demos(repository)?.keys() {
        artifacts.insert(
            name.clone(),
            demo_publication::artifact_identity(&packages.join(name), cancel)?,
        );
    }
    let stamp = BuildStamp {
        independent_origin_sha256: independent_origin::binding()?,
        schema_version: 2,
        build_commit: current["commit"]
            .as_str()
            .ok_or("missing build commit")?
            .to_owned(),
        source_inputs_sha256: current["source_inputs_sha256"]
            .as_str()
            .ok_or("missing source identity")?
            .to_owned(),
        build_inputs_sha256: current["build_inputs_sha256"]
            .as_str()
            .ok_or("missing build identity")?
            .to_owned(),
        platform: platform(),
        artifacts,
    };
    if fingerprints::identities(repository)? != current {
        return Err("source changed during original build recording".into());
    }
    create_json(&packages.join("SOURCE-INPUTS.json"), &stamp)?;
    println!(
        "{}",
        json!({"stage":"original-demo-build","build_commit":stamp.build_commit,"passed":true})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn git(repository: &Path, args: &[&str]) {
        run(Command::new("git")
            .args(args)
            .current_dir(repository)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                repository.join("fixture-global-config"),
            )
            .env("GIT_CONFIG_COUNT", "0")
            .env_remove("MINISIGN_SECRET_KEY"))
        .unwrap();
    }
    #[test]
    fn publisher_repair_keeps_original_build_but_runtime_and_byte_changes_cannot_reuse_it() {
        use crate::receipts::{self, Envelope, Record, Sealed};
        use base64::{Engine, engine::general_purpose::STANDARD};
        use ed25519_dalek::{Signer, SigningKey};
        let temporary = tempfile::tempdir().unwrap();
        let repository = temporary.path().join("repo");
        let packages = temporary.path().join("packages");
        for directory in [
            "src",
            "examples",
            "scripts/demos",
            "crates/distribution/src",
            ".github/workflows",
        ] {
            fs::create_dir_all(repository.join(directory)).unwrap();
        }
        fs::create_dir_all(packages.join("fixture")).unwrap();
        fs::write(repository.join("src/main.rs"), b"runtime input").unwrap();
        fs::write(
            repository.join("crates/distribution/src/demo_publication.rs"),
            b"publisher input",
        )
        .unwrap();
        fs::write(
            repository.join(".github/workflows/demo-build.yml"),
            b"build recipe",
        )
        .unwrap();
        fs::write(
            repository.join(".github/workflows/demo-qualify.yml"),
            b"qualify recipe",
        )
        .unwrap();
        write(
            repository.join("scripts/demos/catalog.json"),
            &json!({"schema_version":1,"demos":[{"id":"fixture","manifest":"examples/demo.json"}]}),
        )
        .unwrap();
        write(
            repository.join("examples/demo.json"),
            &json!({"schema_version":1,"id":"fixture","platforms":[platform(),"macos-aarch64"]}),
        )
        .unwrap();
        fs::write(packages.join("fixture/runtime"), b"runtime bytes").unwrap();
        git(&repository, &["init", "--object-format=sha256", "-q"]);
        git(&repository, &["add", "."]);
        git(
            &repository,
            &[
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@invalid",
                "commit",
                "-qm",
                "initial inputs",
            ],
        );
        let original = fingerprints::current_commit(&repository).unwrap();
        let cancel = Cancellation::fixture();
        record_at(&repository, &packages, &cancel, None).unwrap();
        let stamp = BuildStamp::load(&packages).unwrap();
        let inputs = fingerprints::identities(&repository).unwrap();
        let completed = receipts::now().unwrap();
        let record = Record {
            independent_origin_sha256: None,
            repository: REPO.to_owned(),
            schema_version: 1,
            kind: receipts::KIND.to_owned(),
            passed: true,
            demo: "fixture".into(),
            build_commit: stamp.build_commit.clone(),
            build_source_inputs_sha256: stamp.source_inputs_sha256.clone(),
            build_inputs_sha256: stamp.build_inputs_sha256.clone(),
            qualification_commit: original.clone(),
            qualification_inputs_sha256: inputs["qualification_inputs_sha256"]
                .as_str()
                .unwrap()
                .to_owned(),
            platform: platform(),
            manifest_sha256: hash(&repository.join("examples/demo.json")).unwrap(),
            artifact_sha256: stamp.artifacts["fixture"].clone(),
            tools_sha256: "a".repeat(64),
            completed_unix: completed,
            expires_unix: completed + receipts::LIFETIME,
        };
        let key = SigningKey::from_bytes(&[42; 32]);
        let mut public = b"Ed12345678".to_vec();
        public.extend(key.verifying_key().as_bytes());
        let public = format!("untrusted comment: fixture\n{}", STANDARD.encode(public));
        let mut wrong_origin = record.clone();
        wrong_origin.independent_origin_sha256 = Some("1".repeat(64));
        assert!(wrong_origin.bind_runtime(&repository, &stamp).is_err());
        let mut stale_stamp = stamp.clone();
        stale_stamp.independent_origin_sha256 = Some("2".repeat(64));
        assert!(stale_stamp.verify_origin(&repository, &inputs).is_err());
        assert!(
            wrong_origin
                .bind_runtime(&repository, &stale_stamp)
                .is_err()
        );
        let metadata = serde_json::to_string(&record).unwrap();
        let mut signature = b"Ed12345678".to_vec();
        signature.extend(key.sign(metadata.as_bytes()).to_bytes());
        let envelope = Envelope {
            metadata,
            signature: format!("untrusted comment: fixture\n{}", STANDARD.encode(signature)),
        };
        let authenticate = |envelope: &Envelope| -> Result<Record> {
            signing::verify_with_public(
                envelope.metadata.as_bytes(),
                &envelope.signature,
                &public,
            )?;
            let record: Record = serde_json::from_str(&envelope.metadata)?;
            record.shape(&platform())?;
            Ok(record)
        };
        let records = temporary.path().join("records");
        fs::create_dir(&records).unwrap();
        let candidate = records.join("fixture.json");
        create_json(
            &candidate,
            &receipts::Candidate::Fresh {
                record: Box::new(record.clone()),
            },
        )
        .unwrap();
        let sign = |metadata: &str| -> Result<String> {
            let mut packet = b"Ed12345678".to_vec();
            packet.extend(key.sign(metadata.as_bytes()).to_bytes());
            Ok(format!(
                "untrusted comment: fixture\n{}",
                STANDARD.encode(packet)
            ))
        };
        // Exercise foreign receipts on the Ubuntu signer. An Apple build cannot
        // enter the native cache, and both the stamp and record must match.
        let apple = "macos-aarch64";
        if platform() != apple {
            let source = packages.join("SOURCE-INPUTS.json");
            let mut remote = stamp.clone();
            remote.platform = apple.into();
            replace_json(&source, &remote).unwrap();
            assert!(BuildStamp::load(&packages).is_err());
            let seal = || {
                receipt_signing::seal_at(
                    &repository,
                    receipt_signing::Bundle {
                        packages: &packages,
                        records: &records,
                        target: apple,
                    },
                    &inputs,
                    &cancel,
                    sign,
                    |envelope| {
                        signing::verify_with_public(
                            envelope.metadata.as_bytes(),
                            &envelope.signature,
                            &public,
                        )?;
                        let rec: Record = serde_json::from_str(&envelope.metadata)?;
                        rec.shape(apple)?;
                        Ok(rec)
                    },
                )
            };
            assert!(seal().is_err(), "native record with a foreign build");
            let mut other = record.clone();
            other.platform = apple.into();
            assert!(other.live(completed).is_err());
            replace_json(
                &candidate,
                &receipts::Candidate::Fresh {
                    record: Box::new(other),
                },
            )
            .unwrap();
            seal().unwrap();
            let foreign: Sealed = json_file(&packages.join("QUALIFIED.json")).unwrap();
            let verified: Record =
                serde_json::from_str(&foreign.receipts["fixture"].metadata).unwrap();
            assert_eq!(verified.platform, apple);
            replace_json(&source, &stamp).unwrap();
            assert!(seal().is_err(), "foreign seal with a native build");
            replace_json(
                &candidate,
                &receipts::Candidate::Fresh {
                    record: Box::new(record.clone()),
                },
            )
            .unwrap();
        }
        receipt_signing::seal_at(
            &repository,
            receipt_signing::Bundle {
                packages: &packages,
                records: &records,
                target: &platform(),
            },
            &inputs,
            &cancel,
            sign,
            authenticate,
        )
        .unwrap();
        let first: Sealed = json_file(&packages.join("QUALIFIED.json")).unwrap();
        assert_eq!(first.receipts["fixture"].metadata, envelope.metadata);
        assert_eq!(first.receipts["fixture"].signature, envelope.signature);
        replace_json(
            &candidate,
            &receipts::Candidate::Reused {
                envelope: envelope.clone(),
            },
        )
        .unwrap();
        receipt_signing::seal_at(
            &repository,
            receipt_signing::Bundle {
                packages: &packages,
                records: &records,
                target: &platform(),
            },
            &inputs,
            &cancel,
            |_| Err("reused receipts must never be signed again".into()),
            authenticate,
        )
        .unwrap();
        let reused: Sealed = json_file(&packages.join("QUALIFIED.json")).unwrap();
        assert_eq!(reused.receipts["fixture"].metadata, envelope.metadata);
        assert_eq!(reused.receipts["fixture"].signature, envelope.signature);
        let mut failed = record.clone();
        failed.passed = false;
        replace_json(
            &candidate,
            &receipts::Candidate::Fresh {
                record: Box::new(failed),
            },
        )
        .unwrap();
        assert!(
            receipt_signing::seal_at(
                &repository,
                receipt_signing::Bundle {
                    packages: &packages,
                    records: &records,
                    target: &platform()
                },
                &inputs,
                &cancel,
                |_| Err("failed journey must not reach signer".into()),
                authenticate
            )
            .is_err()
        );
        let preserved: Sealed = json_file(&packages.join("QUALIFIED.json")).unwrap();
        assert_eq!(preserved.receipts["fixture"].signature, envelope.signature);
        fs::write(
            repository.join("crates/distribution/src/demo_publication.rs"),
            b"publisher repair",
        )
        .unwrap();
        git(&repository, &["add", "."]);
        git(
            &repository,
            &[
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@invalid",
                "commit",
                "-qm",
                "publisher fix",
            ],
        );
        let current = fingerprints::identities(&repository).unwrap();
        stamp.verify_origin(&repository, &current).unwrap();
        stamp.verify_bytes(&repository, &packages, &cancel).unwrap();
        receipt_verification::build_with(&repository, &packages, &current, &cancel, authenticate)
            .unwrap();
        receipt_verification::check_record(
            &record,
            &repository,
            &stamp,
            &current,
            &"a".repeat(64),
            completed,
        )
        .unwrap();
        assert!(
            receipt_verification::check_record(
                &record,
                &repository,
                &stamp,
                &current,
                &"b".repeat(64),
                completed
            )
            .is_err()
        );
        assert!(
            receipt_verification::check_record(
                &record,
                &repository,
                &stamp,
                &current,
                &"a".repeat(64),
                record.expires_unix
            )
            .is_err()
        );
        let mut corrupted = envelope.clone();
        corrupted.metadata.push(' ');
        assert!(authenticate(&corrupted).is_err());
        assert_eq!(stamp.build_commit, original);
        assert_ne!(current["commit"], original);
        assert_ne!(current["source_inputs_sha256"], stamp.source_inputs_sha256);
        assert!(
            record_at(&repository, &packages, &cancel, None).is_err(),
            "never overwrite an original build stamp"
        );
        assert_eq!(BuildStamp::load(&packages).unwrap().build_commit, original);
        fs::write(
            repository.join(".github/workflows/demo-qualify.yml"),
            b"changed actual assertion recipe",
        )
        .unwrap();
        git(&repository, &["add", "."]);
        git(
            &repository,
            &[
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@invalid",
                "commit",
                "-qm",
                "new assertions",
            ],
        );
        let new_assertions = fingerprints::identities(&repository).unwrap();
        receipt_verification::build_with(
            &repository,
            &packages,
            &new_assertions,
            &cancel,
            authenticate,
        )
        .unwrap();
        assert!(
            receipt_verification::check_record(
                &record,
                &repository,
                &stamp,
                &new_assertions,
                &"a".repeat(64),
                completed
            )
            .is_err()
        );
        fs::write(packages.join("fixture/runtime"), b"tampered runtime").unwrap();
        assert!(stamp.verify_bytes(&repository, &packages, &cancel).is_err());
        fs::write(repository.join("src/main.rs"), b"runtime source change").unwrap();
        git(&repository, &["add", "."]);
        git(
            &repository,
            &[
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@invalid",
                "commit",
                "-qm",
                "new runtime",
            ],
        );
        assert!(
            stamp
                .verify_origin(&repository, &fingerprints::identities(&repository).unwrap())
                .is_err()
        );
    }
}

#[test]
fn single_selection_requires_one_exact_entry_and_leaves_default_complete() {
    let full = json!({"demos":[{"id":"one"},{"id":"two"}]});
    assert_eq!(scoped(full.clone(), None).unwrap(), full);
    assert_eq!(
        scoped(full.clone(), Some("two")).unwrap()["demos"],
        json!([{"id":"two"}])
    );
    assert!(scoped(full, Some("../two")).is_err());
    assert!(scoped(json!({"demos":[{"id":"two"},{"id":"two"}]}), Some("two")).is_err());
}

#[test]
fn demo_tools_follow_actual_manifest_and_recipe() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("scripts/demos")).unwrap();
    let catalogue = root.join("scripts/demos/catalog.json");
    let declare = |args: Value| {
        fs::write(&catalogue,json!({"schema_version":1,"demos":[{"id":"sample","manifest":"app.json","builder":{"arguments":args}}]}).to_string()).unwrap()
    };
    declare(json!(["$cli"]));
    let file = root.join("app.json");
    fs::write(&file, "{}").unwrap();
    assert!(demo_tools(root).is_err());
    fs::write(&file, r#"{"models":[]}"#).unwrap();
    assert_eq!(demo_tools(root).unwrap(), DemoTools::default());
    declare(json!(["$bun", "$cli"]));
    assert_eq!(
        demo_tools(root).unwrap(),
        DemoTools {
            models: false,
            bun: true
        }
    );
    fs::write(&file, r#"{"models":[{"name":"model"}]}"#).unwrap();
    assert_eq!(
        demo_tools(root).unwrap(),
        DemoTools {
            models: true,
            bun: true
        }
    );
}
