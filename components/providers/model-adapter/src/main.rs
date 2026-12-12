//! Thin signed P3 carrier. Rig and model credentials remain native.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use fastgentic_provider_contracts::{
    Scope,
    model::{AdapterChatRequest, ChatReply, ChatRequest, ModelError},
};
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    schema_version: u32,
    actor: String,
    scope: Scope,
    profiles: BTreeSet<String>,
    endpoint: SocketAddr,
}
fn file(path: &str, bound: usize) -> Result<Vec<u8>, ErrorCode> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(bound as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| ErrorCode::Unavailable)?;
    if bytes.len() > bound {
        return Err(ErrorCode::Exhausted);
    }
    Ok(bytes)
}
fn rejected(code: ModelError) -> ChatReply {
    ChatReply::Rejected { code }
}
fn execute(ctx: &Context, input: &[u8]) -> Result<ChatReply, ErrorCode> {
    if ctx.capability != "model"
        || !["model:chat", "fs:model"]
            .iter()
            .all(|scope| ctx.scopes.iter().any(|value| value == scope))
    {
        return Ok(rejected(ModelError::Denied));
    }
    if input.len() > 70 * 1024 {
        return Ok(rejected(ModelError::Exhausted));
    }
    let request: ChatRequest = match serde_json::from_slice(input) {
        Ok(value) => value,
        Err(_) => return Ok(rejected(ModelError::InvalidRequest)),
    };
    let binding: Binding = serde_json::from_slice(&file("/binding/config.json", 16384)?)
        .map_err(|_| ErrorCode::Incompatible)?;
    if binding.schema_version != 1
        || binding.scope.validate().is_err()
        || !binding.endpoint.ip().is_loopback()
        || binding.endpoint.port() == 0
    {
        return Err(ErrorCode::Incompatible);
    }
    if binding.actor != ctx.actor
        || binding.scope.tenant != ctx.tenant
        || !binding.profiles.contains(&request.profile)
        || !ctx
            .scopes
            .contains(&format!("model:profile:{}", request.profile))
        || !ctx
            .scopes
            .contains(&format!("tcp:connect:{}", binding.endpoint))
    {
        return Ok(rejected(ModelError::Denied));
    }
    let token = file("/binding/token", 64)?;
    if token.len() != 64 || !token.iter().all(u8::is_ascii_hexdigit) {
        return Err(ErrorCode::Incompatible);
    }
    let payload = serde_json::to_vec(&AdapterChatRequest {
        schema_version: 1,
        actor: ctx.actor.clone(),
        scope: binding.scope,
        request,
    })
    .map_err(|_| ErrorCode::Internal)?;
    if payload.len() > 70 * 1024 {
        return Ok(rejected(ModelError::Exhausted));
    }
    let mut socket = TcpStream::connect(binding.endpoint).map_err(|_| ErrorCode::Unavailable)?;
    // Once a request byte is sent, a transport failure cannot prove no effect.
    let uncertain = |_| ErrorCode::UnknownEffect;
    socket.write_all(&token).map_err(uncertain)?;
    socket
        .write_all(&(payload.len() as u32).to_be_bytes())
        .map_err(uncertain)?;
    socket.write_all(&payload).map_err(uncertain)?;
    let mut length = [0; 4];
    socket.read_exact(&mut length).map_err(uncertain)?;
    let length = u32::from_be_bytes(length) as usize;
    if length > 1024 * 1024 {
        return Err(ErrorCode::UnknownEffect);
    }
    let mut bytes = vec![0; length];
    socket.read_exact(&mut bytes).map_err(uncertain)?;
    serde_json::from_slice(&bytes).map_err(|_| ErrorCode::UnknownEffect)
}
struct ModelAdapter;
impl exports::fastgentic::runtime::application::Guest for ModelAdapter {
    fn describe() -> Vec<u8> {
        br#"{"provider":"native-rig-carrier","schema_version":1,"operations":["chat"],"transport":"authenticated-loopback"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        match execute(&ctx, &input) {
            Ok(ChatReply::UnknownEffect { .. }) => StepResult::Failed(Failure {
                code: ErrorCode::UnknownEffect,
                retryable: false,
            }),
            Ok(reply) => match serde_json::to_vec(&reply) {
                Ok(bytes) => StepResult::Completed(bytes),
                Err(_) => StepResult::Failed(Failure {
                    code: ErrorCode::Internal,
                    retryable: false,
                }),
            },
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}
export!(ModelAdapter);
fn main() {}
