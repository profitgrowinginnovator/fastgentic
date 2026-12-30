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
    let config = &def["capabilities"][&ctx.capability]["config"];
    if config.get("history").is_some() {
        let records: catalog::Plan =
            serde_json::from_value(config.clone()).map_err(|_| ErrorCode::Incompatible)?;
        let arguments: Vars = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
        let missing_as_null = cfg!(feature = "receipt-reads") && config["operation"]["op"] == "get";
        let null_conflict = missing_as_null || config["operation"]["op"] == "transition";
        let request = catalog::Request {
            records,
            arguments,
            missing_as_null,
        };
        request.authorize(&ctx.scopes).map_err(|e| match e {
            catalog::Error::Denied => ErrorCode::Denied,
            _ => ErrorCode::InvalidInput,
        })?;
        let query = serde_json::to_vec(&request).map_err(|_| ErrorCode::Internal)?;
        if query.len() > 12000 {
            return Err(ErrorCode::Exhausted);
        }
        let result = host::dispatch(
            "invoke:sql".into(),
            "sql".into(),
            "local.sql@1".into(),
            query,
            "transaction".into(),
        )
        .await;
        // Translate only an acknowledged empty read or unmatched transition, after the durable
        // effect receipt. Propagate every provider failure unchanged.
        if null_conflict && matches!(&result, StepResult::Completed(bytes) if bytes == b"null") {
            return Err(ErrorCode::Conflict);
        }
        return Ok(result);
    }
    let sor: Sor = serde_json::from_value(def["capabilities"][ctx.capability]["config"].clone())
        .map_err(|_| ErrorCode::Incompatible)?;
    let vars: Vars = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if !sor.validate() || !check(&sor.inputs, &vars) {
        return Err(ErrorCode::InvalidInput);
    }
    let statements:Vec<_>=sor.statements.iter().map(|s| {
        let columns:Vec<_>=s.columns.iter().map(|name| (name, sor.entities[&s.entity].fields[name])).collect();
        let parameters: Vec<_> = s.parameters.iter().map(|(_, binding)| match binding.as_str() {
            "$actor" => json!(&ctx.actor),
            "$tenant" => json!(&ctx.tenant),
            _ => vars[binding].clone(),
        }).collect();
        json!({"statement":s.id,"parameters":parameters,"read_only":matches!(s.mode,Mode::Read),"columns":columns})
    }).collect();
    let query = json!({"statements":statements,"schema_version":sor.schema_version});
    let result = host::dispatch(
        format!("invoke:{}", sor.provider_route()),
        sor.provider_route().into(),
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
    if sor.page.is_some() {
        let page = sor
            .project_page(columns, rows, &vars)
            .ok_or(ErrorCode::Incompatible)?;
        return Ok(StepResult::Completed(serde_json::to_vec(&page).unwrap()));
    }
    if sor.outputs.is_empty() {
        return Ok(StepResult::Completed(b"{}".to_vec()));
    }
    if rows.len() != 1 {
        return Err(ErrorCode::Conflict);
    }
    let out = sor
        .project_row(columns, &rows[0])
        .ok_or(ErrorCode::Incompatible)?;
    Ok(StepResult::Completed(serde_json::to_vec(&out).unwrap()))
}
struct Records;
#[path = "../../../../application_description.rs"]
mod application_description;
impl exports::fastgentic::runtime::application::Guest for Records {
    fn describe() -> Vec<u8> {
        application_description::describe(
            br#"{"kind":"fastgentic.sor@1"}"#,
            &Self::export_definition(),
        )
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
