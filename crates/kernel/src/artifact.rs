use crate::contracts::ABI;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("exclusive resource unavailable")]
    Resource,
    #[error("artifact or metadata exceeds size limit")]
    Size,
    #[error("untrusted, expired, revoked or invalid signature")]
    Signature,
    #[error("artifact digest mismatch")]
    Digest,
    #[error("invalid release manifest")]
    Manifest,
    #[error("unsupported ABI")]
    Abi,
    #[error("invalid WebAssembly component")]
    Component,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema: u32,
    pub abi: String,
    pub sha256: String,
    pub tenant: String,
    pub capability: String,
    pub contract: String,
    pub max_grants: BTreeSet<String>,
    pub valid_until_unix_ms: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedRelease {
    pub key_id: String,
    /// Signature covers the exact UTF-8 manifest bytes, including whitespace.
    pub manifest: String,
    pub signature: String,
}
#[derive(Clone)]
pub struct TrustRoot {
    pub key: VerifyingKey,
    pub valid_until_unix_ms: u64,
    pub revoked: bool,
}
pub type TrustRoots = BTreeMap<String, TrustRoot>;
pub fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
pub fn verify(
    bytes: &[u8],
    release: &[u8],
    roots: &TrustRoots,
    now: u64,
) -> Result<Manifest, LoadError> {
    verify_manifest(bytes, release, roots, Some(now)).map(|(manifest, _)| manifest)
}

/// Private, process-local binding to an already verified component. Never
/// deserialize this type or construct it from a cache key or caller digest.
#[derive(PartialEq, Eq)]
pub(crate) struct VerifiedRelease {
    signed: Vec<u8>,
    component_digest: String,
}

impl VerifiedRelease {
    pub(crate) fn admit(
        bytes: &[u8],
        signed: Vec<u8>,
        roots: &TrustRoots,
        now: u64,
    ) -> Result<(Manifest, String, Self), LoadError> {
        let (manifest, signer) = verify_manifest(bytes, &signed, roots, Some(now))?;
        let component_digest = manifest.sha256.clone();
        Ok((
            manifest,
            signer,
            Self {
                signed,
                component_digest,
            },
        ))
    }

    pub(crate) fn revalidate(&self, roots: &TrustRoots, now: u64) -> Result<Manifest, LoadError> {
        let (manifest, _) = verify_metadata(&self.signed, roots, Some(now))?;
        if manifest.sha256 != self.component_digest {
            return Err(LoadError::Digest);
        }
        Ok(manifest)
    }
}

/// Verify the signature and integrity of retained metadata without authorizing execution.
pub(crate) fn verify_historical_metadata(
    bytes: &[u8],
    release: &[u8],
    roots: &TrustRoots,
) -> Result<Manifest, LoadError> {
    verify_manifest(bytes, release, roots, None).map(|(manifest, _)| manifest)
}

fn verify_manifest(
    bytes: &[u8],
    release: &[u8],
    roots: &TrustRoots,
    now: Option<u64>,
) -> Result<(Manifest, String), LoadError> {
    if bytes.len() > 32 * 1024 * 1024 || release.len() > 65_536 {
        return Err(LoadError::Size);
    }
    let (manifest, signer) = verify_metadata(release, roots, now)?;
    if manifest.sha256 != digest(bytes) {
        return Err(LoadError::Digest);
    }
    // Never execute serialized native/precompiled code supplied by a guest.
    if bytes.get(..8) != Some(b"\0asm\x0d\0\x01\0") {
        return Err(LoadError::Component);
    }
    Ok((manifest, signer))
}

