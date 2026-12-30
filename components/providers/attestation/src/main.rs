//! Local test identities. Each instance has one read-only key and scoped assignments.
#[cfg(any(test, target_arch = "wasm32"))]
mod inbox;
#[cfg(any(test, target_arch = "wasm32"))]
mod outbound;
#[cfg(target_arch = "wasm32")]
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
#[cfg(any(test, target_arch = "wasm32"))]
#[path = "../../../infrastructure/local/src/peer_proof.rs"]
mod peer_proof;
#[cfg(any(test, target_arch = "wasm32"))]
use ed25519_dalek::{Signer, SigningKey};
#[cfg(any(test, target_arch = "wasm32"))]
use serde::{Deserialize, Serialize};
#[cfg(any(test, target_arch = "wasm32"))]
use serde_json::{Value, json};
#[cfg(any(test, target_arch = "wasm32"))]
use sha2::{Digest, Sha256};

#[cfg(any(test, target_arch = "wasm32"))]
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct Subject {
    task: String,
    resource: String,
    revision: u32,
    original: String,
    reviewed: String,
    purpose: String,
    format: String,
}
#[cfg(any(test, target_arch = "wasm32"))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    subject: Subject,
    tenant: String,
    author: String,
    peer: String,
    author_key: String,
    peer_key: String,
    recipient: String,
    expires_ms: u64,
}
#[cfg(any(test, target_arch = "wasm32"))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    subject: Subject,
    prior: String,
}
#[cfg(any(test, target_arch = "wasm32"))]
fn hash(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
#[cfg(any(test, target_arch = "wasm32"))]
fn attest(
    a: &Assignment,
    req: &Request,
    tenant: &str,
    actor: &str,
    now: u64,
    key: &SigningKey,
    files: (&[u8], &[u8]),
) -> Option<Value> {
    let (original, reviewed) = files;
    let s = &a.subject;
    let counter = actor == a.peer;
    let own = hex::encode(key.verifying_key().as_bytes());
    if tenant != a.tenant
        || a.author == a.peer
        || a.author_key == a.peer_key
        || (!counter && actor != a.author)
        || req.subject != *s
        || s.revision == 0
        || a.expires_ms <= now
        || a.expires_ms - now > 3600000
        || s.original == s.reviewed
        || s.original != hash(original)
        || s.reviewed != hash(reviewed)
        || original.is_empty()
        || reviewed.is_empty()
        || [
            &a.tenant,
            &a.author,
            &a.peer,
            &a.recipient,
            &s.task,
            &s.resource,
            &s.purpose,
            &s.format,
        ]
        .iter()
        .any(|v| v.trim().is_empty() || v.len() > 128 || v.chars().any(char::is_control))
        || (if counter { &a.peer_key } else { &a.author_key }) != &own
    {
        return None;
    }
    let mut payload = json!({"subject":s,"author":a.author,"peer":a.peer,"tenant":a.tenant,"author_key":a.author_key,"peer_key":a.peer_key});
    let schema = if counter {
        let proof: Value = serde_json::from_str(&req.prior).ok()?;
        if serde_json::to_string(&proof).ok()? != req.prior {
            return None;
        }
        let granted = [format!("a2a:signer:{}", a.author_key)];
        let verified = peer_proof::verify(
            proof.as_object()?.clone(),
            &granted,
            "artifact.approved@1",
            &a.recipient,
            &s.resource,
            &s.task,
            a.expires_ms,
        )?;
        if verified != *payload.as_object()? {
            return None;
        }
        payload["prior_sha256"] = json!(hash(req.prior.as_bytes()));
        "artifact.countersigned@1"
    } else {
        if !req.prior.is_empty() {
            return None;
        }
        "artifact.approved@1"
    };
    let document=json!({"schema":schema,"recipient":a.recipient,"resource":s.resource,"message_id":s.task,"expires_ms":a.expires_ms,"payload":payload}).to_string();
    let signature = hex::encode(key.sign(document.as_bytes()).to_bytes());
    let proof = json!({"document":document,"signature":signature}).to_string();
    if proof.len() > 4096 {
        return None;
    }
    Some(json!({"proof":proof,"digest":hash(proof.as_bytes())}))
}
#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
mod guest {
    use super::*;
    use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
    use std::{
        fs::File,
        io::Read,
        time::{SystemTime, UNIX_EPOCH},
    };
    fn bounded(path: &str, max: u64) -> Option<Vec<u8>> {
        let mut data = Vec::new();
        File::open(path)
            .ok()?
            .take(max + 1)
            .read_to_end(&mut data)
            .ok()?;
        (data.len() as u64 <= max).then_some(data)
    }
    async fn run(ctx: &Context, input: &[u8]) -> Option<Value> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_millis()
            .try_into()
            .ok()?;
        if ctx.capability == "send_pair" {
            if input.len() > 8192
                || !["fs:dispatch", "send:revision"]
                    .iter()
                    .all(|s| ctx.scopes.iter().any(|v| v == s))
            {
                return None;
            }
            let d: inbox::Delivery = serde_json::from_slice(input).ok()?;
            let list: Vec<Assignment> =
                serde_json::from_slice(&bounded("/dispatch/assignments.json", 65536)?).ok()?;
            if list.len() > 32 {
                return None;
            }
            let mut matching = list.iter().filter(|a| a.subject.task == d.task);
            let a = matching.next()?;
            if matching.next().is_some() || a.tenant != ctx.tenant || a.peer != ctx.actor {
                return None;
            }
            let receiver = String::from_utf8(bounded("/dispatch/receiver-key", 64)?).ok()?;
            let seed = zeroize::Zeroizing::new(bounded("/dispatch/seed", 512)?);
            let key = SigningKey::from_pkcs8_der(&seed).ok()?;
            let body = outbound::message(a, &d, &key, &receiver, now)?;
            let addr = String::from_utf8(bounded("/dispatch/endpoint", 64)?)
                .ok()?
                .parse()
                .ok()?;
            let token =
                zeroize::Zeroizing::new(String::from_utf8(bounded("/dispatch/token", 64)?).ok()?);
            let ack = outbound::send(addr, &token, &body).await;
            if let Some(raw) = ack
                && let Some(verified) = inbox::verify_acknowledgment(
                    a,
                    &d,
                    &ctx.tenant,
                    &ctx.actor,
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .ok()?
                        .as_millis()
                        .try_into()
                        .ok()?,
                    &receiver,
                    &raw,
                )
            {
                return Some(
                    json!({"confirmed":true,"acknowledgment":raw,"digest":verified["digest"]}),
                );
            }
            return Some(json!({"confirmed":false,"acknowledgment":"","digest":""}));
        }
        if ctx.capability == "check_receipt" {
            if input.len() > 8192
                || !["fs:enrolment", "verify:receipt"]
                    .iter()
                    .all(|s| ctx.scopes.iter().any(|v| v == s))
            {
                return None;
            }
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Check {
                task: String,
                resource: String,
                approval: String,
                countersignature: String,
                acknowledgment: String,
            }
            let wire: Check = serde_json::from_slice(input).ok()?;
            let delivery = inbox::Delivery {
                task: wire.task,
                resource: wire.resource,
                approval: wire.approval,
                countersignature: wire.countersignature,
            };
            let entries: Vec<Assignment> =
                serde_json::from_slice(&bounded("/enrolment/assignments.json", 65536)?).ok()?;
            if entries.len() > 32 {
                return None;
            }
            let mut matches = entries.iter().filter(|a| a.subject.task == delivery.task);
            let a = matches.next()?;
            if matches.next().is_some() {
                return None;
            }
            let receiver = String::from_utf8(bounded("/enrolment/receiver-key", 64)?).ok()?;
            return inbox::verify_acknowledgment(
                a,
                &delivery,
                &ctx.tenant,
                &ctx.actor,
                now,
                &receiver,
                &wire.acknowledgment,
            );
        }
        let scopes = match ctx.capability.as_str() {
            "attest" => ["fs:identity", "fs:subjects", "attest:revision"],
            "receive" => ["fs:identity", "fs:inbox", "receive:revision"],
            _ => return None,
        };
        if input.len() > 8192 || !scopes.iter().all(|s| ctx.scopes.iter().any(|v| v == s)) {
            return None;
        }
        let assignments: Vec<Assignment> =
            serde_json::from_slice(&bounded("/identity/assignments.json", 65536)?).ok()?;
        if assignments.is_empty() || assignments.len() > 32 {
            return None;
        }
        // The session factory supplies a new PKCS#8 key per signer. Keep
        // compatibility with immutable local test volumes using a raw seed.
        use ed25519_dalek::pkcs8::DecodePrivateKey;
        let seed = zeroize::Zeroizing::new(bounded("/identity/seed", 128)?);
        let key = if seed.len() == 32 {
            SigningKey::from_bytes(seed.as_slice().try_into().ok()?)
        } else {
            SigningKey::from_pkcs8_der(&seed).ok()?
        };
        if ctx.capability == "receive" {
            let delivery: inbox::Delivery = serde_json::from_slice(input).ok()?;
            let mut entries = assignments
                .iter()
                .filter(|item| item.subject.task == delivery.task);
            let a = entries.next()?;
            if entries.next().is_some() {
                return None;
            }
            let ack = inbox::acknowledge(a, &delivery, &ctx.tenant, &ctx.actor, now, &key)?;
            inbox::commit(
                std::path::Path::new("/inbox"),
                &ctx.tenant,
                &delivery,
                &ack,
                &format!("{}:{}", ctx.execution, ctx.trace),
            )?;
            return Some(ack);
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            subject: String,
            prior: String,
        }
        let wire: Wire = serde_json::from_slice(input).ok()?;
        let req = Request {
            subject: serde_json::from_str(&wire.subject).ok()?,
            prior: wire.prior,
        };
        let mut matches = assignments
            .iter()
            .filter(|a| a.subject.task == req.subject.task);
        let a = matches.next()?;
        if matches.next().is_some() || a.subject != req.subject {
            return None;
        }
        let artifact = |digest: &str| {
            if digest.len() != 64
                || !digest
                    .bytes()
                    .all(|v| v.is_ascii_hexdigit() && !v.is_ascii_uppercase())
            {
                return None;
            }
            bounded(&format!("/subjects/{digest}"), 4194304)
        };
        attest(
            a,
            &req,
            &ctx.tenant,
            &ctx.actor,
            now,
            &key,
            (
                &artifact(&a.subject.original)?,
                &artifact(&a.subject.reviewed)?,
            ),
        )
    }
    pub struct Provider;
    impl exports::fastgentic::runtime::application::Guest for Provider {
        fn describe() -> Vec<u8> {
            br#"{"provider":"attest","schema_version":1}"#.to_vec()
        }
        fn export_definition() -> Vec<u8> {
            Self::describe()
        }
        async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
            if checkpoint.is_none()
                && let Some(out) = run(&ctx, &input).await
            {
                return StepResult::Completed(out.to_string().into_bytes());
            }
            StepResult::Failed(Failure {
                code: ErrorCode::Denied,
                retryable: false,
            })
        }
    }
}
#[cfg(target_arch = "wasm32")]
use guest::Provider;
#[cfg(target_arch = "wasm32")]
export!(Provider);
#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_document_and_invoice_proofs() {
        for (purpose, format, original, reviewed) in [
            (
                "contract-review",
                "docx",
                include_bytes!(
                    "../../../../examples/house-buying/buyerlegal/documents/original.docx"
                )
                .as_slice(),
                include_bytes!(
                    "../../../../examples/house-buying/buyerlegal/documents/reviewed.docx"
                )
                .as_slice(),
            ),
            (
                "contract-review",
                "pmd",
                include_bytes!("../../../../examples/house-buying/signing/documents/original.pmd")
                    .as_slice(),
                include_bytes!("../../../../examples/house-buying/signing/documents/reviewed.pmd")
                    .as_slice(),
            ),
            (
                "invoice-approval",
                "text",
                b"invoice-1".as_slice(),
                b"invoice-2".as_slice(),
            ),
        ] {
            let first = SigningKey::from_bytes(&[7; 32]);
            let second = SigningKey::from_bytes(&[8; 32]);
            let subject = Subject {
                task: "request-1".into(),
                resource: "record-1".into(),
                revision: 2,
                original: hash(original),
                reviewed: hash(reviewed),
                purpose: purpose.into(),
                format: format.into(),
            };
            let mut a = Assignment {
                subject: subject.clone(),
                tenant: "workspace".into(),
                author: "first".into(),
                peer: "second".into(),
                author_key: hex::encode(first.verifying_key().as_bytes()),
                peer_key: hex::encode(second.verifying_key().as_bytes()),
                recipient: "inbox".into(),
                expires_ms: 900,
            };
            let mut req = Request {
                subject,
                prior: String::new(),
            };
            let files = (original, reviewed);
            let proof = attest(&a, &req, "workspace", "first", 1, &first, files).unwrap();
            assert_eq!(
                Some(&proof),
                attest(&a, &req, "workspace", "first", 2, &first, files).as_ref()
            );
            assert!(attest(&a, &req, "workspace", "second", 2, &second, files).is_none());
            assert!(
                attest(
                    &a,
                    &req,
                    "workspace",
                    "first",
                    2,
                    &first,
                    (reviewed, original)
                )
                .is_none()
            );
            req.prior = proof["proof"].as_str().unwrap().to_owned();
            a.subject.format = if format == "docx" { "pmd" } else { "docx" }.into();
            req.subject = a.subject.clone();
            assert!(attest(&a, &req, "workspace", "second", 2, &second, files).is_none());
            a.subject.format = format.into();
            req.subject = a.subject.clone();
            let receipt = attest(&a, &req, "workspace", "second", 2, &second, files).unwrap();
            let envelope =
                serde_json::from_str::<Value>(receipt["proof"].as_str().unwrap()).unwrap();
            let payload = peer_proof::verify(
                envelope.as_object().unwrap().clone(),
                &[format!("a2a:signer:{}", a.peer_key)],
                "artifact.countersigned@1",
                "inbox",
                "record-1",
                "request-1",
                900,
            )
            .unwrap();
            assert_eq!(payload["prior_sha256"], proof["digest"]);
            let mut delivery = inbox::Delivery {
                task: a.subject.task.clone(),
                resource: a.subject.resource.clone(),
                approval: req.prior.clone(),
                countersignature: receipt["proof"].as_str().unwrap().to_owned(),
            };
            let third = SigningKey::from_bytes(&[9; 32]);
            let receive = |d: &inbox::Delivery, now, key: &SigningKey| {
                inbox::acknowledge(&a, d, "inbox", "second", now, key)
            };
            let ack = receive(&delivery, 3, &third).unwrap();
            let trusted = hex::encode(third.verifying_key().as_bytes());
            let transport = SigningKey::from_bytes(&[10; 32]);
            assert!(outbound::message(&a, &delivery, &transport, &trusted, 3).is_some());
            assert!(outbound::message(&a, &delivery, &first, &trusted, 3).is_none());
            assert!(outbound::message(&a, &delivery, &transport, &trusted, 900).is_none());
            let check = |key: &str, raw: &str| {
                inbox::verify_acknowledgment(&a, &delivery, &a.tenant, &a.peer, 4, key, raw)
            };
            assert!(check(&trusted, &ack.to_string()).is_some());
            assert!(check(&a.peer_key, &ack.to_string()).is_none());
            assert!(
                check(
                    &trusted,
                    &ack.to_string()
                        .replace("artifact.received", "artifact.approved")
                )
                .is_none()
            );
            assert_eq!(receive(&delivery, 4, &third), Some(ack.clone()));
            assert!(receive(&delivery, 900, &third).is_none());
            assert!(receive(&delivery, 5, &first).is_none());
            assert!(receive(&delivery, 5, &second).is_none());
            assert!(inbox::acknowledge(&a, &delivery, "wrong", "second", 3, &third).is_none());
            let root =
                std::env::temp_dir().join(format!("receipt-{}-{}", std::process::id(), format));
            std::fs::create_dir(&root).unwrap();
            inbox::commit(&root, "inbox", &delivery, &ack, "one").unwrap();
            inbox::commit(&root, "inbox", &delivery, &ack, "two").unwrap();
            delivery.approval.push(' ');
            assert!(receive(&delivery, 3, &third).is_none());
            assert!(inbox::commit(&root, "inbox", &delivery, &ack, "three").is_none());
            assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
            std::fs::remove_dir_all(root).unwrap();
            assert!(attest(&a, &req, "workspace", "second", 900, &second, files).is_none());
            assert!(attest(&a, &req, "other", "second", 2, &second, files).is_none());
            assert!(attest(&a, &req, "workspace", "second", 2, &first, files).is_none());
            a.recipient = "other".into();
            assert!(attest(&a, &req, "workspace", "second", 2, &second, files).is_none());
            a.recipient = "inbox".into();
            req.prior = req.prior.replace("request-1", "request-2");
            assert!(attest(&a, &req, "workspace", "second", 2, &second, files).is_none());
        }
    }
}
