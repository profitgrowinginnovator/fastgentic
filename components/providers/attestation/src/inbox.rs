//! Independent recipient. The public assignment list is enrolled out of band.
//! Delivery proves receipt only. It never changes the state of a business record.
use super::{Assignment, Signer, SigningKey, Value, hash, json, peer_proof};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Delivery {
    pub(super) task: String,
    pub(super) resource: String,
    pub(super) approval: String,
    pub(super) countersignature: String,
}

fn check(proof: &str, key: &str, schema: &str, a: &Assignment) -> Option<Value> {
    let wire: Value = serde_json::from_str(proof).ok()?;
    if serde_json::to_string(&wire).ok()? != proof {
        return None;
    }
    Some(Value::Object(peer_proof::verify(
        wire.as_object()?.clone(),
        &[format!("a2a:signer:{key}")],
        schema,
        &a.recipient,
        &a.subject.resource,
        &a.subject.task,
        a.expires_ms,
    )?))
}

pub(super) fn acknowledge(
    a: &Assignment,
    d: &Delivery,
    tenant: &str,
    actor: &str,
    now: u64,
    key: &SigningKey,
) -> Option<Value> {
    let receiver = hex::encode(key.verifying_key().as_bytes());
    validate_pair(a, d, tenant, actor, now, &receiver)?;
    let statement=json!({"schema":"artifact.received@1","resource":a.subject.resource,
        "recipient":a.tenant,"message_id":d.task,"expires_ms":a.expires_ms,
        "payload":{"receiver":tenant,"receiver_key":receiver,"approval_sha256":hash(d.approval.as_bytes()),
        "countersignature_sha256":hash(d.countersignature.as_bytes())}}).to_string();
    let signature = hex::encode(key.sign(statement.as_bytes()).to_bytes());
    Some(json!({"document":statement,"signature":signature}))
}

// Commit both proofs and the deterministic acknowledgement as one immutable item.
// Never replace another delivery, including after an interrupted acknowledgement.
pub(super) fn commit(
    root: &Path,
    tenant: &str,
    d: &Delivery,
    ack: &Value,
    attempt: &str,
) -> Option<()> {
    let name = hash(json!([tenant, d.task]).to_string().as_bytes());
    let path = root.join(&name);
    let bytes = serde_json::to_vec(
        &json!({"approval":d.approval,"countersignature":d.countersignature,"ack":ack}),
    )
    .ok()?;
    let draft = root.join(format!(".{name}.{}.partial", hash(attempt.as_bytes())));
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .open(&draft)
        .ok()?;
    let write = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = write.and_then(|()| fs::hard_link(&draft, &path));
    fs::remove_file(draft).ok()?;
    if let Err(e) = result {
        if e.kind() != std::io::ErrorKind::AlreadyExists
            || !fs::symlink_metadata(&path).ok()?.is_file()
        {
            return None;
        }
        let mut stored = Vec::new();
        File::open(path)
            .ok()?
            .take(bytes.len() as u64 + 1)
            .read_to_end(&mut stored)
            .ok()?;
        if stored != bytes {
            return None;
        }
    }
    Some(())
}

pub(super) fn validate_pair(
    a: &Assignment,
    d: &Delivery,
    tenant: &str,
    actor: &str,
    now: u64,
    receiver: &str,
) -> Option<()> {
    if tenant != a.recipient
        || actor != a.peer
        || d.task != a.subject.task
        || d.resource != a.subject.resource
        || d.task.is_empty()
        || a.author == a.peer
        || a.author_key == a.peer_key
        || ![receiver, &a.author_key, &a.peer_key].iter().all(|k| {
            k.len() == 64
                && k.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        })
        || receiver == a.author_key
        || receiver == a.peer_key
        || a.expires_ms <= now
        || a.expires_ms - now > 3600000
    {
        return None;
    }
    let mut expected = json!({"subject":a.subject,"author":a.author,"peer":a.peer,"tenant":a.tenant,"author_key":a.author_key,"peer_key":a.peer_key});
    if check(&d.approval, &a.author_key, "artifact.approved@1", a)? != expected {
        return None;
    }
    expected["prior_sha256"] = json!(hash(d.approval.as_bytes()));
    if check(
        &d.countersignature,
        &a.peer_key,
        "artifact.countersigned@1",
        a,
    )? != expected
    {
        return None;
    }
    Some(())
}

pub(super) fn verify_acknowledgment(
    a: &Assignment,
    d: &Delivery,
    tenant: &str,
    actor: &str,
    now: u64,
    receiver: &str,
    raw: &str,
) -> Option<Value> {
    if tenant != a.tenant || raw.len() > 4096 {
        return None;
    }
    validate_pair(a, d, &a.recipient, actor, now, receiver)?;
    let wire: Value = serde_json::from_str(raw).ok()?;
    if serde_json::to_string(&wire).ok()? != raw {
        return None;
    }
    let payload = peer_proof::verify(
        wire.as_object()?.clone(),
        &[format!("a2a:signer:{receiver}")],
        "artifact.received@1",
        tenant,
        &d.resource,
        &d.task,
        a.expires_ms,
    )?;
    if Value::Object(payload)
        != json!({"receiver":a.recipient,"receiver_key":receiver,
        "approval_sha256":hash(d.approval.as_bytes()),"countersignature_sha256":hash(d.countersignature.as_bytes())})
    {
        return None;
    }
    Some(json!({"digest":hash(raw.as_bytes())}))
}
