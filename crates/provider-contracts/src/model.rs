//! Versioned model DTOs. Rig and credentials stay inside the native adapter.
pub mod bindings;
pub mod decision;
mod embeddings;
pub mod protocol;
mod streamed;
mod structured;
mod tools;
use crate::{SCHEMA_VERSION, Scope, identifier};
pub use embeddings::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub use streamed::*;
pub use structured::*;
pub use tools::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    Chat,
    Structured,
    Stream,
    Tools,
    Embeddings,
    Continuations,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Provider {
    Jev,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedding: Option<EmbeddingSettings>,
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

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StreamOperation {
    Stream,
}

/// Separate wire operation; it can never be mistaken for a nonstreaming chat.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamRequest {
    pub schema_version: u32,
    pub operation: StreamOperation,
    pub profile: String,
    pub prompt: String,
    pub max_output_tokens: u32,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterStreamRequest {
    pub schema_version: u32,
    pub actor: String,
    pub scope: Scope,
    pub request: StreamRequest,
}

/// Discovery is metadata-only: it must not resolve a credential or call a model.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DiscoveryOperation {
    Discover,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiscoveryRequest {
    pub schema_version: u32,
    pub operation: DiscoveryOperation,
    pub profile: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterDiscoveryRequest {
    pub schema_version: u32,
    pub actor: String,
    pub scope: Scope,
    /// Derived by the signed carrier from this invocation's verified scopes.
    /// The native service intersects these with its own deployment ceiling.
    pub capabilities: BTreeSet<Capability>,
    pub request: DiscoveryRequest,
}

/// `available` is the intersection of deployment declaration, caller grants and
/// this route's implemented modes. It is not proof of live vendor qualification.
/// Endpoint URLs, secret references and opaque provider internals are omitted.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiscoveryResult {
    pub schema_version: u32,
    pub profile: String,
    pub provider: Provider,
    pub model: String,
    pub declared: BTreeSet<Capability>,
    pub available: BTreeSet<Capability>,
    pub max_output_tokens: u32,
    pub timeout_ms: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum DiscoveryReply {
    Discovered { result: DiscoveryResult },
    Rejected { code: ModelError },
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
        if self.provider == Provider::Jev
            && (self.capabilities != BTreeSet::from([Capability::Structured])
                || self.secret_reference.is_none())
        {
            return Err(ModelError::InvalidProfile);
        }
        if let Some(reference) = &self.secret_reference
            && (reference.scope != self.scope || identifier(&reference.name).is_err())
        {
            return Err(ModelError::InvalidProfile);
        }
        if let Some(settings) = &self.embedding {
            settings
                .validate()
                .map_err(|_| ModelError::InvalidProfile)?;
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
        self.authorize_selection(grant, actor, scope)?;
        if !grant.capabilities.contains(&capability) {
            return Err(ModelError::Denied);
        }
        if !self.capabilities.contains(&capability) {
            return Err(ModelError::UnsupportedCapability);
        }
        Ok(())
    }

    /// Selecting or discovering a profile does not grant inference authority.
    pub fn authorize_selection(
        &self,
        grant: &Grant,
        actor: &str,
        scope: &Scope,
    ) -> Result<(), ModelError> {
        if grant.actor != actor
            || grant.scope != *scope
            || self.scope != *scope
            || !grant.profiles.contains(&self.name)
            || self
                .secret_reference
                .as_ref()
                .is_some_and(|reference| !grant.secret_handles.contains(&reference.name))
        {
            return Err(ModelError::Denied);
        }
        self.validate()?;
        Ok(())
    }

    pub fn discover(
        &self,
        grant: &Grant,
        actor: &str,
        scope: &Scope,
        request: &DiscoveryRequest,
        implemented: &BTreeSet<Capability>,
    ) -> Result<DiscoveryResult, ModelError> {
        self.authorize_selection(grant, actor, scope)?;
        if request.schema_version != SCHEMA_VERSION || request.profile != self.name {
            return Err(ModelError::InvalidRequest);
        }
        Ok(DiscoveryResult {
            schema_version: SCHEMA_VERSION,
            profile: self.name.clone(),
            provider: self.provider,
            model: self.model.clone(),
            declared: self.capabilities.clone(),
            available: self
                .capabilities
                .intersection(&grant.capabilities)
                .filter(|mode| implemented.contains(mode))
                .copied()
                .collect(),
            max_output_tokens: self.max_output_tokens,
            timeout_ms: self.timeout_ms,
        })
    }

    pub fn authorize_chat(
        &self,
        grant: &Grant,
        actor: &str,
        scope: &Scope,
        request: &ChatRequest,
    ) -> Result<(), ModelError> {
        self.authorize_completion(grant, actor, scope, Capability::Chat, request)
    }

    /// Native completion primitives shared by chat and schema-validated output.
    /// The operation's signed scope remains mandatory; no chat grant is added.
    pub fn authorize_completion(
        &self,
        grant: &Grant,
        actor: &str,
        scope: &Scope,
        capability: Capability,
        request: &ChatRequest,
    ) -> Result<(), ModelError> {
        if !matches!(capability, Capability::Chat | Capability::Structured) {
            return Err(ModelError::UnsupportedCapability);
        }
        self.authorize(grant, actor, scope, capability)?;
        self.validate_input(
            request.schema_version,
            &request.profile,
            &request.prompt,
            request.max_output_tokens,
        )
    }

    pub fn authorize_stream(
        &self,
        grant: &Grant,
        actor: &str,
        scope: &Scope,
        request: &StreamRequest,
    ) -> Result<(), ModelError> {
        self.authorize(grant, actor, scope, Capability::Stream)?;
        self.validate_input(
            request.schema_version,
            &request.profile,
            &request.prompt,
            request.max_output_tokens,
        )
    }

    fn validate_input(
        &self,
        schema_version: u32,
        profile: &str,
        prompt: &str,
        max_output_tokens: u32,
    ) -> Result<(), ModelError> {
        if schema_version != SCHEMA_VERSION
            || profile != self.name
            || prompt.is_empty()
            || prompt.len() > 65536
            || max_output_tokens == 0
            || max_output_tokens > self.max_output_tokens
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
            embedding: None,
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
    fn structured_permission_is_independent_of_chat_and_schema_ids_are_bounded() {
        let (mut profile, mut grant, chat) = fixture();
        let mut request = StructuredRequest {
            schema_version: 1,
            operation: StructuredOperation::Structured,
            profile: chat.profile.clone(),
            schema_binding: "approval".into(),
            prompt: chat.prompt.clone(),
            max_output_tokens: chat.max_output_tokens,
        };
        assert_eq!(
            profile.authorize_structured(&grant, "worker", &grant.scope, &request),
            Err(ModelError::Denied)
        );
        profile.capabilities = [Capability::Structured].into();
        grant.capabilities = [Capability::Structured].into();
        assert!(
            profile
                .authorize_structured(&grant, "worker", &grant.scope, &request)
                .is_ok()
        );
        assert_eq!(
            profile.authorize_chat(&grant, "worker", &grant.scope, &chat),
            Err(ModelError::Denied)
        );
        request.schema_binding = "../unapproved".into();
        assert_eq!(
            profile.authorize_structured(&grant, "worker", &grant.scope, &request),
            Err(ModelError::InvalidRequest)
        );
        request.schema_binding = "approval".into();
        request.schema_version = 2;
        assert_eq!(
            profile.authorize_structured(&grant, "worker", &grant.scope, &request),
            Err(ModelError::InvalidRequest)
        );
    }
    #[test]
    fn existing_profile_json_needs_no_embedding_settings() {
        let (profile, _, _) = fixture();
        let encoded = serde_json::to_value(&profile).unwrap();
        assert!(encoded.get("embedding").is_none());
        assert_eq!(serde_json::from_value::<Profile>(encoded).unwrap(), profile);
        assert_eq!(
            profile.embedding_identity(),
            Err(ModelError::UnsupportedCapability)
        );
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

    #[test]
    fn discovery_distinguishes_declarations_from_authorized_implemented_modes() {
        let (mut profile, mut grant, _) = fixture();
        profile
            .capabilities
            .extend([Capability::Tools, Capability::Stream]);
        let request = DiscoveryRequest {
            schema_version: 1,
            operation: DiscoveryOperation::Discover,
            profile: profile.name.clone(),
        };
        let implemented = BTreeSet::from([Capability::Chat]);
        let result = profile
            .discover(&grant, "worker", &grant.scope, &request, &implemented)
            .unwrap();
        assert_eq!(result.declared.len(), 3);
        assert_eq!(result.available, implemented);
        let wire = serde_json::to_string(&result).unwrap();
        assert!(!wire.contains("model-token"));
        assert!(!wire.contains("secret_reference"));
        assert!(!wire.contains("endpoint"));
        grant.capabilities.clear();
        assert!(
            profile
                .discover(&grant, "worker", &grant.scope, &request, &implemented)
                .unwrap()
                .available
                .is_empty()
        );
        grant.secret_handles.clear();
        assert_eq!(
            profile.discover(&grant, "worker", &grant.scope, &request, &implemented),
            Err(ModelError::Denied)
        );
    }

    #[test]
    fn discovery_rejects_foreign_identity_schema_and_injected_fields() {
        let (profile, grant, _) = fixture();
        let mut request = DiscoveryRequest {
            schema_version: 1,
            operation: DiscoveryOperation::Discover,
            profile: profile.name.clone(),
        };
        assert_eq!(
            profile.discover(&grant, "other", &grant.scope, &request, &BTreeSet::new()),
            Err(ModelError::Denied)
        );
        let mut scope = grant.scope.clone();
        scope.application = "other".into();
        assert_eq!(
            profile.discover(&grant, "worker", &scope, &request, &BTreeSet::new()),
            Err(ModelError::Denied)
        );
        request.schema_version = 2;
        assert_eq!(
            profile.discover(&grant, "worker", &grant.scope, &request, &BTreeSet::new()),
            Err(ModelError::InvalidRequest)
        );
        let mut wire = serde_json::to_value(&request).unwrap();
        wire["endpoint"] = serde_json::json!("http://169.254.169.254/");
        assert!(serde_json::from_value::<DiscoveryRequest>(wire).is_err());
    }
}
