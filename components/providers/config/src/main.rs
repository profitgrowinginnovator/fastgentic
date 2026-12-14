//! Read-only v1 config provider. Scope comes from its trusted deployment binding.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use fastgentic_provider_contracts::{
    ConfigError, ConfigRecord, ConfigReply, ConfigScope, Resolution, RuntimeConfigGrant, Scope,
    resolve_config,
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
    #[serde(default)]
    backend: Backend,
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Backend {
    #[default]
    Records,
    LocalEnv,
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

fn local_records(scope: &Scope) -> Result<Vec<ConfigRecord>, ConfigError> {
    scope.validate()?;
    let sources = [
        (
            "platform/config.env".to_owned(),
            ConfigScope::Platform {
                project: scope.project.clone(),
            },
        ),
        (
            format!("environments/{}/config.env", scope.environment),
            ConfigScope::Environment {
                project: scope.project.clone(),
                environment: scope.environment.clone(),
            },
        ),
        (
            format!(
                "environments/{}/applications/{}/config.env",
                scope.environment, scope.application
            ),
            ConfigScope::Application {
                project: scope.project.clone(),
                environment: scope.environment.clone(),
                application: scope.application.clone(),
            },
        ),
        (
            format!(
                "environments/{}/applications/{}/tenants/{}/config.env",
                scope.environment, scope.application, scope.tenant
            ),
            ConfigScope::TenantApplication {
                project: scope.project.clone(),
                environment: scope.environment.clone(),
                application: scope.application.clone(),
                tenant: scope.tenant.clone(),
            },
        ),
    ];
    let collect = || -> Result<Vec<Option<Vec<u8>>>, ConfigError> {
        sources
            .iter()
            .map(|(path, _)| {
                let file = match std::fs::File::open(format!("/values/{path}")) {
                    Ok(file) => file,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                    Err(_) => return Err(ConfigError::Unavailable),
                };
                let mut bytes = Vec::new();
                file.take(1024 * 1024 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|_| ConfigError::Unavailable)?;
                if bytes.len() > 1024 * 1024 {
                    return Err(ConfigError::Exhausted);
                }
                Ok(Some(bytes))
            })
            .collect()
    };
    // Two identical collections establish a coherent snapshot across atomic,
    // monotonically versioned files without requiring a non-WASI locking API.
    let mut previous = collect()?;
    for _ in 0..3 {
        let current = collect()?;
        if previous == current {
            let mut records = Vec::new();
            for ((_, expected), bytes) in sources.iter().zip(current) {
                let Some(bytes) = bytes else {
                    continue;
                };
                let decoded: std::collections::BTreeMap<String, ConfigRecord> =
                    fastgentic_provider_contracts::env_codec::decode(&bytes).map_err(|error| {
                        match error {
                            fastgentic_provider_contracts::env_codec::Error::InvalidData => {
                                ConfigError::InvalidRecord
                            }
                            fastgentic_provider_contracts::env_codec::Error::Exhausted => {
                                ConfigError::Exhausted
                            }
                        }
                    })?;
                for (name, record) in decoded {
                    if record.key != name
                        || record.scope != *expected
                        || record.schema_version != 1
                        || record.version == 0
                    {
                        return Err(ConfigError::InvalidRecord);
                    }
                    records.push(record);
                }
            }
            return Ok(records);
        }
        previous = current;
    }
    Err(ConfigError::Unavailable)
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
    let records = match binding.backend {
        Backend::Records => {
            let records: Vec<ConfigRecord> =
                serde_json::from_slice(&file("/binding/records.json", 65536)?)
                    .map_err(|_| ConfigError::InvalidRecord)?;
            if records.len() > 128 {
                return Err(ConfigError::Exhausted);
            }
            records
        }
        Backend::LocalEnv => {
            if !ctx.scopes.iter().any(|scope| scope == "fs:config-values") {
                return Err(ConfigError::Denied);
            }
            local_records(&binding.scope)?
        }
    };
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
