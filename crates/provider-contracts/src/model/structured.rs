use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StructuredOperation {
    Structured,
    LocalDecision,
    JevDecision,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructuredRequest {
    pub schema_version: u32,
    pub operation: StructuredOperation,
    pub profile: String,
    pub schema_binding: String,
    pub prompt: String,
    pub max_output_tokens: u32,
}
impl StructuredRequest {
    pub fn completion(&self) -> ChatRequest {
        ChatRequest {
            schema_version: self.schema_version,
            profile: self.profile.clone(),
            prompt: self.prompt.clone(),
            max_output_tokens: self.max_output_tokens,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterStructuredRequest {
    pub schema_version: u32,
    pub actor: String,
    pub scope: Scope,
    pub request: StructuredRequest,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructuredResult {
    pub schema_version: u32,
    pub profile: String,
    pub schema_binding: String,
    pub provider: Provider,
    pub model: String,
    pub value: serde_json::Value,
    pub usage: Usage,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum StructuredReply {
    Completed {
        result: StructuredResult,
    },
    Rejected {
        code: ModelError,
    },
    UnknownEffect {
        code: ModelError,
    },
    /// The provider completed, but its text failed the selected JSON contract.
    /// Do not reveal invalid text or automatically request another completion.
    InvalidOutput {
        usage: Usage,
    },
}
impl Profile {
    pub fn authorize_structured(
        &self,
        grant: &Grant,
        actor: &str,
        scope: &Scope,
        request: &StructuredRequest,
    ) -> Result<(), ModelError> {
        match (request.operation, self.provider) {
            (StructuredOperation::LocalDecision, Provider::Ollama)
            | (StructuredOperation::JevDecision, Provider::Jev) => {}
            (StructuredOperation::Structured, Provider::Ollama | Provider::OpenaiCompatible) => {}
            _ => return Err(ModelError::Denied),
        }
        identifier(&request.schema_binding).map_err(|_| ModelError::InvalidRequest)?;
        self.authorize_completion(
            grant,
            actor,
            scope,
            Capability::Structured,
            &request.completion(),
        )
    }
}
