#[cfg(feature = "invoice-ai")]
mod ai;
#[cfg(feature = "protocol-adapters")]
mod durable_tasks;
mod http;
#[cfg(feature = "mcp")]
mod mcp;
#[cfg(feature = "protocol-adapters")]
mod peer_proof;
#[cfg(feature = "protocol-adapters")]
mod protocols;
#[cfg(all(feature = "protocol-adapters", feature = "remote-sql"))]
compile_error!("the registered protocol adapter package uses the local-protocols WIT world");
#[cfg(all(feature = "protocol-adapters", not(feature = "remote-sql")))]
wit_bindgen::generate!({path:"wit",world:"local-protocols",generate_all});
#[cfg(not(any(feature = "remote-sql", feature = "protocol-adapters")))]
wit_bindgen::generate!({path:"wit",world:"local",generate_all});
#[cfg(any(
    feature = "enterprise-review",
    all(feature = "enterprise-identity", feature = "remote-secrets")
))]
wit_bindgen::generate!({path:"wit",world:"enterprise-review",generate_all});
#[cfg(all(
    feature = "remote-broker",
    not(feature = "enterprise-review"),
    not(feature = "enterprise-identity")
))]
wit_bindgen::generate!({path:"wit",world:"enterprise-broker",generate_all});
#[cfg(all(
    feature = "remote-secrets",
    not(feature = "remote-broker"),
    not(feature = "enterprise-identity")
))]
wit_bindgen::generate!({path:"wit",world:"enterprise-with-secrets",generate_all});
#[cfg(all(
    feature = "enterprise-identity",
    not(feature = "enterprise-review"),
    not(feature = "remote-secrets")
))]
wit_bindgen::generate!({path:"wit",world:"enterprise-identity",generate_all});
#[cfg(all(
    feature = "remote-sql",
    not(feature = "remote-secrets"),
    not(feature = "enterprise-identity")
))]
wit_bindgen::generate!({path:"wit",world:"enterprise",generate_all});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

