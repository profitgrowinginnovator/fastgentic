//! Trusted authentication adapter. The deployment supplies all scopes.
use super::*;
use std::{future::Future, pin::Pin};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PrincipalKind {
    Human,
    Agent,
    Service,
}

pub struct VerifiedPrincipal {
    pub issuer: String,
    pub subject: String,
    pub client: String,
    pub tenant: String,
    pub identity: String,
    pub kind: PrincipalKind,
    pub groups: Vec<String>,
    pub roles: Vec<String>,
    pub expiry: tokio::time::Instant,
}
pub type Verification<'a> = Pin<Box<dyn Future<Output = Option<VerifiedPrincipal>> + Send + 'a>>;
pub trait IdentityVerifier: Send + Sync {
    fn verify<'a>(&'a self, token: &'a str) -> Verification<'a>;
}
impl ResidentHost {
    /// Select a single verifier at startup. No static bearer fallback.
    pub fn with_verifier(mut self, verifier: Box<dyn IdentityVerifier>) -> Result<Self, String> {
        if self.deployment.identities.values().any(|i| {
            i.bearer_sha256.is_some()
                || i.expires_unix_ms.is_some()
                || i.authorization
                    .as_ref()
                    .is_some_and(|a| a.accept_oidc_assertion)
        }) {
            return Err("external authentication requires dedicated deployment identities".into());
        }
        self.verifier = Some(verifier);
        Ok(self)
    }
    pub(super) async fn request_binding<'a>(
        &'a self,
        bearer: &'a str,
        hint: Option<&str>,
        operation: Option<&HostOperation>,
    ) -> Result<BearerBinding<'a>, String> {
        let Some(verifier) = &self.verifier else {
            return self.bearer_binding(bearer, hint);
        };
        let denied = "invalid bearer token";
        if hint.is_some() {
            return Err(denied.into());
        }
        self.check_bearer(bearer, &hex::encode(Sha256::digest(bearer.as_bytes())))?;
        let principal = verifier.verify(bearer).await.ok_or(denied)?;
        let (name, identity) = self
            .deployment
            .identities
            .get_key_value(&principal.identity)
            .ok_or(denied)?;
        if identity.revoked
            || identity.tenant != principal.tenant
            || principal.expiry <= tokio::time::Instant::now()
            || self
                .deployment
                .execution_stores
                .values()
                .chain(self.deployment.execution_store.iter())
                .any(|s| s.identity == *name)
            || (principal.kind != PrincipalKind::Human
                && matches!(
                    operation,
                    Some(
                        HostOperation::Deliver { .. }
                            | HostOperation::PresentationAction(_)
                            | HostOperation::ConversationMessage(_)
                            | HostOperation::ConversationTurn { .. }
                    )
                ))
        {
            return Err(denied.into());
        }
        let kind = match principal.kind {
            PrincipalKind::Human => "human",
            PrincipalKind::Agent => "agent",
            PrincipalKind::Service => "service",
        };
        self.kernel
            .authorize(
                &identity.tenant,
                &identity.actor,
                "authenticate",
                kind,
                "",
                "",
                &[],
            )
            .map_err(|_| denied)?;
        Ok(BearerBinding {
            name,
            identity,
            assertion: None,
            expiry: Some(principal.expiry),
        })
    }
}
