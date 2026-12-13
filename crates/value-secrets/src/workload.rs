//! Native Vault JWT bootstrap. Assertion delivery and Vault's issuer/audience/
//! subject policies are operator-owned; no assertion enters a worker or SQL.
mod projected;
use crate::{Envelope, Error, Grant, Operation, VaultTransit, wipe_strings};
use fastgentic_provider_contracts::{identifier, value_secrets::Metadata};
pub use projected::ProjectedAssertion;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

pub struct JwtLogin {
    mount: String,
    role: String,
    max_lease_seconds: u32,
}
impl JwtLogin {
    pub fn new(mount: &str, role: &str, max_lease_seconds: u32) -> Result<Self, Error> {
        identifier(mount).map_err(|_| Error::InvalidInput)?;
        identifier(role).map_err(|_| Error::InvalidInput)?;
        if !(1..=3600).contains(&max_lease_seconds) {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            mount: mount.into(),
            role: role.into(),
            max_lease_seconds,
        })
    }
}

/// Never serializable or printable; expires conservatively from request start.
/// There is no session cache and no fallback to an expired token.
pub struct Session {
    token: Zeroizing<String>,
    deadline: Instant,
}
impl Session {
    pub fn token(&self) -> Result<Zeroizing<String>, Error> {
        if Instant::now() >= self.deadline {
            return Err(Error::Authentication);
        }
        Ok(Zeroizing::new(self.token.to_string()))
    }
}

impl VaultTransit {
    pub async fn authenticate_jwt(
        &self,
        binding: &JwtLogin,
        assertion: Zeroizing<String>,
    ) -> Result<Session, Error> {
        if assertion.len() > 16384
            || assertion.split('.').count() != 3
            || assertion.split('.').any(|part| {
                part.is_empty()
                    || !part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            })
        {
            return Err(Error::Authentication);
        }
        let started = Instant::now();
        let mut payload = serde_json::json!({"role":binding.role,"jwt":assertion.as_str()});
        let request = self
            .client
            .post(
                self.endpoint
                    .join(&format!("v1/auth/{}/login", binding.mount))
                    .map_err(|_| Error::InvalidInput)?,
            )
            .json(&payload);
        wipe_strings(&mut payload);
        let mut response = request.send().await.map_err(|_| Error::Unavailable)?;
        match response.status().as_u16() {
            200 => {}
            400 | 401 | 403 => return Err(Error::Authentication),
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
        decode_session(&bytes, started, binding.max_lease_seconds)
    }

    /// Reauthenticate for each read using fresh assertion delivery. Grant and
    /// envelope checks precede delivery/login; no automatic inference or effect
    /// retry is introduced. The caller still validates its runtime identity.
    pub async fn open_with_workload<F, Fut>(
        &self,
        authority: (&Grant, &str),
        record: (&Metadata, &Envelope),
        binding: &JwtLogin,
        assertion: F,
    ) -> Result<Zeroizing<Vec<u8>>, Error>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<Zeroizing<String>, Error>>,
    {
        let (grant, actor) = authority;
        let (metadata, envelope) = record;
        grant.authorize(actor, metadata, Operation::Decrypt)?;
        self.check(metadata, envelope)?;
        let session = self.authenticate_jwt(binding, assertion().await?).await?;
        self.open(grant, actor, metadata, envelope, || session.token())
            .await
    }
}

fn decode_session(
    bytes: &[u8],
    started: Instant,
    max_lease_seconds: u32,
) -> Result<Session, Error> {
    let mut reply: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| Error::Authentication)?;
    let token = match reply
        .get_mut("auth")
        .and_then(|auth| auth.get_mut("client_token"))
        .map(serde_json::Value::take)
    {
        Some(serde_json::Value::String(token)) => Zeroizing::new(token),
        _ => {
            wipe_strings(&mut reply);
            return Err(Error::Authentication);
        }
    };
    let lease = reply["auth"]["lease_duration"].as_u64();
    wipe_strings(&mut reply);
    let lease = lease
        .filter(|n| *n > 0 && *n <= u64::from(max_lease_seconds))
        .ok_or(Error::Authentication)?;
    if token.is_empty() || token.len() > 2048 || !token.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Error::Authentication);
    }
    let session = Session {
        token,
        deadline: started + Duration::from_secs(lease),
    };
    session.token()?;
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn invalid_or_expired_login_replies_never_expose_a_session() {
        for reply in [
            json!(null),
            json!("invalid"),
            json!({"auth":"invalid"}),
            json!({"auth":{"client_token":7,"lease_duration":1}}),
            json!({"auth":{"client_token":"fixture","lease_duration":0}}),
            json!({"auth":{"client_token":"fixture","lease_duration":3}}),
            json!({"auth":{"client_token":"invalid\n","lease_duration":1}}),
        ] {
            assert!(matches!(
                decode_session(&serde_json::to_vec(&reply).unwrap(), Instant::now(), 2),
                Err(Error::Authentication)
            ));
        }
        let bytes = br#"{"auth":{"client_token":"fixture","lease_duration":1}}"#;
        assert!(matches!(
            decode_session(bytes, Instant::now() - Duration::from_secs(2), 2),
            Err(Error::Authentication)
        ));
        assert!(decode_session(bytes, Instant::now(), 2).is_ok());
        for mount in [".", "..", "jwt/other", "jwt?query"] {
            assert!(matches!(
                JwtLogin::new(mount, "runtime", 2),
                Err(Error::InvalidInput)
            ));
        }
        assert!(JwtLogin::new("jwt", "runtime", 0).is_err());
        assert!(JwtLogin::new("jwt", "runtime", 3601).is_err());
    }
}
