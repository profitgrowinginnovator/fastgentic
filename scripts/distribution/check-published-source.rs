//! Read-only admission for verifying an existing immutable release. Never
//! authorizes publishing changed product bytes under an existing version.
use std::{path::Path, process::Command};

fn complete_sha(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
fn publisher_only(diff: &[u8]) -> bool {
    if diff.is_empty() {
        return true;
    }
    let Some(paths) = diff.strip_suffix(&[0]) else {
        return false;
    };
    paths.split(|byte| *byte == 0).all(|path| {
        matches!(
            path,
            b"README.md"
                | b"docs/demos/getting-started.md"
                | b"crates/distribution/src/publish.rs"
                | b".github/workflows/publish-main.yml"
                | b"scripts/distribution/check-published-source.rs"
                | b"docs/evidence/native-release/registry-client.md"
                | b"docs/evidence/native-release/registry-client-tests.log"
        )
    })
}
fn git(repository: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(repository)
        .output()
        .map_err(|_| "cannot inspect release source")?;
    if !output.status.success() || output.stdout.len() > 1_048_576 {
        return Err("cannot compare bounded immutable release source".into());
    }
    Ok(output.stdout)
}
fn unchanged(repository: &Path, source: &str) -> Result<bool, String> {
    if !complete_sha(source) {
        return Err("a complete immutable release commit is required".into());
    }
    if !git(
        repository,
        &["status", "--porcelain", "-z", "--untracked-files=no"],
    )?
    .is_empty()
    {
        return Err("release verification requires a clean tracked checkout".into());
    }
    let diff = git(
        repository,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--name-only",
            "-z",
            source,
            "HEAD",
        ],
    )?;
    Ok(publisher_only(&diff))
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = if args.len() == 1 {
        unchanged(Path::new("."), &args[0])
    } else {
        Err("usage: check-published-source IMMUTABLE_RELEASE_COMMIT".into())
    };
    match result {
        Ok(true) => {
            println!("published product inputs unchanged; public verification is permitted")
        }
        Ok(false) => {
            eprintln!("product inputs changed; existing release cannot cover this source");
            std::process::exit(1);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    #[test]
    fn only_exact_publisher_paths_are_admitted() {
        assert!(publisher_only(b""));
        assert!(publisher_only(
            b"README.md\0docs/demos/getting-started.md\0"
        ));
        assert!(!publisher_only(b"src/README.md\0"));
        assert!(publisher_only(b"crates/distribution/src/publish.rs\0.github/workflows/publish-main.yml\0scripts/distribution/check-published-source.rs\0"));
        for path in [
            "src/main.rs",
            "Cargo.toml",
            "Cargo.lock",
            "LICENSE",
            "scripts/distribution/source.rs",
            "scripts/distribution/source.Cargo.toml.in",
            "scripts/binstall/release.pub",
            "crates/kernel/src/runtime.rs",
            "crates/release-installer/src/cache.rs",
            "crates/distribution/src/fingerprints.rs",
            "examples/house-buying/demo.json",
            "crates/distribution/src/publish.rs/extra",
            "../crates/distribution/src/publish.rs",
        ] {
            assert!(!publisher_only(format!("{path}\0").as_bytes()), "{path}");
        }
        assert!(!publisher_only(b"crates/distribution/src/publish.rs"));
        assert!(!publisher_only(b"crates/distribution/src/publish.rs\0\0"));
    }
    #[test]
    fn revisions_cannot_be_options_or_mutable_refs() {
        assert!(complete_sha(&"a".repeat(40)));
        assert!(complete_sha(&"1".repeat(64)));
        for value in [
            "HEAD",
            "main",
            "v0.3.0",
            "--output=file",
            "../source",
            "e53f93e",
        ] {
            assert!(!complete_sha(value));
        }
    }
    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    impl Fixture {
        fn write(&self, name: &str, bytes: &str) {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        fn commit(&self) -> String {
            git(&self.0, &["add", "."]).unwrap();
            git(
                &self.0,
                &[
                    "-c",
                    "user.name=Fixture",
                    "-c",
                    "user.email=fixture@example.invalid",
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "core.hooksPath=/dev/null",
                    "commit",
                    "-m",
                    "fixture",
                ],
            )
            .unwrap();
            String::from_utf8(git(&self.0, &["rev-parse", "HEAD"]).unwrap())
                .unwrap()
                .trim()
                .into()
        }
    }
    #[test]
    fn real_git_preserves_published_source_and_rejects_dirty_or_changed_product() {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let directory = std::env::temp_dir().join(format!(
            "fastgentic-published-guard-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let fixture = Fixture(directory);
        git(&fixture.0, &["init"]).unwrap();
        fixture.write("src/main.rs", "original product");
        fixture.write("crates/distribution/src/publish.rs", "old publisher");
        let source = fixture.commit();
        assert!(unchanged(&fixture.0, &source).unwrap());
        fixture.write("crates/distribution/src/publish.rs", "fixed publisher");
        assert!(unchanged(&fixture.0, &source).is_err());
        fixture.commit();
        assert!(unchanged(&fixture.0, &source).unwrap());
        fixture.write("src/main.rs", "changed product");
        fixture.commit();
        assert!(!unchanged(&fixture.0, &source).unwrap());
    }
}
