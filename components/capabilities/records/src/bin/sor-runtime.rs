use fastgentic_records::{
    sor::{Mode, Sor},
    *,
};
use serde_json::{Value, json};
wit_bindgen::generate!({path:"wit",world:"capability",generate_all});
use fastgentic::runtime::{
    host,
    types::{Context, ErrorCode, Failure, StepResult},
};
fn fail(code: ErrorCode) -> StepResult {
    StepResult::Failed(Failure {
        code,
        retryable: false,
    })
}
async fn run(ctx: Context, input: &[u8]) -> Result<StepResult, ErrorCode> {
    let def: Value = serde_json::from_slice(&fastgentic::definition::data::get_lowered())
        .map_err(|_| ErrorCode::Incompatible)?;
    let sor: Sor = serde_json::from_value(def["capabilities"][ctx.capability]["config"].clone())
        .map_err(|_| ErrorCode::Incompatible)?;
    let vars: Vars = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if !sor.validate() || !check(&sor.inputs, &vars) {
        return Err(ErrorCode::InvalidInput);
    }
    let statements:Vec<_>=sor.statements.iter().map(|s| {
        let columns:Vec<_>=s.columns.iter().map(|name| (name, sor.entities[&s.entity].fields[name])).collect();
        let parameters:Vec<_>=s.parameters.iter().map(|(_,v)|&vars[v]).collect();
        json!({"statement":s.id,"parameters":parameters,"read_only":matches!(s.mode,Mode::Read),"columns":columns})
    }).collect();
    let query = json!({"statements":statements,"schema_version":sor.schema_version});
    let result = host::dispatch(
        "invoke:sql".into(),
        "sql".into(),
        "local.sql@1".into(),
        query.to_string().into_bytes(),
        "transaction".into(),
    )
    .await;
    let StepResult::Completed(bytes) = result else {
        return Ok(result);
    };
    let response: Value = serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)?;
    let rows = response["results"]
        .as_array()
        .and_then(|rows| rows.last())
        .and_then(|v| v["rows"].as_array())
        .ok_or(ErrorCode::Incompatible)?;
    let columns = &sor.statements.last().unwrap().columns;
    if sor.outputs.is_empty() {
        return Ok(StepResult::Completed(b"{}".to_vec()));
    }
    if rows.len() != 1 {
        return Err(ErrorCode::Conflict);
    }
    let row = rows[0]
        .as_array()
        .filter(|r| r.len() == columns.len())
        .ok_or(ErrorCode::Incompatible)?;
    let rec = columns.iter().cloned().zip(row.iter().cloned()).collect();
    let out = project(&sor.outputs, &rec).ok_or(ErrorCode::Incompatible)?;
    if !check(&sor.output_types, &out) {
        return Err(ErrorCode::Incompatible);
    }
    Ok(StepResult::Completed(serde_json::to_vec(&out).unwrap()))
}
struct Records;
impl exports::fastgentic::runtime::application::Guest for Records {
    fn describe() -> Vec<u8> {
        br#"{"kind":"fastgentic.sor@1"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        fastgentic::definition::data::get()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        run(ctx, &input).await.unwrap_or_else(fail)
    }
}
export!(Records);
fn main() {}
