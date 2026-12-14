//! Provider-owned v1 configuration contracts, outside the frozen runtime ABI.
//! Grants must come from authenticated signed context, never from worker JSON.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

pub mod config_admin;
pub mod env_codec;
pub mod key_provider;
pub mod model;
pub mod value_secrets;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub project: String,
    pub environment: String,
    pub application: String,
    pub tenant: String,
}
impl Scope {
    pub fn validate(&self) -> Result<(), ConfigError> {
        for field in [
            &self.project,
            &self.environment,
            &self.application,
            &self.tenant,
        ] {
            identifier(field)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "layer", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ConfigScope {
    Platform {
        project: String,
    },
    Environment {
        project: String,
        environment: String,
    },
    Application {
        project: String,
        environment: String,
        application: String,
    },
    TenantApplication {
        project: String,
        environment: String,
        application: String,
        tenant: String,
    },
}
impl ConfigScope {
    fn priority(&self, requested: &Scope) -> Option<u8> {
        match self {
            Self::Platform { project } if project == &requested.project => Some(0),
            Self::Environment {
                project,
                environment,
            } if project == &requested.project && environment == &requested.environment => Some(1),
            Self::Application {
                project,
                environment,
                application,
            } if project == &requested.project
                && environment == &requested.environment
                && application == &requested.application =>
            {
                Some(2)
            }
            Self::TenantApplication {
                project,
                environment,
                application,
                tenant,
            } if project == &requested.project
                && environment == &requested.environment
                && application == &requested.application
                && tenant == &requested.tenant =>
            {
                Some(3)
            }
            _ => None,
        }
    }
}

/// Configuration is non-secret. Credential references belong in typed model
/// profiles; plaintext credentials must use the separate value-secret API.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ConfigState {
    Value { value: Value },
    Removed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigRecord {
    pub schema_version: u32,
    pub key: String,
    pub scope: ConfigScope,
    pub version: u64,
    pub state: ConfigState,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub scope: ConfigScope,
    pub version: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Resolution {
    Value { value: Value, source: Source },
    Removed { source: Source },
    Missing,
}

/// Runtime configuration read authority only. This grants neither secret
/// administration/value reads nor the existing signing-key operations.
#[derive(Clone, Debug)]
pub struct RuntimeConfigGrant {
    pub scope: Scope,
    pub allowed_keys: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConfigError {
    Denied,
    InvalidIdentifier,
    InvalidRecord,
    AmbiguousLayer,
    SecretDesignatedField,
    InvalidRequest,
    UnsupportedSchema,
    UnsupportedOperation,
    Unavailable,
    Exhausted,
}
impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Denied => "configuration access denied",
            Self::InvalidIdentifier => "invalid configuration identifier",
            Self::InvalidRecord => "invalid configuration record",
            Self::AmbiguousLayer => "ambiguous configuration source layer",
            Self::SecretDesignatedField => "use the value-secret API for credential fields",
            Self::InvalidRequest => "invalid configuration request",
            Self::UnsupportedSchema => "unsupported configuration schema",
            Self::UnsupportedOperation => "unsupported configuration operation",
            Self::Unavailable => "configuration backend unavailable",
            Self::Exhausted => "configuration resource bound exceeded",
        })
    }
}
impl std::error::Error for ConfigError {}

/// Read-only provider outcomes, including explicit known rejections. A rejected
/// operation is never a successful resolution and carries no configuration value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ConfigReply {
    Resolved {
        schema_version: u32,
        resolution: Resolution,
    },
    Rejected {
        schema_version: u32,
        code: ConfigError,
    },
}

pub fn identifier(value: &str) -> Result<(), ConfigError> {
    if value.is_empty()
        || value.len() > 128
        || value == "."
        || value == ".."
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    {
        Err(ConfigError::InvalidIdentifier)
    } else {
        Ok(())
    }
}

