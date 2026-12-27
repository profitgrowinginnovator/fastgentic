//! Explicit release input groups. Artifact byte identity remains a separate check.
use super::*;

const SOURCE: &[&str] = &[
    ".cargo",
    ".gitattributes",
    ".gitmodules",
    ".gitignore",
    "LICENSE",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "src",
    "crates",
    "components",
    "wit",
    "schemas",
    "docs/demos/deployment.schema.json",
    "docs/demos/descriptor.schema.json",
    "docs/demos/manifest.schema.json",
    "examples",
    "sdk",
    "scripts",
    "spikes",
    "deployment",
    "docs/prototypes/pc17/firm-review/access.json",
    "docs/prototypes/pc17/firm-review/workers.json",
    "docs/prototypes/pc17/firm-review/overlay.json",
    "docs/prototypes/pc15/onboarding.json",
    "docs/prototypes/pc15/invoice.json",
    "docs/prototypes/pc15/review.json",
    "docs/prototypes/pc15/workspace.json",
];
const PUBLISHER_ONLY: &[&str] = &[
    "scripts/demos/publication.mjs",
    "scripts/demos/publish.py",
    "scripts/demos/public-smoke.py",
    "scripts/demos/wait-codeql.py",
    "crates/distribution/src/publish.rs",
    "crates/distribution/src/publication.rs",
    "crates/distribution/src/demo_publication.rs",
    "crates/distribution/src/public_smoke.rs",
    "crates/distribution/src/public_smoke",
    "crates/distribution/src/receipt_verification.rs",
    "crates/distribution/src/receipt_signing.rs",
    "crates/distribution/src/signing.rs",
    "crates/distribution/src/codeql.rs",
    "crates/distribution/src/isolated_runner.rs",
    "crates/distribution/src/production_image.rs",
];

#[derive(Clone, Copy)]
pub(super) enum Group {
    Source,
    Build,
    Qualification,
}

#[cfg(test)]
fn fingerprint(repository: &Path, group: Group) -> Result<String> {
    let commit = current_commit(repository)?;
    let result = fingerprint_at(repository, group, &commit)?;
    if current_commit(repository)? != commit {
        return Err("release checkout changed during input hashing".into());
    }
    Ok(result)
}

pub(super) fn current_commit(repository: &Path) -> Result<String> {
    let commit = String::from_utf8(capture(
        Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(repository)
            .env_remove("MINISIGN_SECRET_KEY"),
    )?)?
    .trim()
    .to_owned();
    if ![40, 64].contains(&commit.len())
        || !commit
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("release source requires a complete immutable Git commit".into());
    }
    Ok(commit)
}

