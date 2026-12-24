//! Explicit plaintext development storage, separate from signing keys and from
//! production secret backends. Runtime authorization always precedes disk reads.
use fastgentic_provider_contracts::{
    Scope,
    value_secrets::{
        AdminGrant, AdminOperation, Metadata, RuntimeGrant, SecretError, State, next_metadata,
    },
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
pub mod config;
#[cfg(unix)]
mod private_fs;
#[cfg(unix)]
mod runtime_cache;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Denied,
    ProductionForbidden,
    UnsupportedPlatform,
    Corrupt,
    Busy,
    Io,
    CommitUncertain,
    Secret(SecretError),
    Configuration(fastgentic_provider_contracts::ConfigError),
    ConfigAdmin(fastgentic_provider_contracts::config_admin::Error),
    Exhausted,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "local value operation failed: {self:?}")
    }
}
impl std::error::Error for Error {}
impl From<SecretError> for Error {
    fn from(value: SecretError) -> Self {
        Self::Secret(value)
    }
}
impl From<fastgentic_provider_contracts::ConfigError> for Error {
    fn from(value: fastgentic_provider_contracts::ConfigError) -> Self {
        Self::Configuration(value)
    }
}
impl From<fastgentic_provider_contracts::config_admin::Error> for Error {
    fn from(value: fastgentic_provider_contracts::config_admin::Error) -> Self {
        Self::ConfigAdmin(value)
    }
}
impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::Io
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    metadata: Metadata,
    value: Option<String>,
}

/// Deliberately implements neither Debug nor Serialize. A caller must explicitly
/// consume the native value; metadata/list APIs cannot accidentally print it.
pub struct SecretValue(String);
impl SecretValue {
    pub fn into_inner(self) -> String {
        self.0
    }
}

pub struct LocalSecrets {
    scope: Scope,
    ignored: bool,
    #[cfg(unix)]
    directory: private_fs::Directory,
    #[cfg(unix)]
    cache: std::sync::Mutex<runtime_cache::Cache>,
}
impl LocalSecrets {
    /// Check an existing scoped credential without opening an administrative
    /// store or creating directories, locks, ignore files or records.
    pub fn verify_reference(
        project: &Path,
        grant: &RuntimeGrant,
        actor: &str,
        name: &str,
    ) -> Result<(), Error> {
        grant.authorize(actor, &grant.scope, name)?;
        grant.scope.validate()?;
        if grant.scope.environment != "local" {
            return Err(Error::ProductionForbidden);
        }
        #[cfg(unix)]
        {
            let scope = grant.scope.clone();
            let mut directory = private_fs::Directory::project(project)?;
            for field in [
                ".fastgentic",
                "local-values",
                &scope.project,
                &scope.environment,
                &scope.application,
                &scope.tenant,
            ] {
                directory = directory.existing_child(field)?;
            }
            let store = Self {
                directory,
                scope,
                ignored: false,
                cache: Default::default(),
            };
            if !store
                .records()?
                .get(name)
                .and_then(|r| r.value.as_deref())
                .is_some_and(|v| !v.is_empty())
            {
                return Err(SecretError::Missing.into());
            }
            Ok(())
        }
        #[cfg(not(unix))]
        {
            let _ = project;
            Err(Error::UnsupportedPlatform)
        }
    }

