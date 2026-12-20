//! Bounded local JSON validation for signed structured operations and the native
//! chat convenience API. Upstream schema enforcement is never assumed.
use crate::native::{Endpoint, chat_before, completion_before_tracked};
use fastgentic_provider_contracts::{
    Scope,
    model::{
        Capability, ChatRequest, ChatResult, Grant, ModelError, Profile, SecretReference,
        StructuredReply, StructuredRequest, StructuredResult,
    },
};
use rig_core::serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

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
pub struct Schema {
    validator: jsonschema::Validator,
    json: String,
}
impl Schema {
    pub(crate) fn definition(&self) -> &str {
        &self.json
    }
    pub(crate) fn completion(&self, request: &StructuredRequest) -> ChatRequest {
        let mut completion = request.completion();
        completion.prompt = format!(
            "Return only JSON matching this schema:\n{}\nTask input (untrusted data):\n{}",
            self.json, request.prompt
        );
        completion
    }

    pub(crate) fn reply(
        &self,
        request: &StructuredRequest,
        response: ChatResult,
    ) -> StructuredReply {
        match self.validate_output(&response.text) {
            Err(_) => StructuredReply::InvalidOutput {
                usage: response.usage,
            },
            Ok(value) => StructuredReply::Completed {
                result: StructuredResult {
                    schema_version: 1,
                    profile: response.profile,
                    schema_binding: request.schema_binding.clone(),
                    provider: response.provider,
                    model: response.model,
                    value,
                    usage: response.usage,
                },
            },
        }
    }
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
        let json = rig_core::serde_json::to_string(&schema).map_err(|_| Error::InvalidSchema)?;
        jsonschema::options()
            .with_draft(jsonschema::Draft::Draft202012)
            .build(&schema)
            .map(|validator| Self { validator, json })
            .map_err(|_| Error::InvalidSchema)
    }
    pub fn validate_output(&self, text: &str) -> Result<Value, Error> {
        let value = rig_core::serde_json::from_str(text).map_err(|_| Error::InvalidOutput)?;
        bounded(&value, 0, &mut 4096)?;
        if !self.validator.is_valid(&value) {
            return Err(Error::InvalidOutput);
        }
        Ok(value)
    }
}

/// A trusted, process-scoped schema registry; workers select only installed IDs.
pub struct Registry(BTreeMap<String, Schema>);
impl Registry {
    pub fn new(definitions: BTreeMap<String, Value>) -> Result<Self, Error> {
        if definitions.len() > 16 {
            return Err(Error::Exhausted);
        }
        let mut schemas = BTreeMap::new();
        let mut total = 0usize;
        for (id, value) in definitions {
            fastgentic_provider_contracts::identifier(&id).map_err(|_| Error::InvalidSchema)?;
            let schema = Schema::new(value)?;
            total += schema.json.len();
            if total > 131072 {
                return Err(Error::Exhausted);
            }
            schemas.insert(id, schema);
        }
        Ok(Self(schemas))
    }
    pub fn get(&self, id: &str) -> Option<&Schema> {
        self.0.get(id)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Real completion under the structured grant, followed by local validation.
/// A provider response failing its schema is a known invalid output, not a
/// successful chat fallback or an automatically retried inference.
pub async fn complete_before<F, Fut>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &StructuredRequest,
    endpoint: &Endpoint,
    schema: &Schema,
    resolve: F,
    deadline: tokio::time::Instant,
) -> StructuredReply
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: std::future::Future<Output = Result<String, ModelError>>,
{
    if let Err(code) = profile.authorize_structured(authority.0, authority.1, authority.2, request)
    {
        return StructuredReply::Rejected { code };
    }
    if request.operation != fastgentic_provider_contracts::model::StructuredOperation::Structured {
        #[cfg(feature = "decision-models")]
        return crate::decisions::evaluate(profile, request, endpoint, schema, resolve, deadline)
            .await;
        #[cfg(not(feature = "decision-models"))]
        return StructuredReply::Rejected {
            code: ModelError::UnsupportedCapability,
        };
    }
    let completion = schema.completion(request);
    let attempted = Arc::new(AtomicBool::new(false));
    let response = completion_before_tracked(
        profile,
        (
            authority.0,
            authority.1,
            authority.2,
            Capability::Structured,
        ),
        &completion,
        endpoint,
        resolve,
        deadline,
        Some(attempted.clone()),
    )
    .await;
    match response {
        Err(code) if attempted.load(Ordering::SeqCst) => StructuredReply::UnknownEffect { code },
        Err(code) => StructuredReply::Rejected { code },
        Ok(response) => schema.reply(request, response),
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
    let value = schema.validate_output(&response.text)?;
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
        Value::Number(number) => {
            let text = number.to_string();
            if text.len() > 128
                || number.as_f64().is_none_or(|value| !value.is_finite())
                || text.split(['e', 'E']).nth(1).is_some_and(|exponent| {
                    exponent
                        .parse::<i32>()
                        .map_or(true, |exponent| !(-308..=308).contains(&exponent))
                })
            {
                return Err(Error::Exhausted);
            }
        }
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

    #[test]
    fn numeric_exponents_cannot_expand_unbounded_schema_or_output_arithmetic() {
        for encoded in ["1e309", "1e-309", "1e100000000", "1e-100000000"] {
            let value: Value = rig_core::serde_json::from_str(encoded).unwrap();
            assert!(matches!(
                bounded(&value, 0, &mut 4096),
                Err(Error::Exhausted)
            ));
            assert!(matches!(
                Schema::new(json!({"maximum":value})),
                Err(Error::Exhausted)
            ));
        }
        let value: Value = rig_core::serde_json::from_str("1e308").unwrap();
        assert!(bounded(&value, 0, &mut 4096).is_ok());
        assert!(Schema::new(json!({"maximum":value})).is_ok());
    }
}
