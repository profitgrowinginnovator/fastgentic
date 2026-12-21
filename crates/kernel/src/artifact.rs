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
    verify_for_admission(bytes, release, roots, now).map(|(manifest, _)| manifest)
}

/// Retain the verified signer identity across asynchronous preparation.
/// Root keys are fixed at kernel creation. Only revocation can change.
pub(crate) fn verify_for_admission(
    bytes: &[u8],
    release: &[u8],
    roots: &TrustRoots,
    now: u64,
) -> Result<(Manifest, String), LoadError> {
    verify_manifest(bytes, release, roots, Some(now))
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
    if manifest.sha256 != digest(bytes) {
        return Err(LoadError::Digest);
    }
    // Never execute serialized native/precompiled code supplied by a guest.
    if bytes.get(..8) != Some(b"\0asm\x0d\0\x01\0") {
        return Err(LoadError::Component);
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
