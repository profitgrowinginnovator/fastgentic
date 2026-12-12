//! Value-secret authority and version contracts. Signing keys are a separate API.
use crate::{SCHEMA_VERSION, Scope, identifier};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdminOperation {
    Add,
    Update,
    Remove,
    List,
}

/// Construct from trusted operator identity, never from worker JSON.
#[derive(Clone, Debug)]
pub struct AdminGrant {
    pub actor: String,
    pub scope: Scope,
    pub names: BTreeSet<String>,
    pub operations: BTreeSet<AdminOperation>,
}

/// Admin and signing authority do not imply this runtime authority.
#[derive(Clone, Debug)]
pub struct RuntimeGrant {
    pub actor: String,
    pub scope: Scope,
    pub handles: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Present,
    Removed,
}

/// The complete list projection. It deliberately has no value/ciphertext field.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub schema_version: u32,
    pub scope: Scope,
    pub name: String,
    pub version: u64,
    pub state: State,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SecretError {
    Denied,
    InvalidRequest,
    InvalidRecord,
    AlreadyExists,
    Missing,
    Conflict,
    Exhausted,
}
impl std::fmt::Display for SecretError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "value-secret operation rejected: {self:?}")
    }
}
impl std::error::Error for SecretError {}

impl Metadata {
    pub fn validate(&self) -> Result<(), SecretError> {
        if self.schema_version != SCHEMA_VERSION
            || self.version == 0
            || self.scope.validate().is_err()
            || identifier(&self.name).is_err()
        {
            return Err(SecretError::InvalidRecord);
        }
        Ok(())
    }
    /// Canonical authenticated data for a particular encrypted record version.
    /// This does not implement encryption or claim a qualified key backend.
    pub fn authenticated_data(&self) -> Result<Vec<u8>, SecretError> {
        self.validate()?;
        serde_json::to_vec(&(
            "fastgentic.value-secret.aad.v1",
            &self.scope,
            &self.name,
            self.version,
            self.state,
        ))
        .map_err(|_| SecretError::InvalidRecord)
    }
}
impl RuntimeGrant {
    /// Call on every resolution, including cache hits and resumed executions.
    pub fn authorize(&self, actor: &str, scope: &Scope, handle: &str) -> Result<(), SecretError> {
        if self.actor != actor || self.scope != *scope || !self.handles.contains(handle) {
            return Err(SecretError::Denied);
        }
        if identifier(actor).is_err() || scope.validate().is_err() || identifier(handle).is_err() {
            return Err(SecretError::InvalidRequest);
        }
        Ok(())
    }
}
impl AdminGrant {
    pub fn authorize(
        &self,
        actor: &str,
        scope: &Scope,
        name: &str,
        operation: AdminOperation,
    ) -> Result<(), SecretError> {
        if self.actor != actor
            || self.scope != *scope
            || !self.operations.contains(&operation)
            || !self.names.contains(name)
        {
            return Err(SecretError::Denied);
        }
        if identifier(actor).is_err() || scope.validate().is_err() || identifier(name).is_err() {
            return Err(SecretError::InvalidRequest);
        }
        Ok(())
    }
}

