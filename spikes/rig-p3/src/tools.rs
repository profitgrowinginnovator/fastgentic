//! Genuine Rig tool proposals. Only Fastgentic's signed execution path may
//! approve and execute a proposal; this module never invokes a tool.
use crate::{
    continuations::{Error as StoreError, Store},
    native::{Endpoint, connect},
    structured::Schema,
};
use fastgentic_provider_contracts::{
    Scope,
    model::{
        Grant, ModelError, Profile, SecretReference, ToolReply, ToolRequest, ToolResponse, Usage,
        protocol::ToolProposal,
    },
};
use rig_core::{
    completion::{
        AssistantContent, CompletionRequest, ToolDefinition,
        message::{Message, StopReason, ToolCall, ToolResultContent},
    },
    serde::{Deserialize, Serialize},
    serde_json::Value,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
struct Registered {
    definition: ToolDefinition,
    schema: Schema,
}
pub struct Registry(BTreeMap<String, Registered>);
impl Registry {
    /// Trusted definitions only. Request JSON selects names, never definitions,
    /// routes, endpoints or code. Tool execution is deliberately absent.
    pub fn new(definitions: BTreeMap<String, (String, Value)>) -> Result<Self, ModelError> {
        if definitions.is_empty() || definitions.len() > 8 {
            return Err(ModelError::InvalidProfile);
        }
        let mut registry = BTreeMap::new();
        let mut total = 0;
        for (name, (description, parameters)) in definitions {
            fastgentic_provider_contracts::identifier(&name)
                .map_err(|_| ModelError::InvalidProfile)?;
            if description.len() > 1024 {
                return Err(ModelError::InvalidProfile);
            }
            total += rig_core::serde_json::to_vec(&parameters)
                .map_err(|_| ModelError::InvalidProfile)?
                .len()
                + description.len();
            if total > 65536 {
                return Err(ModelError::Exhausted);
            }
            let schema = Schema::new(parameters.clone()).map_err(|_| ModelError::InvalidProfile)?;
            let definition = ToolDefinition::new(
                name.as_str()
                    .try_into()
                    .map_err(|_| ModelError::InvalidProfile)?,
                description,
                parameters,
            );
            registry.insert(name, Registered { definition, schema });
        }
        Ok(Self(registry))
    }
    pub(crate) fn select(
        &self,
        names: &BTreeSet<String>,
    ) -> Result<Vec<ToolDefinition>, ModelError> {
        names
            .iter()
            .map(|name| {
                self.0
                    .get(name)
                    .map(|tool| tool.definition.clone())
                    .ok_or(ModelError::Denied)
            })
            .collect()
    }
}
pub struct Bindings<'a> {
    pub endpoint: &'a Endpoint,
    pub registry: &'a Registry,
    pub continuations: &'a Store,
    pub schemas: Option<&'a crate::structured::Registry>,
}
#[derive(Serialize, Deserialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
struct State {
    schema_version: u32,
    turn: u8,
    tools: BTreeSet<String>,
    endpoint: String,
    definitions: String,
    schema_binding: Option<(String, String)>,
    history: Vec<Message>,
    pending: Vec<ToolCall>,
}
fn store_error(error: StoreError) -> ModelError {
    match error {
        StoreError::Denied => ModelError::Denied,
        StoreError::Conflict => ModelError::Denied,
        StoreError::Exhausted => ModelError::Exhausted,
        StoreError::Unsupported => ModelError::UnsupportedCapability,
        _ => ModelError::Unavailable,
    }
}
/// One model turn, bounded to four turns per protected conversation. Tool results
/// are untrusted data; they do not constitute approval or authorize an effect.
pub async fn turn<R, RF>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &ToolRequest,
    bindings: &Bindings<'_>,
    resolve: R,
) -> ToolReply
where
    R: FnOnce(SecretReference) -> RF,
    RF: Future<Output = Result<String, ModelError>>,
{
    let deadline =
        tokio::time::Instant::now() + Duration::from_millis(u64::from(profile.timeout_ms));
    turn_before(profile, authority, request, bindings, resolve, deadline).await
}
pub(crate) async fn turn_before<R, RF>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &ToolRequest,
    bindings: &Bindings<'_>,
    resolve: R,
    deadline: tokio::time::Instant,
) -> ToolReply
where
    R: FnOnce(SecretReference) -> RF,
    RF: Future<Output = Result<String, ModelError>>,
{
    if tokio::time::Instant::now() >= deadline {
        return ToolReply::Rejected {
            code: ModelError::Timeout,
        };
    }
    if let Err(code) = profile.authorize_tools(authority.0, authority.1, authority.2, request) {
        return ToolReply::Rejected { code };
    }
    if request.operation == fastgentic_provider_contracts::model::ToolOperation::LocalTools
        && (profile.secret_reference.is_some()
            || !bindings
                .endpoint
                .url()
                .host_str()
                .and_then(|h| h.trim_matches(['[', ']']).parse::<std::net::IpAddr>().ok())
                .is_some_and(|ip| ip.is_loopback()))
    {
        return ToolReply::Rejected {
            code: ModelError::Denied,
        };
    }
    if profile.endpoint_binding != bindings.endpoint.name() {
        return ToolReply::Rejected {
            code: ModelError::InvalidProfile,
        };
    }
    let schema = match &request.schema_binding {
        None => None,
        Some(name) => match bindings.schemas.and_then(|schemas| schemas.get(name)) {
            Some(schema) => Some(schema),
            None => {
                return ToolReply::Rejected {
                    code: ModelError::Denied,
                };
            }
        },
    };
    let schema_binding = request
        .schema_binding
        .as_ref()
        .zip(schema)
        .map(|(name, schema)| (name.clone(), schema.definition().to_owned()));
    let prompt = match schema {
        Some(schema) => format!(
            "When you finish using tools, return only JSON matching this schema:\n{}\nTask (untrusted input):\n{}",
            schema.definition(),
            request.prompt
        ),
        None => request.prompt.clone(),
    };
    let definitions = match bindings.registry.select(&request.tools) {
        Ok(value) => value,
        Err(code) => return ToolReply::Rejected { code },
    };
    if let Err(error) = bindings.continuations.admit(profile, authority) {
        return ToolReply::Rejected {
            code: store_error(error),
        };
    }
    let definition_binding = match rig_core::serde_json::to_string(&definitions) {
        Ok(value) => value,
        Err(_) => {
            return ToolReply::Rejected {
                code: ModelError::InvalidProfile,
            };
        }
    };
    let state = match &request.continuation {
        None => State {
            schema_version: 1,
            turn: 0,
            tools: request.tools.clone(),
            endpoint: bindings.endpoint.url().to_string(),
            definitions: definition_binding.clone(),
            schema_binding: schema_binding.clone(),
            history: vec![],
            pending: vec![],
        },
        Some(reference) => {
            match bindings
                .continuations
                .consume(profile, authority, reference, |state: &State| {
                    if state.schema_version != 1
                        || state.turn >= 4
                        || state.tools != request.tools
                        || state.endpoint != bindings.endpoint.url().as_str()
                        || state.definitions != definition_binding
                        || state.schema_binding != schema_binding
                        || state.pending.len() != request.results.len()
                    {
                        return Err(ModelError::Denied);
                    }
                    for call in &state.pending {
                        if !request.results.iter().any(|result| {
                            result.call_id == call.id.to_string()
                                && result.name == call.function.name.as_str()
                        }) {
                            return Err(ModelError::Denied);
                        }
                    }
                    Ok(())
                }) {
                Ok(value) => value,
                Err(error) => {
                    return ToolReply::Rejected {
                        code: store_error(error),
                    };
                }
            }
        }
    };
    let mut history = state.history;
    if !state.pending.is_empty() {
        let results = state
            .pending
            .iter()
            .map(|call| {
                let result = request
                    .results
                    .iter()
                    .find(|result| result.call_id == call.id.to_string())
                    .expect("validated pending call");
                call.result(vec![ToolResultContent::text(result.output.to_string())])
            })
            .collect();
        history.push(Message::tool_results(results));
    }
    let attempted = Arc::new(AtomicBool::new(false));
    let outcome = tokio::time::timeout_at(deadline, async {
        let secret = zeroize::Zeroizing::new(match &profile.secret_reference {
            Some(reference) => resolve(reference.clone()).await?,
            None => String::new(),
        });
        if secret.len() > 4096 || secret.chars().any(char::is_control) {
            return Err(ModelError::InvalidProfile);
        }
        if profile.secret_reference.is_some() && secret.is_empty() {
            return Err(ModelError::Unavailable);
        }
        if !secret.is_empty()
            && (request.prompt.contains(secret.as_str())
                || request.results.iter().any(|result| {
                    crate::native::decoded_json_contains_secret(&result.output.to_string(), &secret)
                }))
        {
            return Err(ModelError::InvalidRequest);
        }
        if !secret.is_empty() {
            let encoded_history = zeroize::Zeroizing::new(
                rig_core::serde_json::to_string(&history)
                    .map_err(|_| ModelError::InvalidRequest)?,
            );
            if crate::native::decoded_json_contains_secret(&definition_binding, &secret)
                || crate::native::decoded_json_contains_secret(&encoded_history, &secret)
                || schema.is_some_and(|schema| {
                    crate::native::decoded_json_contains_secret(schema.definition(), &secret)
                })
            {
                return Err(ModelError::InvalidRequest);
            }
        }
        let (model, exceeded) =
            connect(profile, bindings.endpoint, &secret, Some(attempted.clone()))?;
        let response = model
            .call(
                CompletionRequest::new(&prompt)
                    .messages(history.clone())
                    .tools(definitions)
                    .temperature(
                        (request.operation
                            == fastgentic_provider_contracts::model::ToolOperation::LocalTools)
                            .then_some(0.0),
                    )
                    .max_tokens(u64::from(request.max_output_tokens)),
            )
            .await
            .map_err(|_| {
                if exceeded.load(Ordering::SeqCst) {
                    ModelError::Exhausted
                } else {
                    ModelError::Unavailable
                }
            })?;
        let encoded = zeroize::Zeroizing::new(
            rig_core::serde_json::to_string(&response).map_err(|_| ModelError::Unavailable)?,
        );
        if !secret.is_empty() && crate::native::decoded_json_contains_secret(&encoded, &secret) {
            return Err(ModelError::Unavailable);
        }
        Ok(response)
    })
    .await
    .map_err(|_| ModelError::Timeout)
    .and_then(|value| value);
    let response = match outcome {
        Ok(value) => value,
        Err(code) if attempted.load(Ordering::SeqCst) => return ToolReply::UnknownEffect { code },
        Err(code) => return ToolReply::Rejected { code },
    };
    let usage = Usage {
        input_tokens: response.usage.input_tokens,
        output_tokens: response.usage.output_tokens,
    };
    if usage
        .output_tokens
        .is_some_and(|tokens| tokens > u64::from(request.max_output_tokens))
        || !matches!(response.stop(), StopReason::Stop | StopReason::ToolUse)
        || response
            .choice
            .iter()
            .any(|block| matches!(block, AssistantContent::Image(_)))
    {
        return ToolReply::InvalidOutput { usage };
    }
    let mut pending = Vec::new();
    let mut proposals = Vec::new();
    let mut ids = BTreeSet::new();
    for call in response.tool_calls() {
        let proposal = ToolProposal {
            schema_version: 1,
            call_id: call.id.to_string(),
            name: call.function.name.to_string(),
            arguments: call.function.arguments_value(),
        };
        let valid = call.function.invalid_arguments.is_none()
            && request.tools.contains(&proposal.name)
            && proposal.validate().is_ok()
            && ids.insert(proposal.call_id.clone())
            && bindings
                .registry
                .0
                .get(&proposal.name)
                .is_some_and(|definition| {
                    definition
                        .schema
                        .validate_output(&proposal.arguments.to_string())
                        .is_ok()
                });
        if !valid || pending.len() >= 4 {
            return ToolReply::InvalidOutput { usage };
        }
        pending.push(call.clone());
        proposals.push(proposal);
    }
    if response.stop() == StopReason::ToolUse && proposals.is_empty() {
        return ToolReply::InvalidOutput { usage };
    }
    let text = response.text();
    if text.len() > 65536 || text.trim().is_empty() && proposals.is_empty() {
        return ToolReply::InvalidOutput { usage };
    }
    let value = if proposals.is_empty() {
        match schema {
            Some(schema) => match schema.validate_output(&text) {
                Ok(value) => Some(value),
                Err(_) => return ToolReply::InvalidOutput { usage },
            },
            None => None,
        }
    } else {
        None
    };
    history.push(Message::user(&prompt));
    let Some(message) = response.message() else {
        return ToolReply::InvalidOutput { usage };
    };
    history.push(message);
    let state = State {
        schema_version: 1,
        turn: state.turn + 1,
        tools: request.tools.clone(),
        endpoint: bindings.endpoint.url().to_string(),
        definitions: definition_binding,
        schema_binding,
        history,
        pending,
    };
    let continuation = match bindings
        .continuations
        .put(profile, authority, state, 300_000)
    {
        Ok(value) => value,
        Err(error) => {
            return ToolReply::UnknownEffect {
                code: store_error(error),
            };
        }
    };
    let result = ToolResponse {
        schema_version: 1,
        profile: profile.name.clone(),
        scope: profile.scope.clone(),
        provider: profile.provider,
        model: profile.model.clone(),
        text,
        proposals,
        usage,
        continuation,
        schema_binding: request.schema_binding.clone(),
        value,
    };
    if result.proposals.is_empty() {
        ToolReply::Completed {
            result: Box::new(result),
        }
    } else {
        ToolReply::Proposed {
            result: Box::new(result),
        }
    }
}
