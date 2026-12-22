//! Development-only updates. Admission and retention belong to the host registry.
mod reuse;
use super::*;
use fastgentic_kernel::artifact::digest as sha;
use std::io::Read;

pub(super) struct Watch {
    pub host: fastgentic_host::ResidentHost,
    deployment: PathBuf,
    directory: PathBuf,
    source: PathBuf,
    initial: Option<String>,
}

fn bounded(path: &Path, max: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    if !path.symlink_metadata()?.is_file() {
        return Err("expected a regular file".into());
    }
    let file = fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("expected a regular file".into());
    }
    file.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err("watch input exceeds limit".into());
    }
    Ok(bytes)
}

// Track only the compiler's bounded, root-confined JSON include graph.
fn source_hash(path: &Path) -> Option<String> {
    let root = path.parent()?;
    let mut pending = vec![path.to_owned()];
    let mut files = BTreeMap::new();
    while let Some(p) = pending.pop() {
        if files.contains_key(&p) {
            continue;
        }
        if files.len() >= 32 || !p.starts_with(root) {
            return None;
        }
        let bytes = bounded(&p, 65_536).ok()?;
        let def: Value = serde_json::from_slice(&bytes).ok()?;
        if let Some(includes) = def.get("$include") {
            let includes = includes.as_array()?;
            if includes.len() > 32 {
                return None;
            }
            for include in includes {
                let file = Path::new(include.as_str()?);
                if file.is_absolute() {
                    return None;
                }
                pending.push(p.parent()?.join(file).canonicalize().ok()?);
            }
        }
        files.insert(p, sha(&bytes));
    }
    Some(sha(&serde_json::to_vec(&files).ok()?))
}

fn immutable(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or("missing object directory")?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    staged.write_all(bytes)?;
    staged.as_file().sync_all()?;
    match staged.persist_noclobber(path) {
        Ok(_) => (),
        Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
            if !path.symlink_metadata()?.is_file() || bounded(path, bytes.len() as u64)? != bytes {
                return Err("registry object conflict".into());
            }
        }
        Err(e) => return Err(e.into()),
    }
    #[cfg(unix)]
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}

fn current(directory: &Path) -> Result<Value> {
    let mut latest = directory.join("active.json");
    let approvals = directory.join("approved");
    let mut revision = 1;
    if approvals.try_exists()? {
        for (n, entry) in fs::read_dir(approvals)?.enumerate() {
            if n >= 256 {
                return Err("application history full".into());
            }
            let entry = entry?;
            let name = entry.file_name();
            let Some(number) = name
                .to_str()
                .and_then(|s| s.strip_suffix(".json"))
                .filter(|s| s.len() == 20 && s.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|s| s.parse::<u64>().ok())
            else {
                continue;
            };
            if number > revision {
                latest = entry.path();
                revision = number;
            }
        }
    }
    let value: Value = serde_json::from_slice(&bounded(&latest, 65_536)?)?;
    if value["revision"] != revision {
        return Err("registry revision mismatch".into());
    }
    Ok(value)
}

fn unchanged(index: &Value, version: &str) -> Option<Value> {
    index["routes"]
        .as_object()
        .filter(|routes| {
            !routes.is_empty() && routes.values().all(|route| route["active"] == version)
        })
        .map(|_| json!({"unchanged":true,"revision":index["revision"]}))
}

fn select(
    index: &mut Value,
    target: &str,
    envelopes: Option<&BTreeMap<String, String>>,
) -> Result<u64> {
    let revision = index["revision"].as_u64().ok_or("missing revision")?;
    let routes = index["routes"].as_object_mut().ok_or("missing routes")?;
    if routes.is_empty() || envelopes.is_some_and(|items| items.len() != routes.len()) {
        return Err("changing routes requires a new deployment".into());
    }
    for (name, route) in routes {
        let retained = route["retained"]
            .as_array_mut()
            .ok_or("missing retention")?;
        if !retained.iter().any(|v| v == target) {
            let envelope = envelopes
                .and_then(|e| e.get(name))
                .ok_or("version not retained for every route")?;
            retained.push(json!(target));
            route["release_digests"][target] = json!(envelope);
        }
        route["active"] = json!(target);
    }
    index["revision"] = json!(revision.checked_add(1).ok_or("revision exhausted")?);
    Ok(revision)
}

