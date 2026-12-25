//! The protected controller owns the only enrollment. No external code runs.
use super::*;
use qualification::cancellation::Cancellation;
use serde::Deserialize;

const POLICY: &[u8] = include_bytes!("../../../scripts/demos/independent-origin.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Origin {
    pub repository: String,
    repository_id: u64,
    owner_id: u64,
    pub commit: String,
    tree: String,
    demo: String,
    manifest: String,
    files: BTreeMap<String, String>,
}

pub(super) fn selected() -> Result<Option<Origin>> {
    let Some(pin) = std::env::var_os("FASTGENTIC_INDEPENDENT_COMMIT").filter(|v| !v.is_empty())
    else {
        return Ok(None);
    };
    let policy: Origin = serde_json::from_slice(POLICY)?;
    if pin.to_str() != Some(&policy.commit) || build_provenance::selected() != Some(&policy.demo) {
        return Err("independent publication requires the reviewed commit and demo".into());
    }
    Ok(Some(policy))
}

// Include the immutable origin and exact controller attempt in signed receipts.
// Reusing previously qualified bytes across origins or attempts is forbidden.
pub(super) fn binding() -> Result<Option<String>> {
    let Some(origin) = selected()? else {
        return Ok(None);
    };
    let head = std::env::var("GITHUB_SHA")?;
    let run = std::env::var("GITHUB_RUN_ID")?.parse::<u64>()?;
    let attempt = std::env::var("GITHUB_RUN_ATTEMPT")?.parse::<u64>()?;
    if run == 0
        || attempt == 0
        || !build_provenance::commit(&head)
        || std::env::var("GITHUB_WORKFLOW_REF")?
            != format!("{REPO}/.github/workflows/example.yml@refs/heads/main")
        || std::env::var("GITHUB_EVENT_NAME")? != "workflow_dispatch"
        || std::env::var("GITHUB_REF")? != "refs/heads/main"
        || std::env::var("GITHUB_REPOSITORY")? != REPO
        || fingerprints::current_commit(Path::new("."))? != head
    {
        return Err("independent publication requires the protected main controller".into());
    }
    Ok(Some(origin.digest(&head, run, attempt)))
}

