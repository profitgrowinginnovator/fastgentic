//! Keyless cache verification. Changed assertions/tools never inherit a pass.
use super::*;
use crate::{
    build_provenance::{self, BuildStamp},
    qualification::cancellation::Cancellation,
    receipts::{self, Candidate, Envelope, Record, Sealed},
};

pub(super) fn build_with(
    repository: &Path,
    packages: &Path,
    current: &Value,
    cancel: &Cancellation,
    authenticate: impl Fn(&Envelope) -> Result<Record>,
) -> Result<BuildStamp> {
    let stamp = BuildStamp::load(packages)?;
    stamp.verify_origin(repository, current)?;
    stamp.verify_bytes(repository, packages, cancel)?;
    let sealed: Sealed = build_provenance::json_file(&packages.join("QUALIFIED.json"))?;
    let catalog = build_provenance::demos(repository)?;
    if sealed.schema_version != 1
        || sealed.receipts.keys().collect::<BTreeSet<_>>() != catalog.keys().collect()
    {
        return Err("incomplete signed build attestations".into());
    }
    for (name, envelope) in &sealed.receipts {
        let record = authenticate(envelope)?;
        if record.demo != *name {
            return Err("signed build attestation names another demo".into());
        }
        record.bind_runtime(repository, &stamp)?;
        record.bind_original_qualification(repository, current)?;
    }
    // Expired tests can preserve authenticated build bytes, but never a pass.
    Ok(stamp)
}
pub(super) fn verify_build(
    repository: &Path,
    packages: &Path,
    current: &Value,
    cancel: &Cancellation,
) -> Result<BuildStamp> {
    build_with(
        repository,
        packages,
        current,
        cancel,
        receipts::authenticate,
    )
}
pub(super) fn qualified(
    repository: &Path,
    packages: &Path,
    demo: &str,
    current: &Value,
    tools: &str,
    cancel: &Cancellation,
) -> Result<Envelope> {
    let stamp = verify_build(repository, packages, current, cancel)?;
    let sealed: Sealed = build_provenance::json_file(&packages.join("QUALIFIED.json"))?;
    let envelope = sealed
        .receipts
        .get(demo)
        .ok_or("missing signed demo qualification")?;
    let record = receipts::authenticate(envelope)?;
    check_record(
        &record,
        repository,
        &stamp,
        current,
        tools,
        receipts::now()?,
    )?;
    Ok(envelope.clone())
}
pub(super) fn check_record(
    record: &Record,
    repository: &Path,
    stamp: &BuildStamp,
    current: &Value,
    tools: &str,
    now: u64,
) -> Result<()> {
    record.live(now)?;
    record.bind(repository, stamp, current)?;
    if record.tools_sha256 != tools {
        return Err("actual browser or model tools differ from qualified tools".into());
    }
    Ok(())
}
pub(super) fn report_build(packages: &Path) -> Result<()> {
    let repository = std::env::current_dir()?.canonicalize()?;
    let current = fingerprints::identities(&repository)?;
    let cancel = Cancellation::install()?;
    match verify_build(&repository, packages, &current, &cancel) {
        Ok(stamp) => println!(
            "{}",
            json!({"build_valid":true,"original_build_commit":stamp.build_commit,"build_inputs_sha256":stamp.build_inputs_sha256})
        ),
        Err(error) => println!(
            "{}",
            json!({"build_valid":false,"reason":error.to_string()})
        ),
    }
    Ok(())
}
pub(super) fn report_qualification(packages: &Path, demo: &str, records: &Path) -> Result<()> {
    let repository = std::env::current_dir()?.canonicalize()?;
    let current = fingerprints::identities(&repository)?;
    let cancel = Cancellation::install()?;
    if !build_provenance::demos(&repository)?.contains_key(demo) {
        return Err("undeclared requested demo".into());
    }
    // A remote endpoint can change its weights without changing the model label.
    if crate::rig::selected(demo) {
        println!(
            "{}",
            json!({"qualified":false,"reason":"external Rig requires a fresh journey"})
        );
        return Ok(());
    }
    // Identity is measured from installed bytes, not a version label or cache key.
    let tools = receipts::tools(&repository, &cancel)?;
    match qualified(&repository, packages, demo, &current, &tools, &cancel) {
        Ok(envelope) => {
            let record = receipts::authenticate(&envelope)?;
            fs::create_dir_all(records)?;
            build_provenance::create_json(
                &records.join(format!("{demo}.json")),
                &Candidate::Reused { envelope },
            )?;
            println!(
                "{}",
                json!({"qualified":true,"reused":true,"original_qualification_commit":record.qualification_commit,"completed_unix":record.completed_unix,"expires_unix":record.expires_unix})
            );
        }
        Err(error) => println!("{}", json!({"qualified":false,"reason":error.to_string()})),
    }
    Ok(())
}
