//! A bounded unary trace for signed workers; native SDK sinks can receive text
//! incrementally. A failed trace records partial output and never permits replay.
use super::*;
use protocol::{StreamEvent, StreamGuard, StreamPayload};
pub const MAX_STREAM_RESULT_BYTES: usize = 1024 * 1024 - 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamResult {
    pub schema_version: u32,
    pub profile: String,
    pub provider: Provider,
    pub model: String,
    pub events: Vec<StreamEvent>,
}
impl StreamResult {
    pub fn validate(&self, scope: &Scope, profile: &str) -> Result<(), ModelError> {
        if self.schema_version != SCHEMA_VERSION
            || self.profile != profile
            || identifier(&self.profile).is_err()
            || self.model.is_empty()
            || self.model.len() > 256
            || self.model.chars().any(char::is_control)
            || self.events.is_empty()
            || self.events.len() > 4096
        {
            return Err(ModelError::InvalidRequest);
        }
        let mut guard = StreamGuard::new(
            self.events[0].stream_id.clone(),
            scope.clone(),
            self.profile.clone(),
        )?;
        for event in &self.events {
            if !matches!(
                event.payload,
                StreamPayload::Text { .. }
                    | StreamPayload::Completed {
                        continuation: None,
                        ..
                    }
                    | StreamPayload::Failed { .. }
            ) {
                return Err(ModelError::UnsupportedCapability);
            }
            guard.accept(event, 0)?;
        }
        if !matches!(
            self.events.last().map(|event| &event.payload),
            Some(StreamPayload::Completed { .. } | StreamPayload::Failed { .. })
        ) {
            return Err(ModelError::InvalidRequest);
        }
        if serde_json::to_vec(self)
            .map_err(|_| ModelError::InvalidRequest)?
            .len()
            > MAX_STREAM_RESULT_BYTES
        {
            return Err(ModelError::Exhausted);
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum StreamReply {
    Completed {
        result: StreamResult,
    },
    /// The operation ended with an explicit failed trace. Previously produced
    /// text is partial; no inference may be retried automatically.
    Failed {
        result: StreamResult,
        code: ModelError,
    },
    Rejected {
        code: ModelError,
    },
    UnknownEffect {
        code: ModelError,
    },
}
impl StreamReply {
    pub fn validate(&self, scope: &Scope, profile: &str) -> Result<(), ModelError> {
        match self {
            Self::Completed { result } => {
                result.validate(scope, profile)?;
                if !matches!(
                    result.events.last().map(|event| &event.payload),
                    Some(StreamPayload::Completed { .. })
                ) {
                    return Err(ModelError::InvalidRequest);
                }
            }
            Self::Failed { result, code } => {
                result.validate(scope, profile)?;
                if !matches!(result.events.last().map(|event|&event.payload),Some(StreamPayload::Failed {code:terminal}) if terminal==code)
                {
                    return Err(ModelError::InvalidRequest);
                }
            }
            Self::Rejected { .. } | Self::UnknownEffect { .. } => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn partial() -> (Scope, StreamResult) {
        (
            Scope {
                project: "p".into(),
                environment: "test".into(),
                application: "a".into(),
                tenant: "t".into(),
            },
            StreamResult {
                schema_version: 1,
                profile: "review".into(),
                provider: Provider::Ollama,
                model: "m".into(),
                events: vec![
                    StreamEvent {
                        schema_version: 1,
                        stream_id: "s".into(),
                        sequence: 0,
                        payload: StreamPayload::Text {
                            text: "partial".into(),
                        },
                    },
                    StreamEvent {
                        schema_version: 1,
                        stream_id: "s".into(),
                        sequence: 1,
                        payload: StreamPayload::Failed {
                            code: ModelError::Unavailable,
                        },
                    },
                ],
            },
        )
    }
    #[test]
    fn partial_failure_cannot_be_relabelled_as_completion_or_a_different_error() {
        let (scope, result) = partial();
        assert!(
            StreamReply::Failed {
                result: result.clone(),
                code: ModelError::Unavailable
            }
            .validate(&scope, "review")
            .is_ok()
        );
        assert_eq!(
            StreamReply::Completed {
                result: result.clone()
            }
            .validate(&scope, "review"),
            Err(ModelError::InvalidRequest)
        );
        assert_eq!(
            StreamReply::Failed {
                result,
                code: ModelError::Timeout
            }
            .validate(&scope, "review"),
            Err(ModelError::InvalidRequest)
        );
    }
    #[test]
    fn traces_reject_mixing_reordering_missing_terminals_and_appended_text() {
        let (scope, result) = partial();
        let mut changed = result.clone();
        changed.events[1].stream_id = "other".into();
        assert!(changed.validate(&scope, "review").is_err());
        let mut changed = result.clone();
        changed.events.swap(0, 1);
        assert!(changed.validate(&scope, "review").is_err());
        let mut changed = result.clone();
        changed.events.pop();
        assert!(changed.validate(&scope, "review").is_err());
        let mut changed = result.clone();
        let mut text = changed.events[0].clone();
        text.sequence = 2;
        changed.events.push(text);
        assert!(changed.validate(&scope, "review").is_err());
        assert!(result.validate(&scope, "foreign").is_err());
    }
}
