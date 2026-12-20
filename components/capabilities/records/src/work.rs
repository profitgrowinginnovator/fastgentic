//! Versioned human-work policy carried by the signed flow.
use crate::{Fields, Vars, check, identifier, valid_fields};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub version: u8,
    pub queue: String,
    pub role: String,
    pub skill: String,
    pub escalation_role: String,
    pub jurisdiction: String,
    pub firm: String,
    pub quorum: u8,
    pub due_ms: u64,
    pub timeout_ms: u64,
    pub fields: Fields,
    pub decisions: BTreeMap<String, Choice>,
    pub subscription: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub approve: bool,
    pub form: Fields,
}

impl Policy {
    pub fn valid(&self) -> bool {
        self.version == 1
            && [
                &self.queue,
                &self.role,
                &self.skill,
                &self.escalation_role,
                &self.jurisdiction,
                &self.firm,
                &self.subscription,
            ]
            .iter()
            .all(|s| identifier(s))
            && !matches!(self.subscription.as_str(), "retry" | "effects")
            && (1..=8).contains(&self.quorum)
            && self.due_ms > 0
            && self.due_ms < self.timeout_ms
            && self.timeout_ms <= 2_592_000_000
            && valid_fields(&self.fields)
            && (1..=32).contains(&self.fields.len())
            && (2..=8).contains(&self.decisions.len())
            && self.decisions.values().filter(|d| d.approve).count() == 1
            && self.decisions.iter().all(|(key, d)| {
                identifier(key)
                    && !matches!(key.as_str(), "expired" | "cancelled")
                    && valid_fields(&d.form)
                    && d.form.len() <= 12
            })
    }
    pub fn digest(&self) -> String {
        hex::encode(Sha256::digest(
            serde_json::to_vec(self).expect("string-keyed policy"),
        ))
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    pub subject: String,
    pub document: String,
    pub effect: String,
    pub facts: Vars,
}
impl Proposal {
    pub fn valid(&self, policy: &Policy) -> bool {
        !self.subject.is_empty()
            && self.subject.len() <= 120
            && !self.subject.chars().any(char::is_control)
            && [&self.document, &self.effect].iter().all(|s| {
                s.len() == 64
                    && s.bytes()
                        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
            })
            && check(&policy.fields, &self.facts)
            && self
                .facts
                .values()
                .all(|v| v.as_str().is_none_or(|s| s.len() <= 2000))
    }
}
