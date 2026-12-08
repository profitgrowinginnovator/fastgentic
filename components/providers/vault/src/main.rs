wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});

use base64::{Engine, engine::general_purpose::STANDARD};
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use rustls::{
    ClientConfig, ClientConnection, RootCertStore, StreamOwned,
    pki_types::{CertificateDer, ServerName},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::Arc,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    tenant: String,
    endpoint: SocketAddr,
    server_name: String,
    keys: BTreeMap<String, Key>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    transit_name: String,
    version: u32,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Resolve { name: String },
    Sign { name: String, data_hex: String },
}
fn file(path: &str, bound: usize) -> Result<Vec<u8>, ErrorCode> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(bound as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| ErrorCode::Unavailable)?;
    if bytes.len() > bound {
        return Err(ErrorCode::Exhausted);
    }
    Ok(bytes)
}
fn key_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn request(binding: &Binding, path: &str, payload: Option<Value>) -> Result<Value, ErrorCode> {
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from(file("/binding/ca.der", 65536)?))
        .map_err(|_| ErrorCode::Incompatible)?;
    let tls = ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let server =
        ServerName::try_from(binding.server_name.clone()).map_err(|_| ErrorCode::Incompatible)?;
    let tcp = TcpStream::connect(binding.endpoint).map_err(|_| ErrorCode::Unavailable)?;
    let conn = ClientConnection::new(Arc::new(tls), server).map_err(|_| ErrorCode::Incompatible)?;
    let mut stream = StreamOwned::new(conn, tcp);
    let token = file("/binding/token", 2048)?;
    if token.is_empty()
        || !token
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(b))
    {
        return Err(ErrorCode::Incompatible);
    }
    let token = std::str::from_utf8(&token).map_err(|_| ErrorCode::Incompatible)?;
    let method = if payload.is_some() { "POST" } else { "GET" };
    let body = payload.map(|v| v.to_string()).unwrap_or_default();
    write!(stream,"{method} {path} HTTP/1.0\r\nHost: {}\r\nX-Vault-Token: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",binding.endpoint,body.len()).and_then(|_|stream.flush()).map_err(|_|ErrorCode::Unavailable)?;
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
        Some(403) => return Err(ErrorCode::Denied),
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
fn execute(ctx: &Context, input: &[u8]) -> Result<Value, ErrorCode> {
    if ctx.capability != "secrets" || !ctx.scopes.iter().any(|s| s == "fs:secrets") {
        return Err(ErrorCode::Denied);
    }
    let operation: Request = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    let name = match &operation {
        Request::Resolve { name } | Request::Sign { name, .. } => name,
    };
    if !key_name(name) || !ctx.scopes.contains(&format!("secret:{name}")) {
        return Err(ErrorCode::Denied);
    }
    let binding: Binding = serde_json::from_slice(&file("/binding/config.json", 8192)?)
        .map_err(|_| ErrorCode::Incompatible)?;
    if binding.tenant != ctx.tenant {
        return Err(ErrorCode::Denied);
    }
    let key = binding.keys.get(name).ok_or(ErrorCode::Denied)?;
    if !key_name(&key.transit_name) || key.version == 0 {
        return Err(ErrorCode::Incompatible);
    }
    match &operation {
        Request::Resolve { .. } => {
            let value = request(
                &binding,
                &format!("/v1/transit/keys/{}", key.transit_name),
                None,
            )?;
            let data = &value["data"];
            if data["type"] != "ed25519" || data["exportable"] != false {
                return Err(ErrorCode::Incompatible);
            }
            let encoded = data["keys"][key.version.to_string()]["public_key"]
                .as_str()
                .ok_or(ErrorCode::Incompatible)?;
            let public = STANDARD
                .decode(encoded)
                .map_err(|_| ErrorCode::Incompatible)?;
            if public.len() != 32 {
                return Err(ErrorCode::Incompatible);
            }
            Ok(json!({"handle":name,"public_key":hex::encode(public)}))
        }
        Request::Sign { data_hex, .. } => {
            if data_hex.len() > 16384 {
                return Err(ErrorCode::Exhausted);
            }
            let bytes = hex::decode(data_hex).map_err(|_| ErrorCode::InvalidInput)?;
            let value = request(
                &binding,
                &format!("/v1/transit/sign/{}", key.transit_name),
                Some(json!({"input":STANDARD.encode(bytes),"key_version":key.version})),
            )?;
            let encoded = value["data"]["signature"]
                .as_str()
                .and_then(|s| s.strip_prefix(&format!("vault:v{}:", key.version)))
                .ok_or(ErrorCode::Incompatible)?;
            let sig = STANDARD
                .decode(encoded)
                .map_err(|_| ErrorCode::Incompatible)?;
            if sig.len() != 64 {
                return Err(ErrorCode::Incompatible);
            }
            Ok(json!({"signature":hex::encode(sig)}))
        }
    }
}
struct Vault;
impl exports::fastgentic::runtime::application::Guest for Vault {
    fn describe() -> Vec<u8> {
        br#"{"provider":"vault-transit","capability":"secrets"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        match execute(&ctx, &input) {
            Ok(value) => StepResult::Completed(value.to_string().into_bytes()),
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}
export!(Vault);
fn main() {}
