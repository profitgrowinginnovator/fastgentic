//! Native SDK postvalidation of ordinary chat, not provider schema enforcement.
//! This does not extend the frozen signed-worker chat wire protocol.
use crate::native::{Endpoint, chat_before};
use fastgentic_provider_contracts::{
    Scope,
    model::{ChatRequest, ChatResult, Grant, ModelError, Profile, SecretReference},
};
use rig_core::serde_json::Value;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Model(ModelError),
    InvalidSchema,
    InvalidOutput,
    Exhausted,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "structured model result rejected: {self:?}")
    }
}
impl std::error::Error for Error {}

/// Compiled by trusted native configuration code before accepting requests.
/// No remote/local references, regex execution, format hooks or network loaders.
pub struct Schema(jsonschema::Validator);
impl Schema {
    pub fn new(schema: Value) -> Result<Self, Error> {
        if rig_core::serde_json::to_vec(&schema)
            .map_err(|_| Error::InvalidSchema)?
            .len()
            > 16384
        {
            return Err(Error::Exhausted);
        }
        bounded(&schema, 0, &mut 512)?;
        reject_indirection(&schema)?;
        jsonschema::options()
            .with_draft(jsonschema::Draft::Draft202012)
            .build(&schema)
            .map(Self)
            .map_err(|_| Error::InvalidSchema)
    }
}

/// A valid output retains the model identity and usage from the same real call.
/// Failures never include the untrusted text, schema or provider internals.
pub struct ResultValue {
    pub response: ChatResult,
    pub value: Value,
}

pub async fn chat<F, Fut>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &ChatRequest,
    endpoint: &Endpoint,
    schema: &Schema,
    resolve: F,
) -> Result<ResultValue, Error>
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    let deadline =
        tokio::time::Instant::now() + Duration::from_millis(u64::from(profile.timeout_ms));
    let response = chat_before(profile, authority, request, endpoint, resolve, deadline)
        .await
        .map_err(Error::Model)?;
    let value = rig_core::serde_json::from_str(&response.text).map_err(|_| Error::InvalidOutput)?;
    bounded(&value, 0, &mut 4096)?;
    if !schema.0.is_valid(&value) {
        return Err(Error::InvalidOutput);
    }
    if tokio::time::Instant::now() >= deadline {
        return Err(Error::Model(ModelError::Timeout));
    }
    Ok(ResultValue { response, value })
}

fn bounded(value: &Value, depth: usize, left: &mut usize) -> Result<(), Error> {
    if depth > 32 || *left == 0 {
        return Err(Error::Exhausted);
    }
    *left -= 1;
    match value {
        Value::Array(values) => {
            for value in values {
                bounded(value, depth + 1, left)?;
            }
        }
        Value::Object(values) => {
            for value in values.values() {
                bounded(value, depth + 1, left)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn reject_indirection(value: &Value) -> Result<(), Error> {
    match value {
        Value::Object(values) => {
            for (key, value) in values {
                if matches!(
                    key.as_str(),
                    "$ref"
                        | "$dynamicRef"
                        | "$recursiveRef"
                        | "pattern"
                        | "patternProperties"
                        | "format"
                ) {
                    return Err(Error::InvalidSchema);
                }
                reject_indirection(value)?;
            }
        }
        Value::Array(values) => {
            for value in values {
                reject_indirection(value)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::serde_json::json;
    #[test]
    fn schemas_cannot_load_references_or_run_regex_and_have_explicit_budgets() {
        for key in [
            "$ref",
            "$dynamicRef",
            "$recursiveRef",
            "pattern",
            "patternProperties",
            "format",
        ] {
            assert!(matches!(
                Schema::new(json!({(key):"https://unapproved.invalid/schema"})),
                Err(Error::InvalidSchema)
            ));
        }
        assert!(matches!(
            Schema::new(json!({"type":"not-a-json-schema-type"})),
            Err(Error::InvalidSchema)
        ));
        assert!(matches!(
            Schema::new(json!({"description":"x".repeat(16385)})),
            Err(Error::Exhausted)
        ));
        let mut deep = json!({"type":"boolean"});
        for _ in 0..33 {
            deep = json!({"not":deep});
        }
        assert!(matches!(Schema::new(deep), Err(Error::Exhausted)));
        assert!(Schema::new(json!({"type":"boolean"})).is_ok());
    }
}
