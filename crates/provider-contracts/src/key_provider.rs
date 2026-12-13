//! Internal native-service key route. Application/model workers receive no
//! authority for this route. Never persist these request/reply bytes in a journal.
use crate::{
    SCHEMA_VERSION, identifier,
    value_secrets::{Metadata, State},
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

pub const CONTRACT: &str = "fastgentic.envelope-key@1";

/// Ephemeral per-record DEK, never a KEK or signing key. Redacted and zeroized.
#[derive(Serialize, Deserialize)]
#[serde(transparent)]
pub struct KeyMaterial(Vec<u8>);
impl KeyMaterial {
    pub fn new(mut bytes: Vec<u8>) -> Result<Self, KeyError> {
        if bytes.len() != 32 {
            bytes.zeroize();
            return Err(KeyError::InvalidRequest);
        }
        Ok(Self(bytes))
    }
    pub fn bytes(&self) -> Result<&[u8], KeyError> {
        if self.0.len() != 32 {
            return Err(KeyError::InvalidRequest);
        }
        Ok(&self.0)
    }
}
impl Drop for KeyMaterial {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}
impl std::fmt::Debug for KeyMaterial {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeyMaterial([redacted])")
    }
}

// Preserve the existing encrypted-record wire shape.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WrappedKey {
    pub key_id: String,
    pub key_version: u32,
    pub ciphertext: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "kebab-case", deny_unknown_fields)]
pub enum KeyAction {
    DescribeKey,
    Wrap {
        metadata: Metadata,
        material: KeyMaterial,
        key_version: u32,
    },
    Unwrap {
        metadata: Metadata,
        wrapped: WrappedKey,
    },
    Rewrap {
        metadata: Metadata,
        wrapped: WrappedKey,
        key_version: u32,
    },
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyRequest {
    pub schema_version: u32,
    pub key_id: String,
    pub action: KeyAction,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyError {
    Denied,
    InvalidRequest,
}
impl KeyRequest {
    pub fn validate(&self) -> Result<(), KeyError> {
        if self.schema_version != SCHEMA_VERSION || identifier(&self.key_id).is_err() {
            return Err(KeyError::InvalidRequest);
        }
        match &self.action {
            KeyAction::DescribeKey => {}
            KeyAction::Wrap {
                metadata,
                material,
                key_version,
            } => {
                validate_metadata(metadata)?;
                material.bytes()?;
                if *key_version == 0 {
                    return Err(KeyError::InvalidRequest);
                }
            }
            KeyAction::Unwrap { metadata, wrapped }
            | KeyAction::Rewrap {
                metadata, wrapped, ..
            } => {
                validate_metadata(metadata)?;
                if wrapped.key_id != self.key_id
                    || wrapped.key_version == 0
                    || wrapped.ciphertext.is_empty()
                    || wrapped.ciphertext.len() > 4096
                {
                    return Err(KeyError::InvalidRequest);
                }
                if let KeyAction::Rewrap { key_version, .. } = &self.action
                    && *key_version == 0
                {
                    return Err(KeyError::InvalidRequest);
                }
            }
        }
        Ok(())
    }
    pub fn metadata(&self) -> Option<&Metadata> {
        match &self.action {
            KeyAction::DescribeKey => None,
            KeyAction::Wrap { metadata, .. }
            | KeyAction::Unwrap { metadata, .. }
            | KeyAction::Rewrap { metadata, .. } => Some(metadata),
        }
    }
    pub fn permission(&self) -> &'static str {
        match &self.action {
            KeyAction::DescribeKey => "inspect",
            KeyAction::Wrap { .. } => "wrap",
            KeyAction::Unwrap { .. } => "unwrap",
            KeyAction::Rewrap { .. } => "rewrap",
        }
    }
}
fn validate_metadata(metadata: &Metadata) -> Result<(), KeyError> {
    if metadata.validate().is_err() || metadata.state != State::Present {
        return Err(KeyError::InvalidRequest);
    }
    Ok(())
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum KeyResult {
    Description {
        algorithm: String,
        max_key_version: u32,
        aad_bound: bool,
        non_exportable: bool,
        randomized: bool,
    },
    Wrapped {
        wrapped: WrappedKey,
    },
    Unwrapped {
        material: KeyMaterial,
    },
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyReply {
    pub schema_version: u32,
    pub key_id: String,
    pub result: KeyResult,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn internal_key_material_is_exactly_bounded_redacted_and_not_a_signing_operation() {
        assert!(KeyMaterial::new(vec![7; 31]).is_err());
        let material = KeyMaterial::new(vec![7; 32]).unwrap();
        assert_eq!(material.bytes().unwrap().len(), 32);
        assert_eq!(format!("{material:?}"), "KeyMaterial([redacted])");
        assert!(serde_json::from_value::<KeyRequest>(serde_json::json!({"schema_version":1,"key_id":"envelope","action":{"operation":"sign","data":"forbidden"}})).is_err());
        let request = KeyRequest {
            schema_version: 1,
            key_id: "envelope".into(),
            action: KeyAction::DescribeKey,
        };
        assert!(request.validate().is_ok());
        assert_eq!(request.permission(), "inspect");
    }
}
