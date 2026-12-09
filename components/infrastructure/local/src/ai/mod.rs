mod compose;
mod index;
use super::{Context, ErrorCode};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
};

const GENERATOR: &str = "gemma3:latest";
const EMBEDDER: &str = "all-minilm:22m";
const GENERATOR_DIGEST: &str = "a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a";
const EMBEDDER_DIGEST: &str = "1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef";

fn scope(ctx: &Context, s: &str) -> Result<(), ErrorCode> {
    if ctx.scopes.iter().any(|g| g == s) {
        Ok(())
    } else {
        Err(ErrorCode::Denied)
    }
}
fn endpoint(ctx: &Context) -> Result<SocketAddr, ErrorCode> {
    let mut addresses = ctx
        .scopes
        .iter()
        .filter_map(|g| g.strip_prefix("tcp:connect:"));
    let addr: SocketAddr = addresses
        .next()
        .ok_or(ErrorCode::Denied)?
        .parse()
        .map_err(|_| ErrorCode::Denied)?;
    if !addr.ip().is_loopback() || addr.port() == 0 || addresses.next().is_some() {
        return Err(ErrorCode::Denied);
    }
    Ok(addr)
}
// HTTP/1.0 with Connection: close makes the local service use a length or EOF-delimited body.
fn request<T: DeserializeOwned>(
    addr: SocketAddr,
    path: &str,
    payload: Option<&Value>,
) -> Result<T, ErrorCode> {
    const MAX: usize = 48 * 1024;
    let bytes = payload.map(Value::to_string).unwrap_or_default();
    if bytes.len() > 8192 {
        return Err(ErrorCode::Exhausted);
    }
    let mut socket = TcpStream::connect(addr).map_err(|_| ErrorCode::Unavailable)?;
    write!(socket,"{} {path} HTTP/1.0\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", if payload.is_some(){"POST"}else{"GET"},bytes.len(),bytes).map_err(|_|ErrorCode::Unavailable)?;
    let mut raw = Vec::new();
    socket
        .take(MAX as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| ErrorCode::Unavailable)?;
    if raw.len() > MAX {
        return Err(ErrorCode::Exhausted);
    }
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut res = httparse::Response::new(&mut headers);
    let httparse::Status::Complete(start) = res.parse(&raw).map_err(|_| ErrorCode::Incompatible)?
    else {
        return Err(ErrorCode::Unavailable);
    };
    if res.code != Some(200) {
        return Err(ErrorCode::Unavailable);
    }
    if res
        .headers
        .iter()
        .any(|h| h.name.eq_ignore_ascii_case("transfer-encoding"))
    {
        return Err(ErrorCode::Incompatible);
    }
    serde_json::from_slice(&raw[start..]).map_err(|_| ErrorCode::Incompatible)
}
#[derive(Deserialize)]
struct Tags {
    models: Vec<Tag>,
}
#[derive(Deserialize)]
struct Tag {
    name: String,
    digest: String,
}
fn verified_endpoint(ctx: &Context, model: &str, digest: &str) -> Result<SocketAddr, ErrorCode> {
    let addr = endpoint(ctx)?;
    let tags: Tags = request(addr, "/api/tags", None)?;
    if !tags
        .models
        .iter()
        .any(|tag| tag.name == model && tag.digest == digest)
    {
        return Err(ErrorCode::Incompatible);
    }
    Ok(addr)
}
fn embedding(ctx: &Context, input: &str) -> Result<Vec<f32>, ErrorCode> {
    #[derive(Deserialize)]
    struct Embedded {
        embeddings: Vec<Vec<f32>>,
    }
    let addr = verified_endpoint(ctx, EMBEDDER, EMBEDDER_DIGEST)?;
    let res: Embedded = request(
        addr,
        "/api/embed",
        Some(&json!({"model":EMBEDDER,"input":input,"truncate":false})),
    )?;
    let [v] = <[_; 1]>::try_from(res.embeddings).map_err(|_| ErrorCode::Incompatible)?;
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if v.len() != 384 || !norm.is_finite() || norm == 0.0 {
        return Err(ErrorCode::Incompatible);
    }
    Ok(v.into_iter().map(|x| x / norm).collect())
}
#[path = "../../../../providers/model-assessment.rs"]
mod assessment;
fn assess(ctx: &Context, input: &[u8]) -> Result<Value, ErrorCode> {
    scope(ctx, "model:assess")?;
    assessment::assess(input, GENERATOR, GENERATOR_DIGEST, |data| {
        let addr = verified_endpoint(ctx, GENERATOR, GENERATOR_DIGEST)?;
        request(addr, "/api/generate", Some(data))
    })
}
pub(super) fn run(ctx: &Context, input: &[u8]) -> Result<Value, ErrorCode> {
    match ctx.capability.as_str() {
        "model-compose" => compose::run(ctx, input),
        "model" => assess(ctx, input),
        "policy-index" => index::run(ctx, input),
        _ => Err(ErrorCode::Denied),
    }
}