fn stage_version(
    directory: &Path,
    version: &str,
    bytes: &[u8],
    releases: &Value,
    envelopes: &BTreeMap<String, String>,
) -> Result<Option<site::PendingObjects>> {
    let root = directory.join("objects");
    private_dir(&root)?;
    if !root.symlink_metadata()?.is_dir() {
        return Err("invalid registry object root".into());
    }
    let path = root.join(version);
    if path.try_exists()? {
        // Never own or repair pre-existing content. The host verifies it
        // against the candidate's component and envelope digests below.
        if !path.symlink_metadata()?.is_dir() {
            return Err("invalid registry object directory".into());
        }
        return Ok(None);
    }
    // Bound leftovers even after abrupt process death or cleanup failure.
    if fs::read_dir(&root)?.take(16).count() >= 16 {
        return Err("watch object history is full".into());
    }
    fs::create_dir(&path)?;
    let mut pending = site::PendingObjects {
        directory: path.clone(),
        files: Vec::new(),
        committed: false,
    };
    let mut add = |name: &str, data: &[u8]| -> Result<()> {
        let file = path.join(name);
        immutable(&file, data)?;
        pending.files.push(file);
        Ok(())
    };
    add("application.wasm", bytes)?;
    for (route, hash) in envelopes {
        add(
            &format!("{}-{hash}.json", sha(route.as_bytes())),
            &json_file_bytes(&releases[route])?,
        )?;
    }
    #[cfg(unix)]
    fs::File::open(root)?.sync_all()?;
    Ok(Some(pending))
}

impl Watch {
    pub(super) async fn open(dep: &Path, artifact: &Path, source: &Path) -> Result<Self> {
        let source = source.canonicalize()?;
        let initial = source_hash(&source);
        let base = dep.parent().ok_or("missing deployment directory")?;
        let directory = base.join("versions");
        private_dir(&directory)?;
        let baseline = digest(artifact)?;
        let bindings = read(artifact.with_extension("routes.json"))?;
        let mut routes = BTreeMap::new();
        for name in bindings.as_object().ok_or("invalid bindings")?.keys() {
            routes.insert(
                name,
                json!({"active":baseline,"retained":[baseline],"release_digests":{}}),
            );
        }
        let first = json!({"schema":1,"state_schema_version":1,"revision":1,"routes":routes});
        immutable(&directory.join("active.json"), &json_file_bytes(&first)?)?;
        let mut cfg = read(dep)?;
        cfg["application_registry"] = json!("versions");
        write(dep, &cfg)?;
        let host = fastgentic_host::ResidentHost::load(dep).await?;
        if host.stores_ready().await != Some(true) {
            return Err("local store unavailable".into());
        }
        Ok(Self {
            host,
            directory,
            deployment: dep.into(),
            source,
            initial,
        })
    }

    pub(super) fn status(&self) -> Result<Value> {
        let snapshot = current(&self.directory)?;
        let route = snapshot["routes"]
            .as_object()
            .and_then(|m| m.values().next())
            .ok_or("no watched route")?;
        Ok(
            json!({"revision":snapshot["revision"],"approved":route["active"],"retained":route["retained"]}),
        )
    }

    async fn approve(
        &self,
        index: Value,
        revision: u64,
        guard: impl FnOnce() -> bool,
        stage: impl FnOnce(&Path) -> Result<Option<site::PendingObjects>>,
    ) -> Result<Value> {
        let mut candidate = tempfile::NamedTempFile::new_in(&self.directory)?;
        candidate.write_all(&json_file_bytes(&index)?)?;
        site::activate_if(
            &self.deployment,
            candidate.path(),
            revision,
            Some(&self.host),
            stage,
            guard,
        )
        .await
    }

    pub(super) async fn rollback(&self, target: &str, dry_run: bool) -> Result<Value> {
        let mut index = current(&self.directory)?;
        let revision = select(&mut index, target, None)?;
        if dry_run {
            return Ok(json!({"target":target,"expected_revision":revision}));
        }
        self.approve(index, revision, || true, |_| Ok(None)).await
    }

