//! Both signed flows and tool workers invoke this capability through the
//! normal journal. The grant pins the canonical JSON plan, including egress.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::{
    host,
    types::{Context, ErrorCode, Failure, StepResult},
};
use fastgentic_provider_contracts::{
    ConfigReply, Resolution,
    model::{ModelError, StructuredReply, decision::DecisionPlan},
};
use serde_json::{Value, json};

async fn dispatch<T: serde::de::DeserializeOwned>(
    ctx: &Context,
    target: &str,
    contract: &str,
    input: Value,
    effect: &str,
) -> Result<T, ErrorCode> {
    let permission = format!("invoke:{target}");
    if !ctx.scopes.contains(&permission) {
        return Err(ErrorCode::Denied);
    }
    match host::dispatch(
        permission,
        target.into(),
        contract.into(),
        input.to_string().into_bytes(),
        effect.into(),
    )
    .await
    {
        StepResult::Completed(bytes) if bytes.len() <= 32768 => {
            serde_json::from_slice(&bytes).map_err(|_| ErrorCode::UnknownEffect)
        }
        StepResult::Failed(failure) => Err(failure.code),
        _ => Err(ErrorCode::UnknownEffect),
    }
}
async fn run(ctx: &Context, input: &[u8]) -> Result<Value, ErrorCode> {
    if input.len() > 8192 {
        return Err(ErrorCode::Exhausted);
    }
    let state = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    let key = format!("decision.{}", ctx.capability);
    if !ctx.scopes.contains(&format!("config:key:{key}")) {
        return Err(ErrorCode::Denied);
    }
    let reply: ConfigReply = dispatch(
        ctx,
        "config",
        "local.config@1",
        json!({"schema_version":1,"op":"get","key":key}),
        "decision-config",
    )
    .await?;
    let ConfigReply::Resolved {
        schema_version: 1,
        resolution: Resolution::Value { value, .. },
    } = reply
    else {
        return Err(ErrorCode::Denied);
    };
    let pin = fastgentic_provider_contracts::model::decision::digest(&value);
    if !ctx.scopes.contains(&format!("decision:plan:{pin}")) {
        return Err(ErrorCode::Denied);
    }
    let plan: DecisionPlan = serde_json::from_value(value).map_err(|_| ErrorCode::Incompatible)?;
    let request = plan.request(&state).map_err(|_| ErrorCode::InvalidInput)?;
    let fallback = plan.alternative().map_err(|_| ErrorCode::Incompatible)?;
    let mut response: StructuredReply = dispatch(
        ctx,
        &plan.route,
        "local.model@1",
        json!(request),
        "decision-inference",
    )
    .await?;
    // Only a definite pre-dispatch rejection can select the alternate.
    // Unknown delivery, cancellation, authorization failure and invalid
    // output must never become a second inference.
    let mut selected = &plan;
    if matches!(
        response,
        StructuredReply::Rejected {
            code: ModelError::Unavailable
        }
    ) && let Some(local) = fallback.as_ref()
    {
        let request = local.request(&state).map_err(|_| ErrorCode::InvalidInput)?;
        response = dispatch(
            ctx,
            &local.route,
            "local.model@1",
            json!(request),
            "decision-fallback",
        )
        .await?;
        selected = local;
    }
    match response {
        StructuredReply::Completed { result } => {
            let mut receipt = selected
                .receipt(result)
                .map_err(|_| ErrorCode::Incompatible)?;
            if selected.route != plan.route {
                receipt["fallback_from"] = json!({"provider":plan.provider,"profile":plan.profile,"model":plan.model,"reason":"unavailable"});
            }
            receipt["plan_digest"] = json!(pin);
            receipt["input_digest"] = json!(
                fastgentic_provider_contracts::model::decision::digest(&state)
            );
            Ok(receipt)
        }
        StructuredReply::UnknownEffect { .. } => Err(ErrorCode::UnknownEffect),
        StructuredReply::Rejected { .. } => Err(ErrorCode::Denied),
        StructuredReply::InvalidOutput { .. } => Err(ErrorCode::Incompatible),
    }
}
struct Decision;
impl exports::fastgentic::runtime::application::Guest for Decision {
    fn describe() -> Vec<u8> {
        br#"{"contract":"local.decision@1","schema_version":1,"configuration":"decision.CAPABILITY"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        let result = if checkpoint.is_some() {
            Err(ErrorCode::Incompatible)
        } else {
            run(&ctx, &input).await
        };
        match result {
            Ok(value) => StepResult::Completed(value.to_string().into_bytes()),
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}
export!(Decision);
fn main() {}
