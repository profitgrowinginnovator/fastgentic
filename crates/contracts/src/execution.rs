use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Runnable,
    Running,
    Waiting,
    Completed,
    Failed,
    Cancelled,
}
impl Status {
    pub fn terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Execution {
    pub state_schema_version: u32,
    pub trace_id: String,
    pub id: String,
    pub tenant: String,
    pub application_digest: String,
    pub route: String,
    pub contract: String,
    pub capability: String,
    pub actor: String,
    pub policy_ref: String,
    pub status: Status,
    pub revision: u64,
    pub checkpoint_hex: Option<String>,
    pub event_cursor: u64,
    pub fence: u64,
    pub lease_owner: Option<String>,
    pub lease_until: u64,
    pub deadline: Option<u64>,
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegated_scopes: Option<std::collections::BTreeSet<String>>,
    pub subscription: Option<String>,
    pub input_json: String,
    pub next_input_json: String,
    pub output_json: Option<String>,
    pub failure: Option<String>,
    pub attempt: u32,
    pub max_attempts: u32,
    pub retry_delay_ms: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NewExecution {
    pub state_schema_version: u32,
    pub trace_id: String,
    pub id: String,
    pub application_digest: String,
    pub route: String,
    pub contract: String,
    pub capability: String,
    pub actor: String,
    pub policy_ref: String,
    pub input_json: String,
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegated_scopes: Option<std::collections::BTreeSet<String>>,
    pub deadline: Option<u64>,
    pub max_attempts: u32,
    pub retry_delay_ms: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum Outcome {
    Cancelled,
    Completed {
        output_json: String,
    },
    Failed {
        code: String,
    },
    Waiting {
        checkpoint_hex: Option<String>,
        subscription: String,
        deadline: Option<u64>,
    },
    Runnable {
        checkpoint_hex: Option<String>,
    },
    Retry {
        checkpoint_hex: Option<String>,
        due: u64,
    },
    Reconciliation,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub event_id: String,
    pub execution: String,
    pub expected_revision: u64,
    pub subscription: String,
    pub payload_json: String,
    pub producer: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Health,
    Spawn {
        execution: NewExecution,
        owner: String,
        fence: u64,
    },
    Create {
        execution: NewExecution,
    },
    Get {
        id: String,
    },
    /// Optional read. Missing records and failed storage operations are distinct.
    Find {
        id: String,
    },
    Claim {
        id: String,
        revision: u64,
        owner: String,
        now: u64,
        lease_ms: u64,
    },
    Commit {
        id: String,
        revision: u64,
        fence: u64,
        owner: String,
        now: u64,
        outcome: Outcome,
    },
    Deliver {
        event: Event,
    },
    WakeTimers {
        now: u64,
    },
    CancelOwned {
        id: String,
        actor: String,
        revision: u64,
    },
    Cancel {
        id: String,
    },
    EffectIntent {
        id: String,
        fence: u64,
        owner: String,
        now: u64,
        effect_id: String,
        target: String,
        input_digest: String,
    },
    EffectReceipt {
        id: String,
        fence: u64,
        owner: String,
        now: u64,
        effect_id: String,
        result_json: String,
    },
    EffectUnknown {
        id: String,
        effect_id: String,
    },
    Reconcile {
        id: String,
        effect_id: String,
        input_digest: String,
        result_json: String,
        attestation: String,
    },
    PendingEffects {
        id: String,
    },
    Outbox {
        limit: u32,
    },
    Transitions {
        id: String,
        after: Option<String>,
    },
    Conversation {
        id: String,
        after: Option<String>,
    },
    Ack {
        event_id: String,
    },
    /// Internal candidates only. The host must reauthorize each offer.
    Waiting {
        route: String,
        subscription: String,
    },
    Ready {
        now: u64,
        limit: u32,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Effect {
    New,
    Receipt { result_json: String },
    Unknown,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PendingEffect {
    pub effect_id: String,
    pub target: String,
    pub input_digest: String,
    pub state: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OutboxEvent {
    pub event_id: String,
    pub execution: String,
    pub kind: String,
    pub revision: u64,
    pub actor: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transition {
    pub id: String,
    pub kind: String,
    pub revision: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransitionPage {
    pub execution: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_revision: Option<u64>,
    pub cursor: Option<String>,
    pub events: Vec<Transition>,
    pub more: bool,
    pub reset: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConversationPage {
    pub conversation: String,
    pub turns: Vec<ConversationTurn>,
    pub more: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConversationTurn {
    pub execution: String,
    pub status: Status,
    pub revision: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Response {
    Health(#[serde(deserialize_with = "crate::health::decode")] crate::health::StoreHealth),
    Execution(Box<Execution>),
    Missing { id: String, tenant: String },
    Effect(Effect),
    PendingEffects(Vec<PendingEffect>),
    Ids(Vec<String>),
    Outbox(Vec<OutboxEvent>),
    Transitions(TransitionPage),
    Conversation(ConversationPage),
    Ack,
}

impl Response {
    /// Validate the operation and record identity before native lifecycle code consumes a reply.
    pub fn answers(&self, request: &Request, tenant: &str) -> bool {
        match (request, self) {
            (
                Request::Find { id },
                Self::Missing {
                    id: absent,
                    tenant: scope,
                },
            ) => id == absent && tenant == scope,
            (Request::Waiting { .. }, Self::Ids(ids)) => {
                let mut seen = std::collections::BTreeSet::new();
                ids.len() <= 24
                    && ids.iter().all(|id| {
                        (1..=160).contains(&id.len())
                            && id
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                            && seen.insert(id)
                    })
            }
            (Request::Health, Self::Health(_))
            | (Request::WakeTimers { .. } | Request::Ready { .. }, Self::Ids(_))
            | (Request::EffectIntent { .. }, Self::Effect(_))
            | (Request::Outbox { .. }, Self::Outbox(_))
            | (Request::PendingEffects { .. }, Self::PendingEffects(_))
            | (
                Request::Ack { .. } | Request::EffectReceipt { .. } | Request::EffectUnknown { .. },
                Self::Ack,
            ) => true,
            (Request::Transitions { id, after }, Self::Transitions(page)) => {
                let mut seen = std::collections::BTreeSet::new();
                let prefix = format!("{id}:");
                page.execution == *id
                    && page.events.len() <= 16
                    && page
                        .head_revision
                        .is_none_or(|head| page.events.iter().all(|event| event.revision <= head))
                    && page
                        .cursor
                        .as_ref()
                        .is_none_or(|id| id.starts_with(&prefix) && id.len() <= 256)
                    && !(page.reset && (!page.events.is_empty() || page.more))
                    && (!page.more || !page.events.is_empty())
                    && (page.reset
                        || page.events.last().map(|entry| &entry.id).or(after.as_ref())
                            == page.cursor.as_ref())
                    && page
                        .events
                        .windows(2)
                        .all(|pair| pair[0].revision <= pair[1].revision)
                    && page.events.iter().all(|event| {
                        !event.kind.is_empty()
                            && event.kind.len() <= 32
                            && event.id == format!("{id}:{}:{}", event.revision, event.kind)
                            && after.as_ref() != Some(&event.id)
                            && seen.insert(&event.id)
                    })
            }
            (Request::Conversation { id, after }, Self::Conversation(page)) => {
                let mut seen = std::collections::BTreeSet::new();
                page.conversation == *id
                    && page.turns.len() <= 16
                    && (!page.more || page.turns.len() == 16)
                    && page.turns.iter().all(|turn| {
                        crate::execution_state::valid_execution_id(&turn.execution)
                            && after.as_ref() != Some(&turn.execution)
                            && seen.insert(&turn.execution)
                    })
            }
            (request, Self::Execution(record)) => {
                let id = match request {
                    Request::Create { execution } | Request::Spawn { execution, .. } => {
                        &execution.id
                    }
                    Request::Claim { id, .. }
                    | Request::Commit { id, .. }
                    | Request::CancelOwned { id, .. }
                    | Request::Reconcile { id, .. }
                    | Request::Cancel { id }
                    | Request::Find { id }
                    | Request::Get { id } => id,
                    Request::Deliver { event } => &event.execution,
                    _ => return false,
                };
                record.id == *id
                    && record.tenant == tenant
                    && record.state_schema_version == crate::health::STATE_SCHEMA_VERSION
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod optional_reads {
    use super::*;
    #[test]
    fn missing_requires_optional_read_for_same_tenant_and_reference() {
        let r = Response::Missing {
            id: "record".into(),
            tenant: "one".into(),
        };
        let find = Request::Find {
            id: "record".into(),
        };
        assert!(r.answers(&find, "one"));
        assert!(!r.answers(&find, "two"));
        assert!(!r.answers(&Request::Find { id: "other".into() }, "one"));
        assert!(!r.answers(
            &Request::Get {
                id: "record".into()
            },
            "one"
        ));
    }
}
