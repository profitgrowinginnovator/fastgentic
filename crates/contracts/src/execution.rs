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
    Ack {
        event_id: String,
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
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Response {
    Health(#[serde(deserialize_with = "crate::health::decode")] crate::health::StoreHealth),
    Execution(Box<Execution>),
    Effect(Effect),
    PendingEffects(Vec<PendingEffect>),
    Ids(Vec<String>),
    Outbox(Vec<OutboxEvent>),
    Ack,
}

impl Response {
    /// Validate the operation and record identity before native lifecycle code consumes a reply.
    pub fn answers(&self, request: &Request, tenant: &str) -> bool {
        match (request, self) {
            (Request::Health, Self::Health(_))
            | (Request::WakeTimers { .. } | Request::Ready { .. }, Self::Ids(_))
            | (Request::EffectIntent { .. }, Self::Effect(_))
            | (Request::Outbox { .. }, Self::Outbox(_))
            | (Request::PendingEffects { .. }, Self::PendingEffects(_))
            | (
                Request::Ack { .. } | Request::EffectReceipt { .. } | Request::EffectUnknown { .. },
                Self::Ack,
            ) => true,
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
