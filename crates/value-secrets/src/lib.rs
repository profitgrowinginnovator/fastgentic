//! Native envelope encryption and ciphertext-only signed SQL profiles.
//! Public CLI backend selection and packaged runtime integration remain separate;
//! existing Vault Ed25519 signing contracts are unchanged.
pub mod configuration;
pub mod identity;
pub mod key_provider;
pub mod key_route;
pub mod model;
pub mod records;
pub mod workload;
use base64::{Engine, engine::general_purpose::STANDARD};
pub use fastgentic_provider_contracts::key_provider::WrappedKey;
use fastgentic_provider_contracts::{
    identifier,
    value_secrets::{Metadata, State},
};
use key_provider::KeyProvider;
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, net::IpAddr, time::Duration};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum Operation {
    Encrypt,
    Decrypt,
    Rewrap,
}
/// Supplied by authenticated service context, never deserialized from a worker.
pub struct Grant {
    pub actor: String,
    pub scope: fastgentic_provider_contracts::Scope,
    pub names: BTreeSet<String>,
    pub operations: BTreeSet<Operation>,
}
impl Grant {
    fn authorize(
        &self,
        actor: &str,
        metadata: &Metadata,
        operation: Operation,
    ) -> Result<(), Error> {
        if self.actor != actor
            || self.scope != metadata.scope
            || !self.names.contains(&metadata.name)
            || !self.operations.contains(&operation)
        {
            return Err(Error::Denied);
        }
        metadata.validate().map_err(|_| Error::InvalidInput)?;
        if metadata.state != State::Present {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Denied,
    InvalidInput,
    Unavailable,
    Exhausted,
    Authentication,
    Integrity,
    UnsupportedPlatform,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "value encryption rejected: {self:?}")
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub schema_version: u32,
    pub metadata: Metadata,
    pub algorithm: String,
    pub nonce_hex: String,
    pub ciphertext_base64: String,
    pub wrapped_key: WrappedKey,
}
/// Only public endpoint/key identity and a TLS client are retained. A current
/// short-lived token is resolved independently for each operation.
pub struct VaultTransit {
    client: reqwest::Client,
    endpoint: reqwest::Url,
    key_id: String,
    key_version: u32,
    key_route: Option<key_route::KeyRoute>,
}
impl VaultTransit {
    pub fn new(
        endpoint: &str,
        key_id: &str,
        key_version: u32,
        ca_pem: Option<&[u8]>,
        local_http: bool,
    ) -> Result<Self, Error> {
        identifier(key_id).map_err(|_| Error::InvalidInput)?;
        let endpoint = reqwest::Url::parse(endpoint).map_err(|_| Error::InvalidInput)?;
        let loopback = endpoint
            .host_str()
            .and_then(|s| s.trim_matches(['[', ']']).parse::<IpAddr>().ok())
            .is_some_and(|ip| ip.is_loopback());
        if key_version == 0
            || endpoint.path() != "/"
            || endpoint.query().is_some()
            || endpoint.fragment().is_some()
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
            || !(endpoint.scheme() == "https"
                || local_http && loopback && endpoint.scheme() == "http")
        {
            return Err(Error::InvalidInput);
        }
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            #[cfg(feature = "native-sdk-tls")]
            let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
            #[cfg(not(feature = "native-sdk-tls"))]
            {
                // Default workspace builds retain their existing TLS backend.
                let _ = rustls::ClientConfig::builder();
            }
        }
        let mut builder = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(10));
        if let Some(ca) = ca_pem {
            builder = builder.add_root_certificate(
                reqwest::Certificate::from_pem(ca).map_err(|_| Error::InvalidInput)?,
            );
        }
        Ok(Self {
            client: builder.build().map_err(|_| Error::Unavailable)?,
            endpoint,
            key_id: key_id.into(),
            key_version,
            key_route: None,
        })
    }
    /// Trusted, ephemeral signed-key dispatch. A route failure never falls back
    /// to native HTTP. The caller still delivers fresh native credentials.
    pub fn with_key_route(mut self, route: key_route::KeyRoute) -> Self {
        self.key_route = Some(route);
        self
    }
    async fn request(
        &self,
        op: &str,
        mut payload: serde_json::Value,
        token: Zeroizing<String>,
    ) -> Result<serde_json::Value, Error> {
        if token.is_empty()
            || token.len() > 2048
            || !token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            wipe_strings(&mut payload);
            return Err(Error::Authentication);
        }
        if let Some(route) = &self.key_route {
            let request = key_route::request(op, &self.key_id, self.key_version, &payload);
            wipe_strings(&mut payload);
            let request = request?;
            let reply = tokio::time::timeout(Duration::from_secs(10), route.invoke(request, token))
                .await
                .map_err(|_| Error::Unavailable)??;
            return key_route::response(op, &self.key_id, self.key_version, reply);
        }
        let url = self
            .endpoint
            .join(&format!("v1/transit/{op}/{}", self.key_id))
            .map_err(|_| Error::InvalidInput)?;
        let mut header = reqwest::header::HeaderValue::from_str(token.as_str())
            .map_err(|_| Error::Authentication)?;
        header.set_sensitive(true);
        let request = if op == "keys" {
            self.client.get(url).header("X-Vault-Token", header)
        } else {
            self.client
                .post(url)
                .header("X-Vault-Token", header)
                .json(&payload)
        };
        // Erase our JSON copies after serialization. HTTP/TLS and allocator
        // copies are outside this best-effort guarantee and are never logged.
        wipe_strings(&mut payload);
        let mut response = request.send().await.map_err(|_| Error::Unavailable)?;
        match response.status().as_u16() {
            200 => {}
            403 => return Err(Error::Denied),
            400 => return Err(Error::Integrity),
            429 => return Err(Error::Exhausted),
            _ => return Err(Error::Unavailable),
        }
        if response.content_length().is_some_and(|n| n > 65536) {
            return Err(Error::Exhausted);
        }
        let mut bytes = Zeroizing::new(Vec::new());
        while let Some(chunk) = response.chunk().await.map_err(|_| Error::Unavailable)? {
            if bytes.len() + chunk.len() > 65536 {
                return Err(Error::Exhausted);
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|_| Error::Unavailable)
    }
    async fn checked_token(&self, token: Zeroizing<String>) -> Result<Zeroizing<String>, Error> {
        // The signed key provider validates the current Vault key properties and
        // token on every operation. Avoid a redundant second TLS metadata call;
        // it would spend the same short-lived workload lease twice.
        if self.key_route.is_some() {
            return Ok(token);
        }
        let key = self
            .request(
                "keys",
                serde_json::Value::Null,
                Zeroizing::new(token.to_string()),
            )
            .await?;
        let key = &key["data"];
        if key["type"] != "aes256-gcm96"
            || key["derived"] != true
            || key["exportable"] != false
            || key["allow_plaintext_backup"] != false
            || key["convergent_encryption"] != false
            || !key["latest_version"]
                .as_u64()
                .is_some_and(|version| version >= u64::from(self.key_version))
        {
            return Err(Error::Integrity);
        }
        Ok(token)
    }
    fn wrapped(&self, value: &serde_json::Value) -> Result<WrappedKey, Error> {
        let ciphertext = value["data"]["ciphertext"]
            .as_str()
            .ok_or(Error::Unavailable)?;
        let version = ciphertext
            .strip_prefix("vault:v")
            .and_then(|s| s.split_once(':'))
            .and_then(|(v, _)| v.parse::<u32>().ok())
            .ok_or(Error::Integrity)?;
        if version != self.key_version || ciphertext.len() > 4096 {
            return Err(Error::Integrity);
        }
        Ok(WrappedKey {
            key_id: self.key_id.clone(),
            key_version: version,
            ciphertext: ciphertext.into(),
        })
    }
    fn check(&self, expected: &Metadata, envelope: &Envelope) -> Result<Vec<u8>, Error> {
        if envelope.schema_version != 1
            || envelope.algorithm != "aes256-gcm96"
            || envelope.metadata != *expected
            || envelope.ciphertext_base64.len() > 5500
            || envelope.nonce_hex.len() != 24
        {
            return Err(Error::Integrity);
        }
        self.check_wrapped(&envelope.wrapped_key)?;
        expected
            .authenticated_data()
            .map_err(|_| Error::InvalidInput)
    }
    pub async fn seal(
        &self,
        grant: &Grant,
        actor: &str,
        metadata: Metadata,
        plaintext: &str,
        token: impl FnOnce() -> Result<Zeroizing<String>, Error>,
    ) -> Result<Envelope, Error> {
        grant.authorize(actor, &metadata, Operation::Encrypt)?;
        if plaintext.is_empty() || plaintext.len() > 4096 {
            return Err(Error::InvalidInput);
        }
        let aad = metadata
            .authenticated_data()
            .map_err(|_| Error::InvalidInput)?;
        let random = SystemRandom::new();
        let mut key = Zeroizing::new([0u8; 32]);
        let mut nonce = [0u8; 12];
        random.fill(&mut *key).map_err(|_| Error::Unavailable)?;
        random.fill(&mut nonce).map_err(|_| Error::Unavailable)?;
        let aead = aead::LessSafeKey::new(
            aead::UnboundKey::new(&aead::AES_256_GCM, &*key).map_err(|_| Error::Unavailable)?,
        );
        let mut bytes = Zeroizing::new(plaintext.as_bytes().to_vec());
        aead.seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(&aad),
            &mut *bytes,
        )
        .map_err(|_| Error::Unavailable)?;
        let wrapped = self
            .wrap_key(grant, actor, &metadata, &key, token()?)
            .await?;
        Ok(Envelope {
            schema_version: 1,
            metadata,
            algorithm: "aes256-gcm96".into(),
            nonce_hex: hex::encode(nonce),
            ciphertext_base64: STANDARD.encode(&*bytes),
            wrapped_key: wrapped,
        })
    }
    pub async fn open(
        &self,
        grant: &Grant,
        actor: &str,
        expected: &Metadata,
        envelope: &Envelope,
        token: impl FnOnce() -> Result<Zeroizing<String>, Error>,
    ) -> Result<Zeroizing<Vec<u8>>, Error> {
        grant.authorize(actor, expected, Operation::Decrypt)?;
        let aad = self.check(expected, envelope)?;
        let key = self
            .unwrap_key(grant, actor, expected, &envelope.wrapped_key, token()?)
            .await?;
        let nonce: [u8; 12] = hex::decode(&envelope.nonce_hex)
            .map_err(|_| Error::Integrity)?
            .try_into()
            .map_err(|_| Error::Integrity)?;
        let mut bytes = Zeroizing::new(
            STANDARD
                .decode(&envelope.ciphertext_base64)
                .map_err(|_| Error::Integrity)?,
        );
        if bytes.len() > 4112 {
            return Err(Error::Exhausted);
        }
        let aead = aead::LessSafeKey::new(
            aead::UnboundKey::new(&aead::AES_256_GCM, &key).map_err(|_| Error::Integrity)?,
        );
        let length = aead
            .open_in_place(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(&aad),
                &mut bytes,
            )
            .map_err(|_| Error::Integrity)?
            .len();
        bytes.truncate(length);
        Ok(bytes)
    }
    /// Rewrap only the DEK. The value ciphertext, nonce and record version remain
    /// unchanged; the database must separately CAS the envelope revision.
    pub async fn rewrap(
        &self,
        grant: &Grant,
        actor: &str,
        expected: &Metadata,
        envelope: &Envelope,
        token: impl FnOnce() -> Result<Zeroizing<String>, Error>,
    ) -> Result<Envelope, Error> {
        grant.authorize(actor, expected, Operation::Rewrap)?;
        self.check(expected, envelope)?;
        let mut result = envelope.clone();
        result.wrapped_key = self
            .rewrap_key(grant, actor, expected, &envelope.wrapped_key, token()?)
            .await?;
        Ok(result)
    }
}

