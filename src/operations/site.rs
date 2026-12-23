//! Local release lifecycle. The signed host still owns every execution transition.
use super::*;
use crate::SiteAction;
use rusqlite::{Connection, OpenFlags, params};
use sha2::{Digest, Sha256};
use std::io::Read;

fn selected(site: &Path, id: &str) -> Result<PathBuf> {
    let id = if id == "active" {
        fs::read_to_string(site.join("active"))?
    } else {
        id.to_string()
    };
    if id.len() != 64
        || !id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("expected installed release digest".into());
    }
    let p = site.join("releases").join(id);
    if !p.symlink_metadata()?.is_dir() {
        return Err("unknown release".into());
    }
    Ok(p)
}
fn database(site: &Path) -> Result<Connection> {
    Ok(Connection::open_with_flags(
        site.join("state/executions.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?)
}
fn compatible(site: &Path) -> Result<()> {
    if site.join("state/executions.sqlite").try_exists()?
        && database(site)?.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))? != 1
    {
        return Err("incompatible execution-store schema".into());
    }
    Ok(())
}
fn prepare_activation(site: &Path, id: &str) -> Result<PathBuf> {
    let path = selected(site, id)?;
    let cfg = read(path.join("deployment.json"))?;
    let state = site.join("state");
    compatible(site)?;
    fs::create_dir_all(&state)?;
    let route = string(&cfg["execution_store"], "route")?;
    if !cfg["routes"][route]["files"].as_array().is_some_and(|f| {
        f.iter().any(|m| {
            m["guest_path"] == "/data"
                && m["read_only"] == false
                && m["path"]
                    .as_str()
                    .and_then(|p| path.join(p).canonicalize().ok())
                    .as_ref()
                    == Some(&state)
        })
    }) {
        return Err("local controller requires the local state mount".into());
    }
    if site.join("active").try_exists()? && site.join("state/executions.sqlite").try_exists()? {
        let previous = selected(site, "active")?;
        let old = read(previous.join("deployment.json"))?;
        if previous != path {
            guard_provider_change(
                &database(site)?,
                &provider_binding(&previous, &old)?,
                &provider_binding(&path, &cfg)?,
            )?;
        }
    }
    Ok(path)
}

fn provider_binding(path: &Path, deployment: &Value) -> Result<Value> {
    let mut binding = deployment["routes"]["sql"].clone();
    if binding.is_null() {
        return Ok(binding);
    }
    for key in ["component", "release"] {
        let name = string(&binding, key)?;
        let file = path.join(name);
        if file.parent() != Some(path)
            || !file.symlink_metadata()?.is_file()
            || file.metadata()?.len() > 64 << 20
        {
            return Err("invalid SQL provider asset".into());
        }
        binding[key] = json!(digest(file)?);
    }
    Ok(binding)
}

fn run_release(site: &Path, id: &str) -> Result<PathBuf> {
    let active = selected(site, "active")?;
    if id != "active" && selected(site, id)? != active {
        return Err("activate the requested release before starting new work".into());
    }
    Ok(active)
}

fn guard_provider_change(db: &Connection, previous: &Value, next: &Value) -> Result<()> {
    if previous != next && db.query_row(
        "SELECT EXISTS(SELECT 1 FROM executions WHERE status NOT IN ('Completed','Cancelled','Failed'))",
        [],|row| row.get::<_,bool>(0))? {
        return Err("finish pending work before changing the SQL provider".into());
    }
    Ok(())
}

async fn preflight(active: &Path, deployment: &Path) -> Result<()> {
    let meta = active.join("fastgentic-host").symlink_metadata()?;
    if !meta.is_file() || meta.len() == 0 {
        return Err("invalid installed host".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 {
            return Err("installed host is not executable".into());
        }
    }
    let mut probe = Command::new(active.join("fastgentic-host"));
    probe.arg("--help").stdin(Stdio::null()).kill_on_drop(true);
    let result = tokio::time::timeout(Duration::from_secs(10), probe.output()).await??;
    if !result.status.success()
        || !result
            .stdout
            .starts_with(b"fastgentic-host run DEPLOYMENT.json IDENTITY ROUTE CONTRACT INPUT.json")
    {
        return Err("installed host does not support the expected protocol".into());
    }
    let host = fastgentic_host::ResidentHost::load(deployment).await?;
    if host.stores_ready().await != Some(true) {
        return Err("installed store unavailable".into());
    }
    Ok(())
}

// A local package contains one application component with a signed
// envelope per route. Pin the whole application for sibling dispatch.
// The host still verifies every retained component and envelope.
fn pin_application(
    site: &Path,
    cfg: &mut Value,
    route: &str,
    digest: &str,
    tenant: &str,
) -> Result<()> {
    let mut releases = fs::read_dir(site.join("releases"))?.collect::<std::io::Result<Vec<_>>>()?;
    releases.sort_by_key(|entry| entry.file_name());
    for entry in releases {
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let src = entry.path();
        let old = read(src.join("deployment.json"))?;
        let Some(root) = old["routes"].get(route) else {
            continue;
        };
        if root["infrastructure"] == true {
            continue;
        }
        let manifest = |binding: &Value| -> Result<Value> {
            let file = src.join(string(binding, "release")?);
            if file.parent() != Some(src.as_path()) || !file.symlink_metadata()?.is_file() {
                return Err("invalid pinned application envelope".into());
            }
            Ok(serde_json::from_str(string(&read(file)?, "manifest")?)?)
        };
        let origin = manifest(root)?;
        if origin["sha256"] != digest || origin["tenant"] != tenant {
            continue;
        }
        let component = src.join(string(root, "component")?);
        if component.parent() != Some(src.as_path()) || !component.symlink_metadata()?.is_file() {
            return Err("invalid pinned application component".into());
        }
        for (name, sibling) in old["routes"]
            .as_object()
            .ok_or("missing application routes")?
        {
            if sibling["infrastructure"] == true {
                continue;
            }
            let signed = manifest(sibling)?;
            if sibling["component"] != root["component"]
                || signed["sha256"] != digest
                || signed["tenant"] != tenant
            {
                return Err("inconsistent pinned application".into());
            }
            let active = &mut cfg["routes"][name];
            if !active.is_object() || active["infrastructure"] == true {
                return Err("pinned route missing from active release".into());
            }
            let retained =
                json!({"component":component,"release":src.join(string(sibling, "release")?)});
            if active["retained"].is_null() {
                active["retained"] = json!([]);
            }
            let versions = active["retained"]
                .as_array_mut()
                .ok_or("invalid retained routes")?;
            if !versions.contains(&retained) {
                if versions.len() >= 16 {
                    return Err("finish pending versions before activation".into());
                }
                versions.push(retained);
            }
        }
        return Ok(());
    }
    Err("missing pinned application release".into())
}

fn pin_pending(site: &Path, cfg: &mut Value) -> Result<bool> {
    if !site.join("state/executions.sqlite").try_exists()? {
        return Ok(false);
    }
    let db = database(site)?;
    let mut query = db.prepare(
        "SELECT DISTINCT tenant, json_extract(record,'$.route'),
        json_extract(record,'$.application_digest') FROM executions
        WHERE status NOT IN ('Completed','Cancelled','Failed')",
    )?;
    let mut rows = query.query([])?;
    let mut pending = false;
    while let Some(row) = rows.next()? {
        pin_application(
            site,
            cfg,
            &row.get::<_, String>(1)?,
            &row.get::<_, String>(2)?,
            &row.get::<_, String>(0)?,
        )?;
        pending = true;
    }
    Ok(pending)
}

async fn admit_site(site: &Path, release: &str) -> Result<Value> {
    let candidate = prepare_activation(site, release)?;
    let deployment = candidate.join("deployment.json");
    let mut cfg = read(&deployment)?;
    let pending = pin_pending(site, &mut cfg)?;
    if candidate.join("records.json").try_exists()? && !site.join("records").try_exists()? {
        if site.join("records.initialized").try_exists()? {
            return Err("missing existing records, restore a backup".into());
        }
        // Probe the signed SQL mounts privately. Failed or cancelled admission
        // must not seed the next release's database.
        let staging = tempfile::tempdir_in(site)?;
        seed::activate(staging.path(), &candidate, &cfg)?;
        let mut staged = resolved(&candidate, cfg.clone())?;
        for mount in staged["routes"]["sql"]["files"]
            .as_array_mut()
            .ok_or("missing record mounts")?
        {
            let name = Path::new(string(mount, "path")?)
                .file_name()
                .ok_or("invalid record mount")?;
            mount["path"] = json!(staging.path().join(name));
        }
        let probe = staging.path().join("deployment.json");
        write(&probe, &staged)?;
        preflight(&candidate, &probe).await?;
        seed::activate(site, &candidate, &cfg)?;
    } else {
        seed::activate(site, &candidate, &cfg)?;
        if pending {
            let staging = tempfile::tempdir_in(site)?;
            let probe = staging.path().join("deployment.json");
            write(&probe, &resolved(&candidate, cfg)?)?;
            preflight(&candidate, &probe).await?;
        } else {
            preflight(&candidate, &deployment).await?;
        }
    }
    select_ready(site, &candidate)
}

fn select_ready(site: &Path, path: &Path) -> Result<Value> {
    let id = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("invalid release")?;
    let mut pointer = tempfile::NamedTempFile::new_in(site)?;
    pointer.write_all(id.as_bytes())?;
    pointer.as_file().sync_all()?;
    pointer.persist(site.join("active"))?;
    Ok(json!({"active":id}))
}
fn copy_entry(src: &Path, dst: &Path) -> Result<()> {
    let m = src.symlink_metadata()?;
    if m.is_dir() {
        fs::create_dir(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy_entry(&e.path(), &dst.join(e.file_name()))?;
        }
    } else if m.is_file() {
        fs::copy(src, dst)?;
    } else {
        return Err("unexpected snapshot member".into());
    }
    fs::set_permissions(dst, m.permissions())?;
    Ok(())
}
fn fingerprint(root: &Path) -> Result<String> {
    fn collect(root: &Path, path: &Path, entries: &mut Vec<PathBuf>) -> Result<()> {
        for e in fs::read_dir(path)? {
            let e = e?;
            let p = e.path();
            entries.push(p.strip_prefix(root)?.to_owned());
            if e.file_type()?.is_dir() {
                collect(root, &p, entries)?;
            }
        }
        Ok(())
    }
    let mut entries = vec![];
    collect(root, root, &mut entries)?;
    entries.sort();
    let mut digest = Sha256::new();
    for rel in entries {
        let name = rel
            .to_str()
            .ok_or("non-UTF8 snapshot filename")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        let path = root.join(rel);
        let m = path.symlink_metadata()?;
        digest.update(u32::try_from(name.len())?.to_be_bytes());
        digest.update(name.as_bytes());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            digest.update(((m.permissions().mode() & 0o7777) as u16).to_be_bytes());
        }
        #[cfg(windows)]
        {
            return Err("the released snapshot format requires POSIX permission modes".into());
        }
        if m.is_file() {
            digest.update(b"F");
            let mut f = fs::File::open(path)?;
            let mut buf = [0; 65536];
            let mut h = Sha256::new();
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                h.update(&buf[..n]);
            }
            digest.update(h.finalize());
        } else if m.is_dir() {
            digest.update(b"D");
        } else {
            return Err("unexpected snapshot member".into());
        }
    }
    Ok(hex::encode(digest.finalize()))
}
fn snapshot(source: &Path, dest: &Path, expected: Option<&str>) -> Result<Value> {
    compatible(source)?;
    let dest = std::path::absolute(dest)?;
    let parent = dest.parent().ok_or("invalid destination")?.canonicalize()?;
    let dest = parent.join(dest.file_name().ok_or("invalid destination")?);
    if dest.starts_with(source) || dest.symlink_metadata().is_ok() {
        return Err("choose a new destination outside the site".into());
    }
    let tmp = tempfile::tempdir_in(&parent)?;
    let tree = tmp.path().join("snapshot");
    fs::create_dir(&tree)?;
    for name in ["active", "releases", "state"] {
        copy_entry(&source.join(name), &tree.join(name))?;
    }
    // Retain every statement version for rollback and the durable business
    // records. Never include operator locks or unrelated files from the site.
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name == "records"
            || name.strip_prefix("statements-").is_some_and(|digest| {
                digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit())
            })
        {
            if !entry.file_type()?.is_dir() {
                return Err("invalid site records directory".into());
            }
            copy_entry(&entry.path(), &tree.join(name))?;
        }
    }
    if source.join("records.initialized").try_exists()? {
        copy_entry(
            &source.join("records.initialized"),
            &tree.join("records.initialized"),
        )?;
    }
    let pin = fingerprint(&tree)?;
    if expected.is_some_and(|e| e != pin) {
        return Err("backup digest mismatch".into());
    }
    let db = database(&tree)?;
    let mut stmt = db.prepare("PRAGMA integrity_check")?;
    let checks = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if checks != ["ok"] {
        return Err("snapshot failed SQLite integrity check".into());
    }
    drop(stmt);
    drop(db);
    let release = selected(&tree, "active")?;
    if tree.join("records").try_exists()? || release.join("records.json").try_exists()? {
        let records = Connection::open_with_flags(
            tree.join("records/business.sqlite"),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        if records.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))? != "ok" {
            return Err("snapshot failed record integrity check".into());
        }
        drop(records);
        let deployment = read(release.join("deployment.json"))?;
        seed::check(&tree, &release, &deployment)?;
        if fingerprint(&tree)? != pin {
            return Err("incomplete record snapshot".into());
        }
    }
    publish_directory(&tree, &dest)?;
    Ok(json!(pin))
}
async fn invoke(
    lib: &Path,
    active: &Path,
    dep: &Path,
    op: &str,
    identity: &str,
    args: &[&std::ffi::OsStr],
) -> Result<Value> {
    let mut c = Command::new(active.join("fastgentic-host"));
    c.arg(op).arg(dep).arg(identity).args(args);
    Ok(serde_json::from_slice(&command(lib, c).await?)?)
}
fn resolved(active: &Path, mut cfg: Value) -> Result<Value> {
    for r in cfg["routes"]
        .as_object_mut()
        .ok_or("missing routes")?
        .values_mut()
    {
        for k in ["component", "release"] {
            r[k] = json!(active.join(string(r, k)?));
        }
        if let Some(old) = r.get_mut("retained").and_then(Value::as_array_mut) {
            for r in old {
                for k in ["component", "release"] {
                    r[k] = json!(active.join(string(r, k)?));
                }
            }
        }
        if let Some(m) = r.get_mut("files").and_then(Value::as_array_mut) {
            for m in m {
                m["path"] = json!(active.join(string(m, "path")?));
            }
        }
    }
    Ok(cfg)
}
async fn wake(lib: &Path, site: &Path, actor: &str, limit: u32) -> Result<Value> {
    if !(1..=32).contains(&limit) {
        return Err("invalid wake batch size".into());
    }
    if !site.join("state/executions.sqlite").try_exists()? {
        return Ok(json!([]));
    }
    let active = selected(site, "active")?;
    let cfg = read(active.join("deployment.json"))?;
    compatible(site)?;
    seed::check(site, &active, &cfg)?;
    let principal = &cfg["identities"][actor];
    let tenant = string(principal, "tenant")?;
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis(),
    )?;
    let db = database(site)?;
    let due: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM timers WHERE tenant=? AND due<=?)",
        params![tenant, now],
        |r| r.get(0),
    )?;
    let work = tempfile::tempdir_in(site)?;
    let dep = work.path().join("deployment.json");
    if due {
        let store = &cfg["execution_store"];
        let route = string(store, "route")?;
        let mut direct = cfg.clone();
        direct
            .as_object_mut()
            .ok_or("invalid deployment")?
            .remove("execution_store");
        direct["routes"] = json!({route:cfg["routes"][route]});
        write(&dep, &resolved(&active, direct)?)?;
        let p = work.path().join("wake.json");
        write(&p, &json!({"op":"wake_timers","now":now}))?;
        if invoke(
            lib,
            &active,
            &dep,
            "run",
            string(store, "identity")?,
            &[
                route.as_ref(),
                string(store, "contract")?.as_ref(),
                p.as_os_str(),
            ],
        )
        .await?["type"]
            != "ids"
        {
            return Err("invalid timer wake response".into());
        }
    }
    let mut stmt=db.prepare("SELECT id, record FROM executions WHERE tenant=? AND json_extract(record,'$.actor')=?             AND (status='Runnable' OR (status='Running' AND json_extract(record,'$.lease_until')<=?))             ORDER BY rowid LIMIT ?")?;
    let rows = stmt
        .query_map(
            params![tenant, string(principal, "actor")?, now, limit],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(stmt);
    drop(db);
    let mut results = Vec::new();
    for (eid, record) in rows {
        let rec: Value = serde_json::from_str(&record)?;
        let route = string(&rec, "route")?;
        let mut merged = cfg.clone();
        pin_application(
            site,
            &mut merged,
            route,
            string(&rec, "application_digest")?,
            tenant,
        )?;
        write(&dep, &resolved(&active, merged)?)?;
        results.push(invoke(lib, &active, &dep, "resume", actor, &[eid.as_ref()]).await?);
    }
    Ok(json!(results))
}
pub(super) async fn operate(lib: &Path, site: &Path, action: &SiteAction) -> Result<Value> {
    fs::create_dir_all(site)?;
    let site = site.canonicalize()?;
    let _lock = lock_file(
        &site.join("operator.lock"),
        "site is busy; retry after the active operation completes",
    )?;
    match action {
        SiteAction::Status => {
            let active = selected(&site, "active")?;
            compatible(&site)?;
            seed::check(&site, &active, &read(active.join("deployment.json"))?)?;
            preflight(&active, &active.join("deployment.json")).await?;
            Ok(
                json!({"active":active.file_name().and_then(|n|n.to_str()).ok_or("invalid installed release")?, "ready":true}),
            )
        }
        SiteAction::Activate { release } => admit_site(&site, release).await,
        SiteAction::Backup { destination } => snapshot(&site, destination, None),
        SiteAction::Restore {
            destination,
            trusted_digest,
        } => snapshot(&site, destination, Some(trusted_digest)),
        SiteAction::Run {
            release,
            identity,
            route,
            contract,
            input,
        } => {
            compatible(&site)?;
            let active = run_release(&site, release)?;
            seed::check(&site, &active, &read(active.join("deployment.json"))?)?;
            invoke(
                lib,
                &active,
                &active.join("deployment.json"),
                "run",
                identity,
                &[route.as_ref(), contract.as_ref(), input.as_os_str()],
            )
            .await
        }
        SiteAction::Wake { identity, limit } => wake(lib, &site, identity, *limit).await,
    }
}

