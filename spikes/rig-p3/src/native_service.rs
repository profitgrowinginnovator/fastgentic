//! Authenticated loopback boundary for the real Rig adapter experiment.
//! One private token binds one verified actor and full scope; neither identity
//! nor an endpoint can be supplied in the caller's model request.
use crate::native::{Endpoint, chat_before};
use fastgentic_provider_contracts::model::{
    AdapterChatRequest, AdapterDiscoveryRequest, AdapterStreamRequest, Capability, ChatReply,
    ChatRequest, DiscoveryReply, Grant, ModelError, Profile, Provider, SecretReference,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

const REQUEST_LIMIT: usize = 70 * 1024;
const REPLY_LIMIT: usize = 1024 * 1024;

/// Constructed by native deployment code, never deserialized from worker input.
/// The service token is distinct from the model credential and signing keys.
pub struct Binding {
    pub profile: Profile,
    pub grant: Grant,
    pub endpoint: Endpoint,
    pub token: [u8; 64],
}

/// Trusted operator registry. Profiles select a name, never a URL or authority.
/// Workers cannot construct or modify this registry through model requests.
struct EndpointPolicy {
    provider: Provider,
    handles: BTreeSet<String>,
    allow_anonymous: bool,
}
pub struct RegisteredEndpoint {
    endpoint: Endpoint,
    policy: Option<EndpointPolicy>,
}
impl RegisteredEndpoint {
    pub fn new(
        endpoint: Endpoint,
        provider: Provider,
        handles: BTreeSet<String>,
        allow_anonymous: bool,
    ) -> Result<Self, ModelError> {
        if handles.len() > 16
            || handles
                .iter()
                .any(|name| fastgentic_provider_contracts::identifier(name).is_err())
            || (handles.is_empty() && !allow_anonymous)
        {
            return Err(ModelError::InvalidProfile);
        }
        Ok(Self {
            endpoint,
            policy: Some(EndpointPolicy {
                provider,
                handles,
                allow_anonymous,
            }),
        })
    }
}
pub struct EndpointRegistry(BTreeMap<String, RegisteredEndpoint>);
impl EndpointRegistry {
    /// Compatibility for an existing single operator-bound destination only.
    pub fn new(mut endpoints: Vec<Endpoint>) -> Result<Self, ModelError> {
        if endpoints.len() != 1 {
            return Err(ModelError::InvalidProfile);
        }
        Self::with_bindings(vec![RegisteredEndpoint {
            endpoint: endpoints.pop().unwrap(),
            policy: None,
        }])
    }
    pub fn with_bindings(endpoints: Vec<RegisteredEndpoint>) -> Result<Self, ModelError> {
        if endpoints.is_empty() || endpoints.len() > 16 {
            return Err(ModelError::InvalidProfile);
        }
        let mut registry = BTreeMap::new();
        for endpoint in endpoints {
            if registry
                .insert(endpoint.endpoint.name().to_owned(), endpoint)
                .is_some()
            {
                return Err(ModelError::InvalidProfile);
            }
        }
        Ok(Self(registry))
    }
    pub fn select(&self, profile: &Profile) -> Result<&Endpoint, ModelError> {
        let registered = self
            .0
            .get(&profile.endpoint_binding)
            .ok_or(ModelError::InvalidProfile)?;
        if let Some(policy) = &registered.policy
            && (profile.provider != policy.provider
                || match &profile.secret_reference {
                    Some(reference) => !policy.handles.contains(&reference.name),
                    None => !policy.allow_anonymous,
                })
        {
            return Err(ModelError::Denied);
        }
        Ok(&registered.endpoint)
    }
}

fn authenticates(expected: &[u8; 64], actual: &[u8; 64]) -> bool {
    expected
        .iter()
        .zip(actual)
        .fold(0u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

async fn request(stream: &mut TcpStream) -> std::io::Result<([u8; 64], Vec<u8>)> {
    let mut token = [0; 64];
    stream.read_exact(&mut token).await?;
    let size = stream.read_u32().await? as usize;
    if size > REQUEST_LIMIT {
        return Err(std::io::Error::other(
            "model request exceeds its byte budget",
        ));
    }
    let mut bytes = vec![0; size];
    stream.read_exact(&mut bytes).await?;
    Ok((token, bytes))
}

/// Same authenticated, bounded chat wire with a trusted native backend. The
/// deployment profile remains an authorization/budget ceiling, not a fallback.
#[derive(Clone, Debug)]
pub enum BackendRequest {
    Tools(fastgentic_provider_contracts::model::ToolRequest),
    Embedding(fastgentic_provider_contracts::model::EmbeddingRequest),
    Chat(ChatRequest),
    Stream(fastgentic_provider_contracts::model::StreamRequest),
    Structured(fastgentic_provider_contracts::model::StructuredRequest),
}
#[derive(rig_core::serde::Serialize)]
#[serde(crate = "rig_core::serde", untagged)]
pub enum BackendReply {
    Tools(fastgentic_provider_contracts::model::ToolReply),
    Embedding(fastgentic_provider_contracts::model::EmbeddingReply),
    Chat(ChatReply),
    Stream(fastgentic_provider_contracts::model::StreamReply),
    Structured(fastgentic_provider_contracts::model::StructuredReply),
}

/// Trusted, startup-compiled operation registries; never taken from worker JSON.
pub struct Operations<'a> {
    pub schemas: &'a crate::structured::Registry,
    pub tools: Option<(&'a crate::tools::Registry, &'a crate::continuations::Store)>,
}
pub async fn serve_one_backend<F, Reply>(
    stream: TcpStream,
    binding: &Binding,
    execute: F,
) -> std::io::Result<()>
where
    F: FnOnce(ChatRequest) -> Reply,
    Reply: Future<Output = ChatReply>,
{
    let schemas = crate::structured::Registry::new(BTreeMap::new())
        .map_err(|_| std::io::Error::other("invalid schema registry"))?;
    serve_one_backend_modes(stream, binding, &schemas, |request| async move {
        match request {
            BackendRequest::Tools(_) => {
                BackendReply::Tools(fastgentic_provider_contracts::model::ToolReply::Rejected {
                    code: ModelError::UnsupportedCapability,
                })
            }
            BackendRequest::Embedding(_) => BackendReply::Embedding(
                fastgentic_provider_contracts::model::EmbeddingReply::Rejected {
                    code: ModelError::UnsupportedCapability,
                },
            ),
            BackendRequest::Chat(request) => BackendReply::Chat(execute(request).await),
            BackendRequest::Stream(_) => BackendReply::Stream(
                fastgentic_provider_contracts::model::StreamReply::Rejected {
                    code: ModelError::UnsupportedCapability,
                },
            ),
            BackendRequest::Structured(_) => BackendReply::Structured(
                fastgentic_provider_contracts::model::StructuredReply::Rejected {
                    code: ModelError::UnsupportedCapability,
                },
            ),
        }
    })
    .await
}

/// A trusted backend dispatches only operations authorized by this carrier.
pub async fn serve_one_backend_modes<F, Reply>(
    stream: TcpStream,
    binding: &Binding,
    schemas: &crate::structured::Registry,
    execute: F,
) -> std::io::Result<()>
where
    F: FnOnce(BackendRequest) -> Reply,
    Reply: Future<Output = BackendReply>,
{
    serve_one_backend_operations(
        stream,
        binding,
        &Operations {
            schemas,
            tools: None,
        },
        execute,
    )
    .await
}
pub async fn serve_one_backend_operations<F, Reply>(
    mut stream: TcpStream,
    binding: &Binding,
    operations: &Operations<'_>,
    execute: F,
) -> std::io::Result<()>
where
    F: FnOnce(BackendRequest) -> Reply,
    Reply: Future<Output = BackendReply>,
{
    let schemas = operations.schemas;
    if !stream.local_addr()?.ip().is_loopback() || !stream.peer_addr()?.ip().is_loopback() {
        return Err(std::io::Error::other(
            "model service requires loopback transport",
        ));
    }
    let (token, bytes) = tokio::time::timeout(Duration::from_secs(2), request(&mut stream))
        .await
        .map_err(|_| std::io::Error::other("model request deadline exceeded"))??;
    if authenticates(&binding.token, &token)
        && let Ok(call) = rig_core::serde_json::from_slice::<
            fastgentic_provider_contracts::model::AdapterToolRequest,
        >(&bytes)
    {
        let authorized = (|| {
            if call.schema_version != 1 {
                return Err(ModelError::InvalidRequest);
            }
            binding.profile.authorize_tools(
                &binding.grant,
                &call.actor,
                &call.scope,
                &call.request,
            )?;
            let (registry, _) = operations.tools.ok_or(ModelError::UnsupportedCapability)?;
            registry.select(&call.request.tools)?;
            if call
                .request
                .schema_binding
                .as_ref()
                .is_some_and(|name| schemas.get(name).is_none())
            {
                return Err(ModelError::Denied);
            }
            Ok(call.request)
        })();
        let reply = match authorized {
            Err(code) => {
                BackendReply::Tools(fastgentic_provider_contracts::model::ToolReply::Rejected {
                    code,
                })
            }
            Ok(request) => {
                connected(&mut stream, async {
                    tokio::time::timeout(
                        Duration::from_millis(u64::from(binding.profile.timeout_ms) + 100),
                        execute(BackendRequest::Tools(request)),
                    )
                    .await
                    .unwrap_or(BackendReply::Tools(
                        fastgentic_provider_contracts::model::ToolReply::UnknownEffect {
                            code: ModelError::Timeout,
                        },
                    ))
                })
                .await?
            }
        };
        return send_serialized_reply(&mut stream, &reply).await;
    }
    if authenticates(&binding.token, &token)
        && let Ok(call) = rig_core::serde_json::from_slice::<
            fastgentic_provider_contracts::model::AdapterEmbeddingRequest,
        >(&bytes)
    {
        let authorized = (|| {
            if call.schema_version != 1 {
                return Err(ModelError::InvalidRequest);
            }
            binding.profile.authorize_embedding(
                &binding.grant,
                &call.actor,
                &call.scope,
                &call.request,
            )?;
            Ok(call.request)
        })();
        let reply = match authorized {
            Err(code) => BackendReply::Embedding(
                fastgentic_provider_contracts::model::EmbeddingReply::Rejected { code },
            ),
            Ok(request) => {
                connected(&mut stream, async {
                    tokio::time::timeout(
                        Duration::from_millis(u64::from(binding.profile.timeout_ms) + 100),
                        execute(BackendRequest::Embedding(request)),
                    )
                    .await
                    .unwrap_or(BackendReply::Embedding(
                        fastgentic_provider_contracts::model::EmbeddingReply::UnknownEffect {
                            code: ModelError::Timeout,
                        },
                    ))
                })
                .await?
            }
        };
        return send_serialized_reply(&mut stream, &reply).await;
    }
    // Discovery needs its own fresh metadata backend; never report a startup
    // ceiling as if it were an authenticated current database projection.
    if authenticates(&binding.token, &token)
        && let Ok(call) = rig_core::serde_json::from_slice::<AdapterDiscoveryRequest>(&bytes)
    {
        let code = if call.schema_version != 1
            || call.request.schema_version != 1
            || call.request.profile != binding.profile.name
        {
            ModelError::InvalidRequest
        } else {
            binding
                .profile
                .authorize_selection(&binding.grant, &call.actor, &call.scope)
                .err()
                .unwrap_or(ModelError::UnsupportedCapability)
        };
        return send_reply(&mut stream, &ChatReply::Rejected { code }).await;
    }
    if authenticates(&binding.token, &token)
        && let Ok(call) = rig_core::serde_json::from_slice::<AdapterStreamRequest>(&bytes)
    {
        let authorized = (|| {
            if call.schema_version != 1 {
                return Err(ModelError::InvalidRequest);
            }
            binding.profile.authorize_stream(
                &binding.grant,
                &call.actor,
                &call.scope,
                &call.request,
            )?;
            Ok(call.request)
        })();
        let reply = match authorized {
            Err(code) => BackendReply::Stream(
                fastgentic_provider_contracts::model::StreamReply::Rejected { code },
            ),
            Ok(request) => {
                connected(&mut stream, async {
                    tokio::time::timeout(
                        Duration::from_millis(u64::from(binding.profile.timeout_ms) + 100),
                        execute(BackendRequest::Stream(request)),
                    )
                    .await
                    .unwrap_or(BackendReply::Stream(
                        fastgentic_provider_contracts::model::StreamReply::UnknownEffect {
                            code: ModelError::Timeout,
                        },
                    ))
                })
                .await?
            }
        };
        return send_serialized_reply(&mut stream, &reply).await;
    }
    if authenticates(&binding.token, &token)
        && let Ok(call) = rig_core::serde_json::from_slice::<
            fastgentic_provider_contracts::model::AdapterStructuredRequest,
        >(&bytes)
    {
        let authorized = (|| {
            if call.schema_version != 1 {
                return Err(ModelError::InvalidRequest);
            }
            binding.profile.authorize_structured(
                &binding.grant,
                &call.actor,
                &call.scope,
                &call.request,
            )?;
            if schemas.get(&call.request.schema_binding).is_none() {
                return Err(if schemas.is_empty() {
                    ModelError::UnsupportedCapability
                } else {
                    ModelError::Denied
                });
            }
            Ok(call.request)
        })();
        let reply = match authorized {
            Err(code) => BackendReply::Structured(
                fastgentic_provider_contracts::model::StructuredReply::Rejected { code },
            ),
            Ok(request) => tokio::time::timeout(
                Duration::from_millis(u64::from(binding.profile.timeout_ms) + 100),
                execute(BackendRequest::Structured(request)),
            )
            .await
            .unwrap_or(BackendReply::Structured(
                fastgentic_provider_contracts::model::StructuredReply::UnknownEffect {
                    code: ModelError::Timeout,
                },
            )),
        };
        return send_serialized_reply(&mut stream, &reply).await;
    }
    let authorized = (|| {
        if !authenticates(&binding.token, &token) {
            return Err(ModelError::Denied);
        }
        let call: AdapterChatRequest =
            rig_core::serde_json::from_slice(&bytes).map_err(|_| ModelError::InvalidRequest)?;
        if call.schema_version != 1 {
            return Err(ModelError::InvalidRequest);
        }
        binding
            .profile
            .authorize_chat(&binding.grant, &call.actor, &call.scope, &call.request)?;
        Ok(call.request)
    })();
    let reply = match authorized {
        Err(code) => BackendReply::Chat(ChatReply::Rejected { code }),
        Ok(call) => tokio::time::timeout(
            Duration::from_millis(u64::from(binding.profile.timeout_ms) + 100),
            execute(BackendRequest::Chat(call)),
        )
        .await
        .unwrap_or(BackendReply::Chat(ChatReply::UnknownEffect {
            code: ModelError::Timeout,
        })),
    };
    send_serialized_reply(&mut stream, &reply).await
}

/// The framed client keeps its writer open until the reply. EOF or extra input
/// cancels this one operation; dropping its future drops upstream work too.
async fn connected<T>(stream: &mut TcpStream, work: impl Future<Output = T>) -> std::io::Result<T> {
    tokio::select! {
        result=work=>Ok(result),
        _=stream.read_u8()=>Err(std::io::Error::other("model request disconnected or cancelled")),
    }
}

async fn send_reply(stream: &mut TcpStream, reply: &ChatReply) -> std::io::Result<()> {
    send_serialized_reply(stream, reply).await
}

async fn send_serialized_reply(
    stream: &mut TcpStream,
    reply: &impl rig_core::serde::Serialize,
) -> std::io::Result<()> {
    let bytes = rig_core::serde_json::to_vec(reply)
        .map_err(|_| std::io::Error::other("model reply encoding failed"))?;
    if bytes.len() > REPLY_LIMIT {
        return Err(std::io::Error::other("model reply exceeds its byte budget"));
    }
    tokio::time::timeout(Duration::from_secs(2), async {
        stream.write_u32(bytes.len() as u32).await?;
        stream.write_all(&bytes).await?;
        stream.shutdown().await
    })
    .await
    .map_err(|_| std::io::Error::other("model reply deadline exceeded"))?
}

/// Exactly one bounded operation per connection; no retry or redirect carrier.
/// The owner bounds concurrent connections and cancels by dropping this future.
pub async fn serve_one(
    stream: TcpStream,
    binding: &Binding,
    resolve: impl FnOnce(&SecretReference) -> Result<String, ModelError>,
) -> std::io::Result<()> {
    serve_one_async(stream, binding, |reference| {
        std::future::ready(resolve(&reference))
    })
    .await
}

/// Async credential delivery retains the same authenticated, one-effect carrier.
pub async fn serve_one_async<F, Fut>(
    stream: TcpStream,
    binding: &Binding,
    resolve: F,
) -> std::io::Result<()>
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    serve_one_with_profile_async(stream, binding, || Ok(binding.profile.clone()), resolve).await
}

/// Refresh a trusted named profile only after service identity and scope checks.
/// The callback cannot replace the deployment-owned endpoint or grant.
pub async fn serve_one_with_profile_async<F, Fut>(
    stream: TcpStream,
    binding: &Binding,
    refresh_profile: impl FnOnce() -> Result<Profile, ModelError>,
    resolve: F,
) -> std::io::Result<()>
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    serve_one_with_async_profile(
        stream,
        binding,
        || std::future::ready(refresh_profile()),
        resolve,
    )
    .await
}

