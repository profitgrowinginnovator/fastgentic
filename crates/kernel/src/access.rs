//! Narrow embedding interface. No policy language or guest-controlled identity.
use crate::{Kernel, Principal, artifact::digest, contracts::ErrorCode};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub tenant: String,
    pub actor: String,
    pub action: String,
    pub resource: String,
    pub application: String,
    pub execution: String,
    pub input_digest: String,
}
pub trait AccessPolicy: Send + Sync {
    fn permit(&self, request: &Check) -> bool;
}
impl Kernel {
    pub fn has_access_policy(&self) -> bool {
        self.1.is_some()
    }
    #[allow(clippy::too_many_arguments)]
    pub fn authorize(
        &self,
        tenant: &str,
        actor: &str,
        action: &str,
        resource: &str,
        application: &str,
        execution: &str,
        input: &[u8],
    ) -> Result<(), ErrorCode> {
        if let Some(policy) = &self.1 {
            let request = Check {
                tenant: tenant.into(),
                actor: actor.into(),
                action: action.into(),
                resource: resource.into(),
                application: application.into(),
                execution: execution.into(),
                input_digest: digest(input),
            };
            if !policy.permit(&request) {
                return Err(ErrorCode::Denied);
            }
        }
        Ok(())
    }
    pub fn check_access(
        &self,
        p: &Principal,
        action: &str,
        resource: &str,
    ) -> Result<(), ErrorCode> {
        self.authorize(&p.tenant, &p.actor, action, resource, "", "", &[])
    }
}
