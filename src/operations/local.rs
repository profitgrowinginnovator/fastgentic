mod watch;
use super::*;
use std::collections::BTreeMap;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::time::timeout;

const SITE: &str = ".fastgentic";
const MAX: u64 = 1 << 20;
fn private_dir(path: &Path) -> Result<()> {
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(path)?;
    Ok(())
}
fn exclusive() -> Result<fs::File> {
    lock_file(
        &Path::new(SITE).join("service.lock"),
        "a local service owns this project",
    )
}
fn initialize_database(database: &Path, state: &Path, seed: &Path, cfg: &Value) -> Result<()> {
    let marker = state.join("records.initialized");
    let db = database.join("business.sqlite");
    if !db.try_exists()?
        && (marker.try_exists()? || state.join("executions.sqlite").try_exists()?)
    {
        return Err("business database missing, restore project before restarting".into());
    }
    private_dir(database)?;
    if !database.symlink_metadata()?.is_dir() {
        return Err("invalid business database directory".into());
    }
    if !db.try_exists()? {
        let mut tmp = tempfile::NamedTempFile::new_in(database)?;
        std::io::copy(&mut fs::File::open(seed)?, tmp.as_file_mut())?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(&db)?;
    }
    if !db.symlink_metadata()?.is_file() {
        return Err("invalid business database".into());
    }
    if let Some(expected) = cfg.get("local_record_contract") {
        let conn =
            rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let version = conn.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))?;
        if expected["version"] != version || (marker.try_exists()? && read(&marker)? != *expected) {
            return Err("project database requires migration".into());
        }
    }
    if !marker.try_exists()? {
        write(marker, &cfg["local_record_contract"])?;
    }
    Ok(())
}

pub(super) async fn deployment(
    lib: &Path,
    cfg: &Value,
    artifact: &Path,
    state: &Path,
    folder: &Path,
) -> Result<(PathBuf, Option<Vec<u8>>)> {
    prepare_deployment(lib, cfg, artifact, state, folder, false).await
}

