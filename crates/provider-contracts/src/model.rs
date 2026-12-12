//! Versioned model DTOs. Rig and credentials stay inside the native adapter.
use crate::{SCHEMA_VERSION, Scope, identifier};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    Chat,
    Stream,
    Tools,
    Embeddings,
    Continuations,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Provider {
    Ollama,
    OpenaiCompatible,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecretReference {
    pub scope: Scope,
    pub name: String,
}

/// A deployment-owned endpoint name, never an arbitrary worker-supplied URL.
/// Its concrete URL and egress policy are validated by the native adapter.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub schema_version: u32,
    pub name: String,
    pub scope: Scope,
    pub provider: Provider,
    pub model: String,
    pub endpoint_binding: String,
    pub secret_reference: Option<SecretReference>,
    pub capabilities: BTreeSet<Capability>,
    pub max_output_tokens: u32,
    pub timeout_ms: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatRequest {
    pub schema_version: u32,
    pub profile: String,
    pub prompt: String,
    pub max_output_tokens: u32,
}

/// Signed carrier envelope. Workers cannot set these identity fields: the
/// carrier copies verified context and its private deployment scope binding.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterChatRequest {
    pub schema_version: u32,
    pub actor: String,
    pub scope: Scope,
    pub request: ChatRequest,
}

/// Constructed from verified caller context and deployment bindings, not JSON.
#[derive(Clone, Debug)]
pub struct Grant {
    pub actor: String,
    pub scope: Scope,
    pub profiles: BTreeSet<String>,
    pub capabilities: BTreeSet<Capability>,
    pub secret_handles: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModelError {
    Denied,
    InvalidRequest,
    InvalidProfile,
    UnsupportedCapability,
    Unavailable,
    Timeout,
    Cancelled,
    Exhausted,
}
impl std::fmt::Display for ModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "model operation rejected: {self:?}")
    }
}
impl std::error::Error for ModelError {}

impl Profile {
    pub fn validate(&self) -> Result<(), ModelError> {
        if self.schema_version != SCHEMA_VERSION
            || self.scope.validate().is_err()
            || identifier(&self.name).is_err()
            || identifier(&self.endpoint_binding).is_err()
            || self.model.is_empty()
            || self.model.len() > 256
            || self.model.chars().any(char::is_control)
            || self.capabilities.is_empty()
            || !(1..=32768).contains(&self.max_output_tokens)
            || !(100..=120000).contains(&self.timeout_ms)
        {
            return Err(ModelError::InvalidProfile);
        }
        if let Some(reference) = &self.secret_reference
            && (reference.scope != self.scope || identifier(&reference.name).is_err())
        {
            return Err(ModelError::InvalidProfile);
        }
        Ok(())
    }

    /// Always authorize before secret_reference lookup or any cache access. The
    /// caller owns identity expiry/revocation validation for this invocation.
    pub fn authorize(
        &self,
        grant: &Grant,
        actor: &str,
        scope: &Scope,
        capability: Capability,
    ) -> Result<(), ModelError> {
        if grant.actor != actor
            || grant.scope != *scope
            || self.scope != *scope
            || !grant.profiles.contains(&self.name)
            || !grant.capabilities.contains(&capability)
            || self
                .secret_reference
                .as_ref()
                .is_some_and(|reference| !grant.secret_handles.contains(&reference.name))
        {
            return Err(ModelError::Denied);
        }
        self.validate()?;
        if !self.capabilities.contains(&capability) {
            return Err(ModelError::UnsupportedCapability);
        }
        Ok(())
    }

    pub fn authorize_chat(
        &self,
        grant: &Grant,
        actor: &str,
        scope: &Scope,
        request: &ChatRequest,
    ) -> Result<(), ModelError> {
        self.authorize(grant, actor, scope, Capability::Chat)?;
        if request.schema_version != SCHEMA_VERSION
            || request.profile != self.name
            || request.prompt.is_empty()
            || request.prompt.len() > 65536
            || request.max_output_tokens == 0
            || request.max_output_tokens > self.max_output_tokens
        {
            return Err(ModelError::InvalidRequest);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatResult {
    pub schema_version: u32,
    pub profile: String,
    pub provider: Provider,
    pub model: String,
    pub text: String,
    pub response_id: Option<String>,
    pub usage: Usage,
}

/// An adapter must distinguish a known pre-dispatch rejection from an uncertain
/// model effect. Neither outcome authorizes a blind replay of an attempted call.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ChatReply {
    Completed { result: ChatResult },
    Rejected { code: ModelError },
    UnknownEffect { code: ModelError },
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Profile, Grant, ChatRequest) {
        let scope = Scope {
            project: "project".into(),
            environment: "dev".into(),
            application: "app".into(),
            tenant: "tenant".into(),
        };
        let profile = Profile {
            schema_version: 1,
            name: "review".into(),
            scope: scope.clone(),
            provider: Provider::OpenaiCompatible,
            model: "fixture-model".into(),
            endpoint_binding: "fixture".into(),
            secret_reference: Some(SecretReference {
                scope: scope.clone(),
                name: "model-token".into(),
            }),
            capabilities: BTreeSet::from([Capability::Chat]),
            max_output_tokens: 128,
            timeout_ms: 1000,
        };
        let grant = Grant {
            actor: "worker".into(),
            scope,
            profiles: BTreeSet::from(["review".into()]),
            capabilities: BTreeSet::from([Capability::Chat, Capability::Tools]),
            secret_handles: BTreeSet::from(["model-token".into()]),
        };
        let request = ChatRequest {
            schema_version: 1,
            profile: "review".into(),
            prompt: "Review this".into(),
            max_output_tokens: 64,
        };
        (profile, grant, request)
    }
    #[test]
    fn named_profile_authority_never_crosses_actor_scope_or_handle() {
        let (profile, mut grant, request) = fixture();
        assert!(
            profile
                .authorize_chat(&grant, "worker", &grant.scope, &request)
                .is_ok()
        );
        assert_eq!(
            profile.authorize_chat(&grant, "other", &grant.scope, &request),
            Err(ModelError::Denied)
        );
        grant.scope.tenant = "other".into();
        assert_eq!(
            profile.authorize_chat(&grant, "worker", &grant.scope, &request),
            Err(ModelError::Denied)
        );
        grant.scope = profile.scope.clone();
        grant.secret_handles.clear();
        assert_eq!(
            profile.authorize_chat(&grant, "worker", &grant.scope, &request),
            Err(ModelError::Denied)
        );
    }
    #[test]
    fn unsupported_features_and_worker_endpoint_injection_fail_closed() {
        let (profile, grant, mut request) = fixture();
        assert!(
            crate::non_secret("model.profile", &serde_json::to_value(&profile).unwrap()).is_ok()
        );
        assert_eq!(
            profile.authorize(&grant, "worker", &grant.scope, Capability::Tools),
            Err(ModelError::UnsupportedCapability)
        );
        request.max_output_tokens = 129;
        assert_eq!(
            profile.authorize_chat(&grant, "worker", &grant.scope, &request),
            Err(ModelError::InvalidRequest)
        );
        let mut wire = serde_json::to_value(&request).unwrap();
        wire["endpoint"] = serde_json::json!("http://169.254.169.254/");
        assert!(serde_json::from_value::<ChatRequest>(wire).is_err());
        let mut profile_wire = serde_json::to_value(&profile).unwrap();
        profile_wire["api_key"] = serde_json::json!("canary-not-a-real-key");
        assert!(serde_json::from_value::<Profile>(profile_wire).is_err());
    }
}