fn non_secret(key: &str, value: &Value) -> Result<(), ConfigError> {
    fn designated(key: &str) -> bool {
        key.split('.').any(|part| {
            let name: String = part
                .chars()
                .filter(|c| !matches!(c, '-' | '_'))
                .flat_map(char::to_lowercase)
                .collect();
            matches!(
                name.as_str(),
                "password"
                    | "apikey"
                    | "accesstoken"
                    | "refreshtoken"
                    | "clientsecret"
                    | "privatekey"
                    | "credential"
                    | "credentials"
                    | "authorization"
                    | "bearer"
                    | "token"
                    | "secret"
            )
        })
    }
    if designated(key) {
        return Err(ConfigError::SecretDesignatedField);
    }
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                non_secret(name, value)?;
            }
        }
        Value::Array(values) => {
            for value in values {
                non_secret("", value)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Authorize before reading records, including when a caller supplies cached
/// records. Tombstones stop fallback; unrelated scope records are never candidates.
pub fn resolve_config(
    grant: &RuntimeConfigGrant,
    requested: &Scope,
    key: &str,
    records: &[ConfigRecord],
) -> Result<Resolution, ConfigError> {
    if grant.scope != *requested || !grant.allowed_keys.contains(key) {
        return Err(ConfigError::Denied);
    }
    requested.validate()?;
    identifier(key)?;
    let mut selected: Option<(u8, &ConfigRecord)> = None;
    let mut seen = BTreeSet::new();
    for record in records {
        if record.key != key {
            continue;
        }
        let Some(priority) = record.scope.priority(requested) else {
            continue;
        };
        if record.schema_version != SCHEMA_VERSION || record.version == 0 {
            return Err(ConfigError::InvalidRecord);
        }
        if !seen.insert(priority) {
            return Err(ConfigError::AmbiguousLayer);
        }
        if let ConfigState::Value { value } = &record.state {
            non_secret(key, value)?;
        }
        if selected.is_none_or(|(rank, _)| priority > rank) {
            selected = Some((priority, record));
        }
    }
    let Some((_, record)) = selected else {
        return Ok(Resolution::Missing);
    };
    let source = Source {
        scope: record.scope.clone(),
        version: record.version,
    };
    Ok(match &record.state {
        ConfigState::Value { value } => Resolution::Value {
            value: value.clone(),
            source,
        },
        ConfigState::Removed => Resolution::Removed { source },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn scope() -> Scope {
        Scope {
            project: "project".into(),
            environment: "local".into(),
            application: "app".into(),
            tenant: "firm-a".into(),
        }
    }
    fn record(scope: ConfigScope, state: ConfigState, version: u64) -> ConfigRecord {
        ConfigRecord {
            schema_version: 1,
            key: "model.profile".into(),
            scope,
            version,
            state,
        }
    }
    fn grant() -> RuntimeConfigGrant {
        RuntimeConfigGrant {
            scope: scope(),
            allowed_keys: BTreeSet::from(["model.profile".into()]),
        }
    }
    fn tenant(tenant: &str) -> ConfigScope {
        ConfigScope::TenantApplication {
            project: "project".into(),
            environment: "local".into(),
            application: "app".into(),
            tenant: tenant.into(),
        }
    }
    #[test]
    fn scoped_override_tombstone_and_absence_have_distinct_meanings() {
        let base = record(
            ConfigScope::Platform {
                project: "project".into(),
            },
            ConfigState::Value {
                value: json!("default"),
            },
            1,
        );
        let override_record = record(
            tenant("firm-a"),
            ConfigState::Value {
                value: json!("tenant-profile"),
            },
            2,
        );
        let resolved = resolve_config(
            &grant(),
            &scope(),
            "model.profile",
            &[base.clone(), override_record],
        )
        .unwrap();
        assert!(
            matches!(resolved, Resolution::Value { value, source: Source {version:2, ..} } if value == "tenant-profile")
        );
        let removed = record(tenant("firm-a"), ConfigState::Removed, 3);
        assert!(matches!(
            resolve_config(&grant(), &scope(), "model.profile", &[base, removed]).unwrap(),
            Resolution::Removed {
                source: Source { version: 3, .. }
            }
        ));
        assert_eq!(
            resolve_config(&grant(), &scope(), "model.profile", &[]),
            Ok(Resolution::Missing)
        );
    }
    #[test]
    fn authorization_and_tenant_isolation_apply_before_resolution() {
        let other = record(
            tenant("firm-b"),
            ConfigState::Value {
                value: json!("other-profile"),
            },
            1,
        );
        assert_eq!(
            resolve_config(&grant(), &scope(), "model.profile", &[other]),
            Ok(Resolution::Missing)
        );
        let mut requested = scope();
        requested.tenant = "firm-b".into();
        assert_eq!(
            resolve_config(&grant(), &requested, "model.profile", &[]),
            Err(ConfigError::Denied)
        );
        assert_eq!(
            resolve_config(&grant(), &scope(), "not-granted", &[]),
            Err(ConfigError::Denied)
        );
        let revoked = RuntimeConfigGrant {
            scope: scope(),
            allowed_keys: BTreeSet::new(),
        };
        assert_eq!(
            resolve_config(&revoked, &scope(), "model.profile", &[]),
            Err(ConfigError::Denied)
        );
    }
    #[test]
    fn ambiguity_and_secret_designated_values_fail_safely() {
        let value = record(
            tenant("firm-a"),
            ConfigState::Value { value: json!("a") },
            1,
        );
        assert_eq!(
            resolve_config(&grant(), &scope(), "model.profile", &[value.clone(), value]),
            Err(ConfigError::AmbiguousLayer)
        );
        let secret = record(
            tenant("firm-a"),
            ConfigState::Value {
                value: json!({"settings":[{"api_key":"credential-canary"}]}),
            },
            1,
        );
        let error = resolve_config(&grant(), &scope(), "model.profile", &[secret]).unwrap_err();
        assert_eq!(error, ConfigError::SecretDesignatedField);
        assert!(!error.to_string().contains("credential-canary"));
    }
}
