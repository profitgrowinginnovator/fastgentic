//! Internal signed Vault envelope-key provider. Never grant this route to an
//! application worker or send its material through a durable execution journal.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use base64::{Engine, engine::general_purpose::STANDARD};
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use fastgentic_provider_contracts::{
    Scope, identifier,
    key_provider::{KeyAction, KeyMaterial, KeyReply, KeyRequest, KeyResult, WrappedKey},
};
use rustls::{
    ClientConfig, ClientConnection, RootCertStore, StreamOwned,
    pki_types::{CertificateDer, ServerName},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::Arc,
};
use zeroize::{Zeroize, Zeroizing};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    schema_version: u32,
    actor: String,
    scope: Scope,
    endpoint: SocketAddr,
    server_name: String,
    keys: BTreeMap<String, Key>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    transit_name: String,
    max_version: u32,
    names: BTreeSet<String>,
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
fn scrub(value: &mut Value) {
    match value {
        Value::String(text) => text.zeroize(),
        Value::Array(values) => values.iter_mut().for_each(scrub),
        Value::Object(values) => values.values_mut().for_each(scrub),
        _ => {}
    }
}
fn request(binding: &Binding, path: &str, mut payload: Option<Value>) -> Result<Value, ErrorCode> {
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from(file("/binding/ca.der", 65536)?))
        .map_err(|_| ErrorCode::Incompatible)?;
    let config = ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name =
        ServerName::try_from(binding.server_name.clone()).map_err(|_| ErrorCode::Incompatible)?;
    let socket = TcpStream::connect(binding.endpoint).map_err(|_| ErrorCode::Unavailable)?;
    let connection =
        ClientConnection::new(Arc::new(config), name).map_err(|_| ErrorCode::Incompatible)?;
    let mut stream = StreamOwned::new(connection, socket);
    let token = Zeroizing::new(file("/binding/token", 2048)?);
    if token.is_empty()
        || !token
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(byte))
    {
        return Err(ErrorCode::Incompatible);
    }
    let token = std::str::from_utf8(&token).map_err(|_| ErrorCode::Incompatible)?;
    let method = if payload.is_some() { "POST" } else { "GET" };
    let body = Zeroizing::new(
        payload
            .as_ref()
            .map_or_else(|| Ok(Vec::new()), serde_json::to_vec)
            .map_err(|_| ErrorCode::Internal)?,
    );
    if let Some(payload) = payload.as_mut() {
        scrub(payload);
    }
    let header = Zeroizing::new(format!(
        "{method} {path} HTTP/1.0\r\nHost: {}\r\nX-Vault-Token: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        binding.endpoint,
        body.len()
    ));
    stream
        .write_all(header.as_bytes())
        .and_then(|_| stream.write_all(&body))
        .and_then(|_| stream.flush())
        .map_err(|_| ErrorCode::Unavailable)?;
    let mut raw = Zeroizing::new(Vec::new());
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
        Some(400) => return Err(ErrorCode::InvalidInput),
        Some(429) => return Err(ErrorCode::Exhausted),
        _ => return Err(ErrorCode::Unavailable),
    }
    if response
        .headers
        .iter()
        .any(|header| header.name.eq_ignore_ascii_case("transfer-encoding"))
    {
        return Err(ErrorCode::Incompatible);
    }
    serde_json::from_slice(&raw[start..]).map_err(|_| ErrorCode::Incompatible)
}
fn wrapped(key_id: &str, version: u32, value: &Value) -> Result<WrappedKey, ErrorCode> {
    let ciphertext = value["data"]["ciphertext"]
        .as_str()
        .ok_or(ErrorCode::Incompatible)?;
    if ciphertext.len() > 4096 || !ciphertext.starts_with(&format!("vault:v{version}:")) {
        return Err(ErrorCode::Incompatible);
    }
    Ok(WrappedKey {
        key_id: key_id.into(),
        key_version: version,
        ciphertext: ciphertext.into(),
    })
}
fn execute(ctx: &Context, input: &[u8]) -> Result<KeyReply, ErrorCode> {
    if ctx.capability != "envelope-key"
        || !ctx.scopes.iter().any(|scope| scope == "fs:envelope-key")
    {
        return Err(ErrorCode::Denied);
    }
    if input.len() > 16384 {
        return Err(ErrorCode::Exhausted);
    }
    let operation: KeyRequest =
        serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    operation.validate().map_err(|_| ErrorCode::InvalidInput)?;
    let binding: Binding = serde_json::from_slice(&file("/binding/config.json", 16384)?)
        .map_err(|_| ErrorCode::Incompatible)?;
    if binding.schema_version != 1
        || binding.scope.validate().is_err()
        || identifier(&binding.actor).is_err()
        || binding.keys.is_empty()
        || binding.keys.len() > 16
        || binding.endpoint.port() == 0
    {
        return Err(ErrorCode::Incompatible);
    }
    if ctx.actor != binding.actor
        || ctx.tenant != binding.scope.tenant
        || !ctx
            .scopes
            .contains(&format!("envelope-key:{}", operation.permission()))
        || !ctx
            .scopes
            .contains(&format!("envelope-key:key:{}", operation.key_id))
        || !ctx
            .scopes
            .contains(&format!("tcp:connect:{}", binding.endpoint))
    {
        return Err(ErrorCode::Denied);
    }
    let key = binding
        .keys
        .get(&operation.key_id)
        .ok_or(ErrorCode::Denied)?;
    if identifier(&key.transit_name).is_err()
        || key.max_version == 0
        || key.names.len() > 64
        || key.names.iter().any(|name| identifier(name).is_err())
    {
        return Err(ErrorCode::Incompatible);
    }
    if let Some(metadata) = operation.metadata()
        && (metadata.scope != binding.scope
            || !key.names.contains(&metadata.name)
            || !ctx
                .scopes
                .contains(&format!("envelope-key:record:{}", metadata.name)))
    {
        return Err(ErrorCode::Denied);
    }
    let info = request(
        &binding,
        &format!("/v1/transit/keys/{}", key.transit_name),
        None,
    )?;
    let info = &info["data"];
    let latest = info["latest_version"]
        .as_u64()
        .ok_or(ErrorCode::Incompatible)?;
    if info["type"] != "aes256-gcm96"
        || info["derived"] != true
        || info["exportable"] != false
        || info["allow_plaintext_backup"] != false
        || info["convergent_encryption"] != false
        || latest < u64::from(key.max_version)
    {
        return Err(ErrorCode::Incompatible);
    }
    let result = match &operation.action {
        KeyAction::DescribeKey => KeyResult::Description {
            algorithm: "aes256-gcm96".into(),
            max_key_version: key.max_version,
            aad_bound: true,
            non_exportable: true,
            randomized: true,
        },
        KeyAction::Wrap {
            metadata,
            material,
            key_version,
        } => {
            if *key_version > key.max_version {
                return Err(ErrorCode::Denied);
            }
            let context = metadata
                .authenticated_data()
                .map_err(|_| ErrorCode::InvalidInput)?;
            let value = request(
                &binding,
                &format!("/v1/transit/encrypt/{}", key.transit_name),
                Some(
                    json!({"plaintext":STANDARD.encode(material.bytes().map_err(|_|ErrorCode::InvalidInput)?),"context":STANDARD.encode(context),"key_version":key_version}),
                ),
            )?;
            KeyResult::Wrapped {
                wrapped: wrapped(&operation.key_id, *key_version, &value)?,
            }
        }
        KeyAction::Unwrap {
            metadata,
            wrapped: source,
        }
        | KeyAction::Rewrap {
            metadata,
            wrapped: source,
            ..
        } => {
            if source.key_version > key.max_version
                || !source
                    .ciphertext
                    .starts_with(&format!("vault:v{}:", source.key_version))
            {
                return Err(ErrorCode::Denied);
            }
            let context = metadata
                .authenticated_data()
                .map_err(|_| ErrorCode::InvalidInput)?;
            match &operation.action {
                KeyAction::Unwrap { .. } => {
                    let mut value = request(
                        &binding,
                        &format!("/v1/transit/decrypt/{}", key.transit_name),
                        Some(
                            json!({"ciphertext":source.ciphertext,"context":STANDARD.encode(context)}),
                        ),
                    )?;
                    let encoded = match value["data"]["plaintext"].take() {
                        Value::String(text) => Zeroizing::new(text),
                        _ => return Err(ErrorCode::Incompatible),
                    };
                    let material = KeyMaterial::new(
                        STANDARD
                            .decode(encoded.as_bytes())
                            .map_err(|_| ErrorCode::Incompatible)?,
                    )
                    .map_err(|_| ErrorCode::Incompatible)?;
                    KeyResult::Unwrapped { material }
                }
                KeyAction::Rewrap { key_version, .. } => {
                    if *key_version > key.max_version {
                        return Err(ErrorCode::Denied);
                    }
                    let value = request(
                        &binding,
                        &format!("/v1/transit/rewrap/{}", key.transit_name),
                        Some(
                            json!({"ciphertext":source.ciphertext,"context":STANDARD.encode(context),"key_version":key_version}),
                        ),
                    )?;
                    KeyResult::Wrapped {
                        wrapped: wrapped(&operation.key_id, *key_version, &value)?,
                    }
                }
                _ => return Err(ErrorCode::Internal),
            }
        }
    };
    Ok(KeyReply {
        schema_version: 1,
        key_id: operation.key_id.clone(),
        result,
    })
}
struct EnvelopeKey;
impl exports::fastgentic::runtime::application::Guest for EnvelopeKey {
    fn describe() -> Vec<u8> {
        br#"{"provider":"vault-transit-envelope","contract":"fastgentic.envelope-key@1","internal":true}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        let input = Zeroizing::new(input);
        match execute(&ctx, &input)
            .and_then(|reply| serde_json::to_vec(&reply).map_err(|_| ErrorCode::Internal))
        {
            Ok(bytes) => StepResult::Completed(bytes),
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}
export!(EnvelopeKey);
fn main() {}
