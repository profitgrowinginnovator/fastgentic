//! Bounded local JSON-RPC SendMessage and AG-UI SSE bindings.
use super::mcp::transport;
use super::*;
use serde_json::{Value, json};
use std::net::{SocketAddr, TcpListener, TcpStream};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listener {
    listen: SocketAddr,
    #[serde(default)]
    supervision: Option<u16>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    target: String,
    contract: String,
    #[serde(default)]
    input_field: String,
    structured: Option<StructuredInput>,
    #[serde(default)]
    message_id_field: Option<String>,
    #[serde(default)]
    input_defaults: serde_json::Map<String, Value>,
    task_grants: Option<Vec<String>>,
    task_lookup: Option<TaskLookup>,
    discovery: Option<Discovery>,
    #[serde(default)]
    ag_ui_state_fields: std::collections::BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Discovery {
    name: String,
    description: String,
    version: String,
}

/// A single application data part, admitted by a signed peer and purpose binding.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StructuredInput {
    #[serde(default)]
    signed: bool,
    resource_field: String,
    peer: String,
    schema: String,
    resource: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PeerEnvelope {
    schema: String,
    recipient: String,
    resource: String,
    expires_ms: u64,
    payload: serde_json::Map<String, Value>,
}

const AGENT_CARD: &str = "/.well-known/agent-card.json";

fn discover(ctx: &Context, binding: &Target, listen: SocketAddr) -> Option<Value> {
    let card = binding.discovery.as_ref()?;
    if binding
        .structured
        .as_ref()
        .is_some_and(|s| s.peer != ctx.actor)
        || !ctx.scopes.contains(&format!("delegate:{}", binding.target))
        || ctx
            .scopes
            .iter()
            .any(|s| matches!(s.as_str(), "fs:history" | "fs:task-control"))
        || [&card.name, &card.description, &card.version]
            .iter()
            .any(|field| field.trim().is_empty() || field.len() > 512)
    {
        return None;
    }
    Some(json!({
        "name":card.name, "description":card.description, "version":card.version,
        "supportedInterfaces":[{"url":format!("http://{listen}/rpc"), "protocolBinding":"JSONRPC","protocolVersion":"1.0","tenant":ctx.tenant}],
        "capabilities":{"streaming":false,"pushNotifications":false},
        "defaultInputModes":[if binding.structured.is_some() { "application/json" } else { "text/plain" }],"defaultOutputModes":[if binding.structured.is_some() { "application/json" } else { "text/plain" }],
        "securitySchemes":{"peer":{"httpAuthSecurityScheme":{"scheme":"Bearer"}}},
        "securityRequirements":[{"schemes":{"peer":{"list":[]}}}],
        "skills":[{"id":binding.target,"name":card.name,"description":card.description,"tags":[binding.target]}]
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskLookup {
    parent_route: String,
    input_subscriptions: Vec<String>,
}

impl Target {
    fn message_input(&self, ctx: &Context, msg: &Value) -> Option<Vec<u8>> {
        let parts = msg["parts"].as_array()?;
        let [part] = parts.as_slice() else {
            return None;
        };
        let part = part.as_object()?;
        if let Some(binding) = &self.structured {
            if !self.input_field.is_empty()
                || !self.input_defaults.is_empty()
                || binding.peer != ctx.actor
                || part.len() != 1
            {
                return None;
            }
            let envelope: PeerEnvelope = serde_json::from_value(part.get("data")?.clone()).ok()?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_millis();
            let expiry = u128::from(envelope.expires_ms);
            if envelope.schema != binding.schema
                || envelope.recipient != ctx.tenant
                || envelope.resource != binding.resource
                || expiry <= now
                || expiry > now + 3600000
            {
                return None;
            }
            let mut payload = if binding.signed {
                super::peer_proof::verify(
                    envelope.payload,
                    &ctx.scopes,
                    &binding.schema,
                    &ctx.tenant,
                    &binding.resource,
                    id(&msg["messageId"])?,
                    envelope.expires_ms,
                )?
            } else {
                envelope.payload
            };
            if payload
                .insert(
                    binding.resource_field.clone(),
                    Value::String(envelope.resource),
                )
                .is_some()
            {
                return None;
            }
            if let Some(field) = &self.message_id_field
                && payload
                    .insert(field.clone(), msg["messageId"].clone())
                    .is_some()
            {
                return None;
            }
            return serde_json::to_vec(&payload).ok();
        }
        if part
            .keys()
            .any(|k| matches!(k.as_str(), "data" | "raw" | "url"))
        {
            return None;
        }
        let text = part.get("text")?.as_str()?;
        if text.is_empty() || text.len() > 512 {
            return None;
        }
        Some(self.input(text, id(&msg["messageId"])))
    }

    fn input(&self, text: &str, message_id: Option<&str>) -> Vec<u8> {
        let mut fields = self.input_defaults.clone();
        fields.insert(self.input_field.clone(), Value::String(text.into()));
        if let (Some(field), Some(message_id)) = (&self.message_id_field, message_id) {
            fields.insert(field.clone(), Value::String(message_id.into()));
        }
        Value::Object(fields).to_string().into_bytes()
    }
}

fn id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty() && s.len() <= 128)
}
fn sse(stream: &mut TcpStream, event: Value) -> Result<(), ErrorCode> {
    write!(stream, "data: {event}\n\n")
        .and_then(|_| stream.flush())
        .map_err(|_| ErrorCode::Unavailable)
}
async fn dispatch(ctx: &Context, b: &Target, input: Vec<u8>) -> Result<Value, ErrorCode> {
    if !ctx.scopes.contains(&format!("delegate:{}", b.target)) {
        return Err(ErrorCode::Denied);
    }

    match fastgentic::runtime::host::dispatch(
        format!("invoke:{}", b.target),
        b.target.clone(),
        b.contract.clone(),
        input,
        "protocol-request".into(),
    )
    .await
    {
        StepResult::Completed(bytes) => {
            serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)
        }
        StepResult::Failed(f) => Err(f.code),
        _ => Err(ErrorCode::Incompatible),
    }
}
fn reply(stream: &mut TcpStream, status: u16, value: &Value) -> Result<(), ErrorCode> {
    transport::response(stream, status, value.to_string().as_bytes(), None, false)
        .map_err(|_| ErrorCode::Unavailable)
}
async fn get_task(ctx: &Context, b: &Target, params: &Value) -> Result<Value, (i32, &'static str)> {
    let lookup = b.task_lookup.as_ref().ok_or((-32601, "Method not found"))?;
    let task = id(&params["id"]).ok_or((-32602, "Invalid parameters"))?;
    if params.get("tenant").is_some_and(|v| v != &ctx.tenant)
        || !ctx.scopes.contains(&format!("delegate:{}", b.target))
    {
        return Err((-32001, "Task not found"));
    }
    let data =
        crate::durable_tasks::observe(ctx, task, &b.target, &b.contract, &lookup.parent_route)
            .await?;
    let invalid = (-32603, "Invalid observation");
    let parent = id(&data["parent"]).ok_or(invalid)?;
    if data["execution"] != task {
        return Err(invalid);
    }
    let state = match data["status"].as_str() {
        Some("running" | "runnable") => "TASK_STATE_WORKING",
        Some("waiting")
            if lookup
                .input_subscriptions
                .iter()
                .any(|v| data["subscription"] == *v) =>
        {
            "TASK_STATE_INPUT_REQUIRED"
        }
        Some("waiting") => "TASK_STATE_WORKING",
        Some("failed") => "TASK_STATE_FAILED",
        Some("cancelled") => "TASK_STATE_CANCELED",
        Some("completed") => "TASK_STATE_COMPLETED",
        _ => return Err(invalid),
    };
    let mut task_result = json!({"id":task,"contextId":parent,"status":{"state":state}});
    if state == "TASK_STATE_COMPLETED" {
        let output = data["output_json"].as_str().ok_or(invalid)?;
        task_result["artifacts"] = json!([{"artifactId":"result","parts":[{"text":output}]}]);
    }
    Ok(task_result)
}

async fn cancel_task(
    ctx: &Context,
    binding: &Target,
    params: &Value,
) -> Result<Value, (i32, &'static str)> {
    let lookup = binding
        .task_lookup
        .as_ref()
        .ok_or((-32601, "Method not found"))?;
    let task = id(&params["id"]).ok_or((-32602, "Invalid parameters"))?;
    if !ctx.scopes.iter().any(|scope| scope == "fs:task-control")
        || params
            .get("tenant")
            .is_some_and(|tenant| tenant != &ctx.tenant)
        || !ctx.scopes.contains(&format!("cancel:{}", binding.target))
    {
        return Err((-32001, "Task not found"));
    }
    let receipt = crate::durable_tasks::cancel(
        ctx,
        task,
        &binding.target,
        &binding.contract,
        &lookup.parent_route,
    )
    .await?;
    let parent = id(&receipt["parent"]).ok_or((-32603, "Invalid cancellation receipt"))?;
    Ok(json!({"id":task,"contextId":parent,"status":{"state":"TASK_STATE_CANCELED"}}))
}

// Decode the wire contract before applying the narrower signed binding and
// tenant policy. Unknown methods are handled by the method dispatcher.
fn valid_request_params(method: &Value, params: &Value) -> bool {
    match method.as_str() {
        Some("SendMessage") => {
            serde_json::from_value::<a2a::SendMessageRequest>(params.clone()).is_ok()
        }
        Some("GetTask") => serde_json::from_value::<a2a::GetTaskRequest>(params.clone())
            .is_ok_and(|r| r.history_length.is_none_or(|n| n >= 0)),
        Some("CancelTask") => {
            serde_json::from_value::<a2a::CancelTaskRequest>(params.clone()).is_ok()
        }
        _ => true,
    }
}

async fn a2a(
    stream: &mut TcpStream,
    ctx: &Context,
    b: &Target,
    v: &Value,
) -> Result<(), ErrorCode> {
    let rpc_id = &v["id"];
    let msg = &v["params"]["message"];
    let input = b.message_input(ctx, msg);
    let result = if v["jsonrpc"] != "2.0" || !(rpc_id.is_i64() || id(rpc_id).is_some()) {
        Err((-32600, "Invalid request"))
    } else if !valid_request_params(&v["method"], &v["params"]) {
        Err((-32602, "Invalid parameters"))
    } else if v["method"] == "CancelTask" {
        cancel_task(ctx, b, &v["params"]).await
    } else if v["method"] == "GetTask" {
        get_task(ctx, b, &v["params"]).await
    } else if v["method"] != "SendMessage"
        || ctx
            .scopes
            .iter()
            .any(|s| matches!(s.as_str(), "fs:history" | "fs:task-control"))
    {
        Err((-32601, "Method not found"))
    } else if v["params"].get("tenant").is_some_and(|t| t != &ctx.tenant)
        || msg.get("taskId").is_some()
        || msg.get("contextId").is_some()
        || msg["role"] != "ROLE_USER"
        || id(&msg["messageId"]).is_none()
        || input.is_none()
    {
        Err((-32602, "Invalid parameters"))
    } else if v["params"]["configuration"]["returnImmediately"] == true {
        if let Some(grants) = &b.task_grants {
            match fastgentic::execution::delegation::spawn(
                b.target.clone(), b.contract.clone(),
                input.unwrap_or_default(),
                grants.clone(), "protocol-task".into()
            ).await {
                StepResult::Completed(bytes) => String::from_utf8(bytes)
                    .map(|id| json!({"task":{"id":id,"contextId":ctx.execution,"status":{"state":"TASK_STATE_SUBMITTED"}}}))
                    .map_err(|_|(-32603,"Invalid task receipt")),
                _ => Err((-32603,"Task submission failed")),
            }
        } else {
            Err((-32602, "Task submission unavailable"))
        }
    } else {
        dispatch(ctx,b,input.unwrap_or_default()).await.map(|value| {
            let part = if b.structured.is_some() { json!({"data": value}) } else { json!({"text":value.to_string()}) };
            json!({"message":{"messageId":format!("reply-{}",ctx.execution),"role":"ROLE_AGENT","parts":[part]}})
        }).map_err(|_|(-32603,"Invocation failed"))
    };
    let body = match result {
        Ok(r) => json!({"jsonrpc":"2.0","id":rpc_id,"result":r}),
        Err((code, msg)) => {
            json!({"jsonrpc":"2.0","id":rpc_id,"error":{"code":code,"message":msg}})
        }
    };
    reply(stream, 200, &body)
}
async fn ag_ui(
    stream: &mut TcpStream,
    ctx: &Context,
    b: &Target,
    v: &Value,
) -> Result<(), ErrorCode> {
    let msg = v["messages"].as_array().and_then(|msgs| msgs.last());
    let (Some(thread), Some(run), Some(text)) = (
        id(&v["threadId"]),
        id(&v["runId"]),
        msg.filter(|m| m["role"] == "user")
            .and_then(|m| m["content"].as_str()),
    ) else {
        return reply(stream, 400, &Value::Null);
    };
    write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n").map_err(|_|ErrorCode::Unavailable)?;
    sse(
        stream,
        json!({"type":"RUN_STARTED","threadId":thread,"runId":run}),
    )?;
    if b.structured.is_some() || text.is_empty() || text.len() > 512 {
        return sse(
            stream,
            json!({"type":"RUN_ERROR","message":"Invalid message"}),
        );
    }
    match dispatch(ctx, b, b.input(text, None)).await {
        Ok(value) => {
            let message = &ctx.execution;
            sse(
                stream,
                json!({"type":"TEXT_MESSAGE_START","messageId":message,"role":"assistant"}),
            )?;
            sse(
                stream,
                json!({"type":"TEXT_MESSAGE_CONTENT","messageId":message,"delta":value.to_string()}),
            )?;
            sse(
                stream,
                json!({"type":"TEXT_MESSAGE_END","messageId":message}),
            )?;
            if v["forwardedProps"]["fastgenticStateSnapshots"] == true
                && !b.ag_ui_state_fields.is_empty()
                && let Some(state) = ag_ui_state(&value, &b.ag_ui_state_fields)
            {
                sse(stream, json!({"type":"STATE_SNAPSHOT","snapshot":state}))?;
            }
            sse(
                stream,
                json!({"type":"RUN_FINISHED","threadId":thread,"runId":run}),
            )
        }
        Err(_) => sse(
            stream,
            json!({"type":"RUN_ERROR","message":"Invocation failed"}),
        ),
    }
}
fn ag_ui_state(result: &Value, fields: &std::collections::BTreeSet<String>) -> Option<Value> {
    if fields.len() > 32 {
        return None;
    }
    let data = result.as_object()?;
    let mut snapshot = serde_json::Map::new();
    for field in fields {
        if field.is_empty()
            || field.len() > 64
            || !field
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            || matches!(field.as_str(), "__proto__" | "prototype" | "constructor")
        {
            return None;
        }
        let value = data.get(field)?;
        if !(value.is_null()
            || value.is_number()
            || value.is_boolean()
            || value.as_str().is_some_and(|text| text.len() <= 2048))
        {
            return None;
        }
        snapshot.insert(field.clone(), value.clone());
    }
    let snapshot = Value::Object(snapshot);
    (snapshot.to_string().len() <= 8192).then_some(snapshot)
}

pub(super) async fn serve(ctx: Context, input: &[u8]) -> Result<StepResult, ErrorCode> {
    let Listener {
        listen,
        supervision,
    } = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if !listen.ip().is_loopback() || !ctx.scopes.contains(&format!("tcp:listen:{listen}")) {
        return Err(ErrorCode::Denied);
    }
    let def: Value = serde_json::from_slice(&fastgentic::definition::data::get())
        .map_err(|_| ErrorCode::Incompatible)?;
    let profile = &def["bindings"][&ctx.capability];
    let profile = if let Some(listeners) = profile.get("listeners") {
        if profile.as_object().is_none_or(|map| map.len() != 1) {
            return Err(ErrorCode::Incompatible);
        }
        listeners.get(listen.to_string()).ok_or(ErrorCode::Denied)?
    } else {
        profile
    };
    let binding: Target =
        serde_json::from_value(profile.clone()).map_err(|_| ErrorCode::Incompatible)?;
    let rpc = ctx.capability == "a2a";
    let listener = TcpListener::bind(listen).map_err(|_| ErrorCode::Unavailable)?;
    let mut stream = if let Some(window) = supervision {
        if !ctx.scopes.iter().any(|s| s == "protocol:supervise") || !matches!(window, 250 | 3000) {
            return Err(ErrorCode::Denied);
        }
        listener
            .set_nonblocking(true)
            .map_err(|_| ErrorCode::Unavailable)?;
        let started = std::time::Instant::now();
        loop {
            if started.elapsed().as_millis() >= u128::from(window) {
                return Ok(StepResult::Completed(b"null".to_vec()));
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    stream
                        .set_nonblocking(false)
                        .map_err(|_| ErrorCode::Unavailable)?;
                    break stream;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    wasip3::clocks::monotonic_clock::wait_for(50_000_000).await;
                }
                Err(_) => return Err(ErrorCode::Unavailable),
            }
        }
    } else {
        listener.accept().map_err(|_| ErrorCode::Unavailable)?.0
    };
    let request = transport::receive_on(
        &mut stream,
        &ctx,
        listen,
        if rpc {
            &["/rpc", AGENT_CARD]
        } else {
            &["/agent"]
        },
    );
    match request {
        Err(status) => reply(&mut stream, status, &Value::Null)?,
        Ok((AGENT_CARD, r)) => {
            if r.method != "GET" || !r.body.is_empty() {
                reply(&mut stream, 405, &Value::Null)?;
            } else if let Some(card) = discover(&ctx, &binding, listen) {
                reply(&mut stream, 200, &card)?;
            } else {
                reply(&mut stream, 404, &Value::Null)?;
            }
        }
        Ok((_, r)) if r.method != "POST" => reply(&mut stream, 405, &Value::Null)?,
        Ok((_, r))
            if r.headers
                .get("content-type")
                .and_then(|v| v.split(';').next())
                != Some("application/json") =>
        {
            reply(&mut stream, 415, &Value::Null)?
        }
        Ok((_, r)) if rpc && r.headers.get("a2a-version").map(String::as_str) != Some("1.0") => {
            reply(&mut stream, 400, &Value::Null)?
        }
        Ok((_, r)) => match serde_json::from_slice(&r.body) {
            Ok(v) if rpc => a2a(&mut stream, &ctx, &binding, &v).await?,
            Ok(v) => ag_ui(&mut stream, &ctx, &binding, &v).await?,
            Err(_) => reply(&mut stream, 400, &Value::Null)?,
        },
    }
    Ok(StepResult::Completed(b"null".to_vec()))
}
