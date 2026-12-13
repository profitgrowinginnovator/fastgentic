//! Native SDK composition of signed configuration/identity/SQL and Vault JWT.
//! Callbacks are trusted deployment routes, never worker-supplied projections.
//! This does not configure or package the standalone adapter's production mode.
#[cfg(feature = "signed-database")]
pub mod signed;
use crate::{native::chat_before_tracked, native_service::EndpointRegistry};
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
        crate::native_service::serve_one_backend(stream, binding, |request| async move {
            self.chat_reply(config_key, &request, sql, authenticate, assertion)
                .await
        })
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
        self.chat_tracked(config_key, request, sql, authenticate, assertion, None)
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
            .chat_tracked(
                config_key,
                request,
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
    async fn chat_tracked<S, Sql, A, Auth, J, Assertion>(
        &self,
        config_key: &str,
        request: &ChatRequest,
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
                (config_key, &request.profile, Capability::Chat),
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
            chat_before_tracked(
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
