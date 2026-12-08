//! Bounded local JSON-RPC SendMessage and AG-UI SSE bindings.
use super::mcp::transport;
use super::*;
use serde_json::{Value, json};
use std::net::{SocketAddr, TcpListener, TcpStream};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listener {
    listen: SocketAddr,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    target: String,
    contract: String,
    input_field: String,
    task_grants: Option<Vec<String>>,
}

fn id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty() && s.len() <= 128)
}
fn sse(stream: &mut TcpStream, event: Value) -> Result<(), ErrorCode> {
    write!(stream, "data: {event}\n\n")
        .and_then(|_| stream.flush())
        .map_err(|_| ErrorCode::Unavailable)
}
async fn dispatch(ctx: &Context, b: &Target, text: &str) -> Result<Value, ErrorCode> {
    if !ctx.scopes.contains(&format!("delegate:{}", b.target)) {
        return Err(ErrorCode::Denied);
    }
    if text.is_empty() || text.len() > 512 {
        return Err(ErrorCode::InvalidInput);
    }
    match fastgentic::runtime::host::dispatch(
        format!("invoke:{}", b.target),
        b.target.clone(),
        b.contract.clone(),
        json!({(b.input_field.clone()):text})
            .to_string()
            .into_bytes(),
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
async fn a2a(
    stream: &mut TcpStream,
    ctx: &Context,
    b: &Target,
    v: &Value,
) -> Result<(), ErrorCode> {
    let rpc_id = &v["id"];
    let msg = &v["params"]["message"];
    let text = msg["parts"]
        .as_array()
        .filter(|p| p.len() == 1)
        .and_then(|p| p[0]["text"].as_str());
    let result = if v["jsonrpc"] != "2.0" || !(rpc_id.is_i64() || id(rpc_id).is_some()) {
        Err((-32600, "Invalid request"))
    } else if v["method"] != "SendMessage" {
        Err((-32601, "Method not found"))
    } else if v["params"].get("tenant").is_some_and(|t| t != &ctx.tenant)
        || msg.get("taskId").is_some()
        || msg.get("contextId").is_some()
        || msg["role"] != "ROLE_USER"
        || id(&msg["messageId"]).is_none()
        || text.is_none()
    {
        Err((-32602, "Invalid parameters"))
    } else if v["params"]["configuration"]["returnImmediately"] == true {
        let value = text.unwrap_or_default();
        if value.is_empty() || value.len() > 512 {
            Err((-32602, "Invalid parameters"))
        } else if let Some(grants) = &b.task_grants {
            match fastgentic::execution::delegation::spawn(
                b.target.clone(), b.contract.clone(),
                json!({(b.input_field.clone()):value}).to_string().into_bytes(),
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
        dispatch(ctx,b,text.unwrap_or_default()).await.map(|value|
            json!({"message":{"messageId":format!("reply-{}",ctx.execution),"role":"ROLE_AGENT","parts":[{"text":value.to_string()}]}})
        ).map_err(|_|(-32603,"Invocation failed"))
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
    match dispatch(ctx, b, text).await {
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
pub(super) async fn serve(ctx: Context, input: &[u8]) -> Result<StepResult, ErrorCode> {
    let Listener { listen } = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if !listen.ip().is_loopback() || !ctx.scopes.contains(&format!("tcp:listen:{listen}")) {
        return Err(ErrorCode::Denied);
    }
    let def: Value = serde_json::from_slice(&fastgentic::definition::data::get())
        .map_err(|_| ErrorCode::Incompatible)?;
    let binding: Target = serde_json::from_value(def["bindings"][&ctx.capability].clone())
        .map_err(|_| ErrorCode::Incompatible)?;
    let rpc = ctx.capability == "a2a";
    let listener = TcpListener::bind(listen).map_err(|_| ErrorCode::Unavailable)?;
    let (mut stream, _) = listener.accept().map_err(|_| ErrorCode::Unavailable)?;
    let request = transport::receive(
        &mut stream,
        &ctx,
        listen,
        if rpc { "/rpc" } else { "/agent" },
    );
    match request {
        Err(status) => reply(&mut stream, status, &Value::Null)?,
        Ok(r) if r.method != "POST" => reply(&mut stream, 405, &Value::Null)?,
        Ok(r)
            if r.headers
                .get("content-type")
                .and_then(|v| v.split(';').next())
                != Some("application/json") =>
        {
            reply(&mut stream, 415, &Value::Null)?
        }
        Ok(r) if rpc && r.headers.get("a2a-version").map(String::as_str) != Some("1.0") => {
            reply(&mut stream, 400, &Value::Null)?
        }
        Ok(r) => match serde_json::from_slice(&r.body) {
            Ok(v) if rpc => a2a(&mut stream, &ctx, &binding, &v).await?,
            Ok(v) => ag_ui(&mut stream, &ctx, &binding, &v).await?,
            Err(_) => reply(&mut stream, 400, &Value::Null)?,
        },
    }
    Ok(StepResult::Completed(b"null".to_vec()))
}
