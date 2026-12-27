//! Supervise signed protocol adapters across bounded listener sessions. The guest owns the
//! socket, transport authentication and dispatch. The supervisor never
//! receives a request body or repeats a failed execution.
use super::*;
use fastgentic_host::{HostOperation, ResidentHost};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Receiver {
    profile: String,
    identity: String,
    route: String,
    contract: String,
}

fn validate(receiver: &Receiver, deployment: &Value, listen: &str) -> Result<()> {
    let route = &deployment["routes"][&receiver.route];
    let principal = &deployment["identities"][&receiver.identity];
    let scopes = principal["scopes"]
        .as_array()
        .ok_or("missing protocol identity")?;
    let files = route["files"].as_array().ok_or("missing listener mount")?;
    if !matches!(
        receiver.contract.as_str(),
        "adapter.a2a@1" | "adapter.ag-ui@1" | "adapter.mcp@1"
    ) || route["infrastructure"] != true
        || deployment["execution_store"].is_null()
        || deployment["execution_limits"]["deadline_ms"]
            .as_u64()
            .unwrap_or(0)
            < 30000
        || !scopes.contains(&json!(format!("invoke:{}", receiver.route)))
        || !scopes.contains(&json!(format!("tcp:listen:{listen}")))
        || !scopes.contains(&json!("protocol:supervise"))
        || !files.is_empty()
    {
        return Err("invalid supervised protocol binding".into());
    }
    Ok(())
}

pub(super) async fn serve(launch: &Launch, port: u16, receiver: Receiver) -> Result<()> {
    let root = launch.session.join("workspace");
    let profile = root.join(safe_path(&receiver.profile)?);
    if port == 0 || profile.canonicalize()? != profile || root.canonicalize()? != root {
        return Err("invalid receiver workspace".into());
    }
    validate_private_dir(&profile)?;
    let signals = profile.join("listener");
    validate_private_dir(&signals)?;
    let _lease = lock_file(&signals.join("worker.lock"), "receiver already running")?;
    let path = profile.join("deployment.json");
    if !path.symlink_metadata()?.is_file() {
        return Err("invalid receiver deployment".into());
    }
    let listen = format!("127.0.0.1:{port}");
    validate(&receiver, &read(&path)?, &listen)?;
    let host = ResidentHost::load(&path).await?;
    let stop = tokio::signal::ctrl_c();
    tokio::pin!(stop);
    let mut announced = false;
    loop {
        let window_ms = if announced { 3000 } else { 250 };
        let op = HostOperation::Run {
            route: receiver.route.clone(),
            contract: receiver.contract.clone(),
            input: serde_json::to_vec(&json!({"listen":listen,"supervision":window_ms}))?,
            idempotency_key: None,
        };
        let call = host.dispatch(&receiver.identity, op);
        tokio::pin!(call);
        let (bytes, stopping) = tokio::select! {
            result=&mut call => (result?,false),
            signal=&mut stop => {
                signal?;
                // Let an admitted request finish its durable transaction.
                (call.await?,true)
            }
        };
        let receipt: Value = serde_json::from_slice(&bytes)?;
        if receipt["status"] != "completed" {
            return Err("protocol execution incomplete, inspect retained session".into());
        }
        if !announced && !stopping {
            atomic(
                &launch.ready_file,
                &serde_json::to_vec(&json!({"ready":true,"port":port}))?,
            )?;
            announced = true;
        }
        if stopping {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_exact_listener_authority_and_store() {
        for (route, contract) in [
            ("a2a", "adapter.a2a@1"),
            ("ag-ui", "adapter.ag-ui@1"),
            ("mcp", "adapter.mcp@1"),
        ] {
            let receiver = Receiver {
                profile: "receiver".into(),
                identity: "transport".into(),
                route: route.into(),
                contract: contract.into(),
            };
            let deployment = json!({
                "routes":{(route):{"infrastructure":true,"files":[]}},
                "identities":{"transport":{"scopes":[format!("invoke:{route}"),"tcp:listen:127.0.0.1:15200","protocol:supervise"]}},
                "execution_store":{"route":"journal"},"execution_limits":{"deadline_ms":60000}
            });
            let check = |value: &Value| validate(&receiver, value, "127.0.0.1:15200");
            check(&deployment).unwrap();
            assert!(validate(&receiver, &deployment, "127.0.0.1:15201").is_err());

            for key in [
                "execution_store",
                "identities",
                "execution_limits",
                "routes",
            ] {
                let mut invalid = deployment.clone();
                invalid[key] = Value::Null;
                assert!(check(&invalid).is_err());
            }
        }
    }
}