async fn prepare_deployment(
    lib: &Path,
    cfg: &Value,
    artifact: &Path,
    state: &Path,
    folder: &Path,
    resident: bool,
) -> Result<(PathBuf, Option<Vec<u8>>)> {
    private_dir(state)?;
    let state = state.canonicalize()?;
    let infra = PathBuf::from(string(cfg, "infrastructure")?);
    if !infra.try_exists()? {
        build(
            lib,
            cfg,
            Path::new("infrastructure.json"),
            Some(&infra),
            None,
        )
        .await?;
    }
    let infra = infra.canonicalize()?;
    let mut canonical = None;
    for component in [artifact, &infra] {
        let trust = Path::new(".fastgentic/trust.json");
        if resident {
            // Verify the detached release here. ResidentHost verifies every route
            // and compiles once before the socket can accept a request.
            crate::verify_component(component, trust, None)?;
        } else {
            let (definition, _, _) = crate::definition(component, trust, None).await?;
            if component == artifact {
                canonical = Some(definition);
            }
        }
    }
    let bindings = read(artifact.with_extension("routes.json"))?;
    let mut routes = serde_json::Map::new();
    for (cap, release) in bindings.as_object().ok_or("invalid routes")? {
        id(cap)?;
        if cap == "execution-store" {
            return Err("reserved store route".into());
        }
        let path = folder.join(format!("{cap}.json"));
        write(&path, release)?;
        routes.insert(cap.clone(), json!({"component":artifact,"release":path}));
    }
    routes.insert("execution-store".into(),json!({"component":infra,"release":infra.with_extension("release.json"),"infrastructure":true,"files":[{"scope":"fs:state","path":state,"guest_path":"/data","read_only":false}]}));
    if cfg.get("record_template").is_some() {
        if routes.contains_key("sql") {
            return Err("reserved sql route".into());
        }
        routes.insert(
            "sql".into(),
            plans::mount(lib, cfg, &infra, &state, folder).await?,
        );
    } else if let Some(names) = cfg["local_sql_statements"]
        .as_array()
        .filter(|n| !n.is_empty())
    {
        if routes.contains_key("sql") {
            return Err("application capability collides with the local sql provider".into());
        }
        let mut grants = vec!["fs:sql".into(), "invoke:sql".into()];
        for n in names {
            grants.push(format!(
                "sql:{}",
                id(n.as_str().ok_or("invalid statement name")?)?
            ));
        }
        let mut name = state
            .file_name()
            .ok_or("invalid state path")?
            .to_os_string();
        name.push("-sql");
        let database = state.with_file_name(name);
        initialize_database(&database, &state, Path::new(".fastgentic/seed.sqlite"), cfg)?;
        let release = folder.join("local-sql.release.json");
        write(&release, &sign(&infra, "sql", "local.sql@1", grants, cfg)?)?;
        routes.insert("sql".into(),json!({"component":infra,"release":release,"infrastructure":true,"files":[{"scope":"fs:sql","path":database,"guest_path":"/data","read_only":false},{"scope":"fs:sql","path":Path::new("statements").canonicalize()?,"guest_path":"/statements","read_only":true}]}));
    }
    let path = folder.join("deployment.json");
    write(
        &path,
        &json!({"routes":routes,"identities":{"caller":{"tenant":"local","actor":"developer","scopes":cfg["scopes"]},"store":{"tenant":"local","actor":"store","scopes":["invoke:execution-store","fs:state","execution-store.manage"]}},"trust_roots":read(".fastgentic/trust.json")?,"resource_policy":read(lib.join("resource-policy.json"))?,"execution_limits":{"deadline_ms":60000,"fuel":200000000,"dispatch_depth":8},"execution_store":{"identity":"store","route":"execution-store","contract":"local.execution-store@1","policy_ref":"local"}}),
    )?;
    Ok((path, canonical))
}
async fn host(
    lib: &Path,
    dep: &Path,
    actor: &str,
    route: &str,
    call: Option<(&str, &Value)>,
    folder: &Path,
) -> Result<Value> {
    let mut c = Command::new(tool(lib, "fastgentic-host"));
    if let Some((contract, input)) = call {
        let path = folder.join("request.json");
        write(&path, input)?;
        c.arg("run")
            .arg(dep)
            .arg(actor)
            .arg(route)
            .arg(contract)
            .arg(path);
    } else {
        c.arg("resume").arg(dep).arg(actor).arg(route);
    }
    let v: Value = serde_json::from_slice(&command(lib, c).await?)?;
    result(v)
}
async fn resident(
    host: &fastgentic_host::ResidentHost,
    actor: &str,
    op: fastgentic_host::HostOperation,
) -> Result<Value> {
    result(serde_json::from_slice(&host.dispatch(actor, op).await?)?)
}
fn result(v: Value) -> Result<Value> {
    if matches!(v["status"].as_str(), Some("failed" | "cancelled")) {
        return Err(format!("execution {}: {}", v["status"], v["failure"]).into());
    }
    Ok(v)
}
fn contract(base: &Path, r: &Value, artifact: &Path) -> Result<String> {
    if base.join(string(r, "component")?).canonicalize()? != artifact {
        return Err("route outside selected application".into());
    }
    let release = read(base.join(string(r, "release")?))?;
    let manifest: Value = serde_json::from_str(string(&release, "manifest")?)?;
    Ok(string(&manifest, "contract")?.into())
}
pub(super) async fn test(
    lib: &Path,
    config: &Value,
    source: &Path,
    fixture: Option<(&Path, &str, &Path)>,
) -> Result<Value> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().canonicalize()?;
    let (dep, artifact, actor, tests) = if let Some((dep, actor, cases)) = fixture {
        if source.extension().is_none_or(|e| e != "wasm") {
            return Err("fixture deployment tests require the signed WASM path".into());
        }
        (
            dep.canonicalize()?,
            source.canonicalize()?,
            actor,
            read(cases)?,
        )
    } else {
        let artifact = dir.join("application.wasm");
        build(lib, config, source, Some(&artifact), None).await?;
        (
            deployment(lib, config, &artifact, &dir.join("state"), &dir)
                .await?
                .0,
            artifact,
            "caller",
            read(source)?["tests"].clone(),
        )
    };
    let cfg = read(&dep)?;
    if cfg["identities"].get(actor).is_none() {
        return Err("unknown fixture identity".into());
    }
    let mut passed = vec![];
    for (label, case) in tests
        .as_object()
        .filter(|t| !t.is_empty())
        .ok_or("no declared tests")?
    {
        let fields = case.get("expected_fields");
        if case.as_object().is_none_or(|x| x.len() != 3)
            || case.get("input").is_none()
            || (fields.is_none() == case.get("expected").is_none())
        {
            return Err(format!("tests.{label}: unsupported test contract").into());
        }
        let cap = string(case, "capability")?;
        let ct = contract(
            dep.parent().ok_or("invalid deployment")?,
            &cfg["routes"][cap],
            &artifact,
        )?;
        let mut result = host(lib, &dep, actor, cap, Some((&ct, &case["input"])), &dir).await?;
        for _ in 0..32 {
            if result["status"] != "runnable" {
                break;
            }
            result = host(lib, &dep, actor, string(&result, "execution")?, None, &dir).await?;
        }
        if result["status"] != "completed" {
            return Err(format!("tests.{label}: execution did not complete").into());
        }
        let actual: Value = serde_json::from_str(string(&result, "output_json")?)?;
        let matches = if let Some(f) = fields {
            f.as_object()
                .filter(|m| !m.is_empty())
                .is_some_and(|m| m.iter().all(|(k, v)| actual.get(k) == Some(v)))
        } else {
            actual == case["expected"]
        };
        if !matches {
            return Err(format!("tests.{label}: output differs from expected").into());
        }
        passed.push(label);
    }
    Ok(json!({"passed":passed}))
}

