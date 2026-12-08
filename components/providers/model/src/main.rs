wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use serde::Deserialize;
use serde_json::Value;
use std::net::SocketAddr;
#[path = "../../model-assessment.rs"]
mod assessment;
#[path = "../../https-json.rs"]
mod https;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    tenant: String,
    endpoint: SocketAddr,
    server_name: String,
    model: String,
    digest: String,
}
fn execute(ctx: &Context, input: &[u8]) -> Result<Value, ErrorCode> {
    if ctx.capability != "model" || !ctx.scopes.iter().any(|s| s == "model:assess") {
        return Err(ErrorCode::Denied);
    }
    let b: Binding = serde_json::from_slice(&https::file("/binding/config.json", 8192)?)
        .map_err(|_| ErrorCode::Incompatible)?;
    if ctx.tenant != b.tenant {
        return Err(ErrorCode::Denied);
    }
    if b.digest.len() != 64
        || !b.digest.bytes().all(|v| v.is_ascii_hexdigit())
        || b.model.is_empty()
    {
        return Err(ErrorCode::Incompatible);
    }
    let raw = https::file("/binding/token", 2048)?;
    let token = std::str::from_utf8(&raw).map_err(|_| ErrorCode::Incompatible)?;
    if token.is_empty()
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(ErrorCode::Incompatible);
    }
    let call = |path, payload| {
        https::request(
            b.endpoint,
            &b.server_name,
            "Authorization",
            &format!("Bearer {token}"),
            path,
            payload,
        )
    };
    assessment::assess(input, &b.model, &b.digest, |data| {
        let tags = call("/api/tags", None)?;
        if !tags["models"].as_array().is_some_and(|list| {
            list.iter()
                .any(|v| v["name"] == b.model && v["digest"] == b.digest)
        }) {
            return Err(ErrorCode::Incompatible);
        }
        call("/api/generate", Some(data.clone()))
    })
}
struct Model;
impl exports::fastgentic::runtime::application::Guest for Model {
    fn describe() -> Vec<u8> {
        br#"{"provider":"enterprise-model","capability":"model"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        match execute(&ctx, &input) {
            Ok(value) => StepResult::Completed(value.to_string().into_bytes()),
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}
export!(Model);
fn main() {}