/// Async profile lookup and credential resolution share one bounded
/// operation. Identity and scope are checked before invoking either callback.
pub async fn serve_one_with_async_profile<P, ProfileFuture, F, Fut>(
    stream: TcpStream,
    binding: &Binding,
    refresh_profile: P,
    resolve: F,
) -> std::io::Result<()>
where
    P: FnOnce() -> ProfileFuture,
    ProfileFuture: std::future::Future<Output = Result<Profile, ModelError>>,
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    let endpoints = EndpointRegistry::new(vec![binding.endpoint.clone()])
        .map_err(|_| std::io::Error::other("invalid trusted endpoint registry"))?;
    serve_one_registered_profile(stream, binding, &endpoints, refresh_profile, resolve).await
}

pub(crate) fn stream_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    // Correlation within one response only, never an authority or replay token.
    format!("stream-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Refresh a scoped profile against an immutable operator-owned endpoint registry.
/// Shared deadlines and per-operation credential authorization remain unchanged.
pub async fn serve_one_registered_profile<P, ProfileFuture, F, Fut>(
    stream: TcpStream,
    binding: &Binding,
    endpoints: &EndpointRegistry,
    refresh_profile: P,
    resolve: F,
) -> std::io::Result<()>
where
    P: FnOnce() -> ProfileFuture,
    ProfileFuture: std::future::Future<Output = Result<Profile, ModelError>>,
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    let schemas = crate::structured::Registry::new(BTreeMap::new())
        .map_err(|_| std::io::Error::other("invalid schema registry"))?;
    serve_one_registered_schemas(
        stream,
        binding,
        endpoints,
        &schemas,
        refresh_profile,
        resolve,
    )
    .await
}

