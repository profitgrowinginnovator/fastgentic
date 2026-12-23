//! End-to-end planner checks on real Git objects in a synthetic Cargo workspace.
use serde_json::Value;
use std::{fs, path::PathBuf, process::Command, time::SystemTime};

struct Repo(PathBuf);

impl Repo {
    fn new(format: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let sequence = SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "ci-impact-{}-{nonce}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        let repo = Self(path);
        repo.git(&["init", "--quiet", &format!("--object-format={format}")]);
        repo.write("Cargo.toml", "[package]\nname='fastgentic'\nversion='0.1.0'\nedition='2024'\n[workspace]\nmembers=['crates/ingress']\n");
        repo.write("src/main.rs", "fn main() {}");
        repo.write(
            "crates/ingress/Cargo.toml",
            "[package]\nname='fastgentic-ingress'\nversion='0.1.0'\nedition='2024'\n",
        );
        repo.write("crates/ingress/src/lib.rs", "// synthetic leaf");
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .current_dir(&self.0)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgSign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    fn write(&self, name: &str, body: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    fn commit(&self) -> String {
        self.git(&["add", "--all"]);
        self.git(&["commit", "-qm", "synthetic input"]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn report(&self, base: &str) -> Value {
        let out = Command::new(env!("CARGO_BIN_EXE_ci-impact"))
            .args(["--json", base])
            .current_dir(&self.0)
            .output()
            .unwrap();
        assert!(out.status.success());
        serde_json::from_slice(&out.stdout).unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn committed_diff_preserves_deleted_owner_and_fails_broad_on_uncertainty() {
    let repo = Repo::new("sha1");
    let initial = repo.commit();
    repo.write("docs/readme.md", "notes");
    assert_eq!(repo.report(&initial)["full"], true); // Untracked local change.
    let docs = repo.commit();
    let plan = repo.report(&initial);
    assert_eq!(plan["full"], false);
    assert_eq!(plan["include"].as_object().unwrap().len(), 2);
    assert_eq!(repo.report(&docs)["full"], true); // Empty diff.
    repo.write("crates/ingress/src/helper.rs", "// source");
    let before = repo.commit();
    let leaf = repo.report(&docs);
    assert_eq!(leaf["affected"], serde_json::json!(["fastgentic-ingress"]));
    assert!(leaf["include"]["ingress"].is_array());
    repo.git(&["mv", "crates/ingress/src/helper.rs", "docs/renamed.md"]);
    let after = repo.commit();
    assert_eq!(repo.report(&before)["affected"], leaf["affected"]);
    repo.write("Cargo.toml", "[invalid");
    repo.commit();
    let broken = repo.report(&after);
    assert_eq!(broken["full"], true);
    assert_eq!(broken["skip"], serde_json::json!([]));
}

#[test]
fn sha256_repository_rejects_resolvable_forty_digit_prefix() {
    let repo = Repo::new("sha256");
    let base = repo.commit();
    repo.write("docs/readme.md", "notes");
    repo.commit();
    assert_eq!(base.len(), 64);
    assert_eq!(repo.report(&base)["full"], false);
    let short = &base[..40];
    assert_eq!(repo.git(&["rev-parse", "--verify", short]), base);
    assert_eq!(repo.report(short)["full"], true);
}