fn verify_metadata(
    release: &[u8],
    roots: &TrustRoots,
    now: Option<u64>,
) -> Result<(Manifest, String), LoadError> {
    let release: SignedRelease =
        serde_json::from_slice(release).map_err(|_| LoadError::Manifest)?;
    let root = roots.get(&release.key_id).ok_or(LoadError::Signature)?;
    if now.is_some_and(|now| root.revoked || root.valid_until_unix_ms <= now) {
        return Err(LoadError::Signature);
    }
    let signature = hex::decode(&release.signature).map_err(|_| LoadError::Signature)?;
    let signature = Signature::from_slice(&signature).map_err(|_| LoadError::Signature)?;
    root.key
        .verify_strict(release.manifest.as_bytes(), &signature)
        .map_err(|_| LoadError::Signature)?;
    let manifest: Manifest =
        serde_json::from_str(&release.manifest).map_err(|_| LoadError::Manifest)?;
    if manifest.schema != 1
        || manifest.tenant.is_empty()
        || manifest.tenant.len() > 128
        || manifest.capability.is_empty()
        || manifest.capability.len() > 128
        || manifest.contract.len() > 256
        || manifest.contract.is_empty()
        || manifest.max_grants.len() > 64
        || manifest
            .max_grants
            .iter()
            .any(|g| g.is_empty() || g.len() > 256)
        || now.is_some_and(|now| manifest.valid_until_unix_ms <= now)
    {
        return Err(LoadError::Manifest);
    }
    if manifest.abi != ABI {
        return Err(LoadError::Abi);
    }
    Ok((manifest, release.key_id))
}

impl TrustRoot {
    pub fn from_hex(key: &str, valid_until_unix_ms: u64, revoked: bool) -> Result<Self, LoadError> {
        let bytes: [u8; 32] = hex::decode(key)
            .map_err(|_| LoadError::Signature)?
            .try_into()
            .map_err(|_| LoadError::Signature)?;
        Ok(Self {
            key: VerifyingKey::from_bytes(&bytes).map_err(|_| LoadError::Signature)?,
            valid_until_unix_ms,
            revoked,
        })
    }
}

/// Verify a detached Ed25519 signature against a caller-supplied public key.
pub fn verify_detached_signature(key: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> bool {
    VerifyingKey::from_bytes(key).is_ok_and(|key| {
        key.verify_strict(message, &Signature::from_bytes(signature))
            .is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn resident_release_requires_verified_bytes_and_current_trust() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let bytes = b"\0asm\x0d\0\x01\0";
        let mut roots = TrustRoots::from([(
            "fixture".into(),
            TrustRoot {
                key: key.verifying_key(),
                valid_until_unix_ms: 100,
                revoked: false,
            },
        )]);
        let manifest = serde_json::to_string(&Manifest {
            schema: 1,
            abi: ABI.into(),
            sha256: digest(bytes),
            tenant: "test".into(),
            capability: "show".into(),
            contract: "show@1".into(),
            max_grants: BTreeSet::new(),
            valid_until_unix_ms: 90,
        })
        .unwrap();
        let release = serde_json::to_vec(&SignedRelease {
            key_id: "fixture".into(),
            signature: hex::encode(key.sign(manifest.as_bytes()).to_bytes()),
            manifest,
        })
        .unwrap();
        let (_, _, mut admitted) =
            VerifiedRelease::admit(bytes, release.clone(), &roots, 1).unwrap();
        assert!(matches!(
            VerifiedRelease::admit(b"changed", release, &roots, 1),
            Err(LoadError::Digest)
        ));
        assert_eq!(
            admitted.revalidate(&roots, 89).unwrap().sha256,
            digest(bytes)
        );
        assert!(matches!(
            admitted.revalidate(&roots, 90),
            Err(LoadError::Manifest)
        ));
        assert!(matches!(
            admitted.revalidate(&roots, 100),
            Err(LoadError::Signature)
        ));
        roots.get_mut("fixture").unwrap().revoked = true;
        assert!(matches!(
            admitted.revalidate(&roots, 1),
            Err(LoadError::Signature)
        ));
        roots.get_mut("fixture").unwrap().revoked = false;
        admitted.component_digest = digest(b"other");
        assert!(matches!(
            admitted.revalidate(&roots, 1),
            Err(LoadError::Digest)
        ));
        admitted.component_digest = digest(bytes);
        roots.get_mut("fixture").unwrap().key = SigningKey::from_bytes(&[8; 32]).verifying_key();
        assert!(matches!(
            admitted.revalidate(&roots, 1),
            Err(LoadError::Signature)
        ));
    }
}
