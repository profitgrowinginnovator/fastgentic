use super::ErrorCode;
use rustls::{
    ClientConfig, ClientConnection, RootCertStore, StreamOwned,
    pki_types::{CertificateDer, ServerName},
};
use serde_json::Value;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::Arc,
};
pub fn file(path: &str, bound: usize) -> Result<Vec<u8>, ErrorCode> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(bound as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| ErrorCode::Unavailable)?;
    if bytes.len() > bound {
        return Err(ErrorCode::Exhausted);
    }
    Ok(bytes)
}
pub fn request(
    endpoint: SocketAddr,
    name: &str,
    auth_header: &str,
    token: &str,
    path: &str,
    payload: Option<Value>,
) -> Result<Value, ErrorCode> {
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from(file("/binding/ca.der", 65536)?))
        .map_err(|_| ErrorCode::Incompatible)?;
    let tls = ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let server = ServerName::try_from(name.to_owned()).map_err(|_| ErrorCode::Incompatible)?;
    let tcp = TcpStream::connect(endpoint).map_err(|_| ErrorCode::Unavailable)?;
    let conn = ClientConnection::new(Arc::new(tls), server).map_err(|_| ErrorCode::Incompatible)?;
    let mut stream = StreamOwned::new(conn, tcp);
    if token.is_empty()
        || token.len() > 4096
        || !token.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
    {
        return Err(ErrorCode::Incompatible);
    }
    let method = if payload.is_some() { "POST" } else { "GET" };
    let body = payload.map(|v| v.to_string()).unwrap_or_default();
    write!(stream,"{method} {path} HTTP/1.0\r\nHost: {}\r\n{auth_header}: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",endpoint,body.len()).and_then(|_|stream.flush()).map_err(|_|ErrorCode::Unavailable)?;
    let mut raw = Vec::new();
    stream
        .take(65537)
        .read_to_end(&mut raw)
        .map_err(|_| ErrorCode::Unavailable)?;
    if raw.len() > 65536 {
        return Err(ErrorCode::Exhausted);
    }
    let mut headers = [httparse::EMPTY_HEADER; 48];
    let mut response = httparse::Response::new(&mut headers);
    let httparse::Status::Complete(start) =
        response.parse(&raw).map_err(|_| ErrorCode::Incompatible)?
    else {
        return Err(ErrorCode::Unavailable);
    };
    match response.code {
        Some(200) => {}
        Some(401 | 403) => return Err(ErrorCode::Denied),
        Some(429) => return Err(ErrorCode::Exhausted),
        _ => return Err(ErrorCode::Unavailable),
    }
    if response
        .headers
        .iter()
        .any(|h| h.name.eq_ignore_ascii_case("transfer-encoding"))
    {
        return Err(ErrorCode::Incompatible);
    }
    serde_json::from_slice(&raw[start..]).map_err(|_| ErrorCode::Incompatible)
}
