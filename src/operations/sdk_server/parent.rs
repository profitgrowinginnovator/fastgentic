//! A trusted supervisor can submit only operator-bound deliveries via its own pipes.
use super::*;
use std::io::{BufRead, IsTerminal, Read};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Delivery {
    binding: String,
    input: Value,
    sequence: Option<String>,
    #[serde(default)]
    receipt: bool,
}

fn binding<'a>(profile: &'a Value, request: &Delivery) -> Result<(&'a str, &'a str, &'a str)> {
    let entry = profile["parent_deliveries"]
        .get(&request.binding)
        .ok_or("unbound delivery")?;
    let [actor, route, contract] = entry.as_array().ok_or("invalid delivery")?.as_slice() else {
        return Err("invalid delivery binding".into());
    };
    Ok((
        actor.as_str().ok_or("invalid actor")?,
        route.as_str().ok_or("invalid route")?,
        contract.as_str().ok_or("invalid contract")?,
    ))
}

async fn deliver(server: &Server, request: Delivery) -> Result<Value> {
    let (actor, route, contract) = binding(&server.profile, &request)?;
    let host = server
        .resident_host("workspace", &server.workspace_host)
        .await?;
    let input = serde_json::to_vec(&request.input)?;
    let key = match request.sequence {
        Some(sequence) if (1..=160).contains(&sequence.len()) => {
            hex::encode(Sha256::digest(sequence.as_bytes()))
        }
        Some(_) => return Err("invalid delivery sequence".into()),
        None => hex::encode(Sha256::digest(&input)),
    };
    let mut op = match route {
        "$resume" => HostOperation::Resume {
            execution: string(&request.input, "execution")?.into(),
            expected_revision: Some(
                request.input["revision"]
                    .as_u64()
                    .ok_or("missing revision")?,
            ),
        },
        "$deliver" => HostOperation::Deliver {
            execution: string(&request.input, "execution")?.into(),
            revision: request.input["revision"]
                .as_u64()
                .ok_or("missing revision")?,
            event_id: string(&request.input, "event_id")?.into(),
            subscription: contract.into(),
            payload: serde_json::to_string(&request.input["payload"])?,
        },
        _ => HostOperation::Run {
            route: route.into(),
            contract: contract.into(),
            input,
            idempotency_key: Some(key),
        },
    };
    for _ in 0..=12 {
        let result: Value = serde_json::from_slice(&host.dispatch(actor, op).await?)?;
        if request.receipt {
            return Ok(result);
        }
        match result["status"].as_str() {
            Some("completed") => return Ok(serde_json::from_str(string(&result, "output_json")?)?),
            Some("runnable") => {
                op = HostOperation::Resume {
                    execution: string(&result, "execution")?.into(),
                    expected_revision: Some(result["revision"].as_u64().ok_or("missing revision")?),
                };
            }
            _ => break,
        }
    }
    Err("delivery did not complete".into())
}

pub(super) fn start(server: Rc<Server>) -> Result<()> {
    if io::stdin().is_terminal()
        || io::stdout().is_terminal()
        || server.profile.get("workspace_deployment").is_none()
        || server.profile["parent_deliveries"]
            .as_object()
            .is_none_or(|m| m.is_empty() || m.len() > 64)
    {
        return Err("parent delivery requires pipes and a configured workspace".into());
    }
    // Blocking stdio must never stall the HTTP runtime or its shutdown.
    let (send, mut receive) =
        tokio::sync::mpsc::channel::<(Delivery, tokio::sync::oneshot::Sender<Value>)>(1);
    std::thread::Builder::new()
        .name("parent-delivery".into())
        .spawn(move || {
            let mut reader = io::stdin().lock();
            loop {
                let mut line = Vec::new();
                if reader
                    .by_ref()
                    .take(16385)
                    .read_until(b'\n', &mut line)
                    .is_err()
                    || line.len() > 16384
                    || !line.ends_with(b"\n")
                {
                    break;
                }
                let Ok(request) = serde_json::from_slice(&line) else {
                    break;
                };
                let (reply, result) = tokio::sync::oneshot::channel();
                if send.blocking_send((request, reply)).is_err() {
                    break;
                }
                let Ok(response) = result.blocking_recv() else {
                    break;
                };
                if writeln!(io::stdout().lock(), "{response}").is_err() {
                    break;
                }
            }
        })?;
    tokio::task::spawn_local(async move {
        while let Some((request, reply)) = receive.recv().await {
            let response =
                match tokio::time::timeout(Duration::from_secs(120), deliver(&server, request))
                    .await
                {
                    Ok(Ok(output)) => json!({"completed":true,"output":output}),
                    _ => json!({"completed":false}),
                };
            let _ = reply.send(response);
        }
    });
    Ok(())
}

#[test]
fn only_the_operator_can_bind_a_delivery_identity() {
    let profile = json!({"parent_deliveries":{"receive":["worker","save","record.save@1"]}});
    let request: Delivery =
        serde_json::from_value(json!({"binding":"receive","input":{"actor":"other"}})).unwrap();
    assert_eq!(
        binding(&profile, &request).unwrap(),
        ("worker", "save", "record.save@1")
    );
    assert!(binding(&json!({}), &request).is_err());
    assert!(
        serde_json::from_value::<Delivery>(json!({"binding":"receive","actor":"other","input":{}}))
            .is_err()
    );
}