fn fetch(route: &str, cancel: &Cancellation) -> Result<Vec<u8>> {
    let mut output = tempfile::NamedTempFile::new()?;
    source_build::execute(
        Command::new("gh")
            .args([
                "api",
                "--hostname",
                "github.com",
                "-H",
                "Accept: application/vnd.github.raw+json",
                route,
            ])
            .stdout(output.reopen()?)
            .stderr(std::process::Stdio::null()),
        "verify-independent-origin",
        60,
        cancel,
    )?;
    if output.as_file().metadata()?.len() > 1 << 20 {
        return Err("oversized origin response".into());
    }
    let mut bytes = Vec::new();
    output.as_file_mut().read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn api(route: &str, cancel: &Cancellation) -> Result<Value> {
    Ok(serde_json::from_slice(&fetch(route, cancel)?)?)
}

impl Origin {
    fn digest(&self, head: &str, run: u64, attempt: u64) -> String {
        let mut hash = Sha256::new();
        hash.update(POLICY);
        hash.update(head);
        hash.update(run.to_be_bytes());
        hash.update(attempt.to_be_bytes());
        hex::encode(hash.finalize())
    }

    fn identity(&self, repo: &Value) -> bool {
        repo["full_name"] == self.repository
            && repo["id"] == self.repository_id
            && repo["owner"]["id"] == self.owner_id
            && repo["fork"] == false
            && repo["private"] == false
            && repo["default_branch"] == "main"
    }

    fn verify(
        &self,
        repo: &Value,
        branch: &Value,
        tree: &Value,
        root: &Path,
        blob: impl Fn(&str) -> Result<Vec<u8>>,
    ) -> Result<()> {
        if !self.identity(repo)
            || branch["sha"] != self.commit
            || branch["commit"]["tree"]["sha"] != self.tree
            || tree["sha"] != self.tree
            || tree["truncated"] != false
            || !self.files.contains_key(&self.manifest)
        {
            return Err("independent repository, branch or tree changed".into());
        }
        let mut seen = BTreeSet::new();
        for entry in tree["tree"].as_array().ok_or("missing independent tree")? {
            let path = entry["path"].as_str().ok_or("missing tree path")?;
            if entry["mode"] == "040000" && entry["type"] == "tree" {
                continue;
            }
            if entry["mode"] != "100644" || entry["type"] != "blob" {
                return Err("independent input must be a regular non-executable file".into());
            }
            if matches!(path, "README.md" | "LICENSE") {
                continue;
            }
            let expected = self.files.get(path).ok_or("unreviewed independent input")?;
            if !seen.insert(path)
                || !path.ends_with(".json")
                || path.contains('\\')
                || path.split('/').any(|p| p.is_empty() || p.starts_with('.'))
            {
                return Err("invalid independent input path".into());
            }
            let mut local = root.to_path_buf();
            for component in path.split('/') {
                local.push(component);
                if local.symlink_metadata()?.is_symlink() {
                    return Err("linked independent input".into());
                }
            }
            if !local.is_file() || local.metadata()?.len() > 1 << 20 || hash(&local)? != *expected {
                return Err("unreviewed independent JSON bytes".into());
            }
            let oid = entry["sha"].as_str().ok_or("missing blob identity")?;
            if !build_provenance::commit(oid)
                || hex::encode(Sha256::digest(blob(oid)?)) != *expected
            {
                return Err("independent blob differs from reviewed build input".into());
            }
        }
        if seen.len() != self.files.len() {
            return Err("missing independent JSON input".into());
        }
        Ok(())
    }

    fn writer_allowed(&self, grant: &Value) -> bool {
        grant["total_count"] == 1
            && grant["repositories"]
                .as_array()
                .is_some_and(|r| r.len() == 1 && self.identity(&r[0]))
    }

    pub(super) fn verify_live(
        &self,
        root: &Path,
        cancel: &Cancellation,
        writer: bool,
    ) -> Result<()> {
        if build_provenance::demos(root)?.get(&self.demo) != Some(&self.manifest) {
            return Err("independent descriptor path mismatch".into());
        }
        let repo = format!("repos/{}", self.repository);
        let identity = api(&repo, cancel)?;
        // A single qualification publication is authorized. Never check out
        // external branch content or refresh a previously issued snapshot.
        let refs = api(
            &format!("{repo}/git/matching-refs/heads/demo-publications"),
            cancel,
        )?;
        if refs != json!([]) {
            return Err("independent publication ref already exists".into());
        }
        let branch = api(&format!("{repo}/commits/main"), cancel)?;
        let tree = api(
            &format!("{repo}/git/trees/{}?recursive=1", self.tree),
            cancel,
        )?;
        self.verify(&identity, &branch, &tree, root, |oid| {
            fetch(&format!("{repo}/git/blobs/{oid}"), cancel)
        })?;
        if writer {
            let grant = api("installation/repositories", cancel)?;
            if !self.writer_allowed(&grant) {
                return Err("writer must be scoped to the approved repository only".into());
            }
        }
        Ok(())
    }
}

pub(super) fn check() -> Result<()> {
    let origin = selected()?.ok_or("missing independent origin")?;
    let root = std::env::current_dir()?;
    if build_provenance::demos(&root)?.get(&origin.demo) != Some(&origin.manifest) {
        return Err("independent origin descriptor path mismatch".into());
    }
    origin.verify_live(&root, &Cancellation::install()?, false)?;
    println!(
        "{}",
        json!({"repository":origin.repository,"commit":origin.commit,"tree":origin.tree,"files":origin.files.len()})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enrolled() -> (Origin, Value) {
        let o: Origin = serde_json::from_slice(POLICY).unwrap();
        let repo = json!({"full_name":o.repository,"id":o.repository_id,"owner":{"id":o.owner_id},"fork":false,"private":false,"default_branch":"main"});
        (o, repo)
    }

    #[test]
    fn transfers_forks_and_broad_grants_are_rejected() {
        let (o, repo) = enrolled();
        assert!(o.writer_allowed(&json!({"total_count":1,"repositories":[repo]})));
        assert!(!o.writer_allowed(&json!({"total_count":2,"repositories":[repo]})));
        for (key, v) in [
            ("owner", json!({"id":1})),
            ("id", json!(1)),
            ("full_name", json!("other/repo")),
            ("fork", json!(true)),
            ("private", json!(true)),
            ("default_branch", json!("other")),
        ] {
            let mut changed = repo.clone();
            changed[key] = v;
            assert!(!o.identity(&changed));
            assert!(!o.writer_allowed(&json!({"total_count":1,"repositories":[changed]})));
        }
    }

    #[test]
    fn source_is_exact_and_attempts_are_distinct() {
        let (mut o, repo) = enrolled();
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().to_path_buf();
        o.manifest = "demo.json".into();
        fs::write(root.join(&o.manifest), b"{}").unwrap();
        o.files = [(o.manifest.clone(), hex::encode(Sha256::digest(b"{}")))].into();
        let branch = json!({"sha":o.commit,"commit":{"tree":{"sha":o.tree}}});
        let tree = json!({"sha":o.tree,"truncated":false,"tree":o.files.iter().map(|(path,hash)|json!({"mode":"100644","type":"blob","path":path,"sha":hash})).collect::<Vec<_>>()});
        let verify = |branch: &Value, tree: &Value| {
            o.verify(&repo, branch, tree, &root, |oid| {
                let (file, _) = o.files.iter().find(|(_, hash)| **hash == oid).unwrap();
                Ok(fs::read(root.join(file))?)
            })
        };
        verify(&branch, &tree).unwrap();
        let mut moved = branch.clone();
        moved["sha"] = json!("a".repeat(40));
        assert!(verify(&moved, &tree).is_err());
        assert!(
            o.verify(&repo, &branch, &tree, &root, |_| Ok(vec![]))
                .is_err()
        );
        for (pointer, value) in [
            ("/tree/0/mode", json!("120000")),
            ("/tree/0/path", json!("../escape.json")),
            ("/tree/0/type", json!("commit")),
            ("/truncated", json!(true)),
            ("/tree", json!([])),
        ] {
            let mut invalid = tree.clone();
            *invalid.pointer_mut(pointer).unwrap() = value;
            assert!(verify(&branch, &invalid).is_err());
        }
        let first = o.digest("controller", 1, 1);
        assert_ne!(first, o.digest("controller", 1, 2));
        assert_ne!(first, o.digest("controller", 2, 1));
        assert_ne!(first, o.digest("other", 1, 1));
    }
}
