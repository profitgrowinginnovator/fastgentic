//! Stateless signed model/tool orchestration. Approval checkpoints precede tool
//! effects; generic host dispatch journals every model/config/tool operation.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic_provider_contracts::{ConfigReply, Resolution};
include!("../../../../capabilities/ai/src/tools.rs");

async fn load_policy(ctx: &Context, state: &State) -> Result<(Value, Option<Source>), ErrorCode> {
    let phase = if matches!(state.phase, Phase::Model { .. }) {
        "model"
    } else {
        "execute"
    };
    let key = format!("tools.{}", ctx.capability);
    require(ctx, "invoke:config")?;
    require(ctx, &format!("config:key:{key}"))?;
    let bytes = dispatch(
        "config",
        "local.config@1",
        json!({"schema_version":1,"op":"get","key":key}),
        format!("policy-{}-{phase}", state.turn),
    )
    .await?;
    let reply: ConfigReply = serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)?;
    let (policy_value, source) = match reply {
        ConfigReply::Resolved {
            schema_version: 1,
            resolution: Resolution::Value { value, source },
        } => (value, Some(source)),
        _ => return Err(ErrorCode::Denied),
    };
    Ok((policy_value, source))
}
fn describe() -> Vec<u8> {
    br#"{"contract":"local.tool-agent@1","schema_version":1,"approval":"scoped-preapproval","configuration":"tools.CAPABILITY"}"#.to_vec()
}
fn export_definition() -> Vec<u8> {
    describe()
}
struct ToolAgent;
impl exports::fastgentic::runtime::application::Guest for ToolAgent {
    fn describe() -> Vec<u8> {
        describe()
    }
    fn export_definition() -> Vec<u8> {
        export_definition()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        step(ctx, input, checkpoint).await
    }
}
export!(ToolAgent);
fn main() {}
