wit_bindgen::generate!({path:"wit",world:"capability",generate_all});
use fastgentic::runtime::{host, types::{Context, ErrorCode, Failure, StepResult}};
use serde_json::{Value, json};

fn failure(code: ErrorCode) -> StepResult {
    StepResult::Failed(Failure {code, retryable:false})
}
fn definition() -> Vec<u8> { fastgentic::definition::data::get() }
fn config<T: serde::de::DeserializeOwned>(ctx: &Context) -> Result<T, StepResult> {
    let definition: Value = serde_json::from_slice(&definition()).map_err(|_| failure(ErrorCode::Incompatible))?;
    serde_json::from_value(definition["capabilities"][&ctx.capability]["config"].clone())
        .map_err(|_| failure(ErrorCode::Incompatible))
}
async fn dispatch(route: &str, contract: &str, input: &Value, effect: &str) -> Result<Value, StepResult> {
    let result = host::dispatch(format!("invoke:{route}"), route.into(), contract.into(),
        input.to_string().into_bytes(), effect.into()).await;
    match result {
        StepResult::Completed(bytes) => serde_json::from_slice(&bytes).map_err(|_|failure(ErrorCode::Incompatible)),
        StepResult::Failed(_) => Err(result),
        _ => Err(failure(ErrorCode::Incompatible))
    }
}

fn viewer(ctx: &Context) -> Value {
    let documents: std::collections::BTreeSet<_> = ctx.scopes.iter().filter(|g| g.starts_with("document:")).collect();
    json!({"actor":ctx.actor,"tenant":ctx.tenant,"documents":documents})
}
