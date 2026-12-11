//! Detached signatures for structured A2A messages. The deployment grants the verification key.
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    document: String,
    signature: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Statement {
    schema: String,
    recipient: String,
    resource: String,
    message_id: String,
    expires_ms: u64,
    payload: Map<String, Value>,
}

pub(crate) fn verify(
    proof: Map<String, Value>,
    scopes: &[String],
    schema: &str,
    recipient: &str,
    resource: &str,
    message_id: &str,
    expires_ms: u64,
) -> Option<Map<String, Value>> {
    let mut keys = scopes.iter().filter_map(|s| s.strip_prefix("a2a:signer:"));
    let key = VerifyingKey::from_bytes(&hex::decode(keys.next()?).ok()?.try_into().ok()?).ok()?;
    if keys.next().is_some() {
        return None;
    }
    let proof: Proof = serde_json::from_value(Value::Object(proof)).ok()?;
    if proof.document.len() > 4096 || proof.signature.len() != 128 {
        return None;
    }
    let signature = Signature::from_slice(&hex::decode(proof.signature).ok()?).ok()?;
    key.verify_strict(proof.document.as_bytes(), &signature)
        .ok()?;
    let statement: Statement = serde_json::from_str(&proof.document).ok()?;
    (statement.schema == schema
        && statement.recipient == recipient
        && statement.resource == resource
        && statement.message_id == message_id
        && statement.expires_ms == expires_ms)
        .then_some(statement.payload)
}
