//! Registered guest for the network reference application.
wit_bindgen::generate!({path:"../human/wit",world:"capability",generate_all});
use fastgentic::runtime::{
    host,
    types::{Context, ErrorCode, Failure, StepResult, WaitState},
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Incident {
    node: String,
}

async fn call(route: &str, contract: &str, input: Value, effect: &str) -> Result<Value, ErrorCode> {
    match host::dispatch(
        format!("invoke:{route}"),
        route.into(),
        contract.into(),
        input.to_string().into_bytes(),
        effect.into(),
    )
    .await
    {
        StepResult::Completed(bytes) => {
            serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)
        }
        StepResult::Failed(f) => Err(f.code),
        _ => Err(ErrorCode::Incompatible),
    }
}

async fn step(
    ctx: Context,
    input: &[u8],
    checkpoint: Option<Vec<u8>>,
) -> Result<StepResult, ErrorCode> {
    let def: Value = serde_json::from_slice(&fastgentic::definition::data::get())
        .map_err(|_| ErrorCode::Incompatible)?;
    let cfg = &def["capabilities"][&ctx.capability]["config"];
    let event: Value = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if let Some(saved) = checkpoint {
        let mut state: Value =
            serde_json::from_slice(&saved).map_err(|_| ErrorCode::Incompatible)?;
        if cfg["operation"] == "delegate" {
            if event["type"] != "child-completed"
                || event["child"] != state["child"]
                || event["status"] != "completed"
            {
                return Err(ErrorCode::Conflict);
            }
            return Ok(StepResult::Completed(
                event["output_json"]
                    .as_str()
                    .ok_or(ErrorCode::Incompatible)?
                    .as_bytes()
                    .to_vec(),
            ));
        }
        if event["type"] == "timer" {
            return Err(ErrorCode::Timeout);
        }
        if event["producer"] != state["engineer"] || event["payload"]["confirmed"] != true {
            return Err(ErrorCode::Denied);
        }
        state["confirmed_by"] = event["producer"].clone();
        return Ok(StepResult::Completed(state.to_string().into_bytes()));
    }
    let Incident { node } = serde_json::from_value(event).map_err(|_| ErrorCode::InvalidInput)?;
    if node.is_empty()
        || node.len() > 48
        || !node.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err(ErrorCode::InvalidInput);
    }
    if cfg["operation"] == "delegate" {
        let scopes: Vec<String> =
            serde_json::from_value(cfg["grants"].clone()).map_err(|_| ErrorCode::Incompatible)?;
        let child = fastgentic::execution::delegation::spawn(
            "topology".into(),
            "network.topology@1".into(),
            json!({"node":node}).to_string().into_bytes(),
            scopes,
            "inventory".into(),
        )
        .await;
        return match child {
            StepResult::Completed(bytes) => {
                let id = String::from_utf8(bytes).map_err(|_| ErrorCode::Incompatible)?;
                Ok(StepResult::Waiting(WaitState {
                    checkpoint: json!({"child":id}).to_string().into_bytes(),
                    subscription: format!("child:{id}"),
                    deadline_unix_ms: None,
                }))
            }
            other => Ok(other),
        };
    }
    let record = call(
        "topology",
        "network.topology@1",
        json!({"node":node}),
        "inventory",
    )
    .await?;
    let diagnostic = call(
        "diagnose",
        "network.diagnose@1",
        json!({"link":record["link"]}),
        "diagnosis",
    )
    .await?;
    let query = diagnostic["action"]
        .as_str()
        .ok_or(ErrorCode::Incompatible)?;
    let hits = call(
        "playbooks",
        "network.playbooks@1",
        json!({"op":"search","query":query}),
        "playbooks",
    )
    .await?;
    let citations = hits["citations"]
        .as_array()
        .filter(|h| !h.is_empty())
        .ok_or(ErrorCode::Unavailable)?;
    let peer=call("mcp-client","local.mcp-client@1",json!({"method":"tools/call","params":{"name":"maintenance_window","arguments":{"node":node}}}),"maintenance-window").await?;
    if !peer["structuredContent"]["scheduled"].is_boolean()
        || peer["isError"] == true
        || peer
            .pointer("/structuredContent/node")
            .and_then(Value::as_str)
            != Some(&node)
    {
        return Err(ErrorCode::Incompatible);
    }
    let assessment=call("model","local.model@1",json!({"op":"assess","facts":{"note":format!("Observed link state {}. Maintenance {}",record["link"],peer["structuredContent"]["scheduled"])},"citations":citations,"policy":"Classify link_down only when the observed link is down. Field confirmation is required before closure.","findings":["link_down"],"context_tokens":1024,"output_tokens":64,"max_tokens":1088}),"triage").await?;
    let engineer = record["engineer"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(ErrorCode::Incompatible)?;
    let state = json!({"node":node,"engineer":engineer,"diagnosis":query,"window":peer["structuredContent"],"finding":assessment["response"]["finding"],"model":assessment["model"],"tokens":assessment["tokens"],"playbook":citations[0]["id"],"version":citations[0]["version"]});
    Ok(StepResult::Waiting(WaitState {
        subscription: format!("field-{node}"),
        checkpoint: state.to_string().into_bytes(),
        deadline_unix_ms: Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| ErrorCode::Internal)?
                .as_millis() as u64
                + 3600000,
        ),
    }))
}
struct Network;
impl exports::fastgentic::runtime::application::Guest for Network {
    fn describe() -> Vec<u8> {
        br#"{"kind":"network.incident@1"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        fastgentic::definition::data::get()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        step(ctx, &input, checkpoint).await.unwrap_or_else(|code| {
            StepResult::Failed(Failure {
                code,
                retryable: false,
            })
        })
    }
}
export!(Network);
fn main() {}
