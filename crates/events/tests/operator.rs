use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use std::{fs, process::Command};
#[test]
fn operator_restart() {
    let root = tempfile::tempdir().unwrap();
    let write =
        |name: &str, value: Value| fs::write(root.path().join(name), value.to_string()).unwrap();
    let key = SigningKey::from_bytes(&[91; 32]);
    write(
        "profile",
        json!({"deployment":"deployment","tenant":"local","subscription":"journeys","database":"bus","identity":"operator","public_key":hex::encode(key.verifying_key().as_bytes())}),
    );
    write(
        "deployment",
        json!({"identities":{"operator":{"actor":"developer","tenant":"local","scopes":["events:emit:journeys"]}},"trust_roots":{},"routes":{}}),
    );
    let mut plan: Value = serde_json::from_str(include_str!("travel/subscription.json")).unwrap();
    plan["digest"] = json!("a".repeat(64));
    let body = plan.to_string();
    fs::write(root.path().join("plan"), &body).unwrap();
    fs::write(
        root.path().join("sig"),
        key.sign(&[b"fastgentic.subscription.v1\0".as_slice(), body.as_bytes()].concat())
            .to_bytes(),
    )
    .unwrap();
    write(
        "event",
        json!({"specversion":"1.0","tenant":"local","type":"travel.disruption","source":"urn:operator:rail","dataschema":"urn:travel:disruption:1","id":"x","subject":"x","correlation":"x","time":"2026-12-20T09:00:00Z","data":{"reference":"x","service":"test","request":"test","confirmed":true}}),
    );
    write(
        "batch",
        json!([{"op":"install","body":"plan","signature":"sig"},{"op":"emit","body":"event"},{"op":"transfer"}]),
    );
    for (expected, transferred) in [("Queued", "true"), ("Duplicate", "false")] {
        let output = Command::new(env!("CARGO_BIN_EXE_fastgentic-events"))
            .current_dir(root.path())
            .args(["profile", "batch"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output.stderr);
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains(expected));
        assert_eq!(stdout.lines().last(), Some(transferred));
    }
}
