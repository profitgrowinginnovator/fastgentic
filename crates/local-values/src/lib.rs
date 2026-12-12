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
#[cfg(unix)]
mod private_fs;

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
}
impl LocalSecrets {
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
            let mut directory = private_fs::Directory::project(project)?;
            for name in [".fastgentic", "local-values"] {
                directory = directory.child(name)?;
            }
            let ignored = {
                let _lock = directory.lock()?;
                match directory.read(".gitignore", 8192)? {
                    Some(bytes) => std::str::from_utf8(&bytes)
                        .is_ok_and(|text| text.lines().any(|line| line == "*")),
                    None => {
                        directory.replace(".gitignore", b"*\n!.gitignore\n")?;
                        true
                    }
                }
            };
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
        let Some(bytes) = self.directory.read("secrets.env", 1024 * 1024)? else {
            return Ok(BTreeMap::new());
        };
        let text = std::str::from_utf8(&bytes).map_err(|_| Error::Corrupt)?;
        let mut records = BTreeMap::new();
        for line in text.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, quoted) = line.split_once('=').ok_or(Error::Corrupt)?;
            let key = key.strip_prefix("FG_").ok_or(Error::Corrupt)?;
            let name = String::from_utf8(hex::decode(key).map_err(|_| Error::Corrupt)?)
                .map_err(|_| Error::Corrupt)?;
            let json: String = serde_json::from_str(quoted).map_err(|_| Error::Corrupt)?;
            let record: Record = serde_json::from_str(&json).map_err(|_| Error::Corrupt)?;
            record.metadata.validate()?;
            if record.metadata.scope != self.scope
                || record.metadata.name != name
                || records.len() >= 256
                || record
                    .value
                    .as_ref()
                    .is_some_and(|value| value.len() > 4096)
                || (record.metadata.state == State::Present) != record.value.is_some()
                || records.insert(name, record).is_some()
            {
                return Err(Error::Corrupt);
            }
        }
        Ok(records)
    }
    #[cfg(unix)]
    fn save(&self, records: &BTreeMap<String, Record>) -> Result<(), Error> {
        let mut bytes =
            b"# Fastgentic private development values; never source or commit this file.\n"
                .to_vec();
        for (name, record) in records {
            let json = serde_json::to_string(record).map_err(|_| Error::Corrupt)?;
            let quoted = serde_json::to_string(&json).map_err(|_| Error::Corrupt)?;
            bytes.extend_from_slice(format!("FG_{}={quoted}\n", hex::encode(name)).as_bytes());
        }
        if bytes.len() > 1024 * 1024 {
            return Err(Error::Secret(SecretError::Exhausted));
        }
        self.directory.replace("secrets.env", &bytes)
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
            let value = self
                .records()?
                .remove(name)
                .and_then(|record| record.value)
                .ok_or(SecretError::Missing)?;
            Ok(SecretValue(value))
        }
        #[cfg(not(unix))]
        {
            Err(Error::UnsupportedPlatform)
        }
    }
}