pub(super) fn fingerprint_at(repository: &Path, group: Group, commit: &str) -> Result<String> {
    if ![40, 64].contains(&commit.len())
        || !commit
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("invalid immutable build commit".into());
    }
    if let Some(recipe) = match group {
        Group::Source => None,
        Group::Build => Some(".github/workflows/demo-build.yml"),
        Group::Qualification => Some(".github/workflows/demo-qualify.yml"),
    } {
        let kind = capture(
            Command::new("git")
                .args(["cat-file", "-t", &format!("{commit}:{recipe}")])
                .current_dir(repository)
                .env_remove("MINISIGN_SECRET_KEY"),
        )?;
        if kind != b"blob\n" {
            return Err("release recipe must be a tracked workflow file".into());
        }
    }
    let mut paths: Vec<&str> = match group {
        Group::Source | Group::Build => SOURCE.to_vec(),
        Group::Qualification => vec![
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            "crates/distribution/Cargo.toml",
            "crates/distribution/src/main.rs",
            "crates/distribution/src/fingerprints.rs",
            "crates/distribution/src/qualification.rs",
            "crates/distribution/src/qualification",
            "crates/distribution/src/receipts.rs",
            ".github/actions/rig-secret",
            "src/operations/demo/rig.rs",
            "examples",
            "sdk",
            "scripts/demos",
        ],
    };
    paths.push(match group {
        Group::Source => ".github/workflows",
        Group::Build => ".github/workflows/demo-build.yml",
        Group::Qualification => ".github/workflows/demo-qualify.yml",
    });
    let mut arguments: Vec<String> = ["ls-tree", "-rz", commit, "--"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    arguments.extend(paths.into_iter().map(str::to_owned));
    let mut excluded = Vec::new();
    if !matches!(group, Group::Source) {
        excluded.extend_from_slice(PUBLISHER_ONLY);
    }
    if matches!(group, Group::Build) {
        excluded.extend([
            "scripts/demos/qualify.py",
            "crates/distribution/src/qualification.rs",
            "crates/distribution/src/qualification",
            "crates/distribution/src/receipts.rs",
        ]);
    }
    let dirty = capture(
        Command::new("git")
            .args(["status", "--porcelain", "--untracked-files=all", "--"])
            .args(&arguments[4..])
            .args(excluded.iter().map(|path| format!(":(exclude){path}")))
            .current_dir(repository)
            .env_remove("MINISIGN_SECRET_KEY"),
    )?;
    if !dirty.is_empty() {
        return Err(
            "release input identity requires clean tracked and untracked source inputs".into(),
        );
    }
    let bytes = capture(
        Command::new("git")
            .args(&arguments)
            .current_dir(repository)
            .env_remove("MINISIGN_SECRET_KEY"),
    )?;
    if bytes.is_empty() || bytes.len() > 16 << 20 {
        return Err("empty or oversized release input identity".into());
    }
    // ls-tree intentionally does not support exclusion pathspec magic. Filter
    // complete NUL-delimited records instead of changing their Git byte identity.
    let mut digest = Sha256::new();
    let mut count = 0;
    for record in bytes
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
    {
        let separator = record
            .iter()
            .position(|byte| *byte == b'\t')
            .ok_or("invalid Git tree record")?;
        let name = std::str::from_utf8(&record[separator + 1..])?;
        if excluded.iter().any(|path| {
            name == *path
                || name
                    .strip_prefix(path)
                    .is_some_and(|rest| rest.starts_with('/'))
        }) {
            continue;
        }
        digest.update(record);
        digest.update([0]);
        count += 1;
    }
    if count == 0 {
        return Err("empty release input group".into());
    }
    Ok(hex::encode(digest.finalize()))
}