    async fn update(
        &self,
        lib: &Path,
        cfg: &Value,
        source_digest: &str,
        recent: &mut reuse::Recent,
    ) -> Result<Value> {
        let mut index = current(&self.directory)?;
        let stage = tempfile::tempdir_in(&self.directory)?;
        let path = stage.path().join("application.wasm");
        let snapshot = reuse::snapshot(&self.source, source_digest);
        let key = snapshot
            .as_ref()
            .and_then(|_| reuse::key(lib, cfg, source_digest));
        // Check the build inputs and source together after asynchronous
        // registry validation, immediately before publication.
        let guard = || {
            key.as_ref().is_none_or(|expected| {
                reuse::key(lib, cfg, source_digest).as_ref() == Some(expected)
            }) && source_hash(&self.source).as_deref() == Some(source_digest)
        };
        if let Some(ref key) = key
            && let Some(version) = recent.lookup(key)
        {
            if let Some(result) = unchanged(&index, version) {
                return Ok(result);
            }
            // Same admission path as explicit rollback, plus the live source
            // guard. Missing or damaged retained objects fail closed.
            let revision = select(&mut index, version, None)?;
            return self
                .approve(index, revision, guard, |directory| {
                    if directory != self.directory || current(directory)?["revision"] != revision {
                        return Err("watch inputs changed before reuse".into());
                    }
                    Ok(None)
                })
                .await;
        }
        let source = if let (Some(bytes), Some(_)) = (snapshot, &key) {
            let input = stage.path().join("input");
            fs::create_dir(&input)?;
            let file = input.join(self.source.file_name().ok_or("missing source name")?);
            fs::write(&file, bytes)?;
            file
        } else {
            self.source.clone()
        };
        build(lib, cfg, &source, Some(&path), None).await?;
        if source_hash(&self.source).as_deref() != Some(source_digest) {
            return Err("source changed during compilation".into());
        }
        let bytes = bounded(&path, 32 << 20)?;
        let version = sha(&bytes);
        let releases = read(path.with_extension("routes.json"))?;
        let mut envelopes = BTreeMap::new();
        for (route, release) in releases.as_object().ok_or("invalid routes")? {
            let data = json_file_bytes(release)?;
            envelopes.insert(route.clone(), sha(&data));
        }
        if let Some(result) = unchanged(&index, &version) {
            return Ok(result);
        }
        let retained = index["routes"].as_object().is_some_and(|routes| {
            routes.values().all(|route| {
                route["retained"]
                    .as_array()
                    .is_some_and(|items| items.iter().any(|item| item == &version))
            })
        });
        let revision = select(&mut index, &version, Some(&envelopes))?;
        let outcome = self
            .approve(index, revision, guard, |directory| {
                if directory != self.directory || current(directory)?["revision"] != revision {
                    return Err("application registry changed during build".into());
                }
                if retained {
                    return Ok(None);
                }
                stage_version(directory, &version, &bytes, &releases, &envelopes)
            })
            .await?;
        if let Some(key) = key {
            recent.remember(key, version);
        }
        Ok(outcome)
    }

