//! Native SDK composition of signed configuration/identity/SQL and Vault JWT.
//! Callbacks are trusted deployment routes, never worker-supplied projections.
//! This does not configure or package the standalone adapter's production mode.
#[cfg(feature = "signed-database")]
pub mod signed;
use crate::{native::completion_before_tracked, native_service::EndpointRegistry};
use fastgentic_provider_contracts::{
    ConfigError, RuntimeConfigGrant,
    model::{Capability, ChatReply, ChatRequest, ChatResult, Grant, ModelError},
    value_secrets::RuntimeGrant,
};
use fastgentic_value_secrets::{
    Error, VaultTransit, configuration, model, records, workload::JwtLogin,
};
use rig_core::serde_json::Value;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// Operator-owned bindings and independently authorized runtime grants. None
/// are deserialized from an untrusted model operation. No credential is retained.
pub struct Bindings<'a> {
    pub configuration: &'a configuration::StoreBinding,
    pub secrets: &'a records::StoreBinding,
    pub config_grant: &'a RuntimeConfigGrant,
    pub model_grant: &'a Grant,
    pub secret_grant: &'a RuntimeGrant,
    pub decryption_grant: &'a fastgentic_value_secrets::Grant,
    pub actor: &'a str,
    pub key_provider: &'a VaultTransit,
    pub workload_login: &'a JwtLogin,
    pub endpoints: &'a EndpointRegistry,
    pub lookup_timeout_ms: u32,
}

