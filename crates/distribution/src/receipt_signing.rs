//! Publication-only receipt sealing; repairs do not alter journey identity.
use super::*;
use crate::{
    build_provenance::{self, BuildStamp},
    qualification::cancellation::Cancellation,
    receipts::{Candidate, Envelope, Sealed, authenticate, now},
};
pub(super) fn sign(packages: &Path, records: &Path) -> Result<()> {
    let repository = std::env::current_dir()?.canonicalize()?;
    let packages = packages.canonicalize()?;
    let current = fingerprints::identities(&repository)?;
    let cancel = Cancellation::install()?;
    seal_at(
        &repository,
        &packages,
        records,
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
        authenticate,
    )?;
    println!(
        "{}",
        json!({"stage":"qualification-receipts-signed","passed":true})
    );
    Ok(())
}
pub(super) fn seal_at(
    repository: &Path,
    packages: &Path,
    records: &Path,
    current: &Value,
    cancel: &Cancellation,
    sign: impl Fn(&str) -> Result<String>,
    authenticate: impl Fn(&Envelope) -> Result<crate::receipts::Record>,
) -> Result<()> {
    let stamp = BuildStamp::load(packages)?;
    stamp.verify_origin(repository, current)?;
    stamp.verify_bytes(repository, packages, cancel)?;
    let mut sealed = BTreeMap::new();
    for name in build_provenance::demos(repository)?.keys() {
        let candidate: Candidate =
            build_provenance::json_file(&records.join(format!("{name}.json")))?;
        let envelope = match candidate {
            Candidate::Fresh { record } => {
                if record.demo != *name || record.qualification_commit != current["commit"] {
                    return Err("fresh qualification is not from this exact workflow source".into());
                }
                record.live(now()?)?;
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
                record.live(now()?)?;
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