async fn frame(stream: &mut (impl AsyncRead + Unpin), secs: u64) -> Result<Value> {
    let mut data = Vec::new();
    let mut reader = BufReader::new(stream.take(MAX + 1));
    timeout(
        Duration::from_secs(secs),
        reader.read_until(b'\n', &mut data),
    )
    .await??;
    if data.len() as u64 > MAX || data.last() != Some(&b'\n') {
        return Err("invalid message length".into());
    }
    Ok(serde_json::from_slice(&data)?)
}
async fn send(stream: &mut (impl AsyncWrite + Unpin), v: &Value) -> Result<()> {
    let mut data = serde_json::to_vec(v)?;
    data.push(b'\n');
    if data.len() as u64 > MAX {
        return Err("message exceeds limit".into());
    }
    timeout(Duration::from_secs(10), stream.write_all(&data)).await??;
    Ok(())
}
#[cfg(unix)]
fn endpoint() -> Result<PathBuf> {
    Ok(PathBuf::from(".fastgentic/service.sock"))
}
#[cfg(windows)]
fn endpoint() -> Result<PathBuf> {
    let p = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("missing LOCALAPPDATA")?)
        .join("Fastgentic/Sessions");
    private_dir(&p)?;
    let absolute = std::path::absolute(SITE)?.to_string_lossy().to_lowercase();
    Ok(p.join(format!(
        "{}.json",
        fastgentic_kernel::artifact::digest(absolute.as_bytes())
    )))
}
#[cfg(windows)]
fn proof(
    key: &[u8],
    label: &[u8],
    server: &[u8],
    client: &[u8],
) -> Result<hmac::Hmac<sha2::Sha256>> {
    use hmac::{KeyInit, Mac};
    let mut mac =
        hmac::Hmac::<sha2::Sha256>::new_from_slice(key).map_err(|_| "invalid session key")?;
    mac.update(label);
    mac.update(server);
    mac.update(client);
    Ok(mac)
}
pub(super) async fn client(req: Value) -> Result<Value> {
    #[cfg(unix)]
    let mut s = tokio::net::UnixStream::connect(endpoint()?).await?;
    #[cfg(windows)]
    let mut s = {
        use hmac::Mac;
        let params = read(endpoint()?)?;
        let port = u16::try_from(params["port"].as_u64().ok_or("invalid session port")?)?;
        let key = hex::decode(string(&params, "key")?)?;
        let mut s = timeout(
            Duration::from_secs(10),
            tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)),
        )
        .await??;
        let nonce: [u8; 32] = hex::decode(string(&frame(&mut s, 10).await?, "challenge")?)?
            .try_into()
            .map_err(|_| "invalid challenge")?;
        let mut local = [0; 32];
        getrandom::fill(&mut local)?;
        send(&mut s,&json!({"challenge":hex::encode(local),"proof":hex::encode(proof(&key,b"client",&nonce,&local)?.finalize().into_bytes())})).await?;
        proof(&key, b"server", &nonce, &local)?
            .verify_slice(&hex::decode(string(&frame(&mut s, 10).await?, "proof")?)?)
            .map_err(|_| "invalid local service identity")?;
        s
    };
    send(&mut s, &req).await?;
    let result = frame(&mut s, 245).await?;
    if let Some(err) = result["error"].as_str() {
        return Err(err.to_owned().into());
    }
    Ok(result.get("ok").ok_or("invalid response")?.clone())
}
pub(super) fn reset(yes: bool) -> Result<Value> {
    if !yes {
        return Err("pass --yes to remove project execution history".into());
    }
    let _lock = exclusive()?;
    let p = Path::new(".fastgentic/state");
    if p.try_exists()? {
        fs::remove_dir_all(p)?;
    }
    Ok(json!({"reset":true}))
}
pub(super) async fn serve(
    lib: &Path,
    config: &Value,
    artifact: &Path,
    profile: &str,
    (fixture, actor): (Option<&Path>, Option<&str>),
    watch: Option<&Path>,
    quiet: bool,
) -> Result<()> {
    if profile != "local" {
        return Err("unknown local profile".into());
    }
    let _lock = exclusive()?;
    let artifact = artifact.canonicalize()?;
    let tmp = tempfile::tempdir()?;
    let dir = if watch.is_some() {
        if !config["signing"].is_null() {
            return Err("watch requires the private development key".into());
        }
        let root = Path::new(SITE).join("runtime");
        private_dir(&root)?;
        root.canonicalize()?
    } else {
        tmp.path().canonicalize()?
    };
    let (dep, actor) = match fixture {
        Some(p) => (
            p.canonicalize()?,
            actor.ok_or("select a configured identity")?,
        ),
        None => (
            prepare_deployment(
                lib,
                config,
                &artifact,
                Path::new(".fastgentic/state"),
                &dir,
                watch.is_some(),
            )
            .await?
            .0,
            "caller",
        ),
    };
    let cfg = read(&dep)?;
    if cfg["identities"].get(actor).is_none() {
        return Err("select a configured identity".into());
    }
    let base = dep.parent().ok_or("invalid deployment path")?;
    if !cfg["routes"]
        .as_object()
        .ok_or("missing routes")?
        .values()
        .any(|r| {
            r["component"]
                .as_str()
                .and_then(|p| base.join(p).canonicalize().ok())
                .as_ref()
                == Some(&artifact)
        })
    {
        return Err("artifact missing from deployment".into());
    }
    let mut routes = BTreeMap::new();
    for (alias, cap) in config["public"]
        .as_object()
        .ok_or("missing public bindings")?
    {
        let cap = cap.as_str().ok_or("invalid public binding")?;
        routes.insert(
            alias,
            (cap, contract(base, &cfg["routes"][cap], &artifact)?),
        );
    }
    let live = match watch {
        Some(source) => Some(watch::Watch::open(&dep, &artifact, source).await?),
        None => None,
    };
    let path = endpoint()?;
    if path.try_exists()? {
        fs::remove_file(&path)?;
    }
    #[cfg(unix)]
    let listener = {
        use std::os::unix::fs::PermissionsExt;
        let l = tokio::net::UnixListener::bind(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        l
    };
    #[cfg(windows)]
    let (listener, key) = {
        let l = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
        let mut key = [0; 32];
        getrandom::fill(&mut key)?;
        write(
            &path,
            &json!({"port":l.local_addr()?.port(),"key":hex::encode(key)}),
        )?;
        (l, key)
    };
    struct Remove(PathBuf);
    impl Drop for Remove {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _remove = Remove(path.clone());
    if !quiet {
        println!(
            "{}",
            json!({"endpoint":path,"capabilities":routes.keys().collect::<Vec<_>>()})
        );
    }
    #[cfg(unix)]
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let stopping = async {
        #[cfg(unix)]
        tokio::select! {_=term.recv()=>{},_=tokio::signal::ctrl_c()=>{}}
        #[cfg(windows)]
        let _ = tokio::signal::ctrl_c().await;
    };
    tokio::pin!(stopping);
    let watching = async {
        if let Some(live) = &live {
            live.listen(lib, config).await;
        }
        std::future::pending::<()>().await
    };
    tokio::pin!(watching);
    loop {
        let (mut s, _) =
            tokio::select! {_= &mut stopping=>break,_=&mut watching=>break,v=listener.accept()=>v?};
        let mut shutdown = false;
        let reply: Result<Value> = async {
            #[cfg(windows)]
            {
                use hmac::Mac;
                let mut nonce = [0; 32];
                getrandom::fill(&mut nonce)?;
                send(&mut s, &json!({"challenge": hex::encode(nonce)})).await?;
                let response = frame(&mut s, 10).await?;
                let challenge: [u8; 32] = hex::decode(string(&response, "challenge")?)?
                    .try_into()
                    .map_err(|_| "invalid challenge")?;
                proof(&key, b"client", &nonce, &challenge)?
                    .verify_slice(&hex::decode(string(&response, "proof")?)?)
                    .map_err(|_| "local service authentication failed")?;
                let signed = proof(&key, b"server", &nonce, &challenge)?
                    .finalize()
                    .into_bytes();
                send(&mut s, &json!({"proof": hex::encode(signed)})).await?;
            }
            let req = frame(&mut s, 10).await?;
            match string(&req, "op")? {
                "stop" if req == json!({"op":"stop"}) => {
                    shutdown = true;
                    Ok(json!({"stopped":true}))
                }
                "status" => live.as_ref().ok_or("start run with --watch")?.status(),
                "rollback" => {
                    live.as_ref()
                        .ok_or("start run with --watch")?
                        .rollback(
                            string(&req, "target")?,
                            req["dry_run"]
                                .as_bool()
                                .ok_or("missing dry-run selection")?,
                        )
                        .await
                }
                "invoke" => {
                    let capability = string(&req, "capability")?;
                    let (route, contract) = routes
                        .get(&capability.to_owned())
                        .ok_or("unsupported capability")?;
                    let input = req.get("input").ok_or("missing input")?;
                    if let Some(live) = &live {
                        let input = serde_json::to_vec(input)?;
                        if input.len() > 65_536 {
                            return Err("input exceeds limit".into());
                        }
                        let op = fastgentic_host::HostOperation::Run {
                            route: route.to_string(),
                            contract: contract.clone(),
                            input,
                            idempotency_key: None,
                        };
                        return resident(&live.host, actor, op).await;
                    }
                    host(lib, &dep, actor, route, Some((contract, input)), &dir).await
                }
                "resume" if live.is_some() => {
                    use fastgentic_host::HostOperation;
                    let host = &live.as_ref().ok_or("missing resident host")?.host;
                    let execution = string(&req, "execution")?.to_owned();
                    let status = || HostOperation::Status {
                        execution: execution.clone(),
                    };
                    let mut current = resident(host, actor, status()).await?;
                    if current["status"] == "waiting" && fixture.is_none() {
                        host.wake_due_timers().await?;
                        current = resident(host, actor, status()).await?;
                    }
                    if current["status"] != "runnable" && current["status"] != "running" {
                        return Ok(current);
                    }
                    resident(
                        host,
                        actor,
                        HostOperation::Resume {
                            execution,
                            expected_revision: Some(
                                current["revision"]
                                    .as_u64()
                                    .ok_or("missing execution revision")?,
                            ),
                        },
                    )
                    .await
                }
                "resume" => host(lib, &dep, actor, string(&req, "execution")?, None, &dir).await,
                _ => Err("unsupported invocation".into()),
            }
        }
        .await;
        if shutdown {
            // Release the endpoint and project before acknowledging a restart.
            drop(listener);
            drop(_remove);
            drop(_lock);
            return send(&mut s, &json!({"ok":reply?})).await;
        }
        let _ = send(
            &mut s,
            &match reply {
                Ok(v) => json!({"ok":v}),
                Err(e) => json!({"error":e.to_string()}),
            },
        )
        .await;
    }
    Ok(())
}

#[cfg(test)]
mod record_tests {
    use super::*;
    #[test]
    fn never_reseed_after_data_loss_or_rebind_incompatible_edit() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let state = root.join("state");
        let data = root.join("state-sql");
        fs::create_dir(&state)?;
        let mut app = read("examples/invoice/application.json")?;
        let cfg = json!({"local_record_contract":seed::contract(&app,"save")?});
        seed::compatible(&cfg, &app)?;
        app["capabilities"]["save"]["config"]["schema_version"] = json!(2);
        assert!(seed::compatible(&cfg, &app).is_err());
        app["capabilities"]["save"]["config"]["schema_version"] = json!(1);
        app["capabilities"]["save"]["config"]["entities"]["invoice"]["fields"]["id"] =
            json!("integer");
        assert!(seed::compatible(&cfg, &app).is_err());
        let seed = root.join("seed.sqlite");
        rusqlite::Connection::open(&seed)?.pragma_update(None, "user_version", 1)?;
        initialize_database(&data, &state, &seed, &cfg)?;
        initialize_database(&data, &state, &seed, &cfg)?;
        fs::remove_file(data.join("business.sqlite"))?;
        assert!(initialize_database(&data, &state, &seed, &cfg).is_err());
        assert!(!data.join("business.sqlite").exists());
        Ok(())
    }
}