/// Schema definitions come from trusted deployment configuration, never workers.
pub async fn serve_one_registered_schemas<P, ProfileFuture, F, Fut>(
    stream: TcpStream,
    binding: &Binding,
    endpoints: &EndpointRegistry,
    schemas: &crate::structured::Registry,
    refresh_profile: P,
    resolve: F,
) -> std::io::Result<()>
where
    P: FnOnce() -> ProfileFuture,
    ProfileFuture: Future<Output = Result<Profile, ModelError>>,
    F: FnOnce(SecretReference) -> Fut,
    Fut: Future<Output = Result<String, ModelError>>,
{
    serve_one_registered_operations(
        stream,
        binding,
        endpoints,
        &Operations {
            schemas,
            tools: None,
        },
        refresh_profile,
        resolve,
    )
    .await
}
pub async fn serve_one_registered_operations<P, ProfileFuture, F, Fut>(
    mut stream: TcpStream,
    binding: &Binding,
    endpoints: &EndpointRegistry,
    operations: &Operations<'_>,
    refresh_profile: P,
    resolve: F,
) -> std::io::Result<()>
where
    P: FnOnce() -> ProfileFuture,
    ProfileFuture: std::future::Future<Output = Result<Profile, ModelError>>,
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    let schemas = operations.schemas;
    if !stream.local_addr()?.ip().is_loopback() || !stream.peer_addr()?.ip().is_loopback() {
        return Err(std::io::Error::other(
            "model service requires loopback transport",
        ));
    }
    let (token, bytes) = tokio::time::timeout(Duration::from_secs(2), request(&mut stream))
        .await
        .map_err(|_| std::io::Error::other("model request deadline exceeded"))??;
    if authenticates(&binding.token, &token)
        && let Ok(call) = rig_core::serde_json::from_slice::<
            fastgentic_provider_contracts::model::AdapterToolRequest,
        >(&bytes)
    {
        let operation = async {
            let selected = async {
                if call.schema_version != 1 {
                    return Err(ModelError::InvalidRequest);
                }
                binding.profile.authorize_tools(
                    &binding.grant,
                    &call.actor,
                    &call.scope,
                    &call.request,
                )?;
                let (registry, continuations) =
                    operations.tools.ok_or(ModelError::UnsupportedCapability)?;
                registry.select(&call.request.tools)?;
                if call
                    .request
                    .schema_binding
                    .as_ref()
                    .is_some_and(|name| schemas.get(name).is_none())
                {
                    return Err(ModelError::Denied);
                }
                let started = tokio::time::Instant::now();
                let deadline =
                    started + Duration::from_millis(u64::from(binding.profile.timeout_ms));
                let profile = tokio::time::timeout_at(deadline, refresh_profile())
                    .await
                    .map_err(|_| ModelError::Timeout)??;
                if profile.name != binding.profile.name || profile.scope != binding.profile.scope {
                    return Err(ModelError::InvalidProfile);
                }
                profile.authorize_tools(&binding.grant, &call.actor, &call.scope, &call.request)?;
                let endpoint = endpoints.select(&profile)?;
                let deadline =
                    deadline.min(started + Duration::from_millis(u64::from(profile.timeout_ms)));
                Ok((profile, endpoint, registry, continuations, deadline))
            }
            .await;
            match selected {
                Err(code) => fastgentic_provider_contracts::model::ToolReply::Rejected { code },
                Ok((profile, endpoint, registry, continuations, deadline)) => {
                    crate::tools::turn_before(
                        &profile,
                        (&binding.grant, &call.actor, &call.scope),
                        &call.request,
                        &crate::tools::Bindings {
                            endpoint,
                            registry,
                            continuations,
                            schemas: Some(schemas),
                        },
                        resolve,
                        deadline,
                    )
                    .await
                }
            }
        };
        let reply = connected(&mut stream, operation).await?;
        return send_serialized_reply(&mut stream, &reply).await;
    }
    if authenticates(&binding.token, &token)
        && let Ok(call) = rig_core::serde_json::from_slice::<
            fastgentic_provider_contracts::model::AdapterEmbeddingRequest,
        >(&bytes)
    {
        let operation = async {
            let authorized = async {
                if call.schema_version != 1 {
                    return Err(ModelError::InvalidRequest);
                }
                binding.profile.authorize_embedding(
                    &binding.grant,
                    &call.actor,
                    &call.scope,
                    &call.request,
                )?;
                let started = tokio::time::Instant::now();
                let deadline =
                    started + Duration::from_millis(u64::from(binding.profile.timeout_ms));
                let profile = tokio::time::timeout_at(deadline, refresh_profile())
                    .await
                    .map_err(|_| ModelError::Timeout)??;
                if profile.name != binding.profile.name || profile.scope != binding.profile.scope {
                    return Err(ModelError::InvalidProfile);
                }
                profile.authorize_embedding(
                    &binding.grant,
                    &call.actor,
                    &call.scope,
                    &call.request,
                )?;
                let endpoint = endpoints.select(&profile)?;
                let deadline =
                    deadline.min(started + Duration::from_millis(u64::from(profile.timeout_ms)));
                Ok((profile, endpoint, deadline))
            }
            .await;
            match authorized {
                Err(code) => {
                    fastgentic_provider_contracts::model::EmbeddingReply::Rejected { code }
                }
                Ok((profile, endpoint, deadline)) => {
                    crate::embeddings::embed_before(
                        &profile,
                        (&binding.grant, &call.actor, &call.scope),
                        &call.request,
                        endpoint,
                        resolve,
                        deadline,
                    )
                    .await
                }
            }
        };
        let reply = connected(&mut stream, operation).await?;
        return send_serialized_reply(&mut stream, &reply).await;
    }
    if authenticates(&binding.token, &token)
        && let Ok(call) = rig_core::serde_json::from_slice::<AdapterStreamRequest>(&bytes)
    {
        let operation = async {
            let authorized = async {
                if call.schema_version != 1 {
                    return Err(ModelError::InvalidRequest);
                }
                binding.profile.authorize_stream(
                    &binding.grant,
                    &call.actor,
                    &call.scope,
                    &call.request,
                )?;
                let started = tokio::time::Instant::now();
                let deadline =
                    started + Duration::from_millis(u64::from(binding.profile.timeout_ms));
                let profile = tokio::time::timeout_at(deadline, refresh_profile())
                    .await
                    .map_err(|_| ModelError::Timeout)??;
                if profile.name != binding.profile.name || profile.scope != binding.profile.scope {
                    return Err(ModelError::InvalidProfile);
                }
                profile.authorize_stream(
                    &binding.grant,
                    &call.actor,
                    &call.scope,
                    &call.request,
                )?;
                let endpoint = endpoints.select(&profile)?;
                let deadline =
                    deadline.min(started + Duration::from_millis(u64::from(profile.timeout_ms)));
                Ok((profile, endpoint, deadline))
            }
            .await;
            match authorized {
                Err(code) => fastgentic_provider_contracts::model::StreamReply::Rejected { code },
                Ok((profile, endpoint, deadline)) => {
                    crate::stream::collect_with_credentials_before(
                        &profile,
                        (&binding.grant, &call.actor, &call.scope),
                        &call.request,
                        endpoint,
                        &stream_id(),
                        resolve,
                        deadline,
                    )
                    .await
                }
            }
        };
        let reply = connected(&mut stream, operation).await?;
        return send_serialized_reply(&mut stream, &reply).await;
    }
    if authenticates(&binding.token, &token)
        && let Ok(call) = rig_core::serde_json::from_slice::<
            fastgentic_provider_contracts::model::AdapterStructuredRequest,
        >(&bytes)
    {
        let authorized = async {
            if call.schema_version != 1 {
                return Err(ModelError::InvalidRequest);
            }
            binding.profile.authorize_structured(
                &binding.grant,
                &call.actor,
                &call.scope,
                &call.request,
            )?;
            let schema = schemas
                .get(&call.request.schema_binding)
                .ok_or(ModelError::Denied)?;
            let started = tokio::time::Instant::now();
            let deadline = started + Duration::from_millis(u64::from(binding.profile.timeout_ms));
            let profile = tokio::time::timeout_at(deadline, refresh_profile())
                .await
                .map_err(|_| ModelError::Timeout)??;
            if profile.name != binding.profile.name || profile.scope != binding.profile.scope {
                return Err(ModelError::InvalidProfile);
            }
            profile.authorize_structured(
                &binding.grant,
                &call.actor,
                &call.scope,
                &call.request,
            )?;
            let deadline =
                deadline.min(started + Duration::from_millis(u64::from(profile.timeout_ms)));
            let endpoint = endpoints.select(&profile)?;
            Ok((profile, endpoint, schema, deadline))
        }
        .await;
        let reply = match authorized {
            Err(code) => fastgentic_provider_contracts::model::StructuredReply::Rejected { code },
            Ok((profile, endpoint, schema, deadline)) => {
                crate::structured::complete_before(
                    &profile,
                    (&binding.grant, &call.actor, &call.scope),
                    &call.request,
                    endpoint,
                    schema,
                    resolve,
                    deadline,
                )
                .await
            }
        };
        return send_serialized_reply(&mut stream, &reply).await;
    }
    // Authenticate before parsing/disclosing profile metadata. Discovery shares
    // the same refreshed binding/endpoint policy, but never consumes `resolve`.
    if authenticates(&binding.token, &token)
        && let Ok(call) = rig_core::serde_json::from_slice::<AdapterDiscoveryRequest>(&bytes)
    {
        let discovered = async {
            if call.schema_version != 1 {
                return Err(ModelError::InvalidRequest);
            }
            binding
                .profile
                .authorize_selection(&binding.grant, &call.actor, &call.scope)?;
            if call.request.profile != binding.profile.name {
                return Err(ModelError::InvalidRequest);
            }
            let profile = tokio::time::timeout(
                Duration::from_millis(u64::from(binding.profile.timeout_ms)),
                refresh_profile(),
            )
            .await
            .map_err(|_| ModelError::Timeout)??;
            if profile.name != binding.profile.name || profile.scope != binding.profile.scope {
                return Err(ModelError::InvalidProfile);
            }
            endpoints.select(&profile)?;
            let mut effective_grant = binding.grant.clone();
            effective_grant.capabilities = binding
                .grant
                .capabilities
                .intersection(&call.capabilities)
                .copied()
                .collect();
            profile.discover(
                &effective_grant,
                &call.actor,
                &call.scope,
                &call.request,
                &{
                    let mut modes = BTreeSet::from([Capability::Chat]);
                    if profile.embedding_identity().is_ok()
                        && binding.profile.embedding_identity().is_ok()
                    {
                        modes.insert(Capability::Embeddings);
                    }
                    if !schemas.is_empty() {
                        modes.insert(Capability::Structured);
                    }
                    let tool_modes = BTreeSet::from([Capability::Tools, Capability::Continuations]);
                    if operations.tools.is_some()
                        && tool_modes.is_subset(&profile.capabilities)
                        && tool_modes.is_subset(&effective_grant.capabilities)
                    {
                        modes.extend(tool_modes);
                    }
                    modes.insert(Capability::Stream);
                    modes
                },
            )
        }
        .await;
        let reply = match discovered {
            Ok(result) => DiscoveryReply::Discovered { result },
            Err(code) => DiscoveryReply::Rejected { code },
        };
        return send_serialized_reply(&mut stream, &reply).await;
    }
    let reply = if !authenticates(&binding.token, &token) {
        ChatReply::Rejected {
            code: ModelError::Denied,
        }
    } else {
        match rig_core::serde_json::from_slice::<AdapterChatRequest>(&bytes) {
            Err(_) => ChatReply::Rejected {
                code: ModelError::InvalidRequest,
            },
            Ok(call) if call.schema_version != 1 => ChatReply::Rejected {
                code: ModelError::InvalidRequest,
            },
            Ok(call) => {
                let actor = &call.actor;
                let scope = &call.scope;
                let request = call.request;
                let authorized = async {
                    binding
                        .profile
                        .authorize(&binding.grant, actor, scope, Capability::Chat)?;
                    if request.profile != binding.profile.name {
                        return Err(ModelError::InvalidRequest);
                    }
                    let started = tokio::time::Instant::now();
                    let deadline =
                        started + Duration::from_millis(u64::from(binding.profile.timeout_ms));
                    let profile = tokio::time::timeout_at(deadline, refresh_profile())
                        .await
                        .map_err(|_| ModelError::Timeout)??;
                    if profile.name != binding.profile.name
                        || profile.scope != binding.profile.scope
                    {
                        return Err(ModelError::InvalidProfile);
                    }
                    profile.authorize_chat(&binding.grant, actor, scope, &request)?;
                    let deadline = deadline
                        .min(started + Duration::from_millis(u64::from(profile.timeout_ms)));
                    if tokio::time::Instant::now() >= deadline {
                        return Err(ModelError::Timeout);
                    }
                    let endpoint = endpoints.select(&profile)?;
                    Ok((profile, endpoint, deadline))
                }
                .await;
                match authorized {
                    Err(code) => ChatReply::Rejected { code },
                    Ok((profile, endpoint, deadline)) => match chat_before(
                        &profile,
                        (&binding.grant, actor, scope),
                        &request,
                        endpoint,
                        resolve,
                        deadline,
                    )
                    .await
                    {
                        Ok(result) => ChatReply::Completed { result },
                        // Credential/inference dispatch uncertainty is never replayed.
                        Err(code) => ChatReply::UnknownEffect { code },
                    },
                }
            }
        }
    };
    send_reply(&mut stream, &reply).await
}
