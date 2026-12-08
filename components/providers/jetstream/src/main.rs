wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use base64::{Engine, engine::general_purpose::URL_SAFE};
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{io::Read, net::SocketAddr};
mod client;
use client::{Client, Message};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    tenant: String,
    endpoint: SocketAddr,
    server_name: String,
    user: String,
    bucket: String,
    queue: String,
}
fn file(name: &str, max: usize) -> Result<Vec<u8>, ErrorCode> {
    let mut bytes = Vec::new();
    std::fs::File::open(std::path::Path::new("/binding").join(name))
        .and_then(|f| f.take(max as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| ErrorCode::Unavailable)?;
    if bytes.len() > max {
        return Err(ErrorCode::Exhausted);
    }
    Ok(bytes)
}
fn key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn decode(s: &str) -> Result<Vec<u8>, ErrorCode> {
    if s.len() > 16384 {
        return Err(ErrorCode::Exhausted);
    }
    hex::decode(s).map_err(|_| ErrorCode::InvalidInput)
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Queue {
    Enqueue { id: String, data_hex: String },
    Receive { id: String },
    Next,
    Ack { id: String },
}
fn delivery(id: &str, message: &Message) -> Result<Value, ErrorCode> {
    if message.data.len() > 8192 {
        return Err(ErrorCode::Exhausted);
    }
    Ok(json!({"id":id,"data_hex":hex::encode(&message.data)}))
}
fn queue(client: &mut Client, stream: &str, op: Queue) -> Result<Value, ErrorCode> {
    if let Queue::Next = op {
        for _ in 0..16 {
            let Some(m) = client.fetch(stream, json!({"seq":1,"next_by_subj":"work.*"}))? else {
                return Ok(Value::Null);
            };
            let id = m
                .subject
                .strip_prefix("work.")
                .filter(|s| key(s))
                .ok_or(ErrorCode::Incompatible)?;
            if client.last(stream, &format!("done.{id}"))?.is_none() {
                return delivery(id, &m);
            }
            client.remove(stream, m.seq)?;
        }
        return Err(ErrorCode::Exhausted);
    }
    let id = match &op {
        Queue::Enqueue { id, .. } | Queue::Receive { id } | Queue::Ack { id } => id,
        Queue::Next => unreachable!(),
    };
    if !key(id) {
        return Err(ErrorCode::InvalidInput);
    }
    let pending = format!("work.{id}");
    let done = format!("done.{id}");
    let receipt = client.last(stream, &done)?;
    match &op {
        Queue::Enqueue { data_hex, .. } => {
            let data = decode(data_hex)?;
            if let Some(m) = receipt {
                if m.data != data {
                    return Err(ErrorCode::Conflict);
                }
            } else {
                client.put_once(stream, &pending, &data)?;
                if let Some(m) = client.last(stream, &done)? {
                    if let Some(stale) = client.last(stream, &pending)? {
                        client.remove(stream, stale.seq)?;
                    }
                    if m.data != data {
                        return Err(ErrorCode::Conflict);
                    }
                }
            }
        }
        Queue::Ack { .. } => {
            if receipt.is_none() {
                let m = client
                    .last(stream, &pending)?
                    .ok_or(ErrorCode::Unavailable)?;
                client.put_once(stream, &done, &m.data)?;
                client.remove(stream, m.seq)?;
            }
        }
        Queue::Receive { .. } => {
            if receipt.is_some() {
                return Err(ErrorCode::Unavailable);
            }
            let m = client
                .last(stream, &pending)?
                .ok_or(ErrorCode::Unavailable)?;
            return delivery(id, &m);
        }
        Queue::Next => unreachable!(),
    }
    Ok(json!({"id":id}))
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Object {
    Put { data_hex: String },
    Get { digest: String },
}
fn object(c: &mut Client, bucket: &str, op: Object) -> Result<Value, ErrorCode> {
    let stream = format!("OBJ_{bucket}");
    let (id, data) = match op {
        Object::Put { data_hex } => {
            let bytes = decode(&data_hex)?;
            (hex::encode(Sha256::digest(&bytes)), Some(bytes))
        }
        Object::Get { digest } => (digest, None),
    };
    if id.len() != 64
        || !id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(ErrorCode::InvalidInput);
    }
    let meta = format!("$O.{bucket}.M.{}", URL_SAFE.encode(&id));
    let digest = format!(
        "SHA-256={}",
        URL_SAFE.encode(hex::decode(&id).map_err(|_| ErrorCode::InvalidInput)?)
    );
    let existing = c.last(&stream, &meta)?;
    if let Some(bytes) = &data
        && existing.is_none()
    {
        if !bytes.is_empty() {
            c.put_once(&stream, &format!("$O.{bucket}.C.{id}"), bytes)?;
        }
        let info = json!({"bucket":bucket,"name":id,"nuid":id,"chunks":usize::from(!bytes.is_empty()),"size":bytes.len(),"digest":digest});
        c.put_once(&stream, &meta, info.to_string().as_bytes())?;
        return Ok(json!({"digest":id,"bytes":bytes.len()}));
    }
    let m = existing.ok_or(ErrorCode::Unavailable)?;
    let v: Value = serde_json::from_slice(&m.data).map_err(|_| ErrorCode::Incompatible)?;
    let nuid = v["nuid"]
        .as_str()
        .filter(|s| key(s))
        .ok_or(ErrorCode::Incompatible)?;
    let size = v["size"].as_u64().unwrap_or(0);
    if size > 8192 {
        return Err(ErrorCode::Exhausted);
    }
    if v["bucket"] != bucket
        || v["name"] != id
        || v["digest"] != digest
        || v["deleted"] == true
        || v["options"]["link"].is_object()
    {
        return Err(ErrorCode::Incompatible);
    }
    let subject = format!("$O.{bucket}.C.{nuid}");
    let count = v["chunks"].as_u64().unwrap_or(0);
    if count > 128 {
        return Err(ErrorCode::Exhausted);
    }
    let mut bytes = Vec::new();
    let mut seq = 1;
    for _ in 0..count {
        let chunk = c
            .fetch(&stream, json!({"seq":seq,"next_by_subj":subject}))?
            .ok_or(ErrorCode::Incompatible)?;
        if chunk.subject != subject || chunk.seq < seq || bytes.len() + chunk.data.len() > 8192 {
            return Err(ErrorCode::Incompatible);
        }
        seq = chunk.seq.checked_add(1).ok_or(ErrorCode::Incompatible)?;
        bytes.extend(chunk.data);
    }
    if bytes.len() as u64 != size || hex::encode(Sha256::digest(&bytes)) != id {
        return Err(ErrorCode::Conflict);
    }
    if let Some(expected) = data {
        if bytes != expected {
            return Err(ErrorCode::Conflict);
        }
        Ok(json!({"digest":id,"bytes":bytes.len()}))
    } else {
        Ok(json!({"data_hex":hex::encode(bytes)}))
    }
}
fn execute(ctx: &Context, input: &[u8]) -> Result<Value, ErrorCode> {
    if !matches!(ctx.capability.as_str(), "queue" | "artifacts")
        || !ctx.scopes.contains(&format!("fs:{}", ctx.capability))
    {
        return Err(ErrorCode::Denied);
    }
    let cfg: Binding =
        serde_json::from_slice(&file("config.json", 8192)?).map_err(|_| ErrorCode::Incompatible)?;
    if cfg.tenant != ctx.tenant {
        return Err(ErrorCode::Denied);
    }
    if !key(&cfg.bucket) || !key(&cfg.queue) {
        return Err(ErrorCode::Incompatible);
    }
    let mut c = Client::connect(&cfg)?;
    if ctx.capability == "queue" {
        queue(
            &mut c,
            &cfg.queue,
            serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?,
        )
    } else {
        object(
            &mut c,
            &cfg.bucket,
            serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?,
        )
    }
}
struct JetStream;
impl exports::fastgentic::runtime::application::Guest for JetStream {
    fn describe() -> Vec<u8> {
        br#"{"provider":"jetstream","capabilities":["queue","artifacts"]}"#.to_vec()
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
export!(JetStream);
fn main() {}
