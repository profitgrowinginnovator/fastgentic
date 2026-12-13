//! Stateless knowledge orchestration; never mounts an exclusive filesystem.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::{
    host,
    types::{Context, ErrorCode, Failure, StepResult},
};
use fastgentic_provider_contracts::model::EmbeddingRequest;
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum Plan {
    Rejected {
        code: String,
    },
    Done {
        output: Value,
    },
    Embed {
        expected: String,
        requests: Vec<EmbeddingRequest>,
    },
}
fn failed(code: ErrorCode) -> StepResult {
    StepResult::Failed(Failure {
        code,
        retryable: false,
    })
}
async fn dispatch(route: &str, input: Value, effect: String) -> Result<Vec<u8>, StepResult> {
    match host::dispatch(
        format!("invoke:{route}"),
        route.into(),
        format!("local.{route}@1"),
        input.to_string().into_bytes(),
        effect,
    )
    .await
    {
        StepResult::Completed(bytes) => Ok(bytes),
        other => Err(other),
    }
}
async fn run(ctx: &Context, input: Vec<u8>) -> Result<StepResult, StepResult> {
    if ctx.capability != "policy-index" {
        return Err(failed(ErrorCode::Denied));
    }
    if input.len() > 16384 {
        return Err(failed(ErrorCode::Exhausted));
    }
    let operation: Value =
        serde_json::from_slice(&input).map_err(|_| failed(ErrorCode::InvalidInput))?;
    let bytes = dispatch(
        "policy-index-store",
        json!({"phase":"prepare","operation":operation}),
        "index-prepare".into(),
    )
    .await?;
    let plan: Plan = serde_json::from_slice(&bytes).map_err(|_| failed(ErrorCode::Incompatible))?;
    match plan {
        Plan::Rejected { code } => rejected(code),
        Plan::Done { output } => Ok(StepResult::Completed(output.to_string().into_bytes())),
        Plan::Embed { expected, requests } => {
            if requests.is_empty() || requests.len() > 8 || expected.len() != 64 {
                return Err(failed(ErrorCode::Incompatible));
            }
            let mut replies = Vec::new();
            for (index, request) in requests.into_iter().enumerate() {
                request
                    .validate()
                    .map_err(|_| failed(ErrorCode::Incompatible))?;
                let reply = dispatch(
                    "model",
                    serde_json::to_value(request).map_err(|_| failed(ErrorCode::Internal))?,
                    format!("index-embedding-{index}"),
                )
                .await?;
                replies.push(
                    serde_json::from_slice::<Value>(&reply)
                        .map_err(|_| failed(ErrorCode::UnknownEffect))?,
                );
            }
            let bytes=dispatch("policy-index-store",json!({"phase":"finish","operation":operation,"expected":expected,"replies":replies}),"index-finish".into()).await?;
            match serde_json::from_slice::<Plan>(&bytes)
                .map_err(|_| failed(ErrorCode::Incompatible))?
            {
                Plan::Done { output } => Ok(StepResult::Completed(output.to_string().into_bytes())),
                Plan::Rejected { code } => rejected(code),
                _ => Err(failed(ErrorCode::Incompatible)),
            }
        }
    }
}
fn rejected(code: String) -> Result<StepResult, StepResult> {
    if !matches!(
        code.as_str(),
        "invalid-input"
            | "denied"
            | "unavailable"
            | "conflict"
            | "timeout"
            | "incompatible"
            | "internal"
            | "cancelled"
            | "exhausted"
    ) {
        return Err(failed(ErrorCode::Incompatible));
    }
    Ok(StepResult::Completed(
        json!({"status":"rejected","code":code})
            .to_string()
            .into_bytes(),
    ))
}
struct PolicyIndex;
impl exports::fastgentic::runtime::application::Guest for PolicyIndex {
    fn describe() -> Vec<u8> {
        br#"{"provider":"scoped-policy-index-orchestrator","contract":"local.policy-index@1","schema_version":1}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        run(&ctx, input).await.unwrap_or_else(|failure| failure)
    }
}
export!(PolicyIndex);
fn main() {}