fn artifact_directory(root: &Path, digest: &str, create: bool) -> Result<PathBuf, ErrorCode> {
    if cfg!(feature = "sharded-artifacts") {
        let directory = root.join(&digest[..2]);
        if create {
            std::fs::create_dir_all(&directory).map_err(|_| ErrorCode::Unavailable)?;
        }
        Ok(directory)
    } else {
        Ok(root.to_owned())
    }
}
const MAX: usize = 8192;
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Put { data_hex: String },
    Get { digest: String },
    Enqueue { id: String, data_hex: String },
    Receive { id: String },
    Next,
    Ack { id: String },
    Resolve { name: String },
    Sign { name: String, data_hex: String },
}
fn key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn read(path: &Path) -> Result<Vec<u8>, ErrorCode> {
    let mut data = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| ErrorCode::Unavailable)?
        .take(MAX as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| ErrorCode::Unavailable)?;
    if data.len() > MAX {
        return Err(ErrorCode::Exhausted);
    }
    Ok(data)
}
fn put(root: &Path, name: &str, data: &[u8]) -> Result<(), ErrorCode> {
    let path = root.join(name);
    if path.try_exists().map_err(|_| ErrorCode::Unavailable)? {
        return if read(&path)? == data {
            Ok(())
        } else {
            Err(ErrorCode::Conflict)
        };
    }
    // Each mount has a single owner. A restart may overwrite this staging file.
    let tmp = root.join(".pending");
    let mut f = std::fs::File::create(&tmp).map_err(|_| ErrorCode::Unavailable)?;
    f.write_all(data)
        .and_then(|_| f.sync_all())
        .map_err(|_| ErrorCode::Unavailable)?;
    std::fs::rename(tmp, path).map_err(|_| ErrorCode::Unavailable)
}
fn provider(ctx: &Context, input: &[u8]) -> Result<serde_json::Value, ErrorCode> {
    let op: Request = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    let (kind, scope) = match &op {
        Request::Put { .. } | Request::Get { .. } => ("artifacts", "fs:artifacts"),
        Request::Enqueue { .. } | Request::Receive { .. } | Request::Ack { .. } | Request::Next => {
            ("queue", "fs:queue")
        }
        Request::Resolve { .. } | Request::Sign { .. } => ("secrets", "fs:secrets"),
    };
    if ctx.capability != kind || !ctx.scopes.iter().any(|s| s == scope) {
        return Err(ErrorCode::Denied);
    }
    let root = PathBuf::from("/data");
    match op {
        Request::Put { data_hex } => {
            let data = decode(&data_hex)?;
            let digest = hex::encode(Sha256::digest(&data));
            put(&artifact_directory(&root, &digest, true)?, &digest, &data)?;
            Ok(serde_json::json!({"digest":digest,"bytes":data.len()}))
        }
        Request::Get { digest }
            if digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            let preferred = artifact_directory(&root, &digest, false)?.join(&digest);
            let path = if cfg!(feature = "sharded-artifacts")
                && !preferred.try_exists().map_err(|_| ErrorCode::Unavailable)?
            {
                root.join(&digest)
            } else {
                preferred
            };
            let data = read(&path)?;
            if hex::encode(Sha256::digest(&data)) != digest {
                return Err(ErrorCode::Conflict);
            }
            Ok(serde_json::json!({"data_hex":hex::encode(data)}))
        }
        Request::Enqueue { id, data_hex } if key(&id) => {
            let data = decode(&data_hex)?;
            let acknowledged = root.join(format!("ack-{id}"));
            if acknowledged
                .try_exists()
                .map_err(|_| ErrorCode::Unavailable)?
            {
                if read(&acknowledged)? != data {
                    return Err(ErrorCode::Conflict);
                }
            } else {
                put(&root, &format!("msg-{id}"), &data)?
            }
            Ok(serde_json::json!({"id":id}))
        }
        Request::Next => {
            let mut candidate: Option<String> = None;
            for entry in std::fs::read_dir(&root).map_err(|_| ErrorCode::Unavailable)? {
                let filename = entry.map_err(|_| ErrorCode::Unavailable)?.file_name();
                if let Some(id) = filename.to_str().and_then(|n| n.strip_prefix("msg-"))
                    && key(id)
                    && candidate.as_deref().is_none_or(|old| id < old)
                {
                    candidate = Some(id.to_owned());
                }
            }
            match candidate {
                Some(id) => Ok(
                    serde_json::json!({"id":id,"data_hex":hex::encode(read(&root.join(format!("msg-{id}")))?) }),
                ),
                None => Ok(serde_json::Value::Null),
            }
        }
        Request::Receive { id } if key(&id) => Ok(
            serde_json::json!({"id":id,"data_hex":hex::encode(read(&root.join(format!("msg-{id}")))?) }),
        ),
        Request::Ack { id } if key(&id) => {
            let ack = root.join(format!("ack-{id}"));
            if !ack.try_exists().map_err(|_| ErrorCode::Unavailable)? {
                std::fs::rename(root.join(format!("msg-{id}")), ack)
                    .map_err(|_| ErrorCode::Unavailable)?;
            }
            Ok(serde_json::json!({"id":id}))
        }
        Request::Resolve { name } if key(&name) => {
            if !ctx.scopes.contains(&format!("secret:{name}")) {
                return Err(ErrorCode::Denied);
            }
            let seed: [u8; 32] = read(&root.join(&name))?
                .try_into()
                .map_err(|_| ErrorCode::Incompatible)?;
            let key = ed25519_dalek::SigningKey::from_bytes(&seed);
            Ok(
                serde_json::json!({"handle":name,"public_key":hex::encode(key.verifying_key().as_bytes())}),
            )
        }
        Request::Sign { name, data_hex } if key(&name) => {
            use ed25519_dalek::Signer;
            if !ctx.scopes.contains(&format!("secret:{name}")) {
                return Err(ErrorCode::Denied);
            }
            let seed: [u8; 32] = read(&root.join(&name))?
                .try_into()
                .map_err(|_| ErrorCode::Incompatible)?;
            let sig = ed25519_dalek::SigningKey::from_bytes(&seed).sign(&decode(&data_hex)?);
            Ok(serde_json::json!({"signature":hex::encode(sig.to_bytes())}))
        }
        _ => Err(ErrorCode::InvalidInput),
    }
}
fn decode(value: &str) -> Result<Vec<u8>, ErrorCode> {
    if value.len() > 2 * MAX {
        return Err(ErrorCode::Exhausted);
    }
    hex::decode(value).map_err(|_| ErrorCode::InvalidInput)
}
struct Local;
impl exports::fastgentic::runtime::application::Guest for Local {
    fn describe() -> Vec<u8> {
        #[cfg(feature = "remote-sql")]
        {
            fastgentic::definition::data::get()
        }
        #[cfg(not(feature = "remote-sql"))]
        {
            br#"{"profile":"local"}"#.to_vec()
        }
    }
    fn export_definition() -> Vec<u8> {
        fastgentic::definition::data::get()
    }
    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        #[cfg(feature = "protocol-adapters")]
        if matches!(ctx.capability.as_str(), "a2a" | "ag-ui") {
            return protocols::serve(ctx, &input).await.unwrap_or_else(|code| {
                StepResult::Failed(Failure {
                    code,
                    retryable: false,
                })
            });
        }
        #[cfg(feature = "mcp")]
        if ctx.capability == "mcp-client" {
            return mcp::client::invoke(&ctx, &input)
                .await
                .unwrap_or_else(|code| {
                    StepResult::Failed(Failure {
                        code,
                        retryable: false,
                    })
                });
        }
        #[cfg(feature = "mcp")]
        if ctx.capability == "mcp" {
            return mcp::serve(ctx, &input).await.unwrap_or_else(|code| {
                StepResult::Failed(Failure {
                    code,
                    retryable: false,
                })
            });
        }
        if ctx.capability == "http" {
            return http::serve(ctx, &input).await.unwrap_or_else(|code| {
                StepResult::Failed(Failure {
                    code,
                    retryable: false,
                })
            });
        }
        #[cfg(any(feature = "enterprise-identity", feature = "enterprise-review"))]
        if ctx.capability == "identity" {
            return identity_provider::step(ctx, input, checkpoint).await;
        }
        #[cfg(feature = "enterprise-review")]
        match ctx.capability.as_str() {
            "workforce" => return human_work::step(ctx, input, checkpoint).await,
            "model" => return language_model::step(ctx, input, checkpoint).await,
            _ => {}
        }
        #[cfg(all(feature = "workforce", not(feature = "enterprise-review")))]
        if ctx.capability == "workforce" {
            return state::step(ctx, input, checkpoint).await;
        }
        #[cfg(feature = "remote-broker")]
        if matches!(ctx.capability.as_str(), "queue" | "artifacts") {
            return broker::step(ctx, input, checkpoint).await;
        }
        #[cfg(feature = "remote-secrets")]
        if ctx.capability == "secrets" {
            return transit::step(ctx, input, checkpoint).await;
        }
        #[cfg(feature = "remote-sql")]
        if ctx.capability == "sql" {
            return remote_sql::step(ctx, input, checkpoint).await;
        }
        if matches!(ctx.capability.as_str(), "execution-store" | "sql") {
            return state::step(ctx, input, checkpoint).await;
        }
        #[cfg(feature = "invoice-ai")]
        if matches!(
            ctx.capability.as_str(),
            "model" | "model-compose" | "policy-index"
        ) {
            return match ai::run(&ctx, &input) {
                Ok(v) => StepResult::Completed(v.to_string().into_bytes()),
                Err(code) => StepResult::Failed(Failure {
                    code,
                    retryable: false,
                }),
            };
        }
        match provider(&ctx, &input) {
            Ok(v) => StepResult::Completed(v.to_string().into_bytes()),
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}
export!(Local);
fn main() {}