impl Bindings<'_> {
    /// Serve the existing authenticated signed-carrier wire with this backend.
    /// Startup must load the deployment ceiling from trusted configuration;
    /// every operation still refreshes its actual profile from the database.
    pub async fn serve_one<S, Sql, A, Auth, J, Assertion>(
        &self,
        stream: tokio::net::TcpStream,
        binding: &crate::native_service::Binding,
        config_key: &str,
        sql: S,
        authenticate: A,
        assertion: J,
    ) -> std::io::Result<()>
    where
        S: FnMut(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnMut(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
        J: FnOnce() -> Assertion,
        Assertion: Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
    {
        let schemas = crate::structured::Registry::new(std::collections::BTreeMap::new())
            .map_err(|_| std::io::Error::other("invalid schema registry"))?;
        self.serve_one_schemas(
            stream,
            binding,
            (config_key, &schemas),
            sql,
            authenticate,
            assertion,
        )
        .await
    }
    pub async fn serve_one_schemas<S, Sql, A, Auth, J, Assertion>(
        &self,
        stream: tokio::net::TcpStream,
        binding: &crate::native_service::Binding,
        selection: (&str, &crate::structured::Registry),
        sql: S,
        authenticate: A,
        assertion: J,
    ) -> std::io::Result<()>
    where
        S: FnMut(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnMut(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
        J: FnOnce() -> Assertion,
        Assertion: Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
    {
        let operations = crate::native_service::Operations {
            schemas: selection.1,
            tools: None,
        };
        self.serve_one_operations(
            stream,
            binding,
            (selection.0, &operations),
            sql,
            authenticate,
            assertion,
        )
        .await
    }
    pub async fn serve_one_operations<S, Sql, A, Auth, J, Assertion>(
        &self,
        stream: tokio::net::TcpStream,
        binding: &crate::native_service::Binding,
        selection: (&str, &crate::native_service::Operations<'_>),
        sql: S,
        authenticate: A,
        assertion: J,
    ) -> std::io::Result<()>
    where
        S: FnMut(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnMut(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
        J: FnOnce() -> Assertion,
        Assertion: Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
    {
        let grant = &binding.grant;
        if grant.actor != self.actor
            || grant.scope != self.config_grant.scope
            || grant.actor != self.model_grant.actor
            || grant.scope != self.model_grant.scope
            || grant.profiles != self.model_grant.profiles
            || grant.capabilities != self.model_grant.capabilities
            || grant.secret_handles != self.model_grant.secret_handles
            || self.lookup_timeout_ms > binding.profile.timeout_ms
        {
            return Err(std::io::Error::other(
                "model backend and carrier bindings disagree",
            ));
        }
        crate::native_service::serve_one_backend_operations(
            stream,
            binding,
            selection.1,
            |request| async move {
                use crate::native_service::{BackendReply, BackendRequest};
                match request {
                    BackendRequest::Tools(request) => {
                        BackendReply::Tools(match selection.1.tools {
                            Some((registry, continuations)) => {
                                self.tools_reply(
                                    (selection.0, registry, continuations, selection.1.schemas),
                                    &request,
                                    sql,
                                    authenticate,
                                    assertion,
                                )
                                .await
                            }
                            None => fastgentic_provider_contracts::model::ToolReply::Rejected {
                                code: ModelError::UnsupportedCapability,
                            },
                        })
                    }

                    BackendRequest::Embedding(request) => BackendReply::Embedding(
                        self.embedding_reply(selection.0, &request, sql, authenticate, assertion)
                            .await,
                    ),
                    BackendRequest::Chat(request) => BackendReply::Chat(
                        self.chat_reply(selection.0, &request, sql, authenticate, assertion)
                            .await,
                    ),
                    BackendRequest::Stream(request) => BackendReply::Stream(
                        self.stream_reply_with_credentials(
                            selection.0,
                            &request,
                            sql,
                            authenticate,
                            assertion,
                        )
                        .await,
                    ),
                    BackendRequest::Structured(request) => {
                        match selection.1.schemas.get(&request.schema_binding) {
                            Some(schema) => BackendReply::Structured(
                                self.structured_reply(
                                    (selection.0, schema),
                                    &request,
                                    sql,
                                    authenticate,
                                    assertion,
                                )
                                .await,
                            ),
                            None => BackendReply::Structured(
                                fastgentic_provider_contracts::model::StructuredReply::Rejected {
                                    code: ModelError::Denied,
                                },
                            ),
                        }
                    }
                }
            },
        )
        .await
    }
    /// One inference attempt. Profile lookup, identity, SQL, workload login and
    /// inference share an absolute deadline. A shorter resolved profile timeout
    /// includes time already spent looking it up. No inline/cached fallback.
    pub async fn chat<S, Sql, A, Auth, J, Assertion>(
        &self,
        config_key: &str,
        request: &ChatRequest,
        sql: S,
        authenticate: A,
        assertion: J,
    ) -> Result<ChatResult, ModelError>
    where
        S: FnMut(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnMut(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
        J: FnOnce() -> Assertion,
        Assertion: Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
    {
        self.completion_tracked(
            config_key,
            (Capability::Chat, request),
            sql,
            authenticate,
            assertion,
            None,
        )
        .await
    }

    /// Preserve a known pre-inference rejection versus an attempted, uncertain
    /// external effect. Neither classification permits automatic inference retry.
    pub async fn chat_reply<S, Sql, A, Auth, J, Assertion>(
        &self,
        config_key: &str,
        request: &ChatRequest,
        sql: S,
        authenticate: A,
        assertion: J,
    ) -> ChatReply
    where
        S: FnMut(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnMut(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
        J: FnOnce() -> Assertion,
        Assertion: Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
    {
        let attempted = Arc::new(AtomicBool::new(false));
        match self
            .completion_tracked(
                config_key,
                (Capability::Chat, request),
                sql,
                authenticate,
                assertion,
                Some(attempted.clone()),
            )
            .await
        {
            Ok(result) => ChatReply::Completed { result },
            Err(code) if attempted.load(Ordering::SeqCst) => ChatReply::UnknownEffect { code },
            Err(code) => ChatReply::Rejected { code },
        }
    }
    /// Fresh database profile, signed identity and workload unwrap under the
    /// structured capability. The schema itself is an operator-owned binding.
    pub async fn structured_reply<S, Sql, A, Auth, J, Assertion>(
        &self,
        selection: (&str, &crate::structured::Schema),
        request: &fastgentic_provider_contracts::model::StructuredRequest,
        sql: S,
        authenticate: A,
        assertion: J,
    ) -> fastgentic_provider_contracts::model::StructuredReply
    where
        S: FnMut(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnMut(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
        J: FnOnce() -> Assertion,
        Assertion: Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
    {
        use fastgentic_provider_contracts::model::StructuredReply;
        if request.operation
            != fastgentic_provider_contracts::model::StructuredOperation::Structured
            || fastgentic_provider_contracts::identifier(&request.schema_binding).is_err()
            || request.schema_version != 1
            || request.prompt.is_empty()
            || request.prompt.len() > 65536
            || !(1..=32768).contains(&request.max_output_tokens)
        {
            return StructuredReply::Rejected {
                code: ModelError::InvalidRequest,
            };
        }
        let attempted = Arc::new(AtomicBool::new(false));
        let completion = selection.1.completion(request);
        match self
            .completion_tracked(
                selection.0,
                (Capability::Structured, &completion),
                sql,
                authenticate,
                assertion,
                Some(attempted.clone()),
            )
            .await
        {
            Ok(response) => selection.1.reply(request, response),
            Err(code) if attempted.load(Ordering::SeqCst) => {
                StructuredReply::UnknownEffect { code }
            }
            Err(code) => StructuredReply::Rejected { code },
        }
    }
    /// Compatibility helper for callers with no workload assertion delivery.
    /// Anonymous calls consume no assertion; credentialed profiles fail closed.
    pub async fn stream_reply<S, Sql, A, Auth>(
        &self,
        config_key: &str,
        request: &fastgentic_provider_contracts::model::StreamRequest,
        sql: S,
        authenticate: A,
    ) -> fastgentic_provider_contracts::model::StreamReply
    where
        S: FnMut(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnMut(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
    {
        self.stream_reply_with_credentials(config_key, request, sql, authenticate, || async {
            Err(Error::Denied)
        })
        .await
    }
    /// Refresh profile/identity and resolve only its permitted credential under
    /// one deadline. Anonymous profiles consume no workload assertion.
    pub async fn stream_reply_with_credentials<S, Sql, A, Auth, J, Assertion>(
        &self,
        config_key: &str,
        request: &fastgentic_provider_contracts::model::StreamRequest,
        mut sql: S,
        mut authenticate: A,
        assertion: J,
    ) -> fastgentic_provider_contracts::model::StreamReply
    where
        S: FnMut(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnMut(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
        J: FnOnce() -> Assertion,
        Assertion: Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
    {
        use fastgentic_provider_contracts::model::StreamReply;
        if !(100..=120_000).contains(&self.lookup_timeout_ms)
            || request.schema_version != 1
            || request.prompt.is_empty()
            || request.prompt.len() > 65536
            || !(1..=32768).contains(&request.max_output_tokens)
        {
            return StreamReply::Rejected {
                code: ModelError::InvalidRequest,
            };
        }
        let started = tokio::time::Instant::now();
        let deadline = started + Duration::from_millis(u64::from(self.lookup_timeout_ms));
        let selected = tokio::time::timeout_at(
            deadline,
            model::resolve_with_identity(
                self.configuration,
                (self.config_grant, self.model_grant, self.actor),
                (config_key, &request.profile, Capability::Stream),
                |query| {
                    let future = sql(query);
                    async move { future.await.map_err(configuration_error) }
                },
                &mut authenticate,
            ),
        )
        .await
        .map_err(|_| ModelError::Timeout)
        .and_then(|value| value);
        let (profile, _) = match selected {
            Ok(value) => value,
            Err(code) => return StreamReply::Rejected { code },
        };
        if let Err(code) = profile.authorize_stream(
            self.model_grant,
            self.actor,
            &self.config_grant.scope,
            request,
        ) {
            return StreamReply::Rejected { code };
        }
        let endpoint = match self.endpoints.select(&profile) {
            Ok(endpoint) => endpoint,
            Err(code) => return StreamReply::Rejected { code },
        };
        let deadline = deadline.min(started + Duration::from_millis(u64::from(profile.timeout_ms)));
        crate::stream::collect_with_credentials_before(
            &profile,
            (self.model_grant, self.actor, &self.config_grant.scope),
            request,
            endpoint,
            &crate::native_service::stream_id(),
            |reference| async move {
                if reference.scope != self.config_grant.scope {
                    return Err(ModelError::Denied);
                }
                let value = self
                    .secrets
                    .resolve_with_workload_identity(
                        self.actor,
                        &reference.name,
                        (self.secret_grant, self.decryption_grant),
                        (self.key_provider, self.workload_login, assertion),
                        &mut sql,
                        &mut authenticate,
                    )
                    .await
                    .map_err(model_error)?
                    .ok_or(ModelError::Unavailable)?;
                std::str::from_utf8(&value)
                    .map(str::to_owned)
                    .map_err(|_| ModelError::Unavailable)
            },
            deadline,
        )
        .await
    }
    pub async fn tools_reply<S, Sql, A, Auth, J, Assertion>(
        &self,
        selection: (
            &str,
            &crate::tools::Registry,
            &crate::continuations::Store,
            &crate::structured::Registry,
        ),
        request: &fastgentic_provider_contracts::model::ToolRequest,
        mut sql: S,
        mut authenticate: A,
        assertion: J,
    ) -> fastgentic_provider_contracts::model::ToolReply
    where
        S: FnMut(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnMut(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
        J: FnOnce() -> Assertion,
        Assertion: Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
    {
        use fastgentic_provider_contracts::model::ToolReply;
        if !(100..=120_000).contains(&self.lookup_timeout_ms) || request.validate().is_err() {
            return ToolReply::Rejected {
                code: ModelError::InvalidRequest,
            };
        }
        let started = tokio::time::Instant::now();
        let deadline = started + Duration::from_millis(u64::from(self.lookup_timeout_ms));
        let selected = tokio::time::timeout_at(
            deadline,
            model::resolve_with_identity(
                self.configuration,
                (self.config_grant, self.model_grant, self.actor),
                (selection.0, &request.profile, Capability::Tools),
                |query| {
                    let future = sql(query);
                    async move { future.await.map_err(configuration_error) }
                },
                &mut authenticate,
            ),
        )
        .await
        .map_err(|_| ModelError::Timeout)
        .and_then(|value| value);
        let (profile, _) = match selected {
            Ok(value) => value,
            Err(code) => return ToolReply::Rejected { code },
        };
        let endpoint = match self.endpoints.select(&profile) {
            Ok(value) => value,
            Err(code) => return ToolReply::Rejected { code },
        };
        let deadline = deadline.min(started + Duration::from_millis(u64::from(profile.timeout_ms)));
        crate::tools::turn_before(
            &profile,
            (self.model_grant, self.actor, &self.config_grant.scope),
            request,
            &crate::tools::Bindings {
                endpoint,
                registry: selection.1,
                continuations: selection.2,
                schemas: Some(selection.3),
            },
            |reference| async move {
                if reference.scope != self.config_grant.scope {
                    return Err(ModelError::Denied);
                }
                let value = self
                    .secrets
                    .resolve_with_workload_identity(
                        self.actor,
                        &reference.name,
                        (self.secret_grant, self.decryption_grant),
                        (self.key_provider, self.workload_login, assertion),
                        &mut sql,
                        &mut authenticate,
                    )
                    .await
                    .map_err(model_error)?
                    .ok_or(ModelError::Unavailable)?;
                std::str::from_utf8(&value)
                    .map(str::to_owned)
                    .map_err(|_| ModelError::Unavailable)
            },
            deadline,
        )
        .await
    }
    pub async fn embedding_reply<S, Sql, A, Auth, J, Assertion>(
        &self,
        config_key: &str,
        request: &fastgentic_provider_contracts::model::EmbeddingRequest,
        mut sql: S,
        mut authenticate: A,
        assertion: J,
    ) -> fastgentic_provider_contracts::model::EmbeddingReply
    where
        S: FnMut(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnMut(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
        J: FnOnce() -> Assertion,
        Assertion: Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
    {
        use fastgentic_provider_contracts::model::EmbeddingReply;
        if !(100..=120_000).contains(&self.lookup_timeout_ms) || request.validate().is_err() {
            return EmbeddingReply::Rejected {
                code: ModelError::InvalidRequest,
            };
        }
        let started = tokio::time::Instant::now();
        let deadline = started + Duration::from_millis(u64::from(self.lookup_timeout_ms));
        let selected = tokio::time::timeout_at(
            deadline,
            model::resolve_with_identity(
                self.configuration,
                (self.config_grant, self.model_grant, self.actor),
                (config_key, &request.profile, Capability::Embeddings),
                |query| {
                    let future = sql(query);
                    async move { future.await.map_err(configuration_error) }
                },
                &mut authenticate,
            ),
        )
        .await
        .map_err(|_| ModelError::Timeout)
        .and_then(|value| value);
        let (profile, _) = match selected {
            Ok(value) => value,
            Err(code) => return EmbeddingReply::Rejected { code },
        };
        let endpoint = match self.endpoints.select(&profile) {
            Ok(value) => value,
            Err(code) => return EmbeddingReply::Rejected { code },
        };
        let deadline = deadline.min(started + Duration::from_millis(u64::from(profile.timeout_ms)));
        crate::embeddings::embed_before(
            &profile,
            (self.model_grant, self.actor, &self.config_grant.scope),
            request,
            endpoint,
            |reference| async move {
                if reference.scope != self.config_grant.scope {
                    return Err(ModelError::Denied);
                }
                let value = self
                    .secrets
                    .resolve_with_workload_identity(
                        self.actor,
                        &reference.name,
                        (self.secret_grant, self.decryption_grant),
                        (self.key_provider, self.workload_login, assertion),
                        &mut sql,
                        &mut authenticate,
                    )
                    .await
                    .map_err(model_error)?
                    .ok_or(ModelError::Unavailable)?;
                std::str::from_utf8(&value)
                    .map(str::to_owned)
                    .map_err(|_| ModelError::Unavailable)
            },
            deadline,
        )
        .await
    }
    async fn completion_tracked<S, Sql, A, Auth, J, Assertion>(
        &self,
        config_key: &str,
        mode: (Capability, &ChatRequest),
        mut sql: S,
        mut authenticate: A,
        assertion: J,
        attempted: Option<Arc<AtomicBool>>,
    ) -> Result<ChatResult, ModelError>
    where
        S: FnMut(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnMut(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
        J: FnOnce() -> Assertion,
        Assertion: Future<Output = Result<zeroize::Zeroizing<String>, Error>>,
    {
        let (capability, request) = mode;
        if !matches!(capability, Capability::Chat | Capability::Structured) {
            return Err(ModelError::UnsupportedCapability);
        }
        if !(100..=120_000).contains(&self.lookup_timeout_ms)
            || request.schema_version != 1
            || request.prompt.is_empty()
            || request.prompt.len() > 65536
            || !(1..=32768).contains(&request.max_output_tokens)
        {
            return Err(ModelError::InvalidRequest);
        }
        let started = tokio::time::Instant::now();
        let deadline = started + Duration::from_millis(u64::from(self.lookup_timeout_ms));
        tokio::time::timeout_at(deadline, async {
            let (profile, _) = model::resolve_with_identity(
                self.configuration,
                (self.config_grant, self.model_grant, self.actor),
                (config_key, &request.profile, capability),
                |query| {
                    let future = sql(query);
                    async move { future.await.map_err(configuration_error) }
                },
                &mut authenticate,
            )
            .await?;
            let endpoint = self.endpoints.select(&profile)?;
            let deadline =
                deadline.min(started + Duration::from_millis(u64::from(profile.timeout_ms)));
            completion_before_tracked(
                &profile,
                (
                    self.model_grant,
                    self.actor,
                    &self.config_grant.scope,
                    capability,
                ),
                request,
                endpoint,
                |reference| async move {
                    if reference.scope != self.config_grant.scope {
                        return Err(ModelError::Denied);
                    }
                    let value = self
                        .secrets
                        .resolve_with_workload_identity(
                            self.actor,
                            &reference.name,
                            (self.secret_grant, self.decryption_grant),
                            (self.key_provider, self.workload_login, assertion),
                            &mut sql,
                            &mut authenticate,
                        )
                        .await
                        .map_err(model_error)?
                        .ok_or(ModelError::Unavailable)?;
                    std::str::from_utf8(&value)
                        .map(str::to_owned)
                        .map_err(|_| ModelError::Unavailable)
                },
                deadline,
                attempted,
            )
            .await
        })
        .await
        .map_err(|_| ModelError::Timeout)?
    }
}

fn configuration_error(error: Error) -> ConfigError {
    match error {
        Error::Denied | Error::Authentication => ConfigError::Denied,
        Error::Exhausted => ConfigError::Exhausted,
        _ => ConfigError::Unavailable,
    }
}
fn model_error(error: Error) -> ModelError {
    match error {
        Error::Denied | Error::Authentication => ModelError::Denied,
        Error::Exhausted => ModelError::Exhausted,
        _ => ModelError::Unavailable,
    }
}
