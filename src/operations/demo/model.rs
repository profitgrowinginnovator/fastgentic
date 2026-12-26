//! One pinned native model adapter with a private, factory-generated binding.
use super::*;
use tokio::io::AsyncReadExt;

pub(super) async fn serve(launch: &Launch, port: u16, settings: &str, server: &str) -> Result<()> {
    let root = launch.session.join("workspace");
    let path = root.join(safe_path(settings)?);
    if path.canonicalize()? != path || !path.is_file() || fs::metadata(&path)?.len() > 65536 {
        return Err("invalid adapter settings".into());
    }
    let server_port = launch
        .ports
        .get(id(server)?)
        .ok_or("missing model server")?;
    let endpoint = format!("http://127.0.0.1:{server_port}");
    let address = format!("127.0.0.1:{port}");
    let cfg = read(&path)?;
    if port == 0
        || *server_port == 0
        || *server_port == port
        || cfg["listen"] != address
        || cfg["endpoint_url"] != endpoint
        || cfg["allowed_authorities"] != json!([endpoint])
        || cfg["profile"]["provider"] != "ollama"
        || !launch
            .models
            .iter()
            .any(|m| cfg["profile"]["model"] == m.name)
        || cfg["secret_handles"] != json!([])
        || cfg["local_development"] != true
    {
        return Err(
            "model adapter must use its assigned loopback ports and declared local model".into(),
        );
    }
    for field in ["token_file", "continuation_directory"] {
        let target = Path::new(cfg[field].as_str().ok_or("missing adapter path")?);
        if !target.starts_with(&root) || target.canonicalize()? != target {
            return Err("adapter path escaped its private workspace".into());
        }
    }
    let program = tool(&installed_lib()?, "rig-adapter");
    native_executable(&program)?;
    let deployed = if std::env::var_os("FASTGENTIC_RIG_DEMO").is_some() {
        let route = rig::Route::load()?;
        if route.server != server {
            return Err("unexpected model server".into());
        }
        let file = tempfile::NamedTempFile::new()?;
        serde_json::to_writer(file.as_file(), &deployment(cfg, &route)?)?;
        Some(file)
    } else {
        None
    };
    let mut child = Command::new(program)
        .arg(deployed.as_ref().map_or(path.as_path(), |f| f.path()))
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut out = child
        .stdout
        .take()
        .ok_or("adapter startup stream unavailable")?;
    let response = tokio::time::timeout(Duration::from_secs(30), async {
        let mut line = vec![];
        while line.len() < 1024 {
            let b = out.read_u8().await?;
            if b == b'\n' {
                break;
            }
            line.push(b);
        }
        Ok::<_, std::io::Error>(line)
    })
    .await??;
    let ready: Value = serde_json::from_slice(&response)?;
    if ready["ready"] != true
        || ready["address"] != address
        || ready["schema_version"] != 1
        || ready["pid"] != child.id().ok_or("adapter exited")?
    {
        return Err("invalid model adapter readiness".into());
    }
    atomic(
        &launch.ready_file,
        &serde_json::to_vec(&json!({"ready":true,"port":port}))?,
    )?;
    supervise(&mut child, tokio::signal::ctrl_c()).await
}

async fn supervise(
    child: &mut tokio::process::Child,
    stop: impl std::future::Future<Output = std::io::Result<()>>,
) -> Result<()> {
    tokio::pin!(stop);
    tokio::select! {
        biased;
        stopped = &mut stop => {
            stopped?;
            if child.try_wait()?.is_none() {
                child.kill().await?;
            }
            Ok(())
        },
        status = child.wait() => {
            status?;
            // Owned::stop interrupts the entire process group. The OS can
            // reap the adapter before Tokio delivers our matching signal.
            // Never infer intentional shutdown from the exit status alone.
            match tokio::time::timeout(Duration::from_millis(100), stop).await {
                Ok(result) => Ok(result?),
                Err(_) => Err("private model adapter exited".into()),
            }
        },
    }
}

