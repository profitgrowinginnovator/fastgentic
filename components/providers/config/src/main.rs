//! Read-only v1 config provider. Scope comes from its trusted deployment binding.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use fastgentic_provider_contracts::{
    ConfigError, ConfigRecord, ConfigReply, Resolution, RuntimeConfigGrant, Scope, resolve_config,
};
use serde::Deserialize;
use std::{collections::BTreeSet, io::Read};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    schema_version: u32,
    scope: Scope,
    actor: String,
    allowed_keys: BTreeSet<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema_version: u32,
    op: String,
    key: String,
}
fn file(path: &str, bound: usize) -> Result<Vec<u8>, ConfigError> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|input| input.take(bound as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| ConfigError::Unavailable)?;
    if bytes.len() > bound {
        return Err(ConfigError::Exhausted);
    }
    Ok(bytes)
}
fn execute(ctx: &Context, input: &[u8]) -> Result<Resolution, ConfigError> {
    if ctx.capability != "config"
        || !ctx.scopes.iter().any(|s| s == "config:runtime:get")
        || !ctx.scopes.iter().any(|s| s == "fs:config")
    {
        return Err(ConfigError::Denied);
    }
    if input.len() > 16384 {
        return Err(ConfigError::Exhausted);
    }
    let request: Request =
        serde_json::from_slice(input).map_err(|_| ConfigError::InvalidRequest)?;
    if request.schema_version != 1 {
        return Err(ConfigError::UnsupportedSchema);
    }
    if request.op != "get" {
        return Err(ConfigError::UnsupportedOperation);
    }
    fastgentic_provider_contracts::identifier(&request.key)?;
    if !ctx.scopes.contains(&format!("config:key:{}", request.key)) {
        return Err(ConfigError::Denied);
    }
    let binding: Binding = serde_json::from_slice(&file("/binding/config.json", 16384)?)
        .map_err(|_| ConfigError::InvalidRecord)?;
    if binding.schema_version != 1 {
        return Err(ConfigError::UnsupportedSchema);
    }
    if ctx.tenant != binding.scope.tenant
        || ctx.actor != binding.actor
        || !binding.allowed_keys.contains(&request.key)
    {
        return Err(ConfigError::Denied);
    }
    let records: Vec<ConfigRecord> = serde_json::from_slice(&file("/binding/records.json", 65536)?)
        .map_err(|_| ConfigError::InvalidRecord)?;
    if records.len() > 128 {
        return Err(ConfigError::Exhausted);
    }
    let grant = RuntimeConfigGrant {
        scope: binding.scope.clone(),
        allowed_keys: binding.allowed_keys,
    };
    resolve_config(&grant, &binding.scope, &request.key, &records)
}
struct Config;
impl exports::fastgentic::runtime::application::Guest for Config {
    fn describe() -> Vec<u8> {
        br#"{"provider":"scoped-config","schema_version":1,"operations":["runtime.get"]}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        // This provider only reads configuration. Explicit known rejections are
        // typed outcomes, not successful resolutions or uncertain external effects.
        let reply = match execute(&ctx, &input) {
            Ok(resolution) => ConfigReply::Resolved {
                schema_version: 1,
                resolution,
            },
            Err(code) => ConfigReply::Rejected {
                schema_version: 1,
                code,
            },
        };
        match serde_json::to_vec(&reply) {
            Ok(bytes) => StepResult::Completed(bytes),
            Err(_) => StepResult::Failed(Failure {
                code: ErrorCode::Internal,
                retryable: false,
            }),
        }
    }
}
export!(Config);
fn main() {}
