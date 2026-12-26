//! Compute least-privilege scopes offline. Only the operator can sign a grant.
use super::{AccessPolicy, Check, Invalid, Profile, digest, hash, request_digest, valid};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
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
            || request.is_empty()
            || request.len() > 80
            || !request
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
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

/// Operator inputs for a single signed invocation. The guest remains the
/// authority for task revision, enrollment and current activation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reservation {
    assignment: Assignment,
    instruction: Value,
    ticket: Ticket,
    execution: String,
}

impl Reservation {
    pub fn plan(self, profile: Profile, floor: &std::path::Path) -> Result<Value, Invalid> {
        let Self {
            assignment: a,
            mut instruction,
            ticket,
            execution,
        } = self;
        let permissions = a.scopes(Some(&ticket)).ok_or(Invalid)?;
        instruction.sort_all_objects();
        let pin = serde_json::to_vec(&(&a.tenant, &instruction)).map_err(|_| Invalid)?;
        let application = instruction["release"]
            .as_str()
            .filter(|s| hash(s))
            .ok_or(Invalid)?
            .to_owned();
        if digest(&pin) != a.instruction_pin
            || !valid(&execution)
            || instruction["controller"] == a.actor
            || !instruction["workers"]
                .as_array()
                .is_some_and(|w| w.iter().filter(|b| b["actor"] == a.actor).count() == 1)
            || !instruction["expires_ms"].as_u64().is_some_and(|expiry| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .is_ok_and(|now| now.as_millis() < u128::from(expiry))
            })
        {
            return Err(Invalid);
        }
        let mut input = json!({"work":"advice","instruction":instruction,"ticket":ticket,"action":{"op":"reserve"}});
        input.sort_all_objects();
        let payload = serde_json::to_string(&input).map_err(|_| Invalid)?;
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
