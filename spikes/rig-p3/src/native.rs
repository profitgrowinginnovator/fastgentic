//! Real Rig calls with neutral authority/results and a deployment-owned endpoint.
//! Service authentication, signed-worker routing and packaging remain pending.
use crate::native_transport::BoundedTransport;
use fastgentic_provider_contracts::{
    Scope,
    model::{
        Capability, ChatRequest, ChatResult, Grant, ModelError, Profile, Provider, SecretReference,
        Usage,
    },
};
use rig_core::{
    completion::{AssistantContent, CompletionRequest, message::StopReason},
    providers::{ollama::OllamaConfig, openai::OpenAIConfig},
};
use rig_reqwest::reqwest::{Client, Url, redirect, retry};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::{collections::BTreeSet, net::IpAddr, time::Duration};

/// Constructed only from trusted deployment settings, never worker request JSON.
#[derive(Clone, Debug)]
pub struct Endpoint {
    name: String,
    url: Url,
}
impl Endpoint {
    pub(crate) fn url(&self) -> &Url {
        &self.url
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub fn new(
        name: &str,
        url: &str,
        allowed: &BTreeSet<String>,
        local_http: bool,
    ) -> Result<Self, ModelError> {
        if url.len() > 4096 {
            return Err(ModelError::InvalidProfile);
        }
        let parsed = Url::parse(url).map_err(|_| ModelError::InvalidProfile)?;
        let host = parsed.host_str().ok_or(ModelError::InvalidProfile)?;
        let authority = format!(
            "{}://{}:{}",
            parsed.scheme(),
            host,
            parsed
                .port_or_known_default()
                .ok_or(ModelError::InvalidProfile)?
        );
        let loopback = host
            .trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
        if fastgentic_provider_contracts::identifier(name).is_err()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || !allowed.contains(&authority)
            || !(parsed.scheme() == "https" || parsed.scheme() == "http" && local_http && loopback)
        {
            return Err(ModelError::InvalidProfile);
        }
        Ok(Self {
            name: name.into(),
            url: parsed,
        })
    }
}

/// The resolver is native/internal. Raw credentials never enter a worker DTO.
pub async fn chat(
    profile: &Profile,
    grant: &Grant,
    actor: &str,
    scope: &Scope,
    request: &ChatRequest,
    endpoint: &Endpoint,
    resolve: impl FnOnce(&SecretReference) -> Result<String, ModelError>,
) -> Result<ChatResult, ModelError> {
    chat_async(
        profile,
        grant,
        actor,
        scope,
        request,
        endpoint,
        |reference| std::future::ready(resolve(&reference)),
    )
    .await
}

/// Async native resolution permits the existing signed SQL/Vault path without
/// blocking an executor or placing database/key-provider clients in WASM.
pub async fn chat_async<F, Fut>(
    profile: &Profile,
    grant: &Grant,
    actor: &str,
    scope: &Scope,
    request: &ChatRequest,
    endpoint: &Endpoint,
    resolve: F,
) -> Result<ChatResult, ModelError>
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    let deadline =
        tokio::time::Instant::now() + Duration::from_millis(u64::from(profile.timeout_ms));
    chat_before(
        profile,
        (grant, actor, scope),
        request,
        endpoint,
        resolve,
        deadline,
    )
    .await
}

pub(crate) async fn chat_before<F, Fut>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &ChatRequest,
    endpoint: &Endpoint,
    resolve: F,
    deadline: tokio::time::Instant,
) -> Result<ChatResult, ModelError>
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    chat_before_tracked(
        profile, authority, request, endpoint, resolve, deadline, None,
    )
    .await
}

pub(crate) async fn chat_before_tracked<F, Fut>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &ChatRequest,
    endpoint: &Endpoint,
    resolve: F,
    deadline: tokio::time::Instant,
    attempted: Option<Arc<AtomicBool>>,
) -> Result<ChatResult, ModelError>
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    completion_before_tracked(
        profile,
        (authority.0, authority.1, authority.2, Capability::Chat),
        request,
        endpoint,
        resolve,
        deadline,
        attempted,
    )
    .await
}

