//! Validate the existing signed identity provider's public lease projection.
//! Only a trusted signed dispatch result may enter this boundary; never accept
//! an identity reply supplied in worker input or ordinary configuration.
use crate::Error;
use fastgentic_provider_contracts::{Scope, identifier};
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub fn permission(scope: &Scope, name: &str) -> Result<String, Error> {
    scope.validate().map_err(|_| Error::InvalidInput)?;
    identifier(name).map_err(|_| Error::InvalidInput)?;
    let encoded = serde_json::to_vec(&("fastgentic.value-secret.read.v1", scope, name))
        .map_err(|_| Error::InvalidInput)?;
    Ok(format!(
        "value-secret:read:{}",
        hex::encode(ring::digest::digest(&ring::digest::SHA256, &encoded).as_ref())
    ))
}
/// Administrative authority never implies runtime value or signing-key access.
pub fn admin_permission(
    scope: &Scope,
    name: &str,
    operation: fastgentic_provider_contracts::value_secrets::AdminOperation,
) -> Result<String, Error> {
    scope.validate().map_err(|_| Error::InvalidInput)?;
    identifier(name).map_err(|_| Error::InvalidInput)?;
    let encoded = serde_json::to_vec(&("fastgentic.value-secret.admin.v1", scope, name, operation))
        .map_err(|_| Error::InvalidInput)?;
    Ok(format!(
        "value-secret:admin:{}",
        hex::encode(ring::digest::digest(&ring::digest::SHA256, &encoded).as_ref())
    ))
}
fn now() -> Result<u64, Error> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::Unavailable)?
        .as_millis()
        .try_into()
        .map_err(|_| Error::Unavailable)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Projection {
    contract_version: u32,
    actor: String,
    tenant: String,
    scopes: BTreeSet<String>,
    expires_unix_ms: u64,
}
pub(crate) struct Lease {
    expires: u64,
    deadline: Instant,
}
impl Lease {
    pub(crate) fn checked_permissions(
        actor: &str,
        scope: &Scope,
        expected: &[String],
        reply: serde_json::Value,
    ) -> Result<Self, Error> {
        let first = expected
            .first()
            .filter(|_| expected.len() <= 64)
            .ok_or(Error::Denied)?;
        let granted = reply["scopes"]
            .as_array()
            .filter(|scopes| scopes.len() <= 128)
            .ok_or(Error::Denied)?;
        if expected.iter().any(|expected| {
            expected.is_empty()
                || expected.len() > 256
                || !granted
                    .iter()
                    .any(|scope| scope.as_str() == Some(expected.as_str()))
        }) {
            return Err(Error::Denied);
        }
        Self::checked_permission(actor, scope, first, reply)
    }
    pub(crate) fn checked(
        actor: &str,
        scope: &Scope,
        name: &str,
        reply: serde_json::Value,
    ) -> Result<Self, Error> {
        let expected = permission(scope, name)?;
        Self::checked_permission(actor, scope, &expected, reply)
    }
    pub(crate) fn checked_permission(
        actor: &str,
        scope: &Scope,
        expected: &str,
        reply: serde_json::Value,
    ) -> Result<Self, Error> {
        if expected.is_empty() || expected.len() > 256 || scope.validate().is_err() {
            return Err(Error::Denied);
        }
        let scopes = reply
            .get("scopes")
            .and_then(serde_json::Value::as_array)
            .filter(|s| s.len() <= 128)
            .ok_or(Error::Denied)?;
        if scopes
            .iter()
            .any(|s| s.as_str().is_none_or(|s| s.is_empty() || s.len() > 256))
        {
            return Err(Error::Denied);
        }
        let projection: Projection = serde_json::from_value(reply).map_err(|_| Error::Denied)?;
        let current = now()?;
        if projection.contract_version != 1
            || projection.actor != actor
            || projection.tenant != scope.tenant
            || projection.expires_unix_ms <= current
            || projection.expires_unix_ms - current > 86_400_000
            || projection.scopes.len() > 128
            || projection
                .scopes
                .iter()
                .any(|s| s.is_empty() || s.len() > 256)
            || !projection.scopes.contains(expected)
        {
            return Err(Error::Denied);
        }
        Ok(Self {
            expires: projection.expires_unix_ms,
            deadline: Instant::now() + Duration::from_millis(projection.expires_unix_ms - current),
        })
    }
    pub(crate) fn check(&self) -> Result<(), Error> {
        if Instant::now() >= self.deadline || now()? >= self.expires {
            Err(Error::Denied)
        } else {
            Ok(())
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn signed_identity_projection_cannot_expand_scope_or_extend_expiry() {
        let scope = Scope {
            project: "fixture".into(),
            environment: "local".into(),
            application: "review".into(),
            tenant: "firm-a".into(),
        };
        let allowed = permission(&scope, "model-key").unwrap();
        assert!(allowed.len() < 256);
        let admin = admin_permission(
            &scope,
            "model-key",
            fastgentic_provider_contracts::value_secrets::AdminOperation::List,
        )
        .unwrap();
        assert_ne!(allowed, admin);
        assert_ne!(
            admin,
            admin_permission(
                &scope,
                "model-key",
                fastgentic_provider_contracts::value_secrets::AdminOperation::Update
            )
            .unwrap()
        );
        let reply = json!({"contract_version":1,"actor":"native-model","tenant":"firm-a","scopes":[allowed],"expires_unix_ms":now().unwrap()+60_000});
        Lease::checked("native-model", &scope, "model-key", reply.clone())
            .unwrap()
            .check()
            .unwrap();
        assert!(Lease::checked("foreign", &scope, "model-key", reply.clone()).is_err());
        assert!(Lease::checked("native-model", &scope, "different-key", reply.clone()).is_err());
        let mut foreign = scope.clone();
        foreign.application = "different-app".into();
        assert!(Lease::checked("native-model", &foreign, "model-key", reply.clone()).is_err());
        for (field, value) in [
            ("contract_version", json!(2)),
            ("tenant", json!("firm-b")),
            ("scopes", json!([])),
            ("expires_unix_ms", json!(0)),
            ("expires_unix_ms", json!(now().unwrap() + 86_401_000)),
        ] {
            let mut invalid = reply.clone();
            invalid[field] = value;
            assert!(Lease::checked("native-model", &scope, "model-key", invalid).is_err());
        }
        let mut lease = Lease::checked("native-model", &scope, "model-key", reply).unwrap();
        lease.deadline = Instant::now() - Duration::from_millis(1);
        assert!(lease.check().is_err());
    }
}
