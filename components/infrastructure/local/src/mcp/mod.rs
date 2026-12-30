mod accept_window;
mod arguments;
pub mod client;
#[cfg(feature = "protocol-adapters")]
mod tasks;
pub(super) mod transport;

use super::*;
use serde_json::{Value, json};
use std::net::{SocketAddr, TcpListener, TcpStream};
use transport::response;

const PROTOCOL: &str = "2025-11-25";
const MIME: &str = "text/html;profile=mcp-app";
const SCRIPT: &str = include_str!("form.js");
const SCRIPT_HASH: &str = "9CPRg6CJnHL6AFnPqs5jtm7UwVqtwszHaKuaBZgjhMo=";

struct Tool {
    entry: Value,
    app: Option<AppResource>,
    arguments: Option<arguments::Schema>,
    #[cfg(feature = "protocol-adapters")]
    task: Option<tasks::Binding>,
}
struct AppResource {
    uri: String,
    html: String,
}
impl AppResource {
    fn from_html(html: String) -> Self {
        let uri = format!(
            "ui://fastgentic/{}.html",
            hex::encode(Sha256::digest(html.as_bytes()))
        );
        Self { uri, html }
    }

    fn catalogue(view: &Value) -> Result<Self, ErrorCode> {
        let bundle = include_str!(concat!(env!("OUT_DIR"), "/catalogue-app.js.gz.b64"));
        const LOADER: &str = include_str!("catalogue.js");
        const LOADER_HASH: &str = "3O+DDZ1QpQXuYHD6WSI4PDCH2nuKPizfa5IqaoufwSY=";
        const STYLES: &str = include_str!("../../../../../sdk/packages/react/presentation.css");
        let integrity = integrity_value(&view["integrity"]).ok_or(ErrorCode::Incompatible)?;
        let (style_csp, style_element) = if view["profile"] == "fastgentic.signed-presentation@1" {
            if view.as_object().is_none_or(|fields| fields.len() != 3) {
                return Err(ErrorCode::Incompatible);
            }
            let hash = integrity_value(&view["style_integrity"]).ok_or(ErrorCode::Incompatible)?;
            (
                format!("; style-src 'sha256-{hash}'"),
                format!("<style>{STYLES}</style>"),
            )
        } else if matches!(
            view["spec"]["component"].as_str(),
            Some("OfferComparison@1" | "DateNegotiator@1")
        ) {
            (String::new(), String::new())
        } else {
            return Err(ErrorCode::Incompatible);
        };
        if bundle.is_empty() {
            return Err(ErrorCode::Incompatible);
        }
        let config = hex::encode(serde_json::to_vec(view).map_err(|_| ErrorCode::Incompatible)?);
        // The immutable view includes the executable's content pin. Hashing the multi-hundred-KiB
        // React bundle on every discovery request needlessly consumes the guest's execution fuel.
        let key = Sha256::new()
            .chain_update(b"fastgentic.catalogue.v1")
            .chain_update(LOADER_HASH)
            .chain_update(&config)
            .finalize();
        let uri = format!("ui://fastgentic/{}.html", hex::encode(key));
        let html = format!(
            r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'sha256-{integrity}' 'sha256-{LOADER_HASH}'{style_csp}; base-uri 'none'; form-action 'none'"><title>Fastgentic workspace</title>{style_element}<main data-view="{config}" data-bundle="{bundle}"></main><script>{LOADER}</script></html>"#
        );
        Ok(Self { uri, html })
    }

