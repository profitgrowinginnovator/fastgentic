//! Versioned generic wire contracts. No capability kinds or vendor types.
use serde::{Deserialize, Serialize};
use wasmtime::component::{ComponentType, Lift, Lower};

pub const ABI: &str = "fastgentic:runtime/application@0.1.0";
pub const MAX_PAYLOAD: usize = 65_536;
/// Maximum canonical definition returned by a signed application.
pub const MAX_DEFINITION_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, ComponentType, Lift, Lower)]
#[component(record)]
pub struct Context {
    pub tenant: String,
    pub actor: String,
    pub execution: String,
    pub capability: String,
    #[component(name = "deadline-unix-ms")]
    pub deadline_unix_ms: u64,
    pub trace: String,
    pub idempotency: String,
    pub scopes: Vec<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ComponentType, Lift, Lower)]
#[component(enum)]
#[repr(u8)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    #[component(name = "invalid-input")]
    InvalidInput,
    #[component(name = "denied")]
    Denied,
    #[component(name = "unavailable")]
    Unavailable,
    #[component(name = "conflict")]
    Conflict,
    #[component(name = "timeout")]
    Timeout,
    #[component(name = "unknown-effect")]
    UnknownEffect,
    #[component(name = "incompatible")]
    Incompatible,
    #[component(name = "internal")]
    Internal,
    #[component(name = "cancelled")]
    Cancelled,
    #[component(name = "exhausted")]
    Exhausted,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ComponentType, Lift, Lower)]
#[component(record)]
pub struct Failure {
    pub code: ErrorCode,
    pub retryable: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, ComponentType, Lift, Lower)]
#[component(record)]
pub struct WaitState {
    pub checkpoint: Vec<u8>,
    pub subscription: String,
    #[component(name = "deadline-unix-ms")]
    pub deadline_unix_ms: Option<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize, ComponentType, Lift, Lower)]
#[component(variant)]
#[serde(rename_all = "kebab-case")]
pub enum StepResult {
    #[component(name = "completed")]
    Completed(Vec<u8>),
    #[component(name = "failed")]
    Failed(Failure),
    #[component(name = "waiting")]
    Waiting(WaitState),
    #[component(name = "runnable")]
    Runnable(Vec<u8>),
}
impl StepResult {
    pub fn failed(code: ErrorCode) -> Self {
        Self::Failed(Failure {
            code,
            retryable: false,
        })
    }
    pub(crate) fn valid_wire_result(&self) -> bool {
        self.bounded()
            && match self {
                Self::Completed(bytes) => {
                    serde_json::from_slice::<serde_json::Value>(bytes).is_ok()
                }
                _ => true,
            }
    }
    pub fn bounded(&self) -> bool {
        match self {
            Self::Completed(data) | Self::Runnable(data) => data.len() <= MAX_PAYLOAD,
            Self::Waiting(wait) => {
                wait.checkpoint.len() <= MAX_PAYLOAD && wait.subscription.len() <= 256
            }
            Self::Failed(_) => true,
        }
    }
}
