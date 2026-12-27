//! Local outbound MCP profile. The operator binds a read-only credential to one loopback peer.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Peer {
    address: SocketAddr,
    bearer: String,
}
struct Response {
    session: Option<String>,
    value: Value,
}
// The wire buffer, including framing, was bounded before decoding.
fn chunked(mut bytes: &[u8]) -> Result<Vec<u8>, ErrorCode> {
    let mut body = Vec::new();
    loop {
        let end = bytes
            .windows(2)
            .position(|s| s == b"\r\n")
            .ok_or(ErrorCode::Incompatible)?;
        let size = std::str::from_utf8(&bytes[..end])
            .ok()
            .and_then(|n| usize::from_str_radix(n, 16).ok())
            .ok_or(ErrorCode::Incompatible)?;
        bytes = &bytes[end + 2..];
        let (chunk, tail) = bytes
            .split_at_checked(size)
            .ok_or(ErrorCode::Incompatible)?;
        bytes = tail.strip_prefix(b"\r\n").ok_or(ErrorCode::Incompatible)?;
        if size == 0 {
            return if bytes.is_empty() {
                Ok(body)
            } else {
                Err(ErrorCode::Incompatible)
            };
        }
        body.extend_from_slice(chunk);
    }
}
impl Peer {
    async fn exchange(
        &self,
        method: &str,
        session: Option<&str>,
        message: Option<Value>,
    ) -> Result<Response, ErrorCode> {
        let body = message.as_ref().map(Value::to_string).unwrap_or_default();
        if body.len() > 8192 {
            return Err(ErrorCode::Exhausted);
        }
        // A supervised listener briefly releases its port between windows.
        // Only acquire the initial socket again. No HTTP bytes or session
        // exist at this point, and no send, tool call or response is retried.
        let mut attempts = 0;
        let initializing = message
            .as_ref()
            .is_some_and(|m| m["method"] == "initialize");
        let mut socket = loop {
            match TcpStream::connect(self.address) {
                Ok(socket) => break socket,
                Err(e)
                    if initializing
                        && session.is_none()
                        && attempts < 10
                        && e.kind() == std::io::ErrorKind::ConnectionRefused =>
                {
                    attempts += 1;
                    wasip3::clocks::monotonic_clock::wait_for(50_000_000).await;
                }
                Err(_) => return Err(ErrorCode::Unavailable),
            }
        };
        let mut send = || -> std::io::Result<()> {
            write!(
                socket,
                "{method} /mcp HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nAuthorization: Bearer {}\r\nConnection: close\r\n",
                self.address, self.bearer
            )?;
            if let Some(s) = session {
                write!(socket, "Mcp-Session-Id: {s}\r\n")?;
            }
            if message
                .as_ref()
                .and_then(|m| m.get("method"))
                .and_then(Value::as_str)
                != Some("initialize")
            {
                write!(socket, "MCP-Protocol-Version: {PROTOCOL}\r\n")?;
            }
            write!(socket, "Content-Length: {}\r\n\r\n{body}", body.len())
        };
        send().map_err(|_| ErrorCode::Unavailable)?;
        let mut bytes = Vec::new();
        socket
            .take(32769)
            .read_to_end(&mut bytes)
            .map_err(|_| ErrorCode::Unavailable)?;
        if bytes.len() > 32768 {
            return Err(ErrorCode::Exhausted);
        }
        let mut slots = [httparse::EMPTY_HEADER; 32];
        let mut resp = httparse::Response::new(&mut slots);
        let httparse::Status::Complete(start) =
            resp.parse(&bytes).map_err(|_| ErrorCode::Incompatible)?
        else {
            return Err(ErrorCode::Incompatible);
        };
        if !matches!(resp.code, Some(200 | 202 | 204)) {
            return Err(ErrorCode::Unavailable);
        }
        let header = |key: &str| {
            resp.headers
                .iter()
                .find(|h| h.name.eq_ignore_ascii_case(key))
                .and_then(|h| std::str::from_utf8(h.value).ok())
        };
        let decoded;
        let body = if let Some(mode) = header("transfer-encoding") {
            if !mode.eq_ignore_ascii_case("chunked") || header("content-length").is_some() {
                return Err(ErrorCode::Incompatible);
            }
            decoded = chunked(&bytes[start..])?;
            decoded.as_slice()
        } else {
            if header("content-length")
                .is_some_and(|s| s.parse::<usize>().ok() != Some(bytes.len() - start))
            {
                return Err(ErrorCode::Incompatible);
            }
            &bytes[start..]
        };
        let session = header("mcp-session-id").map(str::to_owned);
        if session.as_ref().is_some_and(|s| {
            s.is_empty() || s.len() > 256 || !s.bytes().all(|b| b.is_ascii_graphic())
        }) {
            return Err(ErrorCode::Incompatible);
        }
        let mut value = Value::Null;
        if let Some(id) = message.as_ref().and_then(|v| v.get("id")) {
            if resp.code != Some(200) {
                return Err(ErrorCode::Incompatible);
            }
            let data = std::str::from_utf8(body).map_err(|_| ErrorCode::Incompatible)?;
            let rpc: Value = match header("content-type").and_then(|s| s.split(';').next()) {
                Some("application/json") => {
                    serde_json::from_str(data).map_err(|_| ErrorCode::Incompatible)?
                }
                Some("text/event-stream") => {
                    let mut found = None;
                    for event in data.replace("\r\n", "\n").split("\n\n") {
                        let text = event
                            .lines()
                            .filter_map(|s| s.strip_prefix("data:"))
                            .map(str::trim_start)
                            .collect::<Vec<_>>()
                            .join("\n");
                        if text.is_empty() {
                            continue;
                        }
                        let msg: Value =
                            serde_json::from_str(&text).map_err(|_| ErrorCode::Incompatible)?;
                        if msg.get("id") == Some(id) && found.replace(msg).is_some() {
                            return Err(ErrorCode::Incompatible);
                        }
                    }
                    found.ok_or(ErrorCode::Incompatible)?
                }
                _ => return Err(ErrorCode::Incompatible),
            };
            if rpc["jsonrpc"] != "2.0" || rpc.get("id") != Some(id) {
                return Err(ErrorCode::Incompatible);
            }
            value = rpc.get("result").cloned().ok_or(ErrorCode::Unavailable)?;
        }
        Ok(Response { session, value })
    }
}
pub async fn invoke(ctx: &Context, input: &[u8]) -> Result<StepResult, ErrorCode> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Call {
        method: String,
        params: Value,
    }
    let call: Call = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    let grant = match call.method.as_str() {
        "tools/list" | "resources/list" => "mcp:discover".into(),
        "tools/call" => format!(
            "mcp:tool:{}",
            call.params["name"]
                .as_str()
                .ok_or(ErrorCode::InvalidInput)?
        ),
        "resources/read" => format!(
            "mcp:resource:{}",
            call.params["uri"].as_str().ok_or(ErrorCode::InvalidInput)?
        ),
        _ => return Err(ErrorCode::InvalidInput),
    };
    if !ctx.scopes.contains(&grant) || !ctx.scopes.iter().any(|s| s == "fs:mcp-client") {
        return Err(ErrorCode::Denied);
    }
    let peer: Peer = serde_json::from_slice(&read(Path::new("/peer/connection.json"))?)
        .map_err(|_| ErrorCode::Incompatible)?;
    if !peer.address.ip().is_loopback()
        || !ctx
            .scopes
            .contains(&format!("tcp:connect:{}", peer.address))
        || peer.bearer.len() < 32
        || peer.bearer.len() > 512
        || !peer.bearer.bytes().all(|b| b.is_ascii_graphic())
    {
        return Err(ErrorCode::Denied);
    }
    let init=peer.exchange("POST",None,Some(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":PROTOCOL,"capabilities":{},"clientInfo":{"name":"Fastgentic","version":"0.1.0"}}}))).await?;
    if init.value["protocolVersion"] != PROTOCOL {
        return Err(ErrorCode::Incompatible);
    }
    let session = init.session.as_deref();
    peer.exchange(
        "POST",
        session,
        Some(json!({"jsonrpc":"2.0","method":"notifications/initialized"})),
    )
    .await?;
    let result = peer
        .exchange(
            "POST",
            session,
            Some(json!({"jsonrpc":"2.0","id":2,"method":call.method,"params":call.params})),
        )
        .await;
    if session.is_some() {
        let _ = peer.exchange("DELETE", session, None).await;
    }
    Ok(StepResult::Completed(
        result?.value.to_string().into_bytes(),
    ))
}
