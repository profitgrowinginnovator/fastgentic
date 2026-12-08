use super::*;
use std::net::{SocketAddr, TcpListener, TcpStream};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    listen: SocketAddr,
    target: String,
    contract: String,
}
fn receive(stream: &mut TcpStream, ctx: &Context) -> Result<Vec<u8>, ErrorCode> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 512];
    while !buf.windows(4).any(|x| x == b"\r\n\r\n") {
        if buf.len() >= 4096 {
            return Err(ErrorCode::InvalidInput);
        }
        let n = stream
            .read(&mut chunk)
            .map_err(|_| ErrorCode::Unavailable)?;
        if n == 0 {
            return Err(ErrorCode::InvalidInput);
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let mut headers = [httparse::EMPTY_HEADER; 24];
    let mut req = httparse::Request::new(&mut headers);
    let parsed = req.parse(&buf).map_err(|_| ErrorCode::InvalidInput)?;
    let httparse::Status::Complete(start) = parsed else {
        return Err(ErrorCode::InvalidInput);
    };
    if start > 4096
        || req.method != Some("POST")
        || req.path != Some("/invoke")
        || req.version != Some(1)
    {
        return Err(ErrorCode::InvalidInput);
    }
    let mut length = None;
    let mut authorized = false;
    for h in req.headers.iter() {
        if h.name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(ErrorCode::InvalidInput);
        }
        if h.name.eq_ignore_ascii_case("authorization") {
            let token = h.value.strip_prefix(b"Bearer ").ok_or(ErrorCode::Denied)?;
            if authorized
                || token.len() < 32
                || !ctx.scopes.contains(&format!(
                    "http:token-sha256:{}",
                    hex::encode(Sha256::digest(token))
                ))
            {
                return Err(ErrorCode::Denied);
            }
            authorized = true;
        }
        if h.name.eq_ignore_ascii_case("content-length") {
            if length.is_some() {
                return Err(ErrorCode::InvalidInput);
            }
            length = Some(
                std::str::from_utf8(h.value)
                    .ok()
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|v| *v <= MAX)
                    .ok_or(ErrorCode::InvalidInput)?,
            );
        }
    }
    if !authorized {
        return Err(ErrorCode::Denied);
    }
    let n = length.ok_or(ErrorCode::InvalidInput)?;
    let mut body = buf.split_off(start);
    if body.len() > n {
        return Err(ErrorCode::InvalidInput);
    }
    let offset = body.len();
    body.resize(n, 0);
    stream
        .read_exact(&mut body[offset..])
        .map_err(|_| ErrorCode::InvalidInput)?;
    serde_json::from_slice::<serde_json::Value>(&body).map_err(|_| ErrorCode::InvalidInput)?;
    Ok(body)
}
fn reply(stream: &mut TcpStream, status: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)
}
pub async fn serve(ctx: Context, input: &[u8]) -> Result<StepResult, ErrorCode> {
    let bind: Binding = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if !bind.listen.ip().is_loopback()
        || !ctx.scopes.contains(&format!("tcp:listen:{}", bind.listen))
    {
        return Err(ErrorCode::Denied);
    }
    let listener = TcpListener::bind(bind.listen).map_err(|_| ErrorCode::Unavailable)?;
    let (mut stream, _) = listener.accept().map_err(|_| ErrorCode::Unavailable)?;
    let body = match receive(&mut stream, &ctx) {
        Ok(body) => body,
        Err(e) => {
            let _ = reply(
                &mut stream,
                if matches!(e, ErrorCode::Denied) {
                    "403 Forbidden"
                } else {
                    "400 Bad Request"
                },
                b"null",
            );
            return Err(e);
        }
    };
    let result = fastgentic::runtime::host::dispatch(
        format!("invoke:{}", bind.target),
        bind.target,
        bind.contract,
        body,
        "request".into(),
    )
    .await;
    match &result {
        StepResult::Completed(body) => reply(&mut stream, "200 OK", body),
        _ => reply(&mut stream, "503 Service Unavailable", b"null"),
    }
    .map_err(|_| ErrorCode::Unavailable)?;
    Ok(result)
}
