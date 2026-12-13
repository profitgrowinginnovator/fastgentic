//! Native named-profile lookup through the existing signed configuration route.
//! The caller supplies trusted grants and a signed dispatch, never worker-owned
//! SQL or identity. The adapter's absolute deadline bounds this async lookup.
//! The caller must refresh authenticated identity before each lookup; these
//! in-memory grant structs are not authentication or a renewable identity lease.
use crate::configuration::StoreBinding;
use fastgentic_provider_contracts::{
    ConfigError, Resolution, RuntimeConfigGrant, Source,
    model::{Capability, Grant, ModelError, Profile},
};
use serde_json::Value;

/// Exact configuration/profile identity permission, distinct from value unwrap.
pub fn permission(
    scope: &fastgentic_provider_contracts::Scope,
    key: &str,
    name: &str,
) -> Result<String, ModelError> {
    scope.validate().map_err(|_| ModelError::InvalidProfile)?;
    fastgentic_provider_contracts::identifier(key).map_err(|_| ModelError::InvalidProfile)?;
    fastgentic_provider_contracts::identifier(name).map_err(|_| ModelError::InvalidProfile)?;
    let encoded = serde_json::to_vec(&("fastgentic.model-profile.read.v1", scope, key, name))
        .map_err(|_| ModelError::InvalidProfile)?;
    Ok(format!(
        "model-profile:read:{}",
        hex::encode(ring::digest::digest(&ring::digest::SHA256, &encoded).as_ref())
    ))
}

/// Authenticate through the deployment's existing signed identity route before
/// SQL, then recheck the same lease before returning a newly resolved profile.
/// A worker-supplied projection is never an acceptable authenticate callback.
pub async fn resolve_with_identity<F, Fut, A, Auth>(
    binding: &StoreBinding,
    authority: (&RuntimeConfigGrant, &Grant, &str),
    selection: (&str, &str, Capability),
    dispatch: F,
    authenticate: A,
) -> Result<(Profile, Source), ModelError>
where
    F: FnOnce(Value) -> Fut,
    Fut: std::future::Future<Output = Result<Value, ConfigError>>,
    A: FnOnce(Value) -> Auth,
    Auth: std::future::Future<Output = Result<Value, crate::Error>>,
{
    let (configuration, grant, actor) = authority;
    let (key, name, capability) = selection;
    authorize_selection(configuration, grant, actor, name, capability)?;
    // Validate the exact binding/key before consulting identity or the backend.
    let _ = binding.get(configuration, key, 2).map_err(error)?;
    let permission = permission(&configuration.scope, key, name)?;
    let reply = authenticate(serde_json::json!({"op":"authorize","scopes":[permission]}))
        .await
        .map_err(identity_error)?;
    let lease =
        crate::identity::Lease::checked_permission(actor, &configuration.scope, &permission, reply)
            .map_err(identity_error)?;
    lease.check().map_err(identity_error)?;
    let result = resolve(binding, authority, selection, dispatch).await?;
    lease.check().map_err(identity_error)?;
    Ok(result)
}

fn identity_error(error: crate::Error) -> ModelError {
    match error {
        crate::Error::Denied | crate::Error::Authentication => ModelError::Denied,
        crate::Error::Exhausted => ModelError::Exhausted,
        _ => ModelError::Unavailable,
    }
}

fn authorize_selection(
    configuration: &RuntimeConfigGrant,
    grant: &Grant,
    actor: &str,
    name: &str,
    capability: Capability,
) -> Result<(), ModelError> {
    if grant.actor != actor
        || grant.scope != configuration.scope
        || !grant.profiles.contains(name)
        || !grant.capabilities.contains(&capability)
    {
        return Err(ModelError::Denied);
    }
    Ok(())
}

/// Read the primary on every invocation. Removal, outage or invalid records
/// never fall back to an inline profile or a previous configuration revision.
pub async fn resolve<F, Fut>(
    binding: &StoreBinding,
    authority: (&RuntimeConfigGrant, &Grant, &str),
    selection: (&str, &str, Capability),
    dispatch: F,
) -> Result<(Profile, Source), ModelError>
where
    F: FnOnce(Value) -> Fut,
    Fut: std::future::Future<Output = Result<Value, ConfigError>>,
{
    let (configuration, grant, actor) = authority;
    let (key, name, capability) = selection;
    authorize_selection(configuration, grant, actor, name, capability)?;
    let request = binding.get(configuration, key, 2).map_err(error)?;
    let reply = dispatch(request).await.map_err(error)?;
    let Resolution::Value { value, source } =
        binding.resolve(configuration, key, &reply).map_err(error)?
    else {
        return Err(ModelError::InvalidProfile);
    };
    let profile: Profile = serde_json::from_value(value).map_err(|_| ModelError::InvalidProfile)?;
    if profile.name != name {
        return Err(ModelError::InvalidProfile);
    }
    profile.authorize(grant, actor, &configuration.scope, capability)?;
    Ok((profile, source))
}