    pub(super) async fn listen(&self, lib: &Path, cfg: &Value) {
        let mut last = self.initial.clone();
        let mut recent = reuse::Recent::default();
        // Check promptly for a follow-up save after processing an edit.
        // Back off to the idle interval after two unchanged scans. Keep
        // the full stability window and post-build source checks below.
        let idle = Duration::from_millis(400);
        let mut interval = idle;
        loop {
            tokio::time::sleep(interval).await;
            let next = source_hash(&self.source);
            if next == last {
                interval = (interval * 2).min(idle);
                continue;
            }
            interval = Duration::from_millis(100);
            tokio::time::sleep(Duration::from_millis(350)).await;
            if next != source_hash(&self.source) {
                continue;
            }
            last = next;
            let Some(ref hash) = last else {
                eprintln!("watch: source unavailable, keeping current release");
                continue;
            };
            match self.update(lib, cfg, hash, &mut recent).await {
                Ok(result) => eprintln!("{result}"),
                Err(_) => eprintln!(
                    "watch: update rejected, keeping current release. Check the definition with fastgentic validate"
                ),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn baseline() -> Value {
        let selection = json!({"active":"a","retained":["a"],"release_digests":{}});
        json!({"revision":1,"routes":{"read":selection,"write":selection}})
    }

    #[test]
    fn retained_no_op_keeps_the_revision_only_when_all_routes_match() {
        let mut index = baseline();
        let mut recent = reuse::Recent::default();
        recent.remember("source".into(), "a".into());
        let version = recent.lookup("source").unwrap();
        for _ in 0..300 {
            assert_eq!(
                unchanged(&index, version),
                Some(json!({"unchanged":true,"revision":1}))
            );
        }
        index["routes"]["write"]["active"] = json!("b");
        assert!(unchanged(&index, version).is_none());
    }

    #[test]
    fn tracks_included_sources_without_leaving_the_project() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().canonicalize()?;
        let file = dir.join("app.json");
        let include = dir.join("flow.json");
        write(&file, &json!({"$include":["flow.json"]}))?;
        assert!(source_hash(&file).is_none());
        write(&include, &json!({"version":1}))?;
        let before = source_hash(&file).unwrap();
        write(&include, &json!({"version":2}))?;
        assert_ne!(source_hash(&file).unwrap(), before);
        write(&file, &json!({"$include":[include]}))?;
        assert!(source_hash(&file).is_none());
        Ok(())
    }

    #[test]
    fn rollback_retains_new_objects_and_moves_every_route() -> Result<()> {
        let mut index = baseline();
        let hashes = BTreeMap::from([("read".into(), "x".into()), ("write".into(), "y".into())]);
        assert_eq!(select(&mut index, "b", Some(&hashes))?, 1);
        assert_eq!(select(&mut index, "a", None)?, 2);
        for (name, hash) in hashes {
            let route = &index["routes"][name];
            assert_eq!(route["active"], "a");
            assert_eq!(route["retained"], json!(["a", "b"]));
            assert_eq!(route["release_digests"]["b"], hash);
        }
        assert!(select(&mut index, "c", None).is_err());
        assert!(select(&mut index, "c", Some(&BTreeMap::new())).is_err());
        Ok(())
    }

    #[tokio::test]
    async fn rejected_and_cancelled_candidates_release_only_their_own_objects() -> Result<()> {
        let root = tempfile::tempdir()?;
        let versions = root.path().join("versions");
        private_dir(&versions)?;
        let dep = root.path().join("deployment.json");
        let candidate = root.path().join("candidate.json");
        // Deliberately incomplete deployment rejects after staging.
        write(&dep, &json!({"application_registry":"versions"}))?;
        write(&candidate, &baseline())?;
        let envelopes = BTreeMap::from([("read".into(), "hash".into())]);
        let stage =
            |v: &str| stage_version(&versions, v, b"wasm", &json!({"read":"signed"}), &envelopes);
        let mut approved = stage("approved")?.unwrap();
        approved.committed = true;
        drop(approved);
        let objects = versions.join("objects");
        for i in 0..20 {
            let mut staged = false;
            let result = site::activate_if(
                &dep,
                &candidate,
                1,
                None,
                |dir| {
                    assert_eq!(dir, versions);
                    assert!(lock_file(&versions.join("activation.lock"), "busy").is_err());
                    staged = true;
                    stage(&format!("rejected-{i}"))
                },
                || true,
            )
            .await;
            assert!(staged && result.is_err());
            assert_eq!(fs::read_dir(&objects)?.count(), 1);
        }
        let held = stage("cancelled")?;
        assert!(stage("approved")?.is_none());
        drop(held);
        assert!(!objects.join("cancelled").exists());
        assert_eq!(
            fs::read(objects.join("approved/application.wasm"))?,
            b"wasm"
        );
        for i in 0..15 {
            fs::create_dir(objects.join(i.to_string()))?;
        }
        assert!(stage("excess").is_err());
        assert_eq!(fs::read_dir(objects)?.count(), 16);
        Ok(())
    }

    #[test]
    fn approval_history_rejects_mismatched_revisions_and_replaced_objects() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let base = dir.join("active.json");
        immutable(&base, &json_file_bytes(&baseline())?)?;
        assert!(immutable(&base, b"different").is_err());
        assert_eq!(current(dir)?, baseline());
        let history = dir.join("approved");
        private_dir(&history)?;
        let file = history.join("00000000000000000002.json");
        write(&file, &baseline())?;
        assert!(current(dir).is_err());
        let mut next = baseline();
        next["revision"] = json!(2);
        write(&file, &next)?;
        assert_eq!(current(dir)?, next);
        Ok(())
    }
}

#[cfg(test)]
mod benchmark;
