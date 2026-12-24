//! Publication-only receipt sealing; repairs do not alter journey identity.
use super::*;
use crate::{
    build_provenance::{self, BuildStamp},
    qualification::cancellation::Cancellation,
    receipts::{Candidate, Envelope, Sealed, authenticate_for, now},
};
pub(super) struct Bundle<'a> {
    pub packages: &'a Path,
    pub records: &'a Path,
    pub target: &'a str,
}

pub(super) fn sign(packages: &Path, records: &Path, target: &str) -> Result<()> {
    let repository = std::env::current_dir()?.canonicalize()?;
    let packages = packages.canonicalize()?;
    let current = fingerprints::identities(&repository)?;
    let cancel = Cancellation::install()?;
    seal_at(
        &repository,
        Bundle {
            packages: &packages,
            records,
            target,
        },
        &current,
        &cancel,
        |metadata| {
            let temporary = tempfile::tempdir()?;
            let message = temporary.path().join("metadata");
            let signature = temporary.path().join("signature");
            fs::write(&message, metadata)?;
            signing::metadata(&message, &signature)?;
            Ok(fs::read_to_string(signature)?)
        },
        |envelope| authenticate_for(envelope, target),
    )?;
    println!(
        "{}",
        json!({"stage":"qualification-receipts-signed","passed":true})
    );
    Ok(())
}
pub(super) fn seal_at(
    repository: &Path,
    bundle: Bundle<'_>,
    current: &Value,
    cancel: &Cancellation,
    sign: impl Fn(&str) -> Result<String>,
    authenticate: impl Fn(&Envelope) -> Result<crate::receipts::Record>,
) -> Result<()> {
    let Bundle {
        packages,
        records,
        target,
    } = bundle;
    let stamp = BuildStamp::load_for(packages, target)?;
    stamp.verify_origin(repository, current)?;
    stamp.verify_bytes(repository, packages, cancel)?;
    let mut sealed = BTreeMap::new();
    for (name, manifest) in &build_provenance::demos(repository)? {
        let spec = read(repository.join(manifest))?;
        if !spec["platforms"].as_array().is_some_and(|values| {
            values
                .iter()
                .any(|value| value == target || value == "portable")
        }) {
            return Err("demo does not declare the requested signing target".into());
        }
        let candidate: Candidate =
            build_provenance::json_file(&records.join(format!("{name}.json")))?;
        let envelope = match candidate {
            Candidate::Fresh { record } => {
                if record.demo != *name || record.qualification_commit != current["commit"] {
                    return Err("fresh qualification is not from this exact workflow source".into());
                }
                record.live_for(now()?, target)?;
                record.bind(repository, &stamp, current)?;
                let metadata = serde_json::to_string(&record)?;
                let signature = sign(&metadata)?;
                Envelope {
                    metadata,
                    signature,
                }
            }
            Candidate::Reused { envelope } => {
                let record = authenticate(&envelope)?;
                if record.demo != *name {
                    return Err("reused qualification names another demo".into());
                }
                record.live_for(now()?, target)?;
                record.bind(repository, &stamp, current)?;
                envelope
            }
        };
        // Verify even newly created signatures using the compiled native verifier.
        authenticate(&envelope)?;
        sealed.insert(name.clone(), envelope);
    }
    if fingerprints::identities(repository)? != *current {
        return Err("source changed while sealing qualification receipts".into());
    }
    stamp.verify_bytes(repository, packages, cancel)?;
    build_provenance::replace_json(
        &packages.join("QUALIFIED.json"),
        &Sealed {
            schema_version: 1,
            receipts: sealed,
        },
    )?;
    Ok(())
}
