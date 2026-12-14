//! Trusted native dispatch for the signed internal key capability. Supply only
//! an ephemeral kernel invocation, with a service actor and private credential
//! binding. Application workers and durable journals must never receive it.
use crate::Error;
use base64::{Engine, engine::general_purpose::STANDARD};
use fastgentic_provider_contracts::{
    Scope,
    key_provider::{KeyAction, KeyMaterial, KeyReply, KeyRequest, KeyResult, WrappedKey},
    value_secrets::{Metadata, State},
};
use serde_json::{Value, json};
use std::{future::Future, pin::Pin, sync::Arc};
use zeroize::Zeroizing;
#[cfg(feature = "signed-key-route")]
mod signed;
#[cfg(feature = "signed-key-route")]
pub use signed::{KeyBinding, KeyPermission, SignedKeyBinding};

type Reply = Pin<Box<dyn Future<Output = Result<KeyReply, Error>> + Send>>;
type Dispatch = dyn Fn(KeyRequest, Zeroizing<String>) -> Reply + Send + Sync;
#[derive(Clone)]
pub struct KeyRoute(Arc<Dispatch>);
impl KeyRoute {
    pub fn new<F, R>(dispatch: F) -> Self
    where
        F: Fn(KeyRequest, Zeroizing<String>) -> R + Send + Sync + 'static,
        R: Future<Output = Result<KeyReply, Error>> + Send + 'static,
    {
        Self(Arc::new(move |request, token| {
            Box::pin(dispatch(request, token))
        }))
    }
    pub(crate) async fn invoke(
        &self,
        request: KeyRequest,
        token: Zeroizing<String>,
    ) -> Result<KeyReply, Error> {
        (self.0)(request, token).await
    }
}

fn metadata(payload: &Value) -> Result<Metadata, Error> {
    let bytes = STANDARD
        .decode(payload["context"].as_str().ok_or(Error::InvalidInput)?)
        .map_err(|_| Error::InvalidInput)?;
    if bytes.len() > 2048 {
        return Err(Error::InvalidInput);
    }
    let (domain, scope, name, version, state): (String, Scope, String, u64, State) =
        serde_json::from_slice(&bytes).map_err(|_| Error::InvalidInput)?;
    let metadata = Metadata {
        schema_version: 1,
        scope,
        name,
        version,
        state,
    };
    if domain != "fastgentic.value-secret.aad.v1"
        || metadata
            .authenticated_data()
            .map_err(|_| Error::InvalidInput)?
            != bytes
    {
        return Err(Error::InvalidInput);
    }
    Ok(metadata)
}
pub(crate) fn request(
    op: &str,
    key_id: &str,
    key_version: u32,
    payload: &Value,
) -> Result<KeyRequest, Error> {
    let wrapped = || -> Result<WrappedKey, Error> {
        let ciphertext = payload["ciphertext"].as_str().ok_or(Error::InvalidInput)?;
        if ciphertext.len() > 4096 {
            return Err(Error::InvalidInput);
        }
        let version = ciphertext
            .strip_prefix("vault:v")
            .and_then(|text| text.split_once(':'))
            .and_then(|(version, _)| version.parse::<u32>().ok())
            .ok_or(Error::InvalidInput)?;
        Ok(WrappedKey {
            key_id: key_id.into(),
            key_version: version,
            ciphertext: ciphertext.into(),
        })
    };
    let action = match op {
        "keys" => KeyAction::DescribeKey,
        "encrypt" => KeyAction::Wrap {
            metadata: metadata(payload)?,
            material: KeyMaterial::new(
                STANDARD
                    .decode(payload["plaintext"].as_str().ok_or(Error::InvalidInput)?)
                    .map_err(|_| Error::InvalidInput)?,
            )
            .map_err(|_| Error::InvalidInput)?,
            key_version,
        },
        "decrypt" => KeyAction::Unwrap {
            metadata: metadata(payload)?,
            wrapped: wrapped()?,
        },
        "rewrap" => KeyAction::Rewrap {
            metadata: metadata(payload)?,
            wrapped: wrapped()?,
            key_version,
        },
        _ => return Err(Error::InvalidInput),
    };
    let request = KeyRequest {
        schema_version: 1,
        key_id: key_id.into(),
        action,
    };
    request.validate().map_err(|_| Error::InvalidInput)?;
    Ok(request)
}
pub(crate) fn response(
    op: &str,
    key_id: &str,
    key_version: u32,
    reply: KeyReply,
) -> Result<Value, Error> {
    if reply.schema_version != 1 || reply.key_id != key_id {
        return Err(Error::Integrity);
    }
    match (op, reply.result) {
        (
            "keys",
            KeyResult::Description {
                algorithm,
                max_key_version,
                aad_bound,
                non_exportable,
                randomized,
            },
        ) => {
            if algorithm != "aes256-gcm96"
                || max_key_version < key_version
                || !aad_bound
                || !non_exportable
                || !randomized
            {
                return Err(Error::Integrity);
            }
            Ok(
                json!({"data":{"type":algorithm,"latest_version":max_key_version,"derived":aad_bound,"exportable":!non_exportable,"allow_plaintext_backup":!non_exportable,"convergent_encryption":!randomized}}),
            )
        }
        ("encrypt" | "rewrap", KeyResult::Wrapped { wrapped }) => {
            if wrapped.key_id != key_id
                || wrapped.key_version != key_version
                || wrapped.ciphertext.len() > 4096
                || !wrapped
                    .ciphertext
                    .starts_with(&format!("vault:v{key_version}:"))
            {
                return Err(Error::Integrity);
            }
            Ok(json!({"data":{"ciphertext":wrapped.ciphertext}}))
        }
        ("decrypt", KeyResult::Unwrapped { material }) => Ok(
            json!({"data":{"plaintext":STANDARD.encode(material.bytes().map_err(|_|Error::Integrity)?)}}),
        ),
        _ => Err(Error::Integrity),
    }
}
