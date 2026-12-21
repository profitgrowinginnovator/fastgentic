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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assign_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<Display>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Display {
    pub title: String,
    pub guidance: String,
    pub labels: BTreeMap<String, String>,
}
fn readable(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && text.len() <= max && !text.chars().any(char::is_control)
}
impl Policy {
    pub fn valid(&self) -> bool {
        self.version == 1
            && self.assign_to.as_ref().is_none_or(|id| readable(id, 128))
            && self.display.as_ref().is_none_or(|v| {
                readable(&v.title, 80)
                    && readable(&v.guidance, 300)
                    && v.labels
                        .iter()
                        .all(|(k, label)| self.fields.contains_key(k) && readable(label, 100))
            })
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

/// A terminal receipt must be tied to the exact pre-decision revision.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub task: String,
    pub revision: u32,
    pub policy: String,
    pub outcome: String,
    pub proposal: Proposal,
    pub approvals: Vec<String>,
    pub binding: String,
    pub reviewer: String,
}
impl Receipt {
    pub fn verify(&self, policy: &Policy, task: &str, requester: &str) -> bool {
        let Some(revision) = self.revision.checked_sub(1) else {
            return false;
        };
        if self.task != task
            || revision == 0
            || self.policy != policy.digest()
            || !self.proposal.valid(policy)
        {
            return false;
        }
        let Ok(data) = serde_json::to_vec(&(task, policy, &self.proposal, revision)) else {
            return false;
        };
        if self.binding != hex::encode(Sha256::digest(data)) {
            return false;
        }
        let approvals = self
            .approvals
            .iter()
            .collect::<std::collections::BTreeSet<_>>();
        if approvals.len() != self.approvals.len()
            || approvals
                .iter()
                .any(|id| id.is_empty() || id.as_str() == requester)
        {
            return false;
        }
        match self.outcome.as_str() {
            "cancelled" => self.reviewer == requester,
            "expired" => self.reviewer.is_empty(),
            key => policy.decisions.get(key).is_some_and(|rule| {
                let quorum = usize::from(policy.quorum);
                !self.reviewer.is_empty()
                    && self.reviewer != requester
                    && if rule.approve {
                        approvals.len() == quorum
                            && self.approvals.last() == Some(&self.reviewer)
                            && revision >= 2 * quorum as u32 - u32::from(policy.assign_to.is_some())
                    } else {
                        approvals.len() < quorum && !approvals.contains(&self.reviewer)
                    }
            }),
        }
    }
}