    fn status(view: &Value) -> Result<Self, ErrorCode> {
        if view["component"] != "StatusSummary@1"
            || !view["field"].is_string()
            || !view["title"].is_string()
            || !view["states"]
                .as_object()
                .is_some_and(|s| (1..=32).contains(&s.len()) && s.values().all(Value::is_string))
        {
            return Err(ErrorCode::Incompatible);
        }
        let config = hex::encode(serde_json::to_vec(view).map_err(|_| ErrorCode::Incompatible)?);
        let script = include_str!("status.js");
        Ok(Self::from_html(format!(
            r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'sha256-i875CwXB2RJ5+J1OsXmxBH6gBSirX2S3ziXtk8wNTZg='; base-uri 'none'; form-action 'none'"><title>Fastgentic status</title><main data-view="{config}"><h1></h1><p aria-live="polite"></p></main><script>{script}</script></html>"#
        )))
    }
}
fn integrity_value(value: &Value) -> Option<&str> {
    value.as_str().filter(|hash| {
        hash.len() == 44
            && hash
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"+/=".contains(&byte))
    })
}
impl Tool {
    fn load(entry: &Value) -> Result<Self, ErrorCode> {
        #[cfg(feature = "protocol-adapters")]
        let task = entry
            .get("task_control")
            .map(|binding| {
                serde_json::from_value(binding.clone()).map_err(|_| ErrorCode::Incompatible)
            })
            .transpose()?;
        if entry.get("task_control").is_some() && !cfg!(feature = "protocol-adapters") {
            return Err(ErrorCode::Incompatible);
        }
        if let Some(input) = entry.get("bound_input") {
            if !input.is_object()
                || entry.get("form").is_some()
                || !entry["description"].is_string()
            {
                return Err(ErrorCode::Incompatible);
            }
            return Ok(Self {
                entry: entry.clone(),
                #[cfg(feature = "protocol-adapters")]
                task,
                app: entry
                    .get("status_view")
                    .map(AppResource::status)
                    .or_else(|| entry.get("catalogue_view").map(AppResource::catalogue))
                    .transpose()?,
                arguments: Some(
                    arguments::Schema::load(&entry["schema"], input)
                        .ok_or(ErrorCode::Incompatible)?,
                ),
            });
        }
        if entry.get("task_control").is_some() {
            return Err(ErrorCode::Incompatible);
        }
        let config = hex::encode(
            serde_json::to_vec(&json!({"name":entry["name"],"form":entry["form"]}))
                .map_err(|_| ErrorCode::Incompatible)?,
        );
        let html = format!(
            r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'sha256-{SCRIPT_HASH}'; form-action 'none'; base-uri 'none'"><title>Fastgentic form</title><main data-form="{config}"><h1></h1><form><label><input type="checkbox"><span></span></label><button type="button" disabled></button><output aria-live="polite"></output></form></main><script>{SCRIPT}</script></html>"#
        );
        Ok(Self {
            entry: entry.clone(),
            app: Some(AppResource::from_html(html)),
            arguments: None,
            #[cfg(feature = "protocol-adapters")]
            task: None,
        })
    }
    fn name(&self) -> &str {
        self.entry["name"].as_str().unwrap_or("")
    }
}