pub(crate) async fn completion_before_tracked<F, Fut>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope, Capability),
    request: &ChatRequest,
    endpoint: &Endpoint,
    resolve: F,
    deadline: tokio::time::Instant,
    attempted: Option<Arc<AtomicBool>>,
) -> Result<ChatResult, ModelError>
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    let (grant, actor, scope, capability) = authority;
    profile.authorize_completion(grant, actor, scope, capability, request)?;
    if tokio::time::Instant::now() >= deadline {
        return Err(ModelError::Timeout);
    }
    if endpoint.name != profile.endpoint_binding {
        return Err(ModelError::InvalidProfile);
    }
    let secret = zeroize::Zeroizing::new(match &profile.secret_reference {
        Some(reference) => tokio::time::timeout_at(deadline, resolve(reference.clone()))
            .await
            .map_err(|_| ModelError::Timeout)??,
        None => String::new(),
    });
    if secret.len() > 4096 || secret.chars().any(char::is_control) {
        return Err(ModelError::InvalidProfile);
    }
    if profile.secret_reference.is_some() && secret.is_empty() {
        return Err(ModelError::Unavailable);
    }
    if tokio::time::Instant::now() >= deadline {
        return Err(ModelError::Timeout);
    }
    let (model, exceeded) = connect(profile, endpoint, &secret, attempted)?;
    let response = tokio::time::timeout_at(
        deadline,
        model.call(
            CompletionRequest::new(&request.prompt)
                .max_tokens(u64::from(request.max_output_tokens)),
        ),
    )
    .await
    .map_err(|_| ModelError::Timeout)?
    .map_err(|_| {
        if exceeded.load(Ordering::SeqCst) {
            ModelError::Exhausted
        } else {
            ModelError::Unavailable
        }
    })?;
    match response.stop() {
        StopReason::Stop => {}
        StopReason::Length => return Err(ModelError::Exhausted),
        StopReason::ToolUse => return Err(ModelError::UnsupportedCapability),
        _ => return Err(ModelError::Unavailable),
    }
    if response.choice.iter().any(|content| {
        matches!(
            content,
            AssistantContent::Image(_) | AssistantContent::Opaque(_)
        )
    }) {
        return Err(ModelError::UnsupportedCapability);
    }
    let text = response.text();
    if text.len() > 65536
        || response
            .origin
            .response_id
            .as_ref()
            .is_some_and(|id| id.len() > 256)
    {
        return Err(ModelError::Exhausted);
    }
    if !secret.is_empty()
        && (text.contains(secret.as_str())
            || decoded_json_contains_secret(&text, &secret)
            || response
                .origin
                .response_id
                .as_ref()
                .is_some_and(|id| id.contains(secret.as_str())))
    {
        return Err(ModelError::Unavailable);
    }
    Ok(ChatResult {
        schema_version: 1,
        profile: profile.name.clone(),
        provider: profile.provider,
        model: profile.model.clone(),
        text,
        response_id: response.origin.response_id.clone(),
        usage: Usage {
            input_tokens: response.usage.input_tokens,
            output_tokens: response.usage.output_tokens,
        },
    })
}

/// Shared fixed endpoint/HTTP policy for real Rig operations; no retries or redirects.
pub(crate) fn connect(
    profile: &Profile,
    endpoint: &Endpoint,
    secret: &str,
    attempted: Option<Arc<AtomicBool>>,
) -> Result<
    (
        rig_core::Model<rig_core::providers::openai::wire::Chat>,
        Arc<AtomicBool>,
    ),
    ModelError,
> {
    let (transport, exceeded) = transport(profile, endpoint, attempted)?;
    let model = match profile.provider {
        Provider::Jev => return Err(ModelError::UnsupportedCapability),
        Provider::OpenaiCompatible => {
            let mut config = OpenAIConfig::new(secret.to_owned());
            config.auth = rig_core::providers::openai::wire::Auth::OptionalBearer;
            config.base_url = endpoint.url.to_string();
            config.connect(transport).chat(&profile.model)
        }
        Provider::Ollama => OllamaConfig::new()
            .with_base_url(endpoint.url.as_str())
            .with_api_key(secret.to_owned())
            .connect(transport)
            .completion(&profile.model),
    };
    Ok((model, exceeded))
}

pub(crate) fn transport(
    profile: &Profile,
    endpoint: &Endpoint,
    attempted: Option<Arc<AtomicBool>>,
) -> Result<(BoundedTransport, Arc<AtomicBool>), ModelError> {
    if endpoint.name != profile.endpoint_binding {
        return Err(ModelError::InvalidProfile);
    }
    let duration = Duration::from_millis(u64::from(profile.timeout_ms));
    let http = Client::builder()
        .no_proxy()
        .redirect(redirect::Policy::none())
        .retry(retry::never())
        .connect_timeout(duration.min(Duration::from_secs(10)))
        .build()
        .map_err(|_| ModelError::Unavailable)?;
    let exceeded = Arc::new(AtomicBool::new(false));
    let transport = BoundedTransport {
        client: http,
        exceeded: exceeded.clone(),
        attempted,
    };
    Ok((transport, exceeded))
}

// Structured consumers decode JSON a second time after Rig decodes the wire.
// Check that representation while the operation's credential is still in scope;
// never retain another credential copy or return an escaped echo to a caller.
pub(crate) fn decoded_json_contains_secret(text: &str, secret: &str) -> bool {
    let Ok(value) = rig_core::serde_json::from_str::<rig_core::serde_json::Value>(text) else {
        return false;
    };
    let mut pending = vec![&value];
    let mut budget = 4096usize;
    while let Some(value) = pending.pop() {
        if budget == 0 {
            return true;
        }
        budget -= 1;
        match value {
            rig_core::serde_json::Value::String(text) if text.contains(secret) => return true,
            rig_core::serde_json::Value::Object(values) => {
                if values.keys().any(|key| key.contains(secret)) {
                    return true;
                }
                pending.extend(values.values());
            }
            rig_core::serde_json::Value::Array(values) => pending.extend(values),
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoint_policy_rejects_injection_and_unapproved_plaintext_routes() {
        let allowed = BTreeSet::from([
            "https://model.example.test:443".into(),
            "http://127.0.0.1:8123".into(),
            "http://evil.test:80".into(),
        ]);
        assert!(Endpoint::new("fixture", "https://model.example.test/v1", &allowed, false).is_ok());
        assert!(Endpoint::new("fixture", "http://127.0.0.1:8123/v1", &allowed, true).is_ok());
        for url in [
            "https://user@model.example.test/v1",
            "https://model.example.test/v1?key=secret",
            "https://model.example.test/v1#secret",
            "https://model.example.test.evil/v1",
            "http://evil.test/v1",
            "http://127.0.0.1:8123/v1",
        ] {
            assert!(
                Endpoint::new("fixture", url, &allowed, false).is_err(),
                "{url}"
            );
        }
        assert!(Endpoint::new("fixture", "http://evil.test/v1", &allowed, true).is_err());
    }
}
