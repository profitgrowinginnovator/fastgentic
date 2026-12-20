//! Tool calls are proposals. Model results never confer execution authority.
use super::protocol::{ContinuationReference, ToolProposal};
use super::*;
use serde_json::Value;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolOperation {
    Tools,
    LocalTools,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolResult {
    pub call_id: String,
    pub name: String,
    pub output: Value,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolRequest {
    pub schema_version: u32,
    pub operation: ToolOperation,
    pub profile: String,
    pub prompt: String,
    pub max_output_tokens: u32,
    pub tools: BTreeSet<String>,
    pub continuation: Option<ContinuationReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_binding: Option<String>,
    #[serde(default)]
    pub results: Vec<ToolResult>,
}
impl std::fmt::Debug for ToolRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ToolRequest([redacted])")
    }
}
impl std::fmt::Debug for ToolResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ToolResult([redacted])")
    }
}
impl ToolRequest {
    pub fn validate(&self) -> Result<(), ModelError> {
        if self.schema_version != SCHEMA_VERSION
            || identifier(&self.profile).is_err()
            || self.prompt.trim().is_empty()
            || self.prompt.len() > 32768
            || !(1..=32768).contains(&self.max_output_tokens)
            || self.tools.is_empty() && self.continuation.is_some()
            || self.tools.len() > 8
            || self.tools.iter().any(|name| identifier(name).is_err())
            || self.results.len() > 4
            || self.continuation.is_none() && !self.results.is_empty()
            || self
                .schema_binding
                .as_ref()
                .is_some_and(|name| identifier(name).is_err())
        {
            return Err(ModelError::InvalidRequest);
        }
        let mut calls = BTreeSet::new();
        for result in &self.results {
            protocol::bounded_json(&result.output)?;
            if result.call_id.is_empty()
                || result.call_id.len() > 256
                || result.call_id.chars().any(char::is_control)
                || !calls.insert(&result.call_id)
                || !self.tools.contains(&result.name)
                || serde_json::to_vec(&result.output)
                    .map_err(|_| ModelError::InvalidRequest)?
                    .len()
                    > 8192
            {
                return Err(ModelError::InvalidRequest);
            }
        }
        if serde_json::to_vec(self)
            .map_err(|_| ModelError::InvalidRequest)?
            .len()
            > 65536
        {
            return Err(ModelError::Exhausted);
        }
        Ok(())
    }
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolResponse {
    pub schema_version: u32,
    pub profile: String,
    pub scope: Scope,
    pub provider: Provider,
    pub model: String,
    pub text: String,
    pub proposals: Vec<ToolProposal>,
    pub usage: Usage,
    pub continuation: ContinuationReference,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_binding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ToolReply {
    Proposed { result: Box<ToolResponse> },
    Completed { result: Box<ToolResponse> },
    Rejected { code: ModelError },
    UnknownEffect { code: ModelError },
    InvalidOutput { usage: Usage },
}
impl std::fmt::Debug for ToolReply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ToolReply([redacted])")
    }
}
impl Profile {
    pub fn authorize_tools(
        &self,
        grant: &Grant,
        actor: &str,
        scope: &Scope,
        request: &ToolRequest,
    ) -> Result<(), ModelError> {
        if request.operation == ToolOperation::LocalTools && self.provider != Provider::Ollama {
            return Err(ModelError::Denied);
        }
        self.authorize(grant, actor, scope, Capability::Tools)?;
        self.authorize(grant, actor, scope, Capability::Continuations)?;
        if request.schema_binding.is_some() {
            self.authorize(grant, actor, scope, Capability::Structured)?;
        }
        request.validate()?;
        if request.profile != self.name || request.max_output_tokens > self.max_output_tokens {
            return Err(ModelError::InvalidRequest);
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterToolRequest {
    pub schema_version: u32,
    pub actor: String,
    pub scope: Scope,
    pub request: ToolRequest,
}
impl ToolReply {
    pub fn validate(
        &self,
        scope: &Scope,
        request: &ToolRequest,
        now_unix_ms: u64,
    ) -> Result<(), ModelError> {
        let (result, proposed) = match self {
            Self::Proposed { result } => (result, true),
            Self::Completed { result } => (result, false),
            _ => return Ok(()),
        };
        if result.schema_version != 1
            || result.profile != request.profile
            || result.scope != *scope
            || result.model.is_empty()
            || result.model.len() > 256
            || result.model.chars().any(char::is_control)
            || result.text.len() > 65536
            || result.proposals.len() > 4
            || proposed == result.proposals.is_empty()
            || result.schema_binding != request.schema_binding
            || proposed && result.value.is_some()
            || !proposed && request.schema_binding.is_some() != result.value.is_some()
        {
            return Err(ModelError::InvalidRequest);
        }
        if !proposed
            && (result.text.trim().is_empty()
                || result.value.as_ref().is_some_and(|value| {
                    serde_json::from_str::<Value>(&result.text).ok().as_ref() != Some(value)
                }))
        {
            return Err(ModelError::InvalidRequest);
        }
        result
            .continuation
            .validate_binding(scope, &request.profile, now_unix_ms)?;
        let mut ids = BTreeSet::new();
        for proposal in &result.proposals {
            proposal.validate()?;
            if !request.tools.contains(&proposal.name) || !ids.insert(&proposal.call_id) {
                return Err(ModelError::Denied);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request() -> ToolRequest {
        ToolRequest {
            schema_version: 1,
            operation: ToolOperation::Tools,
            profile: "review".into(),
            prompt: "private business prompt".into(),
            max_output_tokens: 128,
            tools: ["lookup".into()].into(),
            continuation: None,
            schema_binding: None,
            results: vec![],
        }
    }

    fn scope() -> Scope {
        Scope {
            project: "p".into(),
            environment: "test".into(),
            application: "a".into(),
            tenant: "t".into(),
        }
    }

    #[test]
    fn tool_wire_rejects_worker_authority_and_unbound_or_duplicate_results() {
        let mut request = request();
        assert!(request.validate().is_ok());
        let mut wire = serde_json::to_value(&request).unwrap();
        wire["endpoint"] = json!("http://169.254.169.254/");
        assert!(serde_json::from_value::<ToolRequest>(wire).is_err());
        request.results.push(ToolResult {
            call_id: "one".into(),
            name: "lookup".into(),
            output: json!({"private": "result"}),
        });
        assert_eq!(request.validate(), Err(ModelError::InvalidRequest));
        request.continuation = Some(ContinuationReference {
            schema_version: 1,
            handle: "a".repeat(64),
            scope: scope(),
            profile: "review".into(),
            expires_unix_ms: 100,
        });
        assert!(request.validate().is_ok());
        request.results.push(request.results[0].clone());
        assert_eq!(request.validate(), Err(ModelError::InvalidRequest));
        assert!(!format!("{request:?}").contains("business"));
        assert!(!format!("{:?}", request.results[0]).contains("private"));
    }

    #[test]
    fn tool_reply_checks_full_scope_proposals_expiry_and_final_json_agreement() {
        let request = request();
        let mut result = ToolResponse {
            schema_version: 1,
            profile: request.profile.clone(),
            scope: scope(),
            provider: Provider::Ollama,
            model: "model".into(),
            text: String::new(),
            proposals: vec![ToolProposal {
                schema_version: 1,
                call_id: "one".into(),
                name: "lookup".into(),
                arguments: json!({}),
            }],
            usage: Usage {
                input_tokens: Some(1),
                output_tokens: Some(2),
            },
            continuation: ContinuationReference {
                schema_version: 1,
                handle: "b".repeat(64),
                scope: scope(),
                profile: "review".into(),
                expires_unix_ms: 100,
            },
            schema_binding: None,
            value: None,
        };
        let reply = |result: ToolResponse| ToolReply::Proposed {
            result: Box::new(result),
        };
        assert!(
            reply(result.clone())
                .validate(&scope(), &request, 99)
                .is_ok()
        );
        let mut without_tools = request.clone();
        without_tools.tools.clear();
        assert!(without_tools.validate().is_ok());
        assert!(
            reply(result.clone())
                .validate(&scope(), &without_tools, 99)
                .is_err()
        );
        without_tools.continuation = Some(result.continuation.clone());
        assert_eq!(without_tools.validate(), Err(ModelError::InvalidRequest));
        assert!(
            reply(result.clone())
                .validate(&scope(), &request, 100)
                .is_err()
        );
        result.scope.application = "foreign".into();
        assert!(
            reply(result.clone())
                .validate(&scope(), &request, 1)
                .is_err()
        );
        result.scope = scope();
        result.proposals[0].name = "unregistered".into();
        assert!(
            reply(result.clone())
                .validate(&scope(), &request, 1)
                .is_err()
        );
        result.proposals.clear();
        result.text = "{\"decision\":\"no\"}".into();
        result.schema_binding = Some("decision".into());
        result.value = Some(json!({"decision":"yes"}));
        let mut structured = request;
        structured.schema_binding = Some("decision".into());
        assert!(
            ToolReply::Completed {
                result: Box::new(result)
            }
            .validate(&scope(), &structured, 1)
            .is_err()
        );
    }
}