fn wipe_strings(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::String(value) => value.zeroize(),
        serde_json::Value::Array(values) => values.iter_mut().for_each(wipe_strings),
        serde_json::Value::Object(values) => values.values_mut().for_each(wipe_strings),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_provider_endpoints_require_tls_or_explicit_literal_loopback_development() {
        for endpoint in [
            "http://example.com/",
            "http://localhost/",
            "https://user:password@example.com/",
            "https://example.com/v1/",
            "https://example.com/?token=private",
            "https://example.com/#fragment",
        ] {
            assert!(VaultTransit::new(endpoint, "envelope", 1, None, true).is_err());
        }
        assert!(VaultTransit::new("http://127.0.0.1:1/", "envelope", 1, None, false).is_err());
        assert!(VaultTransit::new("http://127.0.0.1:1/", "..", 1, None, true).is_err());
        assert!(VaultTransit::new("http://127.0.0.1:1/", "envelope", 0, None, true).is_err());
    }
    #[tokio::test]
    async fn encryption_authority_does_not_grant_decryption_or_resolve_a_token_on_denial() {
        let metadata = Metadata {
            schema_version: 1,
            scope: fastgentic_provider_contracts::Scope {
                project: "fixture".into(),
                environment: "local".into(),
                application: "demo".into(),
                tenant: "firm-a".into(),
            },
            name: "model-key".into(),
            version: 1,
            state: State::Present,
        };
        let grant = Grant {
            actor: "native-worker".into(),
            scope: metadata.scope.clone(),
            names: [metadata.name.clone()].into(),
            operations: [Operation::Encrypt].into(),
        };
        let provider = VaultTransit::new("http://127.0.0.1:1/", "envelope", 1, None, true).unwrap();
        assert!(matches!(
            provider
                .seal(
                    &grant,
                    "foreign-worker",
                    metadata.clone(),
                    "fixture",
                    || panic!("token on denied actor")
                )
                .await,
            Err(Error::Denied)
        ));
        let envelope = Envelope {
            schema_version: 1,
            metadata: metadata.clone(),
            algorithm: "aes256-gcm96".into(),
            nonce_hex: "00".repeat(12),
            ciphertext_base64: String::new(),
            wrapped_key: WrappedKey {
                key_id: "envelope".into(),
                key_version: 1,
                ciphertext: "vault:v1:fixture".into(),
            },
        };
        assert!(matches!(
            provider
                .open(&grant, "native-worker", &metadata, &envelope, || panic!(
                    "encryption implied decryption"
                ))
                .await,
            Err(Error::Denied)
        ));
        assert!(matches!(
            provider
                .rewrap(&grant, "native-worker", &metadata, &envelope, || panic!(
                    "encryption implied rewrap"
                ))
                .await,
            Err(Error::Denied)
        ));
    }
}
