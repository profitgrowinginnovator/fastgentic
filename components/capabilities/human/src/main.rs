wit_bindgen::generate!({path:"wit",world:"capability",generate_all});
use fastgentic::runtime::{
    host,
    types::{Context, ErrorCode, Failure, StepResult, WaitState},
};
mod research;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    case_id: String,
    original: String,
    deadline: i64,
}

async fn step(
    ctx: Context,
    input: Vec<u8>,
    checkpoint: Option<Vec<u8>>,
) -> Result<StepResult, ErrorCode> {
    let definition: Value = serde_json::from_slice(&fastgentic::definition::data::get())
        .map_err(|_| ErrorCode::Incompatible)?;
    let cfg = &definition["capabilities"][&ctx.capability]["config"];
    if cfg["operation"] == "research-worker" {
        return research::worker(cfg, &input).await;
    }
    if cfg["operation"] == "research" {
        return research::command(&ctx, cfg, &input, checkpoint.as_deref()).await;
    }
    let state: Input = serde_json::from_slice(checkpoint.as_deref().unwrap_or(&input))
        .map_err(|_| ErrorCode::InvalidInput)?;
    if state.deadline <= 0
        || state.case_id.is_empty()
        || state.case_id.len() > 128
        || state.original.len() != 64
        || !state.original.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(ErrorCode::InvalidInput);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| ErrorCode::Unavailable)?
        .as_millis();
    if now >= state.deadline as u128 {
        return Err(ErrorCode::Timeout);
    }
    let route = cfg["workforce"].as_str().ok_or(ErrorCode::Incompatible)?;
    let contract = cfg["contract"].as_str().ok_or(ErrorCode::Incompatible)?;
    let (request, effect) = if checkpoint.is_none() {
        let analysis = if cfg.get("reference").is_some() {
            let result = host::dispatch(
                "invoke:model".into(),
                "model".into(),
                "local.model@1".into(),
                research::prompt(cfg, &state.case_id, &state.original, None)?,
                "analyze".into(),
            )
            .await;
            let StepResult::Completed(bytes) = result else {
                return Ok(result);
            };
            Some(serde_json::from_slice::<Value>(&bytes).map_err(|_| ErrorCode::Incompatible)?)
        } else {
            None
        };
        (
            json!({"analysis":analysis,"op":"offer","case_id":state.case_id,"original":state.original,"deadline":state.deadline,"firm":cfg["firm"],"jurisdiction":cfg["jurisdiction"],"skill":cfg["skill"]}),
            "offer".to_string(),
        )
    } else {
        let event: Value = serde_json::from_slice(&input).map_err(|_| ErrorCode::InvalidInput)?;
        let id = event["event_id"]
            .as_str()
            .filter(|v| !v.is_empty() && v.len() <= 100)
            .ok_or(ErrorCode::InvalidInput)?;
        (
            json!({"op":"collect","case_id":state.case_id,"original":state.original}),
            format!("collect-{id}"),
        )
    };
    let result = host::dispatch(
        format!("invoke:{route}"),
        route.into(),
        contract.into(),
        request.to_string().into_bytes(),
        effect,
    )
    .await;
    let StepResult::Completed(bytes) = result else {
        return Ok(result);
    };
    let reply: Value = serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)?;
    if checkpoint.is_some() && reply["phase"] == "cancelled" {
        if reply["case_id"] != state.case_id || reply["original"] != state.original {
            return Err(ErrorCode::Incompatible);
        }
        return Err(ErrorCode::Cancelled);
    }
    if checkpoint.is_some() && reply["phase"] == "completed" {
        if reply["case_id"] != state.case_id
            || reply["original"] != state.original
            || reply["reviewer"].as_str().is_none()
            || reply["peer"].as_str().is_none()
            || reply["reviewer"] == reply["peer"]
            || reply["structured_findings"].as_array().is_none_or(|items| {
                items.is_empty()
                    || items.iter().any(|item| {
                        item["author"] != reply["reviewer"]
                            || item["document"] != state.original
                            || item["reviewed"] != reply["reviewed"]
                            || item["text"].as_str().is_none_or(|s| s.trim().is_empty())
                    })
            })
            || reply["outstanding_enquiries"]
                .as_array()
                .is_none_or(|items| {
                    items
                        .iter()
                        .any(|item| item.as_str().is_none_or(|s| s.trim().is_empty()))
                })
            || reply["reviewed"]
                .as_str()
                .is_none_or(|s| s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(ErrorCode::Incompatible);
        }
        return Ok(StepResult::Completed(bytes));
    }
    if checkpoint.is_none() && reply["task"] != ctx.execution
        || checkpoint.is_some() && reply["phase"] != "pending"
    {
        return Err(ErrorCode::Incompatible);
    }
    Ok(StepResult::Waiting(WaitState {
        subscription: format!("review-{}", state.case_id),
        checkpoint: serde_json::to_vec(&state).map_err(|_| ErrorCode::Internal)?,
        deadline_unix_ms: Some(state.deadline as u64),
    }))
}
struct Human;
#[path = "../../../application_description.rs"]
mod application_description;
impl exports::fastgentic::runtime::application::Guest for Human {
    fn describe() -> Vec<u8> {
        application_description::describe(
            br#"{"kind":"fastgentic.human@1"}"#,
            &Self::export_definition(),
        )
    }
    fn export_definition() -> Vec<u8> {
        fastgentic::definition::data::get()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        step(ctx, input, checkpoint).await.unwrap_or_else(|code| {
            StepResult::Failed(Failure {
                code,
                retryable: false,
            })
        })
    }
}
export!(Human);
fn main() {}
