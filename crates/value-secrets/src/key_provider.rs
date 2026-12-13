//! Native, independently authorized envelope-key capability. This contract is
//! separate from Ed25519 resolve/sign. No cloud KMS implementation is implied.
use super::{Error, Grant, Operation, VaultTransit, WrappedKey};
use base64::{Engine, engine::general_purpose::STANDARD};
use fastgentic_provider_contracts::value_secrets::Metadata;
use zeroize::Zeroizing;

pub use fastgentic_provider_contracts::key_provider::CONTRACT;

/// Callers supply current native credentials after checking their own scope.
/// Implementations must independently check grant, AAD and key identity. Raw
/// DEKs stay native and zeroizing; this trait is not an application wire API.
pub trait KeyProvider {
    fn wrap_key(
        &self,
        grant: &Grant,
        actor: &str,
        metadata: &Metadata,
        key: &Zeroizing<[u8; 32]>,
        token: Zeroizing<String>,
    ) -> impl Future<Output = Result<WrappedKey, Error>> + Send;

    fn unwrap_key(
        &self,
        grant: &Grant,
        actor: &str,
        metadata: &Metadata,
        wrapped: &WrappedKey,
        token: Zeroizing<String>,
    ) -> impl Future<Output = Result<Zeroizing<Vec<u8>>, Error>> + Send;

    fn rewrap_key(
        &self,
        grant: &Grant,
        actor: &str,
        metadata: &Metadata,
        wrapped: &WrappedKey,
        token: Zeroizing<String>,
    ) -> impl Future<Output = Result<WrappedKey, Error>> + Send;
}

impl VaultTransit {
    pub(super) fn check_wrapped(&self, wrapped: &WrappedKey) -> Result<(), Error> {
        if wrapped.key_id != self.key_id
            || wrapped.key_version == 0
            || wrapped.key_version > self.key_version
            || wrapped.ciphertext.len() > 4096
            || !wrapped
                .ciphertext
                .starts_with(&format!("vault:v{}:", wrapped.key_version))
        {
            return Err(Error::Integrity);
        }
        Ok(())
    }
}

impl KeyProvider for VaultTransit {
    async fn wrap_key(
        &self,
        grant: &Grant,
        actor: &str,
        metadata: &Metadata,
        key: &Zeroizing<[u8; 32]>,
        token: Zeroizing<String>,
    ) -> Result<WrappedKey, Error> {
        grant.authorize(actor, metadata, Operation::Encrypt)?;
        let aad = metadata
            .authenticated_data()
            .map_err(|_| Error::InvalidInput)?;
        let value = self
            .request(
                "encrypt",
                serde_json::json!({
                    "plaintext":STANDARD.encode(key.as_slice()),
                    "context":STANDARD.encode(&aad), "key_version":self.key_version,
                }),
                self.checked_token(token).await?,
            )
            .await?;
        self.wrapped(&value)
    }

    async fn unwrap_key(
        &self,
        grant: &Grant,
        actor: &str,
        metadata: &Metadata,
        wrapped: &WrappedKey,
        token: Zeroizing<String>,
    ) -> Result<Zeroizing<Vec<u8>>, Error> {
        grant.authorize(actor, metadata, Operation::Decrypt)?;
        self.check_wrapped(wrapped)?;
        let aad = metadata
            .authenticated_data()
            .map_err(|_| Error::InvalidInput)?;
        let mut value = self
            .request(
                "decrypt",
                serde_json::json!({
                    "ciphertext":wrapped.ciphertext, "context":STANDARD.encode(&aad),
                }),
                self.checked_token(token).await?,
            )
            .await?;
        let encoded = match value["data"]["plaintext"].take() {
            serde_json::Value::String(encoded) => Zeroizing::new(encoded),
            _ => return Err(Error::Integrity),
        };
        let key = Zeroizing::new(
            STANDARD
                .decode(encoded.as_bytes())
                .map_err(|_| Error::Integrity)?,
        );
        if key.len() != 32 {
            return Err(Error::Integrity);
        }
        Ok(key)
    }

    async fn rewrap_key(
        &self,
        grant: &Grant,
        actor: &str,
        metadata: &Metadata,
        wrapped: &WrappedKey,
        token: Zeroizing<String>,
    ) -> Result<WrappedKey, Error> {
        grant.authorize(actor, metadata, Operation::Rewrap)?;
        self.check_wrapped(wrapped)?;
        let aad = metadata
            .authenticated_data()
            .map_err(|_| Error::InvalidInput)?;
        let value = self
            .request(
                "rewrap",
                serde_json::json!({
                    "ciphertext":wrapped.ciphertext, "context":STANDARD.encode(&aad),
                    "key_version":self.key_version,
                }),
                self.checked_token(token).await?,
            )
            .await?;
        self.wrapped(&value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastgentic_provider_contracts::{Scope, value_secrets::State};

    // Generic entrypoint proves this is a substitutable native key contract,
    // not a signing-provider alias or a Vault-specific call at its consumers.
    async fn denied_operations(provider: &impl KeyProvider) {
        let metadata = Metadata {
            schema_version: 1,
            scope: Scope {
                project: "p".into(),
                environment: "e".into(),
                application: "a".into(),
                tenant: "t".into(),
            },
            name: "credential".into(),
            version: 1,
            state: State::Present,
        };
        let grant = Grant {
            actor: "worker".into(),
            scope: metadata.scope.clone(),
            names: ["credential".into()].into(),
            operations: Default::default(),
        };
        let wrapped = WrappedKey {
            key_id: "envelope".into(),
            key_version: 1,
            ciphertext: "vault:v1:fixture".into(),
        };
        assert!(matches!(
            provider
                .wrap_key(
                    &grant,
                    "worker",
                    &metadata,
                    &Zeroizing::new([0; 32]),
                    Zeroizing::new("fixture".into())
                )
                .await,
            Err(Error::Denied)
        ));
        assert_eq!(
            provider
                .unwrap_key(
                    &grant,
                    "worker",
                    &metadata,
                    &wrapped,
                    Zeroizing::new("fixture".into())
                )
                .await,
            Err(Error::Denied)
        );
        assert!(matches!(
            provider
                .rewrap_key(
                    &grant,
                    "worker",
                    &metadata,
                    &wrapped,
                    Zeroizing::new("fixture".into())
                )
                .await,
            Err(Error::Denied)
        ));
    }

    #[tokio::test]
    async fn all_key_operations_authorize_before_network_and_are_separate_from_signing() {
        let provider = VaultTransit::new("http://127.0.0.1:1/", "envelope", 1, None, true).unwrap();
        denied_operations(&provider).await;
        assert_eq!(CONTRACT, "fastgentic.envelope-key@1");
    }
}
