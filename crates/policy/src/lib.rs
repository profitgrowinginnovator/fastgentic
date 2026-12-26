//! Operator-signed Cedar profiles. This crate is outside the native kernel and guest ABI.
pub mod advice;
mod dispatch;
mod evidence;
mod floor;
use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityUid, PolicySet, Request, Schema, ValidationMode,
    Validator,
};
use ed25519_dalek::{Signature, VerifyingKey};
pub use fastgentic_kernel::access::{AccessPolicy, Check};
use fastgentic_kernel::artifact::digest;
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    sync::{Arc, RwLock},
    time::{SystemTime, UNIX_EPOCH},
};
const SCHEMA: &str = include_str!("v1.cedarschema");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema: u32,
    revision: u64,
    expires: u64,
    actors: Vec<Actor>,
    resources: Vec<Resource>,
    policies: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Actor {
    tenant: String,
    id: String,
    kind: String,
    roles: BTreeSet<String>,
    #[serde(default)]
    delegator: String,
    #[serde(default)]
    approval_key: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resource {
    tenant: String,
    operation: String,
    target: String,
    owner: String,
    class: String,
    #[serde(default)]
    application: Option<String>,
    #[serde(default)]
    inputs: Option<BTreeSet<String>>,
    #[serde(default)]
    approval: bool,
    #[serde(default)]
    evidence: evidence::Bindings,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    tenant: String,
    approver: String,
    request: String,
    expires: u64,
    signature: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    document: String,
    signature: String,
    #[serde(default)]
    approvals: Vec<Approval>,
}
struct Active {
    revision: u64,
    expires: u64,
    pin: String,
    schema: Schema,
    policies: PolicySet,
    actors: BTreeMap<(String, String), Actor>,
    resources: BTreeMap<(String, String, String), Resource>,
    approvals: BTreeMap<(String, String), Approval>,
}
#[derive(Debug)]
pub struct Invalid;
impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid authorization profile")
    }
}
impl std::error::Error for Invalid {}
fn now() -> Option<u64> {
    Some(SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs())
}
fn valid(v: &str) -> bool {
    !v.is_empty() && v.len() <= 256 && !v.chars().any(char::is_control)
}
fn hash(v: &str) -> bool {
    v.len() == 64
        && v.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn key(value: &str) -> Option<VerifyingKey> {
    let k = VerifyingKey::from_bytes(&hex::decode(value).ok()?.try_into().ok()?).ok()?;
    (!k.is_weak()).then_some(k)
}
fn verify(key: &VerifyingKey, bytes: &[u8], signature: &str) -> Option<()> {
    key.verify_strict(
        bytes,
        &Signature::from_slice(&hex::decode(signature).ok()?).ok()?,
    )
    .ok()
}
fn uid(kind: &str, id: &str) -> Option<EntityUid> {
    format!("{kind}::{}", serde_json::to_string(id).ok()?)
        .parse()
        .ok()
}
pub fn approval_message(
    pin: &str,
    tenant: &str,
    approver: &str,
    request: &str,
    expires: u64,
) -> Vec<u8> {
    serde_json::to_vec(&(
        "fastgentic.approval.v1",
        pin,
        tenant,
        approver,
        request,
        expires,
    ))
    .expect("strings")
}
pub fn request_digest(req: &Check) -> String {
    digest(&serde_json::to_vec(req).expect("strings"))
}
pub fn signing_message(document: &str) -> Vec<u8> {
    [b"fastgentic.policy.v1\0".as_slice(), document.as_bytes()].concat()
}
impl Active {
    fn parse(root: &VerifyingKey, bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 262144 {
            return None;
        }
        let env: Envelope = serde_json::from_slice(bytes).ok()?;
        verify(root, &signing_message(&env.document), &env.signature)?;
        let pin = digest(env.document.as_bytes());
        let doc: Document = serde_json::from_str(&env.document).ok()?;
        if doc.schema != 1
            || doc.revision == 0
            || doc.expires <= now()?
            || doc.policies.is_empty()
            || doc.policies.len() > 128
            || doc.actors.is_empty()
            || doc.resources.is_empty()
        {
            return None;
        }
        let schema = Schema::from_cedarschema_str(SCHEMA).ok()?.0;
        let policies: PolicySet = doc.policies.join("\n").parse().ok()?;
        if policies.policies().count() != doc.policies.len()
            || policies.templates().next().is_some()
            || !Validator::new(schema.clone())
                .validate(&policies, ValidationMode::Strict)
                .validation_passed()
        {
            return None;
        }
        let mut actors = BTreeMap::new();
        let mut keys = BTreeSet::new();
        for a in doc.actors {
            if !valid(&a.tenant)
                || !valid(&a.id)
                || !matches!(a.kind.as_str(), "human" | "agent" | "service")
                || !a.roles.iter().all(|s| valid(s))
                || a.roles.len() > 64
                || (a.id == "@registry" && a.kind != "service")
            {
                return None;
            }
            if let Some(k) = &a.approval_key {
                let public = key(k)?;
                if a.kind != "human" || public == *root || !keys.insert(public.to_bytes()) {
                    return None;
                }
            }
            if actors.insert((a.tenant.clone(), a.id.clone()), a).is_some() {
                return None;
            }
        }
        for a in actors.values() {
            if a.kind == "agent" {
                let d = actors.get(&(a.tenant.clone(), a.delegator.clone()))?;
                if d.kind != "human" {
                    return None;
                }
            } else if !a.delegator.is_empty() {
                return None;
            }
        }
        let mut resources = BTreeMap::new();
        for r in doc.resources {
            if ![&r.tenant, &r.operation, &r.target, &r.class, &r.owner]
                .iter()
                .all(|s| valid(s))
                || !actors.contains_key(&(r.tenant.clone(), r.owner.clone()))
                || r.application.as_ref().is_some_and(|a| !hash(a))
                || r.inputs
                    .as_ref()
                    .is_some_and(|v| v.is_empty() || !v.iter().all(|s| hash(s)))
            {
                return None;
            }
            if resources
                .insert((r.tenant.clone(), r.operation.clone(), r.target.clone()), r)
                .is_some()
            {
                return None;
            }
        }
        let mut approvals = BTreeMap::new();
        for a in env.approvals {
            let person = actors.get(&(a.tenant.clone(), a.approver.clone()))?;
            if !person.roles.contains("approver") || !hash(&a.request) || a.expires > doc.expires {
                return None;
            }
            verify(
                &key(person.approval_key.as_deref()?)?,
                &approval_message(&pin, &a.tenant, &a.approver, &a.request, a.expires),
                &a.signature,
            )?;
            if approvals
                .insert((a.tenant.clone(), a.request.clone()), a)
                .is_some()
            {
                return None;
            }
        }
        Some(Self {
            revision: doc.revision,
            expires: doc.expires,
            pin,
            schema,
            policies,
            actors,
            resources,
            approvals,
        })
    }
    fn decide(&self, c: &Check, id: &str) -> Option<(bool, &'static str)> {
        let time = now()?;
        if time >= self.expires {
            return Some((false, "expired"));
        }
        let a = self.actors.get(&(c.tenant.clone(), c.actor.clone()))?;
        if c.action == "authenticate" && c.resource != a.kind {
            return Some((false, "kind"));
        }
        let r = self
            .resources
            .get(&(c.tenant.clone(), c.action.clone(), c.resource.clone()))?;
        if r.application.as_ref().is_some_and(|v| v != &c.application)
            || r.inputs
                .as_ref()
                .is_some_and(|s| !s.contains(&c.input_digest))
        {
            return Some((false, "constraint"));
        }
        let approval = self
            .approvals
            .get(&(c.tenant.clone(), id.to_owned()))
            .filter(|x| x.expires > time && x.approver != a.id && x.approver != a.delegator);
        if r.approval && approval.is_none() {
            return Some((false, "approval"));
        }
        if matches!(
            c.action.as_str(),
            "deliver"
                | "gateway:deliver"
                | "gateway:presentation-action"
                | "gateway:conversation-message"
                | "gateway:conversation-turn"
        ) && a.kind != "human"
        {
            return Some((false, "human"));
        }
        // A delegated agent cannot obtain a decision forbidden to its human.
        // The schema requires a human delegator so this cannot recurse further.
        if a.kind == "agent" && c.action != "authenticate" {
            let mut owner = c.clone();
            owner.actor.clone_from(&a.delegator);
            if !self.decide(&owner, &request_digest(&owner))?.0 {
                return Some((false, "delegation"));
            }
        }
        let action = uid("Action", "access")?;
        let resource = format!("{}:{}", c.action, c.resource);
        let entities = Entities::from_json_value(json!([
 {"uid":{"type":"Actor","id":a.id},"attrs":{"tenant":a.tenant,"kind":a.kind,"roles":a.roles,"delegator":a.delegator},"parents":[]},
 {"uid":{"type":"Resource","id":resource},"attrs":{"tenant":r.tenant,"owner":r.owner,"class":r.class,"target":r.target},"parents":[]}
 ]),Some(&self.schema)).ok()?;
        let context = Context::from_json_value(
            json!({
                "operation":c.action,
                "application":c.application,
                "execution":c.execution,
                "input":c.input_digest,
                "approved":approval.is_some(),
                "approver":approval.map_or("",|x|x.approver.as_str())
            }),
            Some((&self.schema, &action)),
        )
        .ok()?;
        let req = Request::new(
            uid("Actor", &a.id)?,
            action,
            uid("Resource", &resource)?,
            context,
            Some(&self.schema),
        )
        .ok()?;
        let result = Authorizer::new().is_authorized(&req, &self.policies, &entities);
        if result.diagnostics().errors().next().is_some() {
            return None;
        }
        Some(if result.decision() == Decision::Allow {
            (true, "permit")
        } else {
            (false, "deny")
        })
    }
}
pub struct Engine {
    evidence_root: Option<std::path::PathBuf>,
    reads: std::sync::Mutex<()>,
    root: VerifyingKey,
    active: RwLock<Active>,
    audit: Box<dyn Fn(&str) -> bool + Send + Sync>,
}
impl Engine {
    pub fn new(
        public: &str,
        minimum: u64,
        profile: &[u8],
        audit: impl Fn(&str) -> bool + Send + Sync + 'static,
    ) -> Result<Self, Invalid> {
        Self::configured(public, minimum, profile, None, audit)
    }
    fn configured(
        public: &str,
        minimum: u64,
        profile: &[u8],
        evidence_root: Option<std::path::PathBuf>,
        audit: impl Fn(&str) -> bool + Send + Sync + 'static,
    ) -> Result<Self, Invalid> {
        let root = key(public).ok_or(Invalid)?;
        let active = Active::parse(&root, profile)
            .filter(|p| {
                p.revision >= minimum && minimum > 0 && p.valid_store(evidence_root.as_deref())
            })
            .ok_or(Invalid)?;
        Ok(Self {
            root,
            evidence_root,
            reads: std::sync::Mutex::new(()),
            active: RwLock::new(active),
            audit: Box::new(audit),
        })
    }
    pub fn activate(&self, profile: &[u8]) -> Result<(), Invalid> {
        let next = Active::parse(&self.root, profile)
            .filter(|p| p.valid_store(self.evidence_root.as_deref()))
            .ok_or(Invalid)?;
        let mut active = self.active.write().map_err(|_| Invalid)?;
        if next.revision <= active.revision {
            return Err(Invalid);
        }
        *active = next;
        Ok(())
    }
    pub fn simulate(&self, c: &Check) -> bool {
        self.evaluate(c, false)
    }

    fn evaluate(&self, c: &Check, audit: bool) -> bool {
        let Ok(mut active) = self.active.read() else {
            return false;
        };
        let id = request_digest(c);
        let decide = |policy: &Active| {
            policy
                .decide(c, &id)
                .unwrap_or((false, "invalid-or-unmapped"))
        };
        let mut result = decide(&active);
        if result.0 {
            match active.evidence_for(c, &id) {
                None => result = (false, "evidence"),
                Some(None) => {}
                Some(Some(pair)) => {
                    let revision = active.revision;
                    drop(active);
                    // Serialize bounded file buffers without obstructing revocation.
                    let verified = self.reads.lock().is_ok_and(|_guard| {
                        self.evidence_root
                            .as_deref()
                            .is_some_and(|root| pair.verify(root, &c.tenant, &c.input_digest))
                    });
                    let Ok(current) = self.active.read() else {
                        return false;
                    };
                    active = current;
                    result = if !verified || active.revision != revision {
                        (false, "evidence")
                    } else {
                        decide(&active)
                    };
                }
            }
        }
        let (allowed, reason) = result;
        if !audit {
            return allowed;
        }
        let line = json!({
            "event":"policy","revision":active.revision,"policy":active.pin,
            "request":id,"reason":reason,"allow":allowed
        })
        .to_string();
        (self.audit)(&line) && allowed
    }
}
impl AccessPolicy for Engine {
    fn permit(&self, c: &Check) -> bool {
        self.evaluate(c, true)
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    evidence_root: Option<std::path::PathBuf>,
    public_key: String,
    minimum_revision: u64,
    envelope: serde_json::Value,
}
impl Profile {
    pub fn evidence_root(&self) -> Option<&std::path::Path> {
        self.evidence_root.as_deref()
    }
    pub fn open(self) -> Result<Arc<dyn AccessPolicy>, Invalid> {
        Ok(Arc::new(self.engine()?))
    }
    pub fn engine(self) -> Result<Engine, Invalid> {
        Engine::configured(
            &self.public_key,
            self.minimum_revision,
            &serde_json::to_vec(&self.envelope).map_err(|_| Invalid)?,
            self.evidence_root,
            |line| writeln!(std::io::stderr().lock(), "{line}").is_ok(),
        )
    }
}
