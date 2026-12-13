//! Native SDK composition of signed configuration/identity/SQL and Vault JWT.
//! Callbacks are trusted deployment routes, never worker-supplied projections.
//! This does not configure or package the standalone adapter's production mode.
use crate::{native::chat_before, native_service::EndpointRegistry};
use fastgentic_provider_contracts::{
    ConfigError, RuntimeConfigGrant,
    model::{Capability, ChatRequest, ChatResult, Grant, ModelError},
    value_secrets::RuntimeGrant,
};
use fastgentic_value_secrets::{
    Error, VaultTransit, configuration, model, records, workload::JwtLogin,
};
use rig_core::serde_json::Value;
use std::time::Duration;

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
    /// One inference attempt. Profile lookup, identity, SQL, workload login and
    /// inference share an absolute deadline. A shorter resolved profile timeout
    /// includes time already spent looking it up. No inline/cached fallback.
    pub async fn chat<S, Sql, A, Auth, J, Assertion>(
        &self,
        config_key: &str,
        request: &ChatRequest,
        mut sql: S,
        mut authenticate: A,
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
            chat_before(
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
