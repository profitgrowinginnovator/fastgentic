//! Genuine Rig embeddings, separate from completion interfaces. Only neutral,
//! validated normalized vectors and configured identity leave this module.
use crate::native::{Endpoint, transport};
use fastgentic_provider_contracts::{
    Scope,
    model::{
        EmbeddingReply, EmbeddingRequest, EmbeddingResult, Grant, ModelError, Profile, Provider,
        SecretReference, Usage,
    },
};
use rig_core::providers::{ollama::OllamaConfig, openai::OpenAIConfig};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub async fn embed<F, Fut>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &EmbeddingRequest,
    endpoint: &Endpoint,
    resolve: F,
) -> EmbeddingReply
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: Future<Output = Result<String, ModelError>>,
{
    let deadline =
        tokio::time::Instant::now() + Duration::from_millis(u64::from(profile.timeout_ms));
    embed_before(profile, authority, request, endpoint, resolve, deadline).await
}
pub(crate) async fn embed_before<F, Fut>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &EmbeddingRequest,
    endpoint: &Endpoint,
    resolve: F,
    deadline: tokio::time::Instant,
) -> EmbeddingReply
where
    F: FnOnce(SecretReference) -> Fut,
    Fut: Future<Output = Result<String, ModelError>>,
{
    if let Err(code) = profile.authorize_embedding(authority.0, authority.1, authority.2, request) {
        return EmbeddingReply::Rejected { code };
    }
    let identity = match profile.embedding_identity() {
        Ok(value) => value,
        Err(code) => return EmbeddingReply::Rejected { code },
    };
    if request.identity != identity {
        return EmbeddingReply::ReindexRequired {
            expected: request.identity.clone(),
            current: identity,
        };
    }
    if endpoint.name() != profile.endpoint_binding {
        return EmbeddingReply::Rejected {
            code: ModelError::InvalidProfile,
        };
    }
    let attempted = Arc::new(AtomicBool::new(false));
    let invalid_output = AtomicBool::new(false);
    let response = tokio::time::timeout_at(deadline, async {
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
            && request
                .inputs
                .iter()
                .any(|text| text.contains(secret.as_str()))
        {
            return Err(ModelError::InvalidRequest);
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(ModelError::Timeout);
        }
        let (transport, exceeded) = transport(profile, endpoint, Some(attempted.clone()))?;
        let width = Some(identity.settings.dimensions as usize);
        let response = match profile.provider {
            Provider::Jev => return Err(ModelError::UnsupportedCapability),
            Provider::OpenaiCompatible => {
                let mut config = OpenAIConfig::new(secret.to_string());
                config.auth = rig_core::providers::openai::wire::Auth::OptionalBearer;
                config.base_url = endpoint.url().to_string();
                config
                    .connect(transport)
                    .embedding(&profile.model, width)
                    .call(request.inputs.clone())
                    .await
            }
            Provider::Ollama => {
                OllamaConfig::new()
                    .with_base_url(endpoint.url().as_str())
                    .with_api_key(secret.to_string())
                    .connect(transport)
                    .embedding(&profile.model, width)
                    .call(request.inputs.clone())
                    .await
            }
        }
        .map_err(|error| {
            if matches!(
                error,
                rig_core::error::ProviderError::MismatchedDimensions { .. }
                    | rig_core::error::ProviderError::Response(_)
                    | rig_core::error::ProviderError::Json(_)
            ) {
                invalid_output.store(true, Ordering::SeqCst);
            }
            if exceeded.load(Ordering::SeqCst) {
                ModelError::Exhausted
            } else {
                ModelError::Unavailable
            }
        })?;
        Ok(response)
    })
    .await
    .map_err(|_| ModelError::Timeout)
    .and_then(|value| value);
    let mut response = match response {
        Ok(value) => value,
        Err(_) if invalid_output.load(Ordering::SeqCst) => {
            return EmbeddingReply::InvalidOutput {
                usage: Usage {
                    input_tokens: None,
                    output_tokens: None,
                },
            };
        }
        Err(code) if attempted.load(Ordering::SeqCst) => {
            return EmbeddingReply::UnknownEffect { code };
        }
        Err(code) => return EmbeddingReply::Rejected { code },
    };
    let usage = Usage {
        input_tokens: response.usage.input_tokens,
        output_tokens: response.usage.output_tokens,
    };
    // Rig 0.44 folds vectors in response order and discards OpenAI indices.
    // Validate the retained wire document before associating vectors with inputs.
    if profile.provider == Provider::OpenaiCompatible {
        let Some(data) = response.raw.get("data").and_then(|value| value.as_array()) else {
            return EmbeddingReply::InvalidOutput { usage };
        };
        if data.len() != request.inputs.len() || data.len() != response.embeddings.len() {
            return EmbeddingReply::InvalidOutput { usage };
        }
        let mut ordered = vec![None; data.len()];
        for (datum, embedding) in data.iter().zip(response.embeddings.drain(..)) {
            let Some(index) = datum.get("index").and_then(|value| value.as_u64()) else {
                return EmbeddingReply::InvalidOutput { usage };
            };
            let Ok(index) = usize::try_from(index) else {
                return EmbeddingReply::InvalidOutput { usage };
            };
            let Some(slot) = ordered.get_mut(index) else {
                return EmbeddingReply::InvalidOutput { usage };
            };
            let raw_vector = datum.get("embedding").and_then(|value| value.as_array());
            if slot.is_some()
                || raw_vector.is_none_or(|values| {
                    values.len() != embedding.vec.len()
                        || values.iter().zip(&embedding.vec).any(|(raw, value)| {
                            raw.as_f64()
                                .is_none_or(|number| !number.is_finite() || number != *value)
                        })
                })
            {
                return EmbeddingReply::InvalidOutput { usage };
            }
            *slot = Some(embedding);
        }
        response.embeddings = ordered.into_iter().flatten().collect();
        for (embedding, input) in response.embeddings.iter_mut().zip(&request.inputs) {
            embedding.document.clone_from(input);
        }
    }
    if response
        .model
        .as_ref()
        .is_some_and(|model| model != &profile.model)
        || response.embeddings.len() != request.inputs.len()
    {
        return EmbeddingReply::InvalidOutput { usage };
    }
    let mut vectors = Vec::with_capacity(response.embeddings.len());
    for (embedding, input) in response.embeddings.into_iter().zip(&request.inputs) {
        if embedding.document != *input
            || embedding.vec.len() != identity.settings.dimensions as usize
            || embedding
                .vec
                .iter()
                .any(|value| !value.is_finite() || value.abs() > f64::from(f32::MAX))
        {
            return EmbeddingReply::InvalidOutput { usage };
        }
        let norm = embedding
            .vec
            .iter()
            .map(|value| value * value)
            .sum::<f64>()
            .sqrt();
        if !norm.is_finite() || norm == 0.0 {
            return EmbeddingReply::InvalidOutput { usage };
        }
        vectors.push(
            embedding
                .vec
                .into_iter()
                .map(|value| (value / norm) as f32)
                .collect(),
        );
    }
    EmbeddingReply::Completed {
        result: EmbeddingResult {
            schema_version: 1,
            profile: profile.name.clone(),
            scope: profile.scope.clone(),
            identity,
            vectors,
            usage,
        },
    }
}
