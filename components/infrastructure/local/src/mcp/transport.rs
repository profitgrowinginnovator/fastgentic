use super::*;
use std::collections::BTreeMap;

pub struct Request {
    pub method: String,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}
pub fn receive(
    stream: &mut TcpStream,
    ctx: &Context,
    addr: SocketAddr,
    path: &str,
) -> Result<Request, u16> {
    receive_on(stream, ctx, addr, &[path]).map(|(_, request)| request)
}
pub fn receive_on<'a>(
    stream: &mut TcpStream,
    ctx: &Context,
    addr: SocketAddr,
    paths: &[&'a str],
) -> Result<(&'a str, Request), u16> {
    let mut raw = Vec::new();
    let mut chunk = [0; 512];
    while !raw.windows(4).any(|w| w == b"\r\n\r\n") {
        if raw.len() >= 4096 {
            return Err(400);
        }
        let n = stream.read(&mut chunk).map_err(|_| 400u16)?;
        if n == 0 {
            return Err(400);
        }
        raw.extend_from_slice(&chunk[..n]);
    }
    let mut slots = [httparse::EMPTY_HEADER; 32];
    let mut req = httparse::Request::new(&mut slots);
    let httparse::Status::Complete(start) = req.parse(&raw).map_err(|_| 400u16)? else {
        return Err(400);
    };
    if start > 4096 || req.version != Some(1) {
        return Err(400);
    }
    let path = paths
        .iter()
        .copied()
        .find(|p| Some(*p) == req.path)
        .ok_or(400u16)?;
    let method = req.method.ok_or(400u16)?.to_owned();
    let mut headers = BTreeMap::new();
    for header in req.headers.iter() {
        let name = header.name.to_ascii_lowercase();
        let value = std::str::from_utf8(header.value)
            .map_err(|_| 400u16)?
            .trim();
        if name == "transfer-encoding" || headers.insert(name, value.to_owned()).is_some() {
            return Err(400);
        }
    }
    if headers.get("host") != Some(&addr.to_string())
        || headers
            .get("origin")
            .is_some_and(|s| s != &format!("http://{addr}"))
    {
        return Err(403);
    }
    let token = headers.remove("authorization").ok_or(401u16)?;
    let token = token
        .strip_prefix("Bearer ")
        .filter(|t| t.len() >= 32)
        .ok_or(401u16)?;
    if !ctx.scopes.contains(&format!(
        "http:token-sha256:{}",
        hex::encode(Sha256::digest(token.as_bytes()))
    )) {
        return Err(403);
    }
    let len = match headers.get("content-length") {
        Some(value) => value
            .parse::<usize>()
            .ok()
            .filter(|n| *n <= 8192)
            .ok_or(400u16)?,
        None if method != "POST" => 0,
        None => return Err(400),
    };
    let mut body = raw.split_off(start);
    if body.len() > len {
        return Err(400);
    }
    let offset = body.len();
    body.resize(len, 0);
    stream.read_exact(&mut body[offset..]).map_err(|_| 400u16)?;
    Ok((
        path,
        Request {
            method,
            headers,
            body,
        },
    ))
}
pub fn response(
    stream: &mut TcpStream,
    status: u16,
    body: &[u8],
    session: Option<&str>,
    sse: bool,
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        406 => "Not Acceptable",
        415 => "Unsupported Media Type",
        _ => "Service Unavailable",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nConnection: close\r\nCache-Control: no-store\r\n"
    )?;
    if let Some(s) = session {
        write!(stream, "Mcp-Session-Id: {s}\r\n")?;
    }
    if sse {
        write!(
            stream,
            "Content-Type: text/event-stream\r\n\r\nevent: message\ndata: "
        )?;
        stream.write_all(body)?;
        stream.write_all(b"\n\n")
    } else {
        write!(
            stream,
            "Content-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )?;
        stream.write_all(body)
    }
}

// Supervised demos release an idle listener so the owner can stop it.
// An admitted request always runs under the host's execution deadline.
pub(crate) async fn accept(
    listener: &std::net::TcpListener,
    ctx: &Context,
    supervision: Option<u16>,
) -> Result<Option<TcpStream>, ErrorCode> {
    let stream = if let Some(window) = supervision {
        if !ctx.scopes.iter().any(|s| s == "protocol:supervise") || !matches!(window, 250 | 3000) {
            return Err(ErrorCode::Denied);
        }
        listener
            .set_nonblocking(true)
            .map_err(|_| ErrorCode::Unavailable)?;
        let started = std::time::Instant::now();
        loop {
            if started.elapsed().as_millis() >= u128::from(window) {
                return Ok(None);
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
    Ok(Some(stream))
}
