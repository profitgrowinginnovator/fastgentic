//! Configuration administration is separate from runtime, secret and signing grants.
use crate::{
    ConfigError, ConfigRecord, ConfigScope, ConfigState, RuntimeConfigGrant, Scope, identifier,
    resolve_config,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Operation {
    Add,
    Update,
    Remove,
    List,
}
#[derive(Clone, Debug)]
pub struct Grant {
    pub actor: String,
    pub scope: ConfigScope,
    pub keys: BTreeSet<String>,
    pub operations: BTreeSet<Operation>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Change {
    Add { value: serde_json::Value },
    Update { value: serde_json::Value },
    Remove,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mutation {
    pub schema_version: u32,
    pub scope: ConfigScope,
    pub key: String,
    pub expected_version: Option<u64>,
    pub change: Change,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Error {
    Denied,
    InvalidRequest,
    InvalidRecord,
    AlreadyExists,
    Missing,
    Conflict,
    Exhausted,
    Value(ConfigError),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Self::Value(error) = self {
            write!(f, "{error}")
        } else {
            write!(f, "configuration administration rejected: {self:?}")
        }
    }
}
impl std::error::Error for Error {}
impl Grant {
    pub fn authorize(
        &self,
        actor: &str,
        scope: &ConfigScope,
        key: &str,
        operation: Operation,
    ) -> Result<(), Error> {
        if self.actor != actor
            || self.scope != *scope
            || !self.keys.contains(key)
            || !self.operations.contains(&operation)
        {
            return Err(Error::Denied);
        }
        identifier(actor)
            .and_then(|_| identifier(key))
            .map_err(|_| Error::InvalidRequest)
    }
}
/// Apply while holding the backend transaction/lock. This never grants a worker
/// additional authority and does not perform a separate signing/secret operation.
pub fn next_record(
    grant: &Grant,
    actor: &str,
    requested: &Scope,
    mutation: &Mutation,
    current: Option<&ConfigRecord>,
) -> Result<ConfigRecord, Error> {
    let operation = match mutation.change {
        Change::Add { .. } => Operation::Add,
        Change::Update { .. } => Operation::Update,
        Change::Remove => Operation::Remove,
    };
    grant.authorize(actor, &mutation.scope, &mutation.key, operation)?;
    requested.validate().map_err(|_| Error::InvalidRequest)?;
    if mutation.schema_version != 1 || mutation.scope.priority(requested).is_none() {
        return Err(Error::InvalidRequest);
    }
    if let Some(current) = current
        && (current.scope != mutation.scope
            || current.key != mutation.key
            || current.schema_version != 1
            || current.version == 0)
    {
        return Err(Error::InvalidRecord);
    }
    let version = match operation {
        Operation::Add => {
            if mutation.expected_version.is_some() {
                return Err(Error::InvalidRequest);
            }
            if current.is_some() {
                return Err(Error::AlreadyExists);
            }
            1
        }
        Operation::Update | Operation::Remove => {
            let record = current.ok_or(Error::Missing)?;
            if mutation.expected_version != Some(record.version) {
                return Err(Error::Conflict);
            }
            if operation == Operation::Remove && record.state == ConfigState::Removed {
                return Err(Error::Missing);
            }
            record.version.checked_add(1).ok_or(Error::Exhausted)?
        }
        Operation::List => return Err(Error::InvalidRequest),
    };
    let state = match &mutation.change {
        Change::Add { value } | Change::Update { value } => ConfigState::Value {
            value: value.clone(),
        },
        Change::Remove => ConfigState::Removed,
    };
    if serde_json::to_vec(&state)
        .map_err(|_| Error::InvalidRequest)?
        .len()
        > 65536
    {
        return Err(Error::Exhausted);
    }
    let record = ConfigRecord {
        schema_version: 1,
        key: mutation.key.clone(),
        scope: mutation.scope.clone(),
        version,
        state,
    };
    let runtime = RuntimeConfigGrant {
        scope: requested.clone(),
        allowed_keys: [mutation.key.clone()].into(),
    };
    resolve_config(
        &runtime,
        requested,
        &mutation.key,
        std::slice::from_ref(&record),
    )
    .map_err(Error::Value)?;
    Ok(record)
}
