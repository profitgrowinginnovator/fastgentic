//! Thin signed P3 carrier. Rig and model credentials remain native.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use fastgentic_provider_contracts::{
    Scope,
    model::{
        AdapterChatRequest, AdapterDiscoveryRequest, AdapterEmbeddingRequest, AdapterStreamRequest,
        AdapterStructuredRequest, AdapterToolRequest, Capability, ChatReply, ChatRequest,
        DiscoveryReply, DiscoveryRequest, EmbeddingReply, EmbeddingRequest, ModelError,
        StreamReply, StreamRequest, StructuredReply, StructuredRequest, ToolReply, ToolRequest,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    #[serde(default)]
    capability: Option<String>,
    schema_version: u32,
    actor: String,
    scope: Scope,
    profiles: BTreeSet<String>,
    #[serde(default)]
    schemas: BTreeSet<String>,
    #[serde(default)]
    tools: BTreeSet<String>,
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
#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Request {
    Tools(ToolRequest),
    Embedding(EmbeddingRequest),
    Structured(StructuredRequest),
    Discovery(DiscoveryRequest),
    Stream(StreamRequest),
    Chat(ChatRequest),
}
#[derive(Serialize)]
#[serde(untagged)]
enum Reply {
    Tools(ToolReply),
    Embedding(EmbeddingReply),
    Structured(StructuredReply),
    Stream(StreamReply),
    Discovery(DiscoveryReply),
    Chat(ChatReply),
}
impl From<ChatReply> for Reply {
    fn from(value: ChatReply) -> Self {
        Self::Chat(value)
    }
}
fn execute(ctx: &Context, input: &[u8]) -> Result<Reply, ErrorCode> {
    if !ctx.scopes.iter().any(|value| value == "fs:model") {
        return Ok(rejected(ModelError::Denied).into());
    }
    if input.len() > 70 * 1024 {
        return Ok(rejected(ModelError::Exhausted).into());
    }
    let request: Request = match serde_json::from_slice(input) {
        Ok(value) => value,
        Err(_) => return Ok(rejected(ModelError::InvalidRequest).into()),
    };
    let (profile, operation_scope) = match &request {
        Request::Tools(request) => (&request.profile, "model:tools"),
        Request::Embedding(request) => (&request.profile, "model:embeddings"),
        Request::Chat(request) => (&request.profile, "model:chat"),
        Request::Structured(request) => (&request.profile, "model:structured"),
        Request::Discovery(request) => (&request.profile, "model:discover"),
        Request::Stream(request) => (&request.profile, "model:stream"),
    };
    if !ctx.scopes.iter().any(|scope| scope == operation_scope) {
        return Ok(rejected(ModelError::Denied).into());
    }
    let binding: Binding = serde_json::from_slice(&file("/binding/config.json", 16384)?)
        .map_err(|_| ErrorCode::Incompatible)?;
    if binding.schema_version != 1
        || binding.scope.validate().is_err()
        || !binding.endpoint.ip().is_loopback()
        || binding.endpoint.port() == 0
    {
        return Err(ErrorCode::Incompatible);
    }
    if binding.capability.as_deref().unwrap_or("model") != ctx.capability
        || binding.actor != ctx.actor
        || binding.scope.tenant != ctx.tenant
        || !binding.profiles.contains(profile)
        || !ctx.scopes.contains(&format!("model:profile:{profile}"))
        || !ctx
            .scopes
            .contains(&format!("tcp:connect:{}", binding.endpoint))
    {
        return Ok(rejected(ModelError::Denied).into());
    }
    if let Request::Structured(request) = &request
        && (!binding.schemas.contains(&request.schema_binding)
            || !ctx
                .scopes
                .contains(&format!("model:schema:{}", request.schema_binding)))
    {
        return Ok(Reply::Structured(StructuredReply::Rejected {
            code: ModelError::Denied,
        }));
    }
    if let Request::Tools(request) = &request {
        if request.validate().is_err() {
            return Ok(Reply::Tools(ToolReply::Rejected {
                code: ModelError::InvalidRequest,
            }));
        }
        if !ctx
            .scopes
            .iter()
            .any(|scope| scope == "model:continuations")
            || request.tools.iter().any(|name| {
                !binding.tools.contains(name) || !ctx.scopes.contains(&format!("model:tool:{name}"))
            })
        {
            return Ok(Reply::Tools(ToolReply::Rejected {
                code: ModelError::Denied,
            }));
        }
        if request.schema_binding.as_ref().is_some_and(|name| {
            !binding.schemas.contains(name)
                || !ctx.scopes.iter().any(|scope| scope == "model:structured")
                || !ctx.scopes.contains(&format!("model:schema:{name}"))
        }) {
            return Ok(Reply::Tools(ToolReply::Rejected {
                code: ModelError::Denied,
            }));
        }
    }
    let token = file("/binding/token", 64)?;
    if token.len() != 64 || !token.iter().all(u8::is_ascii_hexdigit) {
        return Err(ErrorCode::Incompatible);
    }
    let payload = match &request {
        Request::Tools(request) => serde_json::to_vec(&AdapterToolRequest {
            schema_version: 1,
            actor: ctx.actor.clone(),
            scope: binding.scope.clone(),
            request: request.clone(),
        }),
        Request::Embedding(request) => serde_json::to_vec(&AdapterEmbeddingRequest {
            schema_version: 1,
            actor: ctx.actor.clone(),
            scope: binding.scope.clone(),
            request: request.clone(),
        }),
        Request::Structured(request) => serde_json::to_vec(&AdapterStructuredRequest {
            schema_version: 1,
            actor: ctx.actor.clone(),
            scope: binding.scope.clone(),
            request: request.clone(),
        }),

        Request::Chat(request) => serde_json::to_vec(&AdapterChatRequest {
            schema_version: 1,
            actor: ctx.actor.clone(),
            scope: binding.scope.clone(),
            request: request.clone(),
        }),
        Request::Stream(request) => serde_json::to_vec(&AdapterStreamRequest {
            schema_version: 1,
            actor: ctx.actor.clone(),
            scope: binding.scope.clone(),
            request: request.clone(),
        }),
        Request::Discovery(request) => serde_json::to_vec(&AdapterDiscoveryRequest {
            schema_version: 1,
            actor: ctx.actor.clone(),
            scope: binding.scope.clone(),
            capabilities: [
                ("model:chat", Capability::Chat),
                ("model:structured", Capability::Structured),
                ("model:stream", Capability::Stream),
                ("model:tools", Capability::Tools),
                ("model:embeddings", Capability::Embeddings),
                ("model:continuations", Capability::Continuations),
            ]
            .into_iter()
            .filter(|(scope, _)| ctx.scopes.iter().any(|granted| granted.as_str() == *scope))
            .map(|(_, mode)| mode)
            .collect(),
            request: request.clone(),
        }),
    }
    .map_err(|_| ErrorCode::Internal)?;
    if payload.len() > 70 * 1024 {
        return Ok(rejected(ModelError::Exhausted).into());
    }
    let mut socket = match TcpStream::connect(binding.endpoint) {
        Ok(socket) => socket,
        Err(e)
            if e.kind() == std::io::ErrorKind::ConnectionRefused
                && matches!(&request, Request::Structured(r) if r.operation!=fastgentic_provider_contracts::model::StructuredOperation::Structured) =>
        {
            return Ok(Reply::Structured(StructuredReply::Rejected {
                code: ModelError::Unavailable,
            }));
        }
        Err(_) => return Err(ErrorCode::Unavailable),
    };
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
    match request {
        Request::Tools(request) => {
            let reply: ToolReply =
                serde_json::from_slice(&bytes).map_err(|_| ErrorCode::UnknownEffect)?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| ErrorCode::UnknownEffect)?
                .as_millis();
            reply
                .validate(
                    &binding.scope,
                    &request,
                    u64::try_from(now).map_err(|_| ErrorCode::UnknownEffect)?,
                )
                .map_err(|_| ErrorCode::UnknownEffect)?;
            Ok(Reply::Tools(reply))
        }
        Request::Embedding(request) => {
            let reply: EmbeddingReply =
                serde_json::from_slice(&bytes).map_err(|_| ErrorCode::UnknownEffect)?;
            reply
                .validate(&binding.scope, &request)
                .map_err(|_| ErrorCode::UnknownEffect)?;
            Ok(Reply::Embedding(reply))
        }
        Request::Structured(_) => serde_json::from_slice(&bytes).map(Reply::Structured),
        Request::Chat(_) => serde_json::from_slice(&bytes).map(Reply::Chat),
        Request::Stream(request) => {
            let reply: StreamReply =
                serde_json::from_slice(&bytes).map_err(|_| ErrorCode::UnknownEffect)?;
            reply
                .validate(&binding.scope, &request.profile)
                .map_err(|_| ErrorCode::UnknownEffect)?;
            Ok(Reply::Stream(reply))
        }
        Request::Discovery(_) => serde_json::from_slice(&bytes).map(Reply::Discovery),
    }
    .map_err(|_| ErrorCode::UnknownEffect)
}
struct ModelAdapter;
impl exports::fastgentic::runtime::application::Guest for ModelAdapter {
    fn describe() -> Vec<u8> {
        br#"{"provider":"native-rig-carrier","schema_version":1,"operations":["chat","structured","stream","embed","tools","discover"],"transport":"authenticated-loopback"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        match execute(&ctx, &input) {
            Ok(Reply::Chat(ChatReply::UnknownEffect { .. }))
            | Ok(Reply::Tools(ToolReply::UnknownEffect { .. }))
            | Ok(Reply::Structured(StructuredReply::UnknownEffect { .. }))
            | Ok(Reply::Embedding(EmbeddingReply::UnknownEffect { .. }))
            | Ok(Reply::Stream(StreamReply::UnknownEffect { .. })) => StepResult::Failed(Failure {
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