struct Session {
    id: String,
    revision: u32,
    initialized: bool,
    ready: bool,
    ui: bool,
}
type RpcResult = Result<Value, (i32, &'static str)>;
async fn request(
    ctx: &Context,
    tools: &[Tool],
    session: &mut Session,
    method: &str,
    p: &Value,
) -> RpcResult {
    if method == "initialize" && !session.initialized {
        if !p["protocolVersion"].is_string()
            || !p["capabilities"].is_object()
            || !p["clientInfo"]["name"].is_string()
        {
            return Err((-32602, "Invalid initialization"));
        }
        session.ui = p
            .pointer("/capabilities/extensions/io.modelcontextprotocol~1ui/mimeTypes")
            .and_then(Value::as_array)
            .is_some_and(|v| v.iter().any(|m| m == MIME));
        session.initialized = true;
        return Ok(
            json!({"protocolVersion":PROTOCOL,"capabilities":{"tools":{},"resources":{}},"serverInfo":{"name":"Fastgentic","version":"0.1.0"}}),
        );
    }
    if method == "ping" {
        return Ok(json!({}));
    }
    if !session.ready {
        return Err((-32600, "Session is not ready"));
    }
    let visible = || {
        tools
            .iter()
            .filter(|t| ctx.scopes.contains(&format!("invoke:{}", t.name())))
    };
    match method {
        "tools/list" => Ok(json!({"tools":visible().map(|t|{
            let mut v=json!({"name":t.name(),"inputSchema":t.entry["schema"],"outputSchema":t.entry["output"],"description":t.entry.get("description").unwrap_or(&t.entry["form"]["title"])});
            if let Some(app) = t.app.as_ref().filter(|_|session.ui) {v["_meta"]=json!({"ui":{"resourceUri":app.uri}})}
            v
        }).collect::<Vec<_>>()})),
        "resources/list" => Ok(
            json!({"resources":visible().filter(|_|session.ui).filter_map(|t|t.app.as_ref().map(|app|json!({"uri":app.uri,"name":t.name(),"mimeType":MIME}))).collect::<Vec<_>>()}),
        ),
        "resources/read" => {
            let app = visible()
                .filter_map(|t| t.app.as_ref())
                .find(|app| session.ui && p["uri"] == app.uri)
                .ok_or((-32002, "Resource unavailable"))?;
            Ok(
                json!({"contents":[{"uri":app.uri,"mimeType":MIME,"text":app.html,"_meta":{"ui":{"csp":{"connectDomains":[],"resourceDomains":[]}}}}]}),
            )
        }
        "tools/call" => {
            if p.get("task").is_some() {
                return Err((-32601, "Task-augmented tool calls are unavailable"));
            }
            let call: rmcp::model::CallToolRequestParams = serde_json::from_value(p.clone())
                .map_err(|_| (-32602, "Invalid tool parameters"))?;
            let t = visible()
                .find(|t| call.name == t.name())
                .ok_or((-32602, "Tool unavailable"))?;
            let args = call
                .arguments
                .as_ref()
                .ok_or((-32602, "Invalid arguments"))?;
            let input = if let Some(schema) = &t.arguments {
                schema
                    .bind(&t.entry["bound_input"], args)
                    .ok_or((-32602, "Invalid arguments"))?
            } else {
                let field = t.entry["form"]["field"]["name"]
                    .as_str()
                    .ok_or((-32603, "Invalid catalogue"))?;
                if args.len() != 1 || !args.get(field).is_some_and(Value::is_boolean) {
                    return Err((-32602, "Invalid arguments"));
                }
                p["arguments"].clone()
            };
            if let Some(action) = p.get("_meta").and_then(|m| m.get("fastgentic/action"))
                && (!session.ui
                    || action["session"] != session.id
                    || action["revision"].as_u64() != Some(session.revision.into()))
            {
                return Err((-32001, "Stale or unauthorized action"));
            }
            session.revision += 1;
            #[cfg(feature = "protocol-adapters")]
            if let Some(binding) = &t.task {
                let output = binding.call(ctx, &input).await?;
                return Ok(
                    json!({"isError":false,"structuredContent":output,"content":[{"type":"text","text":output.to_string()}]}),
                );
            }
            let result = fastgentic::runtime::host::dispatch(
                format!("invoke:{}", t.name()),
                t.name().into(),
                t.entry["contract"]
                    .as_str()
                    .ok_or((-32603, "Invalid contract"))?
                    .into(),
                input.to_string().into_bytes(),
                format!("call-{}", session.revision),
            )
            .await;
            let mut value = match result {
                StepResult::Completed(bytes) => {
                    let output: Value = serde_json::from_slice(&bytes)
                        .map_err(|_| (-32603, "Invalid capability output"))?;
                    json!({"isError":false,"structuredContent":output,"content":[{"type":"text","text":output.to_string()}]})
                }
                _ => {
                    json!({"isError":true,"content":[{"type":"text","text":"The capability declined this request."}]})
                }
            };
            if session.ui {
                value["_meta"] = json!({"session":session.id,"revision":session.revision})
            }
            Ok(value)
        }
        _ => Err((-32601, "Unknown method")),
    }
}

// Only one application call is admitted per session. A separate authenticated POST
// can cancel it while the P3 host-dispatch future is pending.
async fn cancellation(
    listener: &TcpListener,
    ctx: &Context,
    addr: SocketAddr,
    session: &str,
    id: &Value,
) -> Result<(), ErrorCode> {
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let req = match transport::receive(&mut stream, ctx, addr, "/mcp") {
                    Ok(r) => r,
                    Err(code) => {
                        let _ = response(&mut stream, code, &[], None, false);
                        continue;
                    }
                };
                if req.headers.get("mcp-session-id").map(String::as_str) != Some(session) {
                    let _ = response(&mut stream, 404, &[], None, false);
                    continue;
                }
                let msg: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
                if req.method == "POST"
                    && req.headers.get("mcp-protocol-version").map(String::as_str) == Some(PROTOCOL)
                    && req
                        .headers
                        .get("content-type")
                        .and_then(|s| s.split(';').next())
                        == Some("application/json")
                    && msg["jsonrpc"] == "2.0"
                    && msg.get("id").is_none()
                    && msg["method"] == "notifications/cancelled"
                    && msg.pointer("/params/requestId") == Some(id)
                {
                    let _ = response(&mut stream, 202, &[], None, false);
                    return Ok(());
                }
                let _ = response(&mut stream, 503, &[], None, false);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                wasip3::clocks::monotonic_clock::wait_for(2_000_000).await
            }
            Err(_) => return Err(ErrorCode::Unavailable),
        }
    }
}
pub async fn serve(ctx: Context, input: &[u8]) -> Result<StepResult, ErrorCode> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Activation {
        listen: SocketAddr,
        #[serde(default)]
        supervision: Option<u16>,
    }
    let a: Activation = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if !a.listen.ip().is_loopback() || !ctx.scopes.contains(&format!("tcp:listen:{}", a.listen)) {
        return Err(ErrorCode::Denied);
    }
    let profile: Value = serde_json::from_slice(&fastgentic::definition::data::get())
        .map_err(|_| ErrorCode::Incompatible)?;
    let entries = profile
        .pointer("/bindings/mcp/tools")
        .and_then(Value::as_array)
        .ok_or(ErrorCode::Incompatible)?;
    let tools = entries
        .iter()
        .map(Tool::load)
        .collect::<Result<Vec<_>, _>>()?;
    let listener = TcpListener::bind(a.listen).map_err(|_| ErrorCode::Unavailable)?;
    let mut session = Session {
        id: hex::encode(Sha256::digest(
            json!([ctx.tenant, ctx.actor, ctx.execution, ctx.trace]).to_string(),
        )),
        revision: 0,
        ready: false,
        initialized: false,
        ui: false,
    };
    for _ in 0..64 {
        let Some(mut stream) = transport::accept(&listener, &ctx, a.supervision).await? else {
            return Ok(StepResult::Completed(b"null".to_vec()));
        };
        let r = match transport::receive(&mut stream, &ctx, a.listen, "/mcp") {
            Ok(r) => r,
            Err(status) => {
                let _ = response(&mut stream, status, &[], None, false);
                continue;
            }
        };
        let session_header = r.headers.get("mcp-session-id");
        if session.initialized && session_header != Some(&session.id)
            || !session.initialized && session_header.is_some()
        {
            let _ = response(&mut stream, 404, &[], None, false);
            continue;
        }
        if session.initialized
            && r.headers.get("mcp-protocol-version").map(String::as_str) != Some(PROTOCOL)
        {
            let _ = response(&mut stream, 400, &[], None, false);
            continue;
        }
        if r.method == "DELETE" && session.initialized {
            let _ = response(&mut stream, 200, b"{}", None, false);
            return Ok(StepResult::Completed(
                json!({"calls":session.revision}).to_string().into_bytes(),
            ));
        }
        if r.method != "POST" {
            let _ = response(&mut stream, 405, &[], None, false);
            continue;
        }
        if r.headers
            .get("content-type")
            .and_then(|s| s.split(';').next())
            != Some("application/json")
        {
            let _ = response(&mut stream, 415, &[], None, false);
            continue;
        }
        let accepted: Vec<_> = r
            .headers
            .get("accept")
            .map(String::as_str)
            .unwrap_or("")
            .split(',')
            .map(str::trim)
            .collect();
        if !accepted.contains(&"application/json") || !accepted.contains(&"text/event-stream") {
            let _ = response(&mut stream, 406, &[], None, false);
            continue;
        }
        let msg: Value = match serde_json::from_slice(&r.body) {
            Ok(v) => v,
            Err(_) => {
                let _ = response(&mut stream, 400, &[], None, false);
                continue;
            }
        };
        let Some(method) = msg["method"].as_str().filter(|_| msg["jsonrpc"] == "2.0") else {
            let _ = response(&mut stream, 400, &[], None, false);
            continue;
        };
        let Some(id) = msg.get("id") else {
            if method == "notifications/initialized" && session.initialized {
                session.ready = true;
            }
            let _ = response(&mut stream, 202, &[], None, false);
            continue;
        };
        if !id.is_string() && !id.is_i64() {
            let _ = response(&mut stream, 400, &[], None, false);
            continue;
        }
        let sse = method == "tools/call" && msg["params"].get("task").is_none();
        let result = if sse {
            // A disconnect alone never cancels an accepted request.
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n: accepted\n\n"
            );
            listener
                .set_nonblocking(true)
                .map_err(|_| ErrorCode::Unavailable)?;
            let session_id = session.id.clone();
            let decision = {
                let dispatch =
                    std::pin::pin!(request(&ctx, &tools, &mut session, method, &msg["params"]));
                let control =
                    std::pin::pin!(cancellation(&listener, &ctx, a.listen, &session_id, id));
                match futures_util::future::select(dispatch, control).await {
                    futures_util::future::Either::Left((result, _)) => result,
                    futures_util::future::Either::Right((r, _)) => {
                        r?;
                        Err((-32800, "Request cancelled"))
                    }
                }
            };
            listener
                .set_nonblocking(false)
                .map_err(|_| ErrorCode::Unavailable)?;
            decision
        } else {
            request(&ctx, &tools, &mut session, method, &msg["params"]).await
        };
        let reply = match result {
            Ok(v) => json!({"jsonrpc":"2.0","id":id,"result":v}),
            Err((code, message)) => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
            }
        };
        if sse {
            let _ = write!(stream, "event: message\ndata: {reply}\n\n");
        } else {
            let _ = response(
                &mut stream,
                200,
                reply.to_string().as_bytes(),
                session.initialized.then_some(&session.id),
                false,
            );
        }
    }
    finish_window(a.supervision, session.revision)
}

// Rejected connections consume the same budget as valid requests. A supervisor
// can now bind a fresh session without replaying the last admitted call.
fn finish_window(supervision: Option<u16>, calls: u32) -> Result<StepResult, ErrorCode> {
    if supervision.is_none() {
        return Err(ErrorCode::Exhausted);
    }
    Ok(StepResult::Completed(
        json!({"calls":calls}).to_string().into_bytes(),
    ))
}

#[cfg(test)]
#[test]
fn supervised_connection_limit_allows_renewal() {
    for calls in [0, 1, 64] {
        for window in [250, 3000] {
            let Ok(StepResult::Completed(bytes)) = finish_window(Some(window), calls) else {
                panic!("supervisor requires a completed window");
            };
            assert_eq!(
                serde_json::from_slice::<Value>(&bytes).unwrap(),
                json!({"calls":calls})
            );
        }
    }
    assert!(matches!(finish_window(None, 0), Err(ErrorCode::Exhausted)));
}