fn error(error: ConfigError) -> ModelError {
    match error {
        ConfigError::Denied => ModelError::Denied,
        ConfigError::Unavailable => ModelError::Unavailable,
        ConfigError::Exhausted => ModelError::Exhausted,
        _ => ModelError::InvalidProfile,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastgentic_provider_contracts::Scope;

    #[tokio::test]
    async fn denied_profile_lookups_never_dispatch_and_outages_never_fall_back() {
        let scope = Scope {
            project: "fixture".into(),
            environment: "local".into(),
            application: "review".into(),
            tenant: "firm".into(),
        };
        let binding = StoreBinding::new(scope.clone()).unwrap();
        let configuration = RuntimeConfigGrant {
            scope: scope.clone(),
            allowed_keys: ["model.review".into()].into(),
        };
        let grant = Grant {
            actor: "runtime".into(),
            scope,
            profiles: ["review".into()].into(),
            capabilities: [Capability::Chat].into(),
            secret_handles: Default::default(),
        };
        for index in 0..6 {
            let mut configuration = configuration.clone();
            let mut grant = grant.clone();
            match index {
                0 => grant.actor = "foreign".into(),
                1 => grant.scope.tenant = "foreign".into(),
                2 => {
                    grant.profiles.clear();
                }
                3 => {
                    grant.capabilities.clear();
                }
                4 => {
                    configuration.allowed_keys.clear();
                }
                _ => {
                    configuration.scope.application = "foreign".into();
                    grant.scope = configuration.scope.clone();
                }
            }
            assert!(matches!(
                resolve(
                    &binding,
                    (&configuration, &grant, "runtime"),
                    ("model.review", "review", Capability::Chat),
                    |_| async { panic!("denied profile reached SQL") },
                )
                .await,
                Err(ModelError::Denied)
            ));
            assert!(matches!(
                resolve_with_identity(
                    &binding,
                    (&configuration, &grant, "runtime"),
                    ("model.review", "review", Capability::Chat),
                    |_| async { panic!("denied profile reached SQL") },
                    |_| async { panic!("denied profile reached identity") },
                )
                .await,
                Err(ModelError::Denied)
            ));
        }
        let required = permission(&configuration.scope, "model.review", "review").unwrap();
        assert_ne!(
            required,
            crate::identity::permission(&configuration.scope, "model.review").unwrap()
        );
        assert_ne!(
            required,
            permission(&configuration.scope, "model.other", "review").unwrap()
        );
        assert_ne!(
            required,
            permission(&configuration.scope, "model.review", "other").unwrap()
        );
        let mut other_scope = configuration.scope.clone();
        other_scope.application = "other".into();
        assert_ne!(
            required,
            permission(&other_scope, "model.review", "review").unwrap()
        );
        for index in 0..5 {
            let expires = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64
                + 30_000;
            let mut projection = serde_json::json!({"contract_version":1,"actor":"runtime",
                "tenant":"firm","scopes":[required],"expires_unix_ms":expires});
            match index {
                0 => projection["actor"] = serde_json::json!("foreign"),
                1 => projection["tenant"] = serde_json::json!("foreign"),
                2 => {
                    projection["scopes"] = serde_json::json!([crate::identity::permission(
                        &configuration.scope,
                        "model.review"
                    )
                    .unwrap()])
                }
                3 => projection["expires_unix_ms"] = serde_json::json!(0),
                _ => projection["unknown"] = serde_json::json!(true),
            }
            assert!(matches!(
                resolve_with_identity(
                    &binding,
                    (&configuration, &grant, "runtime"),
                    ("model.review", "review", Capability::Chat),
                    |_| async { panic!("invalid signed projection reached SQL") },
                    |_| async { Ok(projection) },
                )
                .await,
                Err(ModelError::Denied)
            ));
        }
        assert!(matches!(
            resolve(
                &binding,
                (&configuration, &grant, "runtime"),
                ("model.review", "review", Capability::Chat),
                |_| async { Err(ConfigError::Unavailable) },
            )
            .await,
            Err(ModelError::Unavailable)
        ));
    }
}