pub(super) async fn activate_applications(
    deployment: &Path,
    candidate: &Path,
    expected_revision: u64,
) -> Result<Value> {
    activate_if(
        deployment,
        candidate,
        expected_revision,
        None,
        |_| Ok(None),
        || true,
    )
    .await
}

/// Own only the new directory and files created by this activation.
/// Drop runs on rejection or cancellation, before the writer lock is released.
pub(super) struct PendingObjects {
    pub directory: PathBuf,
    pub files: Vec<PathBuf>,
    pub committed: bool,
}

impl Drop for PendingObjects {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        for file in &self.files {
            let _ = fs::remove_file(file);
        }
        let _ = fs::remove_dir(&self.directory);
    }
}

pub(super) async fn activate_if(
    deployment: &Path,
    candidate: &Path,
    expected_revision: u64,
    resident: Option<&fastgentic_host::ResidentHost>,
    stage: impl FnOnce(&Path) -> Result<Option<PendingObjects>>,
    unchanged: impl FnOnce() -> bool,
) -> Result<Value> {
    let config = read(deployment)?;
    let relative = Path::new(string(&config, "application_registry")?);
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return Err("invalid application registry path".into());
    }
    let directory = deployment.parent().unwrap_or(Path::new(".")).join(relative);
    let _lock = lock_file(
        &directory.join("activation.lock"),
        "application activation busy",
    )?;
    let mut bytes = Vec::new();
    fs::File::open(candidate)?
        .take(65_537)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 65_536 {
        return Err("application index exceeds limit".into());
    }
    let start = std::time::Instant::now();
    let pending = stage(&directory)?;
    let revision = fastgentic_host::ResidentHost::validate_application_index_with_source(
        deployment,
        expected_revision,
        &bytes,
        resident,
    )
    .await?;
    let approvals = directory.join("approved");
    fs::create_dir_all(&approvals)?;
    // Retain a bounded number of operator-approved generations until GC is available.
    if fs::read_dir(&approvals)?.take(256).count() >= 255 {
        return Err("application activation history is full".into());
    }
    let mut approval = tempfile::NamedTempFile::new_in(&approvals)?;
    approval
        .as_file()
        .set_permissions(fs::metadata(directory.join("active.json"))?.permissions())?;
    approval.write_all(&bytes)?;
    approval.as_file().sync_all()?;
    if !unchanged() {
        return Err("source changed during admission".into());
    }
    approval.persist_noclobber(approvals.join(format!("{revision:020}.json")))?;
    // The approval is visible even if a later directory sync fails.
    if let Some(mut objects) = pending {
        objects.committed = true;
    }
    #[cfg(unix)]
    {
        fs::File::open(&approvals)?.sync_all()?;
        fs::File::open(&directory)?.sync_all()?;
    }
    Ok(json!({"revision":revision,"elapsed_ms":start.elapsed().as_millis()}))
}