/// Validate a single-key CAS transition under a backend's exclusive transaction.
/// The backend must atomically persist the value/ciphertext and this metadata.
/// Tombstones retain their version; recreating uses update with that exact version.
pub fn next_metadata(
    grant: &AdminGrant,
    actor: &str,
    scope: &Scope,
    name: &str,
    operation: AdminOperation,
    expected_version: Option<u64>,
    current: Option<&Metadata>,
) -> Result<Metadata, SecretError> {
    grant.authorize(actor, scope, name, operation)?;
    if let Some(current) = current {
        current.validate()?;
        if current.scope != *scope || current.name != name {
            return Err(SecretError::InvalidRecord);
        }
    }
    let (version, state) = match operation {
        AdminOperation::Add => {
            if expected_version.is_some() {
                return Err(SecretError::InvalidRequest);
            }
            if current.is_some() {
                return Err(SecretError::AlreadyExists);
            }
            (1, State::Present)
        }
        AdminOperation::Update | AdminOperation::Remove => {
            let current = current.ok_or(SecretError::Missing)?;
            if expected_version != Some(current.version) {
                return Err(SecretError::Conflict);
            }
            if operation == AdminOperation::Remove && current.state == State::Removed {
                return Err(SecretError::Missing);
            }
            (
                current
                    .version
                    .checked_add(1)
                    .ok_or(SecretError::Exhausted)?,
                if operation == AdminOperation::Remove {
                    State::Removed
                } else {
                    State::Present
                },
            )
        }
        AdminOperation::List => return Err(SecretError::InvalidRequest),
    };
    Ok(Metadata {
        schema_version: SCHEMA_VERSION,
        scope: scope.clone(),
        name: name.into(),
        version,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn grant() -> AdminGrant {
        AdminGrant {
            actor: "operator".into(),
            scope: Scope {
                project: "project".into(),
                environment: "local".into(),
                application: "app".into(),
                tenant: "firm-a".into(),
            },
            names: ["model-token".into()].into(),
            operations: [
                AdminOperation::Add,
                AdminOperation::Update,
                AdminOperation::Remove,
                AdminOperation::List,
            ]
            .into(),
        }
    }
    #[test]
    fn exact_cas_and_tombstones_prevent_lost_updates_and_version_reset() {
        let grant = grant();
        let transition = |op, expected, current| {
            next_metadata(
                &grant,
                "operator",
                &grant.scope,
                "model-token",
                op,
                expected,
                current,
            )
        };
        let first = transition(AdminOperation::Add, None, None).unwrap();
        assert_eq!(
            transition(AdminOperation::Add, None, Some(&first)),
            Err(SecretError::AlreadyExists)
        );
        assert_eq!(
            transition(AdminOperation::Update, Some(2), Some(&first)),
            Err(SecretError::Conflict)
        );
        assert_eq!(
            transition(AdminOperation::Update, Some(1), None),
            Err(SecretError::Missing)
        );
        let removed = transition(AdminOperation::Remove, Some(1), Some(&first)).unwrap();
        assert_eq!((removed.version, removed.state), (2, State::Removed));
        assert_eq!(
            transition(AdminOperation::Add, None, Some(&removed)),
            Err(SecretError::AlreadyExists)
        );
        assert_eq!(
            transition(AdminOperation::Remove, Some(2), Some(&removed)),
            Err(SecretError::Missing)
        );
        let recreated = transition(AdminOperation::Update, Some(2), Some(&removed)).unwrap();
        assert_eq!((recreated.version, recreated.state), (3, State::Present));
        assert_eq!(
            transition(AdminOperation::Update, Some(1), Some(&recreated)),
            Err(SecretError::Conflict)
        );
    }
    #[test]
    fn cache_reads_reauthorize_and_never_inherit_admin_or_signing_rights() {
        let admin = grant();
        let mut runtime = RuntimeGrant {
            actor: "worker".into(),
            scope: admin.scope.clone(),
            handles: ["model-token".into()].into(),
        };
        runtime
            .authorize("worker", &admin.scope, "model-token")
            .unwrap();
        assert_eq!(
            runtime.authorize("operator", &admin.scope, "model-token"),
            Err(SecretError::Denied)
        );
        runtime.handles.clear();
        assert_eq!(
            runtime.authorize("worker", &admin.scope, "model-token"),
            Err(SecretError::Denied)
        );
        let mut foreign = admin.scope.clone();
        foreign.tenant = "firm-b".into();
        assert_eq!(
            admin.authorize("operator", &foreign, "model-token", AdminOperation::Add),
            Err(SecretError::Denied)
        );
        assert_eq!(
            admin.authorize("operator", &admin.scope, "signing-key", AdminOperation::Add),
            Err(SecretError::Denied)
        );
    }
    #[test]
    fn aad_binds_all_scope_fields_name_version_and_tombstone_state() {
        let grant = grant();
        let record = next_metadata(
            &grant,
            "operator",
            &grant.scope,
            "model-token",
            AdminOperation::Add,
            None,
            None,
        )
        .unwrap();
        let original = record.authenticated_data().unwrap();
        for field in [
            "project",
            "environment",
            "application",
            "tenant",
            "name",
            "version",
            "state",
        ] {
            let mut wire = serde_json::to_value(&record).unwrap();
            match field {
                "version" => wire[field] = 2.into(),
                "state" => wire[field] = "removed".into(),
                "name" => wire[field] = "another".into(),
                _ => wire["scope"][field] = "another".into(),
            }
            let changed: Metadata = serde_json::from_value(wire).unwrap();
            assert_ne!(original, changed.authenticated_data().unwrap(), "{field}");
        }
        let mut leakage = serde_json::to_value(record).unwrap();
        leakage["value"] = "synthetic-secret".into();
        assert!(serde_json::from_value::<Metadata>(leakage).is_err());
    }
}
