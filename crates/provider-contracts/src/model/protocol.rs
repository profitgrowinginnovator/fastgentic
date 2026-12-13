//! Neutral contracts for modes that a route must explicitly advertise.
//! These validators do not execute tools, store continuations or enable a mode.
use super::{ModelError, Usage};
use crate::{SCHEMA_VERSION, Scope, identifier};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The provider's original call ID is retained verbatim; do not regenerate it
/// during replay. Execution owns approval, tool grants and durable effect IDs.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolProposal {
    pub schema_version: u32,
    pub call_id: String,
    pub name: String,
    pub arguments: Value,
}
impl std::fmt::Debug for ToolProposal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ToolProposal([redacted])")
    }
}
impl ToolProposal {
    pub fn validate(&self) -> Result<(), ModelError> {
        if self.schema_version != SCHEMA_VERSION
            || !bounded_id(&self.call_id)
            || identifier(&self.name).is_err()
            || !self.arguments.is_object()
        {
            return Err(ModelError::InvalidRequest);
        }
        bounded_json(&self.arguments)
    }
}

/// Only an opaque lookup handle may cross the worker ABI. Native storage must
/// protect the provider's actual continuation and reauthorize every lookup.
/// Validating these fields does not authenticate a handle or grant access.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContinuationReference {
    pub schema_version: u32,
    pub handle: String,
    pub scope: Scope,
    pub profile: String,
    pub expires_unix_ms: u64,
}
impl std::fmt::Debug for ContinuationReference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ContinuationReference([redacted])")
    }
}
impl ContinuationReference {
    pub fn validate_binding(
        &self,
        scope: &Scope,
        profile: &str,
        now_unix_ms: u64,
    ) -> Result<(), ModelError> {
        if self.scope != *scope || self.profile != profile || self.expires_unix_ms <= now_unix_ms {
            return Err(ModelError::Denied);
        }
        if self.schema_version != SCHEMA_VERSION
            || self.scope.validate().is_err()
            || identifier(&self.profile).is_err()
            || self.handle.len() != 64
            || !self
                .handle
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(ModelError::InvalidRequest);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FinishReason {
    Stop,
    OutputLimit,
    ToolProposals,
}

/// One ordered, transient stream. A failure can follow already-visible deltas.
/// No event authorizes reconnect/replay or autonomous execution of a proposal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum StreamPayload {
    Text {
        text: String,
    },
    ToolProposal {
        proposal: ToolProposal,
    },
    Completed {
        reason: FinishReason,
        usage: Usage,
        continuation: Option<ContinuationReference>,
    },
    Failed {
        code: ModelError,
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamEvent {
    pub schema_version: u32,
    pub stream_id: String,
    pub sequence: u32,
    pub payload: StreamPayload,
}

/// Validate before forwarding a fragment. State stays unchanged on rejection.
/// The transport separately bounds buffering, time, cancellation and total wire
/// bytes; this guard bounds emitted content and events without retaining text.
pub struct StreamGuard {
    stream_id: String,
    scope: Scope,
    profile: String,
    next: u32,
    bytes: usize,
    terminal: bool,
    tools: std::collections::BTreeSet<String>,
}
impl StreamGuard {
    pub fn new(stream_id: String, scope: Scope, profile: String) -> Result<Self, ModelError> {
        if !bounded_id(&stream_id) || scope.validate().is_err() || identifier(&profile).is_err() {
            return Err(ModelError::InvalidRequest);
        }
        Ok(Self {
            stream_id,
            scope,
            profile,
            next: 0,
            bytes: 0,
            terminal: false,
            tools: Default::default(),
        })
    }

    pub fn accept(&mut self, event: &StreamEvent, now_unix_ms: u64) -> Result<(), ModelError> {
        if self.terminal
            || event.schema_version != SCHEMA_VERSION
            || event.stream_id != self.stream_id
            || event.sequence != self.next
        {
            return Err(ModelError::InvalidRequest);
        }
        if self.next >= 4096 {
            return Err(ModelError::Exhausted);
        }
        let (bytes, terminal, call) = match &event.payload {
            StreamPayload::Text { text } => {
                if text.is_empty() || text.len() > 16384 {
                    return Err(ModelError::InvalidRequest);
                }
                (text.len(), false, None)
            }
            StreamPayload::ToolProposal { proposal } => {
                proposal.validate()?;
                if self.tools.len() >= 32 || self.tools.contains(&proposal.call_id) {
                    return Err(ModelError::InvalidRequest);
                }
                (
                    serde_json::to_vec(proposal)
                        .map_err(|_| ModelError::InvalidRequest)?
                        .len(),
                    false,
                    Some(proposal.call_id.clone()),
                )
            }
            StreamPayload::Completed {
                reason,
                continuation,
                ..
            } => {
                if (*reason == FinishReason::ToolProposals) != !self.tools.is_empty() {
                    return Err(ModelError::InvalidRequest);
                }
                if let Some(reference) = continuation {
                    reference.validate_binding(&self.scope, &self.profile, now_unix_ms)?;
                }
                (0, true, None)
            }
            StreamPayload::Failed { .. } => (0, true, None),
        };
        if self.bytes.saturating_add(bytes) > 1024 * 1024 {
            return Err(ModelError::Exhausted);
        }
        self.bytes += bytes;
        self.next += 1;
        self.terminal = terminal;
        if let Some(id) = call {
            self.tools.insert(id);
        }
        Ok(())
    }
}

fn bounded_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 256 && id.bytes().all(|b| b.is_ascii_graphic())
}
pub(super) fn bounded_json(value: &Value) -> Result<(), ModelError> {
    // Bound before serializing: deeply nested or enormous input is untrusted.
    let mut pending = vec![(value, 0)];
    let mut nodes = 0;
    let mut bytes = 0usize;
    while let Some((value, depth)) = pending.pop() {
        nodes += 1;
        if depth > 16 || nodes > 1024 {
            return Err(ModelError::Exhausted);
        }
        match value {
            Value::Object(fields) => {
                if fields.len() > 1024 {
                    return Err(ModelError::Exhausted);
                }
                for (key, value) in fields {
                    bytes = bytes.saturating_add(key.len());
                    pending.push((value, depth + 1));
                }
            }
            Value::Array(values) => {
                if values.len() > 1024 {
                    return Err(ModelError::Exhausted);
                }
                pending.extend(values.iter().map(|value| (value, depth + 1)));
            }
            Value::String(text) => bytes = bytes.saturating_add(text.len()),
            _ => {}
        }
        if bytes > 16384 || pending.len() > 1024 {
            return Err(ModelError::Exhausted);
        }
    }
    struct Limit(usize);
    impl std::io::Write for Limit {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if bytes.len() > 16384 - self.0 {
                return Err(std::io::Error::other("tool JSON exceeds its byte budget"));
            }
            self.0 += bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    serde_json::to_writer(&mut Limit(0), value).map_err(|_| ModelError::Exhausted)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope() -> Scope {
        Scope {
            project: "p".into(),
            environment: "e".into(),
            application: "a".into(),
            tenant: "t".into(),
        }
    }
    fn event(sequence: u32, payload: StreamPayload) -> StreamEvent {
        StreamEvent {
            schema_version: 1,
            stream_id: "stream-1".into(),
            sequence,
            payload,
        }
    }
    fn proposal() -> ToolProposal {
        ToolProposal {
            schema_version: 1,
            call_id: "call/provider:42".into(),
            name: "lookup".into(),
            arguments: serde_json::json!({"case":"synthetic"}),
        }
    }
    #[test]
    fn ordered_partial_stream_is_terminal_after_failure_and_never_replayable() {
        let mut guard = StreamGuard::new("stream-1".into(), scope(), "review".into()).unwrap();
        let text = event(
            0,
            StreamPayload::Text {
                text: "partial".into(),
            },
        );
        assert!(guard.accept(&text, 1).is_ok());
        assert_eq!(guard.accept(&text, 1), Err(ModelError::InvalidRequest));
        let failure = event(
            1,
            StreamPayload::Failed {
                code: ModelError::Unavailable,
            },
        );
        assert!(guard.accept(&failure, 1).is_ok());
        assert_eq!(
            guard.accept(
                &event(
                    2,
                    StreamPayload::Text {
                        text: "late".into()
                    }
                ),
                1
            ),
            Err(ModelError::InvalidRequest)
        );
    }
    #[test]
    fn tool_ids_remain_exact_and_duplicate_proposals_are_rejected() {
        let mut guard = StreamGuard::new("stream-1".into(), scope(), "review".into()).unwrap();
        let p = proposal();
        let wire = serde_json::to_string(&p).unwrap();
        assert_eq!(
            serde_json::from_str::<ToolProposal>(&wire).unwrap().call_id,
            "call/provider:42"
        );
        assert!(
            guard
                .accept(
                    &event(
                        0,
                        StreamPayload::ToolProposal {
                            proposal: p.clone()
                        }
                    ),
                    1
                )
                .is_ok()
        );
        assert_eq!(
            guard.accept(&event(1, StreamPayload::ToolProposal { proposal: p }), 1),
            Err(ModelError::InvalidRequest)
        );
        assert!(
            guard
                .accept(
                    &event(
                        1,
                        StreamPayload::Completed {
                            reason: FinishReason::ToolProposals,
                            usage: Usage {
                                input_tokens: Some(1),
                                output_tokens: None
                            },
                            continuation: None
                        }
                    ),
                    1
                )
                .is_ok()
        );
    }
    #[test]
    fn continuation_requires_protected_lookup_and_exact_scope_profile_expiry() {
        let reference = ContinuationReference {
            schema_version: 1,
            handle: "a".repeat(64),
            scope: scope(),
            profile: "review".into(),
            expires_unix_ms: 100,
        };
        assert!(reference.validate_binding(&scope(), "review", 99).is_ok());
        assert_eq!(
            reference.validate_binding(&scope(), "review", 100),
            Err(ModelError::Denied)
        );
        let mut foreign = scope();
        foreign.tenant = "foreign".into();
        assert_eq!(
            reference.validate_binding(&foreign, "review", 1),
            Err(ModelError::Denied)
        );
        assert_eq!(
            reference.validate_binding(&scope(), "other", 1),
            Err(ModelError::Denied)
        );
        assert!(!format!("{reference:?}").contains(&reference.handle));
    }
    #[test]
    fn malformed_and_oversized_tool_payloads_fail_before_use() {
        let mut p = proposal();
        p.arguments = serde_json::json!([1]);
        assert_eq!(p.validate(), Err(ModelError::InvalidRequest));
        p.arguments = serde_json::json!({"value":"x".repeat(16385)});
        assert_eq!(p.validate(), Err(ModelError::Exhausted));
        p.arguments = serde_json::json!({});
        for _ in 0..18 {
            p.arguments = serde_json::json!({"nested":p.arguments});
        }
        assert_eq!(p.validate(), Err(ModelError::Exhausted));
    }

    #[test]
    fn stream_budgets_and_rejected_events_cannot_advance_the_cursor() {
        let mut guard = StreamGuard::new("stream-1".into(), scope(), "review".into()).unwrap();
        let mut wrong = event(
            0,
            StreamPayload::Text {
                text: "first".into(),
            },
        );
        wrong.stream_id = "foreign".into();
        assert_eq!(guard.accept(&wrong, 1), Err(ModelError::InvalidRequest));
        wrong.stream_id = "stream-1".into();
        wrong.schema_version = 2;
        assert_eq!(guard.accept(&wrong, 1), Err(ModelError::InvalidRequest));
        wrong.schema_version = 1;
        assert!(guard.accept(&wrong, 1).is_ok());
        for sequence in 1..64 {
            assert!(
                guard
                    .accept(
                        &event(
                            sequence,
                            StreamPayload::Text {
                                text: "x".repeat(16384)
                            }
                        ),
                        1
                    )
                    .is_ok()
            );
        }
        assert_eq!(
            guard.accept(
                &event(
                    64,
                    StreamPayload::Text {
                        text: "x".repeat(16384)
                    }
                ),
                1
            ),
            Err(ModelError::Exhausted)
        );
        assert!(
            guard
                .accept(
                    &event(
                        64,
                        StreamPayload::Failed {
                            code: ModelError::Exhausted
                        }
                    ),
                    1
                )
                .is_ok()
        );
    }

    #[test]
    fn tool_arguments_are_not_debug_output_and_unknown_wire_fields_are_rejected() {
        let mut proposal = proposal();
        proposal.arguments = serde_json::json!({"sensitive":"fixture-private-value"});
        assert!(!format!("{proposal:?}").contains("fixture-private-value"));
        let mut wire = serde_json::to_value(&proposal).unwrap();
        wire["approve"] = serde_json::json!(true);
        assert!(serde_json::from_value::<ToolProposal>(wire).is_err());
    }
}
