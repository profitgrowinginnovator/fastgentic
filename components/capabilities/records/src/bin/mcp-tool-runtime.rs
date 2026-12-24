// The signed definition fixes the service route, tool and exact input/output shape.
use fastgentic_records::{Fields, Vars, check, identifier, valid_fields};
use serde::Deserialize;
use serde_json::{Value, json};
wit_bindgen::generate!({path:"wit",world:"capability",generate_all});
use fastgentic::runtime::{
    host,
    types::{Context, ErrorCode, Failure, StepResult},
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    target: String,
    tool: String,
    inputs: Fields,
    outputs: Fields,
    // Keys whose values must be preserved by the supplier (for example the case ID).
    correlate: Vec<String>,
}

async fn run(ctx: Context, input: &[u8]) -> Result<Vec<u8>, ErrorCode> {
    let definition: Value = serde_json::from_slice(&fastgentic::definition::data::get())
        .map_err(|_| ErrorCode::Incompatible)?;
    let binding: Binding =
        serde_json::from_value(definition["capabilities"][&ctx.capability]["config"].clone())
            .map_err(|_| ErrorCode::Incompatible)?;
    if !identifier(&binding.target)
        || !identifier(&binding.tool)
        || !valid_fields(&binding.inputs)
        || !valid_fields(&binding.outputs)
        || binding.correlate.len() > 16
        || binding.correlate.iter().any(|k| {
            !binding.inputs.contains_key(k) || binding.inputs.get(k) != binding.outputs.get(k)
        })
    {
        return Err(ErrorCode::Incompatible);
    }
    let args: Vars = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if !check(&binding.inputs, &args) {
        return Err(ErrorCode::InvalidInput);
    }
    let grant = format!("invoke:{}", binding.target);
    if !ctx.scopes.contains(&grant) || !ctx.scopes.contains(&format!("mcp:tool:{}", binding.tool)) {
        return Err(ErrorCode::Denied);
    }
    let request = json!({"method":"tools/call","params":{"name":binding.tool,"arguments":args}});
    let bytes = match host::dispatch(
        grant,
        binding.target,
        "local.mcp-client@1".into(),
        request.to_string().into_bytes(),
        "tool-call".into(),
    )
    .await
    {
        StepResult::Completed(bytes) => bytes,
        StepResult::Failed(f) => return Err(f.code),
        _ => return Err(ErrorCode::Incompatible),
    };
    let mut result: Value = serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)?;
    if result
        .get("isError")
        .is_some_and(|v| v.as_bool() != Some(false))
    {
        return Err(ErrorCode::Conflict);
    }
    let outputs: Vars = serde_json::from_value(result["structuredContent"].take())
        .map_err(|_| ErrorCode::Incompatible)?;
    if !check(&binding.outputs, &outputs)
        || binding
            .correlate
            .iter()
            .any(|k| args.get(k) != outputs.get(k))
    {
        return Err(ErrorCode::Incompatible);
    }
    serde_json::to_vec(&outputs).map_err(|_| ErrorCode::Internal)
}
struct Tool;
#[path = "../../../../application_description.rs"]
mod application_description;
impl exports::fastgentic::runtime::application::Guest for Tool {
    fn describe() -> Vec<u8> {
        application_description::describe(
            br#"{"kind":"fastgentic.mcp-tool@1"}"#,
            &Self::export_definition(),
        )
    }
    fn export_definition() -> Vec<u8> {
        fastgentic::definition::data::get()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        let result = if checkpoint.is_some() {
            Err(ErrorCode::InvalidInput)
        } else {
            run(ctx, &input).await
        };
        match result {
            Ok(bytes) => StepResult::Completed(bytes),
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}
export!(Tool);
fn main() {}
