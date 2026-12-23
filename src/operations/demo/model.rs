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
    let program = launch.assets.join("bin/rig-adapter");
    native_executable(&program)?;
    let mut child = Command::new(program)
        .arg(path)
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
    tokio::select! {
        stopped=tokio::signal::ctrl_c()=>{stopped?;child.kill().await?;Ok(())},
        _=child.wait()=>Err("private model adapter exited".into()),
    }
}