#[cfg(unix)]
#[tokio::test]
async fn adapter_exit_requires_a_supervisor_stop() {
    let exited = || {
        tokio::process::Command::new("/usr/bin/true")
            .spawn()
            .unwrap()
    };
    let mut unexpected = exited();
    assert!(
        supervise(&mut unexpected, std::future::pending())
            .await
            .is_err()
    );
    let mut concurrent = exited();
    concurrent.wait().await.unwrap();
    supervise(&mut concurrent, async {
        tokio::task::yield_now().await;
        Ok(())
    })
    .await
    .unwrap();
}

pub(super) fn authority(raw: &str) -> Result<String> {
    let url = reqwest::Url::parse(raw).map_err(|_| "invalid Rig URL")?;
    let host = url.host_str().ok_or("missing Rig host")?;
    let local = host
        .trim_matches(['[', ']'])
        .parse::<std::net::IpAddr>()
        .is_ok_and(|ip| ip.is_loopback());
    if !(url.scheme() == "https"
        || (url.scheme() == "http" && local && std::env::var_os("GITHUB_ACTIONS").is_none()))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.query().is_some()
    {
        return Err(
            "Rig requires a credential-free HTTPS endpoint or local loopback fixture".into(),
        );
    }
    Ok(format!(
        "{}://{}:{}",
        url.scheme(),
        host,
        url.port_or_known_default().ok_or("invalid Rig port")?
    ))
}

fn deployment(mut cfg: Value, route: &rig::Route) -> Result<Value> {
    if route
        .scope
        .as_ref()
        .is_some_and(|s| s != &cfg["profile"]["scope"])
    {
        return Err("adapter deployment scope mismatch".into());
    }
    let fields = cfg.as_object_mut().ok_or("invalid adapter deployment")?;
    for forbidden in [
        "credential_file",
        "local_secret_project",
        "profile_config",
        "endpoint_bindings",
    ] {
        if fields.contains_key(forbidden) {
            return Err("conflicting provider policy".into());
        }
    }
    fields.remove("endpoint_url");
    fields.remove("allowed_authorities");
    let profile = &mut cfg["profile"];
    profile["provider"] = json!("openai-compatible");
    profile["model"] = json!(route.model);
    let mut handles = vec![];
    if let Some(project) = &route.project {
        use fastgentic_provider_contracts::value_secrets::RuntimeGrant;
        let scope = serde_json::from_value::<fastgentic_provider_contracts::Scope>(
            profile["scope"].clone(),
        )?;
        profile["secret_reference"] = json!({"scope":scope,"name":"api_key"});
        handles.push("api_key");
        let actor = cfg["actor"].as_str().ok_or("missing adapter actor")?;
        let grant = RuntimeGrant {
            actor: actor.into(),
            scope: scope.clone(),
            handles: ["api_key".to_owned()].into(),
        };
        fastgentic_local_values::LocalSecrets::open_development(project, scope)?
            .resolve(&grant, actor, "api_key")?;
        cfg["local_secret_project"] = json!(project);
    }
    cfg["schema_version"] = json!(2);
    cfg["secret_handles"] = json!(handles);
    cfg["endpoint_bindings"] = json!([{"name":cfg["profile"]["endpoint_binding"],"provider":"openai-compatible","url":route.url,
      "allowed_authorities":[authority(&route.url)?],"secret_handles":handles,"allow_anonymous":handles.is_empty()}]);
    Ok(cfg)
}

#[test]
fn fixed_endpoint_policy() {
    assert_eq!(
        authority("https://example.org/v1").unwrap(),
        "https://example.org:443"
    );
    for bad in [
        "http://example.org",
        "https://key@example.org",
        "https://example.org?token=test",
        "https://example.org/#key",
    ] {
        assert!(authority(bad).is_err());
    }
}
