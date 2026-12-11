#[path = "../src/peer_proof.rs"]
mod peer_proof;

use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Map, Value, json};

#[test]
fn peer_grants_bind_detached_statements_to_the_exact_envelope() {
    let signer = SigningKey::from_bytes(&[11; 32]);
    let scopes = vec![format!(
        "a2a:signer:{}",
        hex::encode(signer.verifying_key().as_bytes())
    )];
    let document = json!({"schema":"demo.ready@1","recipient":"firm-a","resource":"case-a","message_id":"event-a","expires_ms":1234,"payload":{"notice":"ready"}}).to_string();
    let signature = hex::encode(signer.sign(document.as_bytes()).to_bytes());
    let proof: Map<String, Value> =
        serde_json::from_value(json!({"document":document,"signature":signature})).unwrap();
    let check = |scopes: &[String], schema, recipient, resource, id, expiry| {
        peer_proof::verify(
            proof.clone(),
            scopes,
            schema,
            recipient,
            resource,
            id,
            expiry,
        )
    };
    assert_eq!(
        check(&scopes, "demo.ready@1", "firm-a", "case-a", "event-a", 1234).unwrap()["notice"],
        "ready"
    );
    for (schema, recipient, resource, id, expiry) in [
        ("demo.other@1", "firm-a", "case-a", "event-a", 1234),
        ("demo.ready@1", "firm-b", "case-a", "event-a", 1234),
        ("demo.ready@1", "firm-a", "case-b", "event-a", 1234),
        ("demo.ready@1", "firm-a", "case-a", "event-b", 1234),
        ("demo.ready@1", "firm-a", "case-a", "event-a", 1235),
    ] {
        assert!(check(&scopes, schema, recipient, resource, id, expiry).is_none());
    }
    for invalid in [
        vec![],
        vec![scopes[0].clone(), scopes[0].clone()],
        vec!["a2a:signer:00".into()],
    ] {
        assert!(
            check(
                &invalid,
                "demo.ready@1",
                "firm-a",
                "case-a",
                "event-a",
                1234
            )
            .is_none()
        );
    }
}