pub(super) fn report(repository: &Path) -> Result<()> {
    println!("{}", identities(repository)?);
    Ok(())
}
pub(super) fn identities(repository: &Path) -> Result<Value> {
    let commit = current_commit(repository)?;
    let source = fingerprint_at(repository, Group::Source, &commit)?;
    let build = fingerprint_at(repository, Group::Build, &commit)?;
    let qualification = fingerprint_at(repository, Group::Qualification, &commit)?;
    if current_commit(repository)? != commit {
        return Err("release checkout changed during input hashing".into());
    }
    Ok(json!({"schema_version":2,"commit":commit,
        "source_inputs_sha256":source,
        "build_inputs_sha256":build,
        "qualification_inputs_sha256":qualification}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn git(root: &Path, args: &[&str]) {
        run(Command::new("git")
            .current_dir(root)
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", root.join("fixture-global-config"))
            .env("GIT_CONFIG_COUNT", "0")
            .env_remove("MINISIGN_SECRET_KEY"))
        .unwrap();
    }
    fn commit(root: &Path) {
        git(root, &["add", "."]);
        git(
            root,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@fastgentic.invalid",
                "commit",
                "-qm",
                "fixture",
            ],
        );
    }
    fn write_input(root: &Path, name: &str, value: &str) {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, value).unwrap();
    }
    #[test]
    fn publisher_repairs_cannot_change_the_declared_runtime_or_test_identity() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        git(root, &["init", "-q"]);
        for (path, value) in [
            ("src/main.rs", "runtime"),
            ("crates/distribution/src/qualification.rs", "journey"),
            ("crates/distribution/src/publication.rs", "publisher"),
            (
                "crates/distribution/src/demo_publication.rs",
                "native publisher",
            ),
            (
                "crates/distribution/src/public_smoke.rs",
                "fresh public acceptance",
            ),
            (
                "crates/distribution/src/public_smoke/restart.rs",
                "receipt observer",
            ),
            (".github/workflows/demo-build.yml", "build recipe"),
            (".github/workflows/demo-qualify.yml", "test recipe"),
            (".github/workflows/publish-main.yml", "publication recipe"),
            (
                "crates/distribution/src/isolated_runner.rs",
                "production runner admission",
            ),
            (
                "crates/distribution/src/production_image.rs",
                "separate production gate",
            ),
        ] {
            write_input(root, path, value);
        }
        commit(root);
        let source = fingerprint(root, Group::Source).unwrap();
        let build = fingerprint(root, Group::Build).unwrap();
        let qualification = fingerprint(root, Group::Qualification).unwrap();
        write_input(
            root,
            "crates/distribution/src/publication.rs",
            "publisher repair",
        );
        write_input(
            root,
            "crates/distribution/src/demo_publication.rs",
            "native publisher repair",
        );
        write_input(
            root,
            "crates/distribution/src/public_smoke.rs",
            "new mandatory fresh public assertion",
        );
        write_input(
            root,
            "crates/distribution/src/public_smoke/restart.rs",
            "updated receipt observer",
        );
        write_input(
            root,
            ".github/workflows/publish-main.yml",
            "publication repair",
        );
        write_input(
            root,
            "crates/distribution/src/isolated_runner.rs",
            "production admission repair",
        );
        write_input(
            root,
            "crates/distribution/src/production_image.rs",
            "production assertion repair",
        );
        commit(root);
        assert_ne!(fingerprint(root, Group::Source).unwrap(), source);
        assert_eq!(fingerprint(root, Group::Build).unwrap(), build);
        assert_eq!(
            fingerprint(root, Group::Qualification).unwrap(),
            qualification
        );
        write_input(
            root,
            "crates/distribution/src/qualification.rs",
            "new assertion",
        );
        commit(root);
        assert_eq!(fingerprint(root, Group::Build).unwrap(), build);
        assert_ne!(
            fingerprint(root, Group::Qualification).unwrap(),
            qualification
        );
        write_input(root, "src/main.rs", "runtime repair");
        commit(root);
        assert_ne!(fingerprint(root, Group::Build).unwrap(), build);
    }
    #[test]
    fn build_and_qualification_recipes_are_inputs_to_their_own_stages() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        git(root, &["init", "-q"]);
        write_input(root, "src/main.rs", "runtime");
        write_input(root, ".github/workflows/demo-build.yml", "build");
        write_input(root, ".github/workflows/demo-qualify.yml", "test");
        commit(root);
        let build = fingerprint(root, Group::Build).unwrap();
        let qualification = fingerprint(root, Group::Qualification).unwrap();
        write_input(root, ".github/workflows/demo-build.yml", "changed build");
        commit(root);
        assert_ne!(fingerprint(root, Group::Build).unwrap(), build);
        assert_eq!(
            fingerprint(root, Group::Qualification).unwrap(),
            qualification
        );
        let build = fingerprint(root, Group::Build).unwrap();
        write_input(root, ".github/workflows/demo-qualify.yml", "changed test");
        commit(root);
        assert_eq!(fingerprint(root, Group::Build).unwrap(), build);
        assert_ne!(
            fingerprint(root, Group::Qualification).unwrap(),
            qualification
        );
    }

    #[test]
    fn embedded_schemas_change_the_source_and_build_identity() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        git(root, &["init", "-q"]);
        write_input(root, ".github/workflows/demo-build.yml", "build");
        write_input(root, "src/main.rs", "runtime");
        commit(root);
        for path in [
            "schemas/application.schema.json",
            "docs/demos/deployment.schema.json",
            "docs/demos/descriptor.schema.json",
            "docs/demos/manifest.schema.json",
        ] {
            let build = fingerprint(root, Group::Build).unwrap();
            let source = fingerprint(root, Group::Source).unwrap();
            write_input(root, path, "schema");
            commit(root);
            assert_ne!(fingerprint(root, Group::Build).unwrap(), build);
            assert_ne!(fingerprint(root, Group::Source).unwrap(), source);
        }
    }

    #[test]
    fn missing_recipes_and_uncommitted_runtime_inputs_cannot_claim_an_identity() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        git(root, &["init", "-q"]);
        write_input(root, "src/main.rs", "runtime");
        commit(root);
        assert!(fingerprint(root, Group::Build).is_err());
        write_input(root, ".github/workflows/demo-build.yml", "build");
        commit(root);
        assert!(fingerprint(root, Group::Build).is_ok());
        write_input(root, "src/main.rs", "uncommitted runtime");
        assert!(fingerprint(root, Group::Build).is_err());
        commit(root);
        write_input(root, "src/untracked.rs", "untracked dependency");
        assert!(fingerprint(root, Group::Build).is_err());
    }
}