    /// An explicit development choice. No production/default fallback exists.
    pub fn open_development(project: &Path, scope: Scope) -> Result<Self, Error> {
        scope.validate().map_err(|_| Error::Denied)?;
        if matches!(
            scope.environment.to_ascii_lowercase().as_str(),
            "prod" | "production" | "staging"
        ) {
            return Err(Error::ProductionForbidden);
        }
        #[cfg(unix)]
        {
            let (mut directory, ignored) = private_fs::Directory::development(project)?;
            for name in [
                &scope.project,
                &scope.environment,
                &scope.application,
                &scope.tenant,
            ] {
                directory = directory.child(name)?;
            }
            Ok(Self {
                scope,
                ignored,
                directory,
                cache: std::sync::Mutex::new(runtime_cache::Cache::default()),
            })
        }
        #[cfg(not(unix))]
        {
            let _ = project;
            Err(Error::UnsupportedPlatform)
        }
    }
    /// Existing ignore files are preserved, even if their rules need attention.
    pub fn ignored_by_local_rule(&self) -> bool {
        self.ignored
    }
    #[cfg(unix)]
    fn records(&self) -> Result<BTreeMap<String, Record>, Error> {
        let records: BTreeMap<String, Record> = self.directory.read_env("secrets.env")?;
        for (name, record) in &records {
            record.metadata.validate()?;
            if record.metadata.scope != self.scope
                || record.metadata.name != *name
                || record
                    .value
                    .as_ref()
                    .is_some_and(|value| value.len() > 4096)
                || (record.metadata.state == State::Present) != record.value.is_some()
            {
                return Err(Error::Corrupt);
            }
        }
        Ok(records)
    }
    #[cfg(unix)]
    fn save(&self, records: &BTreeMap<String, Record>) -> Result<(), Error> {
        self.directory.write_env("secrets.env", records)
    }
    pub fn mutate(
        &self,
        grant: &AdminGrant,
        actor: &str,
        name: &str,
        operation: AdminOperation,
        expected: Option<u64>,
        value: Option<String>,
    ) -> Result<Metadata, Error> {
        grant.authorize(actor, &self.scope, name, operation)?;
        if operation == AdminOperation::List
            || (operation == AdminOperation::Remove) != value.is_none()
            || value
                .as_ref()
                .is_some_and(|value| value.is_empty() || value.len() > 4096)
        {
            return Err(Error::Secret(SecretError::InvalidRequest));
        }
        #[cfg(unix)]
        {
            let _lock = self.directory.lock()?;
            // Clear before a write, including an uncertain post-rename failure.
            self.cache.lock().map_err(|_| Error::Io)?.clear();
            let mut records = self.records()?;
            let metadata = next_metadata(
                grant,
                actor,
                &self.scope,
                name,
                operation,
                expected,
                records.get(name).map(|record| &record.metadata),
            )?;
            if records.len() >= 256 && !records.contains_key(name) {
                return Err(Error::Secret(SecretError::Exhausted));
            }
            records.insert(
                name.into(),
                Record {
                    metadata: metadata.clone(),
                    value,
                },
            );
            self.save(&records)?;
            Ok(metadata)
        }
        #[cfg(not(unix))]
        {
            let _ = expected;
            Err(Error::UnsupportedPlatform)
        }
    }
    pub fn list(&self, grant: &AdminGrant, actor: &str) -> Result<Vec<Metadata>, Error> {
        // Check authority before opening even an existing cache/storage file.
        if grant.actor != actor
            || grant.scope != self.scope
            || !grant.operations.contains(&AdminOperation::List)
        {
            return Err(Error::Denied);
        }
        #[cfg(unix)]
        {
            let _lock = self.directory.lock()?;
            Ok(self
                .records()?
                .into_iter()
                .filter(|(name, _)| grant.names.contains(name))
                .map(|(_, record)| record.metadata)
                .collect())
        }
        #[cfg(not(unix))]
        {
            Err(Error::UnsupportedPlatform)
        }
    }
    /// Native operator projection after owner-only project/storage checks. This
    /// is not a runtime value-resolution API and never returns secret values.
    pub fn operator_metadata(&self) -> Result<Vec<Metadata>, Error> {
        #[cfg(unix)]
        {
            let _lock = self.directory.lock()?;
            Ok(self
                .records()?
                .into_values()
                .map(|record| record.metadata)
                .collect())
        }
        #[cfg(not(unix))]
        {
            Err(Error::UnsupportedPlatform)
        }
    }
    pub fn resolve(
        &self,
        grant: &RuntimeGrant,
        actor: &str,
        name: &str,
    ) -> Result<SecretValue, Error> {
        grant.authorize(actor, &self.scope, name)?;
        #[cfg(unix)]
        {
            let _lock = self.directory.lock()?;
            let stamp = self.directory.stamp("secrets.env")?;
            let mut cache = self.cache.lock().map_err(|_| Error::Io)?;
            cache.observe(stamp);
            if let Some(value) = cache.get(name) {
                return Ok(SecretValue(value));
            }
            let value = self
                .records()?
                .remove(name)
                .and_then(|record| record.value)
                .ok_or(SecretError::Missing)?;
            cache.insert(name, &value);
            Ok(SecretValue(value))
        }
        #[cfg(not(unix))]
        {
            Err(Error::UnsupportedPlatform)
        }
    }
}
