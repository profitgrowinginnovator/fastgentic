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
    if grant.actor != actor
        || grant.scope != configuration.scope
        || !grant.profiles.contains(name)
        || !grant.capabilities.contains(&capability)
    {
        return Err(ModelError::Denied);
    }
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
