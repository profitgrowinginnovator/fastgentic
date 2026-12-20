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
    let frame = CheckedFrame::validate(&bytes, &request)?;
    match request {
        Request::Tools(request) => {
            let reply: ToolReply = frame.decode()?;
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
            let reply: EmbeddingReply = frame.decode()?;
            reply
                .validate(&binding.scope, &request)
                .map_err(|_| ErrorCode::UnknownEffect)?;
            Ok(Reply::Embedding(reply))
        }
        Request::Structured(_) => frame.decode().map(Reply::Structured),
        Request::Chat(_) => frame.decode().map(Reply::Chat),
        Request::Stream(request) => {
            let reply: StreamReply = frame.decode()?;
            reply
                .validate(&binding.scope, &request.profile)
                .map_err(|_| ErrorCode::UnknownEffect)?;
            Ok(Reply::Stream(reply))
        }
        Request::Discovery(_) => frame.decode().map(Reply::Discovery),
    }
}

// Only the local request selects a reply type. Validate the entire wire
// envelope before admitting it to any of the six typed decoders.
struct CheckedFrame<'a>(&'a str);
impl<'a> CheckedFrame<'a> {
    fn validate(bytes: &'a [u8], request: &Request) -> Result<Self, ErrorCode> {
        #[derive(Deserialize)]
        struct Header {
            kind: String,
            result: Option<ResultHeader>,
        }
        #[derive(Deserialize)]
        struct ResultHeader {
            schema_version: Option<u32>,
            profile: Option<String>,
            schema_binding: Option<String>,
        }
        let bad = ErrorCode::UnknownEffect;
        let text = std::str::from_utf8(bytes)
            .map_err(|_| bad)?
            .trim_matches([' ', '\n', '\r', '\t']);
        if bytes.len() > 1024 * 1024 || !text.starts_with('{') || !text.ends_with('}') {
            return Err(bad);
        }
        let mut decoder = serde_json::Deserializer::from_str(text);
        let header = Header::deserialize(&mut decoder).map_err(|_| bad)?;
        decoder.end().map_err(|_| bad)?;
        let valid = match (header.kind.as_str(), request) {
            ("rejected", _) => header.result.is_none(),
            (_, Request::Discovery(r)) => {
                header.kind == "discovered"
                    && header.result.is_some_and(|v| {
                        v.schema_version == Some(1) && v.profile.as_ref() == Some(&r.profile)
                    })
            }
            ("unknown-effect", _) => header.result.is_none(),
            (
                "invalid-output",
                Request::Tools(_) | Request::Embedding(_) | Request::Structured(_),
            )
            | ("reindex-required", Request::Embedding(_)) => header.result.is_none(),
            ("completed", Request::Chat(r)) => header.result.is_some_and(|v| {
                v.schema_version == Some(1) && v.profile.as_ref() == Some(&r.profile)
            }),
            ("completed", Request::Structured(r)) => header.result.is_some_and(|v| {
                v.schema_version == Some(1)
                    && v.profile.as_ref() == Some(&r.profile)
                    && v.schema_binding.as_ref() == Some(&r.schema_binding)
            }),
            ("proposed" | "completed", Request::Tools(_))
            | ("failed" | "completed", Request::Stream(_))
            | ("completed", Request::Embedding(_)) => header.result.is_some(),
            _ => false,
        };
        valid.then_some(Self(text)).ok_or(bad)
    }
    fn decode<T: serde::de::DeserializeOwned>(&self) -> Result<T, ErrorCode> {
        let mut decoder = serde_json::Deserializer::from_str(self.0);
        let value = T::deserialize(&mut decoder).map_err(|_| ErrorCode::UnknownEffect)?;
        decoder.end().map_err(|_| ErrorCode::UnknownEffect)?;
        Ok(value)
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use fastgentic_provider_contracts::model::{DiscoveryOperation, StructuredOperation};
    #[test]
    fn bind_result_to_operation_profile_and_schema() {
        let req = Request::Structured(StructuredRequest {
            schema_version: 1,
            operation: StructuredOperation::Structured,
            profile: "local".into(),
            schema_binding: "rating".into(),
            prompt: "rate".into(),
            max_output_tokens: 8,
        });
        let frame = r#"{"kind":"completed","result":{"schema_version":1,"profile":"local","schema_binding":"rating","provider":"ollama","model":"local","value":true,"usage":{"input_tokens":1,"output_tokens":1}}}"#;
        let reply: StructuredReply = CheckedFrame::validate(frame.as_bytes(), &req)
            .unwrap()
            .decode()
            .unwrap();
        assert!(matches!(reply, StructuredReply::Completed { .. }));
        let escaped = frame.replace("local", r"loc\u0061l");
        assert!(
            CheckedFrame::validate(escaped.as_bytes(), &req)
                .unwrap()
                .decode::<StructuredReply>()
                .is_ok()
        );
        for bad in [
            frame.replace("local", "other"),
            frame.replace("rating", "other"),
            frame.replace("completed", "proposed"),
            frame.replace("version\":1", "version\":2"),
            format!("{frame}{frame}"),
        ] {
            assert!(CheckedFrame::validate(bad.as_bytes(), &req).is_err());
        }
        let discovery = Request::Discovery(DiscoveryRequest {
            schema_version: 1,
            operation: DiscoveryOperation::Discover,
            profile: "local".into(),
        });
        assert!(CheckedFrame::validate(frame.as_bytes(), &discovery).is_err());
    }

    #[test]
    fn unknown_malformed_and_oversized_replies_fail_closed() {
        let req = Request::Chat(ChatRequest {
            schema_version: 1,
            profile: "local".into(),
            prompt: "hello".into(),
            max_output_tokens: 8,
        });
        for bad in [
            b"".as_slice(),
            b"{",
            b"{\xff}",
            br#"{"kind":"rejected","kind":"rejected"}"#,
            br#"{"kind":"completed"}"#,
            br#"{"kind":"unknown"}"#,
            &vec![b' '; 1024 * 1024 + 1],
        ] {
            assert!(CheckedFrame::validate(bad, &req).is_err());
        }
        let extra = br#"{"kind":"rejected","code":"denied","extra":true}"#;
        assert!(
            CheckedFrame::validate(extra, &req)
                .unwrap()
                .decode::<ChatReply>()
                .is_err()
        );
        let known = br#"{"kind":"rejected","code":"denied"}"#;
        assert!(matches!(
            CheckedFrame::validate(known, &req)
                .unwrap()
                .decode::<ChatReply>(),
            Ok(ChatReply::Rejected {
                code: ModelError::Denied
            })
        ));
    }
}