#[cfg(all(test, unix))]
mod portable_tests {
    use super::*;
    fn activate(site: &Path, id: &str) -> Result<Value> {
        let path = prepare_activation(site, id)?;
        seed::activate(site, &path, &read(path.join("deployment.json"))?)?;
        select_ready(site, &path)
    }

    #[test]
    fn installed_digest_cannot_bypass_activation_or_switch_provider_bytes() -> Result<()> {
        let root = tempfile::tempdir()?;
        let site = root.path();
        let a = "1".repeat(64);
        let b = "2".repeat(64);
        let cfg = json!({"routes":{"sql":{"component":"infra.wasm","release":"sql.json"}}});
        for id in [&a, &b] {
            let path = site.join("releases").join(id);
            fs::create_dir_all(&path)?;
            fs::write(path.join("infra.wasm"), id)?;
            fs::write(path.join("sql.json"), "same")?;
        }
        fs::write(site.join("active"), &a)?;
        assert!(run_release(site, &b).is_err());
        assert_eq!(run_release(site, &a)?, run_release(site, "active")?);
        assert_ne!(
            provider_binding(&selected(site, &a)?, &cfg)?,
            provider_binding(&selected(site, &b)?, &cfg)?
        );
        Ok(())
    }

    #[tokio::test]
    async fn unfinished_work_requires_all_signed_application_routes_before_switch() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let site = temp.path().canonicalize()?;
        let prior = "1".repeat(64);
        let next = "2".repeat(64);
        let original = site.join("releases").join(&prior);
        let candidate = site.join("releases").join(&next);
        fs::create_dir_all(&original)?;
        fs::create_dir_all(&candidate)?;
        fs::create_dir(site.join("state"))?;
        let mut cfg = json!({"execution_store":{"route":"store"},"routes":{
            "store":{"infrastructure":true,"files":[{"path":"../../state","guest_path":"/data","read_only":false}]},
            "start":{"component":"app.wasm","release":"start.json"},
            "check":{"component":"app.wasm","release":"check.json"}
        }});
        write(original.join("deployment.json"), &cfg)?;
        fs::write(original.join("app.wasm"), "test")?;
        for route in ["start", "check"] {
            write(
                original.join(format!("{route}.json")),
                &json!({"manifest":json!({"tenant":"local","sha256":"old"}).to_string()}),
            )?;
        }
        fs::write(site.join("active"), &prior)?;
        let db = Connection::open(site.join("state/executions.sqlite"))?;
        db.execute_batch(
            "PRAGMA user_version=1; CREATE TABLE executions(tenant TEXT, status TEXT, record TEXT)",
        )?;
        db.execute(
            "INSERT INTO executions VALUES ('local','Waiting',?)",
            [json!({"route":"start","application_digest":"old"}).to_string()],
        )?;
        for name in ["start", "check"] {
            let mut missing = cfg.clone();
            missing["routes"].as_object_mut().unwrap().remove(name);
            write(candidate.join("deployment.json"), &missing)?;
            let error = admit_site(&site, &next).await.unwrap_err();
            assert!(
                error.to_string().contains("pinned route missing"),
                "{error}"
            );
            assert_eq!(fs::read_to_string(site.join("active"))?, prior);
        }
        assert!(pin_pending(&site, &mut cfg)?);
        for name in ["start", "check"] {
            assert_eq!(
                cfg["routes"][name]["retained"][0]["component"],
                json!(original.join("app.wasm"))
            );
        }
        assert!(cfg["routes"]["store"]["retained"].is_null());
        db.execute("UPDATE executions SET status='Completed'", [])?;
        assert!(!pin_pending(&site, &mut cfg)?);
        Ok(())
    }

    #[test]
    fn provider_edits_require_drained_work() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE executions(status TEXT); INSERT INTO executions VALUES ('Waiting')",
        )?;
        let first = json!({"routes":{"sql":{"files":["v1"]}}});
        let second = json!({"routes":{"sql":{"files":["v2"]}}});
        guard_provider_change(&db, &first, &first)?;
        assert!(guard_provider_change(&db, &first, &second).is_err());
        db.execute("UPDATE executions SET status='Completed'", [])?;
        guard_provider_change(&db, &first, &second)
    }

    #[tokio::test]
    async fn snapshot_preserves_transactions_and_rejects_changed_statements() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let site = temp.path().join("site");
        let digest = "1".repeat(64);
        let release = site.join("releases").join(&digest);
        fs::create_dir_all(&release)?;
        let app = read("examples/invoice/application.json")?;
        let seed = read("examples/invoice/example.json")?;
        let recipe = json!({"application_id":app["application_id"],"record":app["capabilities"]["save"],"declaration":seed["local_records"],"statements":{
            "find_invoice":fs::read_to_string("examples/invoice/statements/find_invoice.sql")?,
            "save_invoice":fs::read_to_string("examples/invoice/statements/save_invoice.sql")?
        }});
        let bytes = json_file_bytes(&recipe)?;
        let name = format!("statements-{}", fastgentic_kernel::artifact::digest(&bytes));
        fs::write(release.join("records.json"), bytes)?;
        let dep = json!({"execution_store":{"route":"execution-store"},"routes":{
            "execution-store":{"files":[{"path":"../../state","guest_path":"/data","read_only":false}]},
            "sql":{"files":[{"scope":"fs:sql","path":"../../records","guest_path":"/data","read_only":false},{"scope":"fs:sql","path":format!("../../{name}"),"guest_path":"/statements","read_only":true}]}
        }});
        let mut dep = dep;
        for route in ["execution-store", "sql"] {
            dep["routes"][route]["component"] = json!("infrastructure.wasm");
            dep["routes"][route]["release"] = json!(format!("{route}.json"));
        }
        write(release.join("deployment.json"), &dep)?;
        let site = site.canonicalize()?;
        let other = "2".repeat(64);
        let broken = site.join("releases").join(&other);
        fs::create_dir(&broken)?;
        let mut bad_recipe = recipe.clone();
        bad_recipe["declaration"]["rows"]["supplier"][0]["id"] = json!("Wrong");
        let bytes = json_file_bytes(&bad_recipe)?;
        let mut bad_cfg = dep.clone();
        bad_cfg["routes"]["sql"]["files"][1]["path"] = json!(format!(
            "../../statements-{}",
            fastgentic_kernel::artifact::digest(&bytes)
        ));
        fs::write(broken.join("records.json"), bytes)?;
        write(broken.join("deployment.json"), &bad_cfg)?;
        assert!(admit_site(&site, &other).await.is_err());
        for name in ["active", "records", "records.initialized"] {
            assert!(!site.join(name).exists());
        }
        activate(&site, &digest)?;
        Connection::open(site.join("state/executions.sqlite"))?.pragma_update(
            None,
            "user_version",
            1,
        )?;
        Connection::open(site.join("records/business.sqlite"))?.execute(
            "INSERT INTO invoice(id,supplier,total) VALUES ('deployed','Acme',240)",
            [],
        )?;
        activate(&site, &digest)?;
        let backup = temp.path().join("backup");
        let restored = temp.path().canonicalize()?.join("restored");
        let pin = snapshot(&site, &backup, None)?;
        snapshot(&backup, &restored, Some(pin.as_str().unwrap()))?;
        activate(&restored, &digest)?;
        let db = Connection::open(restored.join("records/business.sqlite"))?;
        assert_eq!(
            db.query_row("SELECT total FROM invoice WHERE id='deployed'", [], |r| r
                .get::<_, i64>(
                0
            ))?,
            240
        );
        db.pragma_update(None, "user_version", 2)?;
        assert!(activate(&restored, &digest).is_err());
        fs::write(site.join(&name).join("find_invoice.sql"), "changed")?;
        assert!(activate(&site, &digest).is_err());
        assert!(snapshot(&site, &temp.path().join("bad"), None).is_err());
        Ok(())
    }
}
