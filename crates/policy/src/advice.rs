//! Compute least-privilege scopes offline. Only the operator can sign a grant.
use super::{AccessPolicy, Check, Invalid, Profile, digest, hash, request_digest, valid};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Discovery {
    tenant: String,
    actor: String,
    instruction_pin: String,
    generation: u32,
}
impl Discovery {
    pub fn scopes(&self) -> Option<[String; 3]> {
        let Self {
            tenant,
            actor,
            instruction_pin: pin,
            generation,
        } = self;
        if !valid(tenant) || !valid(actor) || !hash(pin) || *generation == 0 {
            return None;
        }
        let bytes = serde_json::to_vec(&("discover-v1", tenant, actor, pin, generation)).ok()?;
        Some([
            "fs:workforce".into(),
            format!("workforce:observe:{pin}"),
            format!("workforce:discover:{}", digest(&bytes)),
        ])
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Assignment {
    tenant: String,
    actor: String,
    instruction_pin: String,
    generation: u32,
    task: String,
    revision: u32,
    request: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ticket {
    generation: u32,
    task: String,
    revision: u32,
    request: String,
    binding: String,
    original: String,
    extraction: String,
}

impl Assignment {
    pub fn scopes(&self, ticket: Option<&Ticket>) -> Option<[String; 3]> {
        let Self {
            tenant,
            actor,
            instruction_pin: pin,
            generation,
            task,
            revision,
            request,
        } = self;
        if !valid(tenant)
            || !valid(actor)
            || !hash(pin)
            || *generation == 0
            || !valid(task)
            || !identifier(request)
        {
            return None;
        }
        let scope = match ticket {
            None => {
                let bytes = serde_json::to_vec(&(
                    "prepare-v1",
                    tenant,
                    actor,
                    pin,
                    generation,
                    task,
                    revision,
                    request,
                ))
                .ok()?;
                format!("workforce:prepare:{}", digest(&bytes))
            }
            Some(t) => {
                if t.generation != *generation
                    || t.task != *task
                    || t.revision != *revision
                    || t.request != *request
                    || !hash(&t.binding)
                    || !hash(&t.original)
                    || !hash(&t.extraction)
                {
                    return None;
                }
                let bytes = serde_json::to_vec(&(
                    "advice-v1",
                    tenant,
                    actor,
                    pin,
                    generation,
                    task,
                    revision,
                    &t.binding,
                    &t.original,
                    &t.extraction,
                    request,
                ))
                .ok()?;
                format!("workforce:reserve:{}", digest(&bytes))
            }
        };
        Some([
            "fs:workforce".into(),
            format!("workforce:observe:{pin}"),
            scope,
        ])
    }
}

// Mirror the workforce guest's activation wire format. Reject duplicate
// fields before converting to canonical JSON for the enrollment pin.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Instruction {
    controller: String,
    subject: String,
    release: String,
    expires_ms: i64,
    workers: Vec<Worker>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Worker {
    actor: String,
    firm: String,
    policy: String,
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl Instruction {
    fn admits(&self, actor: &str, now: u128) -> bool {
        identifier(&self.controller)
            && valid(&self.subject)
            && !self.subject.trim().is_empty()
            && hash(&self.release)
            && u128::try_from(self.expires_ms).is_ok_and(|expires| expires > now)
            && (1..=8).contains(&self.workers.len())
            && self.workers.windows(2).all(|w| w[0].actor < w[1].actor)
            && self.workers.iter().all(|w| {
                identifier(&w.actor)
                    && w.actor != self.controller
                    && identifier(&w.firm)
                    && hash(&w.policy)
            })
            && self.workers.iter().any(|w| w.actor == actor)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Candidate {
    available: bool,
    task: String,
    revision: u32,
}

/// Bind a discovery reply to the operator's enrollment. The reply is
/// untrusted until both the selected policy and workforce guest check it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preparation {
    discovery: Discovery,
    instruction: Instruction,
    candidate: Candidate,
}

// Neither discovery nor preparation can use an unsigned or wildcard
// resource. The provider rechecks the live generation on every call.
fn permit_pickup(profile: Profile, floor: &std::path::Path, check: &Check) -> Result<(), Invalid> {
    let (_lock, engine) = profile.selected_engine(floor)?;
    {
        let active = engine.active.read().map_err(|_| Invalid)?;
        let actor = active
            .actors
            .get(&(check.tenant.clone(), check.actor.clone()))
            .ok_or(Invalid)?;
        let resource = active
            .resources
            .get(&(
                check.tenant.clone(),
                check.action.clone(),
                check.resource.clone(),
            ))
            .ok_or(Invalid)?;
        if actor.kind != "service"
            || resource.application.as_ref() != Some(&check.application)
            || !resource
                .inputs
                .as_ref()
                .is_some_and(|inputs| inputs.contains(&check.input_digest))
        {
            return Err(Invalid);
        }
    }
    if !engine.permit(check) {
        return Err(Invalid);
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueueRead {
    discovery: Discovery,
    instruction: Instruction,
    // Preserve the exact serialization used for the enrollment digest.
    // The workforce guest independently validates the typed policy.
    policy_json: String,
    execution: String,
}

impl QueueRead {
    fn request(self) -> Result<(Check, String, [String; 3]), Invalid> {
        let Self {
            discovery,
            instruction,
            policy_json,
            execution,
        } = self;
        let permissions = discovery.scopes().ok_or(Invalid)?;
        let Discovery {
            tenant,
            actor,
            instruction_pin,
            generation,
        } = discovery;
        if policy_json.len() > 16 * 1024 {
            return Err(Invalid);
        }
        let policy: Value = serde_json::from_str(&policy_json).map_err(|_| Invalid)?;
        let policy_pin = digest(policy_json.as_bytes());
        if !valid(&execution)
            || policy["version"] != 1
            || !instruction.workers.iter().any(|worker| {
                worker.actor == actor
                    && policy["firm"] == worker.firm
                    && worker.policy == policy_pin
            })
        {
            return Err(Invalid);
        }
        let application = instruction.release.clone();
        let instruction = instruction.verified(&tenant, &actor, &instruction_pin)?;
        let mut input = json!({"work":"next_advice","instruction":instruction,"generation":generation,"policy":policy});
        input.sort_all_objects();
        let payload = serde_json::to_string(&input).map_err(|_| Invalid)?;
        if payload.len() > 16 * 1024 {
            return Err(Invalid);
        }
        let check = Check {
            tenant,
            actor,
            action: "invoke".into(),
            resource: "workforce".into(),
            application,
            execution,
            input_digest: digest(payload.as_bytes()),
        };
        Ok((check, payload, permissions))
    }

    pub fn preview(self) -> Result<Check, Invalid> {
        self.request().map(|(check, _, _)| check)
    }

    pub fn plan(self, profile: Profile, floor: &std::path::Path) -> Result<Value, Invalid> {
        let (check, payload, permissions) = self.request()?;
        permit_pickup(profile, floor, &check)?;
        Ok(json!({"check":check,"input_json":payload,"permissions":permissions}))
    }
}

impl Preparation {
    /// A digest for the policy issuer. No grant or task contents.
    pub fn preview(self) -> Result<Check, Invalid> {
        self.request().map(|(_, check, _)| check)
    }

    pub fn plan(self, profile: Profile, floor: &std::path::Path) -> Result<Value, Invalid> {
        let (assignment, check, payload) = self.request()?;
        let permissions = assignment.scopes(None).ok_or(Invalid)?;
        permit_pickup(profile, floor, &check)?;
        Ok(
            json!({"assignment":assignment,"check":check,"input_json":payload,"permissions":permissions}),
        )
    }

    fn request(self) -> Result<(Assignment, Check, String), Invalid> {
        let Self {
            discovery,
            instruction,
            candidate,
        } = self;
        discovery.scopes().ok_or(Invalid)?;
        if !candidate.available || !valid(&candidate.task) {
            return Err(Invalid);
        }
        let Discovery {
            tenant,
            actor,
            instruction_pin,
            generation,
        } = discovery;
        let application = instruction.release.clone();
        let instruction = instruction.verified(&tenant, &actor, &instruction_pin)?;
        // Keep a stable request identity when a delivery repeats. A new
        // activation or human revision must never inherit that identity.
        let request = digest(
            &serde_json::to_vec(&(
                "pickup-v1",
                &tenant,
                &actor,
                &instruction_pin,
                generation,
                &candidate.task,
                candidate.revision,
            ))
            .map_err(|_| Invalid)?,
        );
        let assignment = Assignment {
            tenant,
            actor,
            instruction_pin,
            generation,
            task: candidate.task,
            revision: candidate.revision,
            request,
        };
        let mut input = json!({"work":"prepare_advice","instruction":instruction,"generation":generation,"request":assignment.request,"task":assignment.task,"revision":assignment.revision});
        input.sort_all_objects();
        let payload = serde_json::to_string(&input).map_err(|_| Invalid)?;
        if payload.len() > 16 * 1024 {
            return Err(Invalid);
        }
        let check = Check {
            tenant: assignment.tenant.clone(),
            actor: assignment.actor.clone(),
            action: "invoke".into(),
            resource: "workforce".into(),
            application,
            execution: format!("prepare-{}", assignment.request),
            input_digest: digest(payload.as_bytes()),
        };
        Ok((assignment, check, payload))
    }
}

impl Instruction {
    fn verified(self, tenant: &str, actor: &str, pin: &str) -> Result<Value, Invalid> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| Invalid)?
            .as_millis();
        if !self.admits(actor, now) {
            return Err(Invalid);
        }
        let mut instruction = serde_json::to_value(self).map_err(|_| Invalid)?;
        instruction.sort_all_objects();
        if digest(&serde_json::to_vec(&(tenant, &instruction)).map_err(|_| Invalid)?) != pin {
            return Err(Invalid);
        }
        Ok(instruction)
    }
}

/// Operator inputs for a single signed invocation. The guest remains the
/// authority for task revision, enrollment and current activation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reservation {
    assignment: Assignment,
    instruction: Instruction,
    ticket: Ticket,
    execution: String,
}

impl Reservation {
    pub fn plan(self, profile: Profile, floor: &std::path::Path) -> Result<Value, Invalid> {
        let Self {
            assignment: a,
            instruction,
            ticket,
            execution,
        } = self;
        let permissions = a.scopes(Some(&ticket)).ok_or(Invalid)?;
        if !valid(&execution) {
            return Err(Invalid);
        }
        let application = instruction.release.clone();
        let instruction = instruction.verified(&a.tenant, &a.actor, &a.instruction_pin)?;
        let mut input = json!({"work":"advice","instruction":instruction,"ticket":ticket,"action":{"op":"reserve"}});
        input.sort_all_objects();
        let payload = serde_json::to_string(&input).map_err(|_| Invalid)?;
        if payload.len() > 16 * 1024 {
            return Err(Invalid);
        }
        let check = Check {
            tenant: a.tenant,
            actor: a.actor,
            action: "invoke".into(),
            resource: "workforce".into(),
            application,
            execution,
            input_digest: digest(payload.as_bytes()),
        };
        let (_lock, engine) = profile.selected_engine(floor)?;
        let pair = engine
            .active
            .read()
            .map_err(|_| Invalid)?
            .evidence_for(&check, &request_digest(&check))
            .flatten()
            .ok_or(Invalid)?;
        if !pair.matches_source(&ticket.original, &ticket.extraction) || !engine.permit(&check) {
            return Err(Invalid);
        }
        Ok(json!({"check":check,"input_json":payload,"permissions":permissions}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn discovery_scopes_are_distinct_and_generation_bound() {
        let mut d = Discovery {
            tenant: "acme".into(),
            actor: "analyst".into(),
            instruction_pin: "a".repeat(64),
            generation: 1,
        };
        let scopes = d.scopes().unwrap();
        assert_eq!(scopes[0], "fs:workforce");
        assert_eq!(
            scopes[1],
            format!("workforce:observe:{}", d.instruction_pin)
        );
        let key = digest(
            &serde_json::to_vec(&json!([
                "discover-v1",
                "acme",
                "analyst",
                d.instruction_pin,
                1
            ]))
            .unwrap(),
        );
        assert_eq!(scopes[2], format!("workforce:discover:{key}"));
        d.generation = 2;
        assert_ne!(d.scopes().unwrap(), scopes);
        d.generation = 0;
        assert!(d.scopes().is_none());
    }
    #[test]
    fn guest_instruction_limits() {
        let worker = json!({"actor":"agent","firm":"office","policy":"a".repeat(64)});
        let valid = json!({"controller":"owner","subject":"one","release":"b".repeat(64),"expires_ms":100,"workers":[worker]});
        let admits = |v: Value| {
            serde_json::from_value::<Instruction>(v).is_ok_and(|i| i.admits("agent", 99))
        };
        assert!(admits(valid.clone()));
        for (field, bad) in [
            ("/controller", json!("agent")),
            ("/subject", json!("  ")),
            ("/expires_ms", json!(99)),
            ("/workers/0/firm", json!("bad-name")),
            ("/workers/0/policy", json!("bad")),
            ("/workers", json!([worker, worker])),
            ("/workers", json!([])),
        ] {
            let mut changed = valid.clone();
            *changed.pointer_mut(field).unwrap() = bad;
            assert!(!admits(changed));
        }
        let mut changed = valid;
        changed["workers"][0]["extra"] = json!(true);
        assert!(!admits(changed));
    }

    #[test]
    fn exact_stage_and_identity() {
        let pin = "a".repeat(64);
        let mut a:Assignment=serde_json::from_value(json!({"tenant":"office","actor":"worker","instruction_pin":pin,"generation":1,"task":"item","revision":0,"request":"first"})).unwrap();
        let mut t:Ticket=serde_json::from_value(json!({"generation":1,"task":"item","revision":0,"request":"first","binding":"b".repeat(64),"original":"c".repeat(64),"extraction":"d".repeat(64)})).unwrap();
        let read = a.scopes(None).unwrap();
        let write = a.scopes(Some(&t)).unwrap();
        assert!(read[2].starts_with("workforce:prepare:"));
        assert!(write[2].starts_with("workforce:reserve:"));
        a.actor = "other".into();
        assert_ne!(read, a.scopes(None).unwrap());
        assert_ne!(write, a.scopes(Some(&t)).unwrap());
        a.actor = "worker".into();
        t.original = "e".repeat(64);
        assert_ne!(write, a.scopes(Some(&t)).unwrap());
        t.revision = 1;
        assert!(a.scopes(Some(&t)).is_none());
        t.revision = 0;
        a.generation = 2;
        assert!(a.scopes(Some(&t)).is_none());
    }
}
