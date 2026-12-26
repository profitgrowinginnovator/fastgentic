//! Compute least-privilege scopes offline. Only the operator can sign a grant.
use super::{digest, hash, valid};
use serde::Deserialize;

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

#[derive(Deserialize)]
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
