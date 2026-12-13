//! Genuine bounded Rig streaming. Dropping this future cancels its one request.
//! Credentialed calls use fresh scoped resolution and a bounded reflection filter.
use crate::native::{Endpoint, connect};
use fastgentic_provider_contracts::{
    Scope,
    model::{
        Grant, ModelError, Profile, SecretReference, StreamRequest, Usage,
        protocol::{FinishReason, StreamEvent, StreamGuard, StreamPayload},
    },
};
use futures_util::StreamExt;
use rig_core::{
    completion::{CompletionRequest, message::StopReason},
    streaming::{Item, PartKind, StreamEvent as RigEvent},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// Each sink future supplies backpressure and shares the absolute deadline.
/// An error after emitted text is partial; never reconnect or infer again.
pub async fn stream<F, Fut>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &StreamRequest,
    endpoint: &Endpoint,
    stream_id: &str,
    sink: F,
) -> Result<(), ModelError>
where
    F: FnMut(StreamEvent) -> Fut,
    Fut: Future<Output = Result<(), ModelError>>,
{
    let deadline =
        tokio::time::Instant::now() + Duration::from_millis(u64::from(profile.timeout_ms));
    stream_before(
        profile, authority, request, endpoint, stream_id, deadline, sink,
    )
    .await
}

pub(crate) async fn stream_before<F, Fut>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &StreamRequest,
    endpoint: &Endpoint,
    stream_id: &str,
    deadline: tokio::time::Instant,
    sink: F,
) -> Result<(), ModelError>
where
    F: FnMut(StreamEvent) -> Fut,
    Fut: Future<Output = Result<(), ModelError>>,
{
    profile.authorize_stream(authority.0, authority.1, authority.2, request)?;
    if profile.secret_reference.is_some() {
        return Err(ModelError::UnsupportedCapability);
    }
    stream_secret_before(
        profile,
        (authority.0, authority.1, authority.2, ""),
        request,
        endpoint,
        stream_id,
        deadline,
        sink,
    )
    .await
}
/// Credentialed incremental streaming. The reflection suffix introduces a bounded
/// delay; dropping this future cancels lookup, inference and its consumer.
pub async fn stream_with_credentials<R, RF, F, Fut>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &StreamRequest,
    endpoint: &Endpoint,
    stream_id: &str,
    resolve: R,
    sink: F,
) -> Result<(), ModelError>
where
    R: FnOnce(SecretReference) -> RF,
    RF: Future<Output = Result<String, ModelError>>,
    F: FnMut(StreamEvent) -> Fut,
    Fut: Future<Output = Result<(), ModelError>>,
{
    let deadline =
        tokio::time::Instant::now() + Duration::from_millis(u64::from(profile.timeout_ms));
    profile.authorize_stream(authority.0, authority.1, authority.2, request)?;
    if endpoint.name() != profile.endpoint_binding {
        return Err(ModelError::InvalidProfile);
    }
    StreamGuard::new(stream_id.into(), authority.2.clone(), profile.name.clone())?;
    let secret = credential(profile, authority, request, resolve, deadline).await?;
    stream_secret_before(
        profile,
        (authority.0, authority.1, authority.2, &secret),
        request,
        endpoint,
        stream_id,
        deadline,
        sink,
    )
    .await
}
async fn credential<R, RF>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &StreamRequest,
    resolve: R,
    deadline: tokio::time::Instant,
) -> Result<zeroize::Zeroizing<String>, ModelError>
where
    R: FnOnce(SecretReference) -> RF,
    RF: Future<Output = Result<String, ModelError>>,
{
    profile.authorize_stream(authority.0, authority.1, authority.2, request)?;
    let secret = zeroize::Zeroizing::new(match &profile.secret_reference {
        Some(reference) => tokio::time::timeout_at(deadline, resolve(reference.clone()))
            .await
            .map_err(|_| ModelError::Timeout)??,
        None => String::new(),
    });
    if secret.len() > 4096 || secret.chars().any(char::is_control) {
        return Err(ModelError::InvalidProfile);
    }
    if profile.secret_reference.is_some() && secret.is_empty() {
        return Err(ModelError::Unavailable);
    }
    if !secret.is_empty()
        && (request.prompt.contains(secret.as_str()) || profile.model.contains(secret.as_str()))
    {
        return Err(ModelError::InvalidRequest);
    }
    Ok(secret)
}
async fn stream_secret_before<F, Fut>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope, &str),
    request: &StreamRequest,
    endpoint: &Endpoint,
    stream_id: &str,
    deadline: tokio::time::Instant,
    mut sink: F,
) -> Result<(), ModelError>
where
    F: FnMut(StreamEvent) -> Fut,
    Fut: Future<Output = Result<(), ModelError>>,
{
    profile.authorize_stream(authority.0, authority.1, authority.2, request)?;
    if profile.secret_reference.is_some() && authority.3.is_empty() {
        return Err(ModelError::Unavailable);
    }
    if tokio::time::Instant::now() >= deadline {
        return Err(ModelError::Timeout);
    }
    let mut guard = StreamGuard::new(stream_id.into(), authority.2.clone(), profile.name.clone())?;
    let attempted = Arc::new(AtomicBool::new(false));
    let (model, exceeded) = connect(profile, endpoint, authority.3, Some(attempted.clone()))?;
    let mut sequence = 0u32;
    let mut sink_failed = false;
    let mut reflection = crate::stream_secrets::Filter::new(authority.3);
    let outcome = async {
        let mut response = model
            .stream(
                CompletionRequest::new(&request.prompt)
                    .max_tokens(u64::from(request.max_output_tokens)),
            )
            .map_err(|_| ModelError::InvalidRequest)?;
        while let Some(item) = tokio::time::timeout_at(deadline, response.next())
            .await
            .map_err(|_| ModelError::Timeout)?
        {
            let item = item.map_err(|_| {
                if exceeded.load(Ordering::SeqCst) {
                    ModelError::Exhausted
                } else {
                    ModelError::Unavailable
                }
            })?;
            match item {
                Item::Event(RigEvent::Text { text, .. }) if !text.is_empty() => {
                    let text = reflection.push(&text)?;
                    emit_text(
                        (&mut guard, &mut sequence, stream_id, &mut sink_failed),
                        deadline,
                        &mut sink,
                        &text,
                    )
                    .await?;
                }
                Item::Event(
                    RigEvent::Start {
                        kind: PartKind::Text,
                        ..
                    }
                    | RigEvent::End { .. }
                    | RigEvent::Text { .. },
                ) => {}
                _ => return Err(ModelError::UnsupportedCapability),
            }
        }
        let response = tokio::time::timeout_at(deadline, response.finish())
            .await
            .map_err(|_| ModelError::Timeout)?
            .map_err(|_| ModelError::Unavailable)?;
        let reason = match response.stop() {
            StopReason::Stop => FinishReason::Stop,
            StopReason::Length => FinishReason::OutputLimit,
            _ => return Err(ModelError::UnsupportedCapability),
        };
        let tail = reflection.finish()?;
        emit_text(
            (&mut guard, &mut sequence, stream_id, &mut sink_failed),
            deadline,
            &mut sink,
            &tail,
        )
        .await?;
        emit(
            (&mut guard, &mut sequence, stream_id, &mut sink_failed),
            deadline,
            &mut sink,
            StreamPayload::Completed {
                reason,
                usage: Usage {
                    input_tokens: response.usage.input_tokens,
                    output_tokens: response.usage.output_tokens,
                },
                continuation: None,
            },
        )
        .await
    }
    .await;
    if let Err(code) = outcome {
        if !sink_failed
            && attempted.load(Ordering::SeqCst)
            && tokio::time::Instant::now() < deadline
        {
            let _ = emit(
                (&mut guard, &mut sequence, stream_id, &mut sink_failed),
                deadline,
                &mut sink,
                StreamPayload::Failed { code },
            )
            .await;
        }
        return Err(code);
    }
    Ok(())
}

async fn emit_text<F, Fut>(
    state: (&mut StreamGuard, &mut u32, &str, &mut bool),
    deadline: tokio::time::Instant,
    sink: &mut F,
    mut text: &str,
) -> Result<(), ModelError>
where
    F: FnMut(StreamEvent) -> Fut,
    Fut: Future<Output = Result<(), ModelError>>,
{
    while !text.is_empty() {
        let mut end = text.len().min(16384);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        emit(
            (state.0, state.1, state.2, state.3),
            deadline,
            sink,
            StreamPayload::Text {
                text: text[..end].into(),
            },
        )
        .await?;
        text = &text[end..];
    }
    Ok(())
}
async fn emit<F, Fut>(
    state: (&mut StreamGuard, &mut u32, &str, &mut bool),
    deadline: tokio::time::Instant,
    sink: &mut F,
    payload: StreamPayload,
) -> Result<(), ModelError>
where
    F: FnMut(StreamEvent) -> Fut,
    Fut: Future<Output = Result<(), ModelError>>,
{
    let event = StreamEvent {
        schema_version: 1,
        stream_id: state.2.into(),
        sequence: *state.1,
        payload,
    };
    state.0.accept(&event, 0)?;
    *state.1 += 1;
    let result = tokio::time::timeout_at(deadline, sink(event))
        .await
        .map_err(|_| ModelError::Timeout)
        .and_then(|value| value);
    if result.is_err() {
        *state.3 = true;
    }
    result
}

/// Signed calls return a bounded trace. The incremental sink API above stays
/// separate; collection does not claim a live browser/worker output channel.
pub(crate) async fn collect_with_credentials_before<R, RF>(
    profile: &Profile,
    authority: (&Grant, &str, &Scope),
    request: &StreamRequest,
    endpoint: &Endpoint,
    stream_id: &str,
    resolve: R,
    deadline: tokio::time::Instant,
) -> fastgentic_provider_contracts::model::StreamReply
where
    R: FnOnce(SecretReference) -> RF,
    RF: Future<Output = Result<String, ModelError>>,
{
    use fastgentic_provider_contracts::model::StreamReply;
    if let Err(code) = profile.authorize_stream(authority.0, authority.1, authority.2, request) {
        return StreamReply::Rejected { code };
    }
    if endpoint.name() != profile.endpoint_binding {
        return StreamReply::Rejected {
            code: ModelError::InvalidProfile,
        };
    }
    if let Err(code) = StreamGuard::new(stream_id.into(), authority.2.clone(), profile.name.clone())
    {
        return StreamReply::Rejected { code };
    }
    let secret = match credential(profile, authority, request, resolve, deadline).await {
        Ok(value) => value,
        Err(code) => return fastgentic_provider_contracts::model::StreamReply::Rejected { code },
    };
    collect_secret_before(
        profile,
        (authority.0, authority.1, authority.2, &secret),
        request,
        endpoint,
        stream_id,
        deadline,
    )
    .await
}
async fn collect_secret_before(
    profile: &Profile,
    authority: (&Grant, &str, &Scope, &str),
    request: &StreamRequest,
    endpoint: &Endpoint,
    stream_id: &str,
    deadline: tokio::time::Instant,
) -> fastgentic_provider_contracts::model::StreamReply {
    use fastgentic_provider_contracts::model::{
        MAX_STREAM_RESULT_BYTES, StreamReply, StreamResult,
    };
    if let Err(code) = profile.authorize_stream(authority.0, authority.1, authority.2, request) {
        return StreamReply::Rejected { code };
    }
    if tokio::time::Instant::now() >= deadline {
        return StreamReply::Rejected {
            code: ModelError::Timeout,
        };
    }
    if StreamGuard::new(stream_id.into(), authority.2.clone(), profile.name.clone()).is_err() {
        return StreamReply::Rejected {
            code: ModelError::InvalidRequest,
        };
    }
    let mut events = Vec::new();
    let mut bytes = 0usize;
    let outcome = stream_secret_before(
        profile,
        authority,
        request,
        endpoint,
        stream_id,
        deadline,
        |event| {
            let result = (|| {
                let size = rig_core::serde_json::to_vec(&event)
                    .map_err(|_| ModelError::InvalidRequest)?
                    .len()
                    + 1;
                if events.len() >= 4095
                    || bytes.saturating_add(size) > MAX_STREAM_RESULT_BYTES - 1024
                {
                    return Err(ModelError::Exhausted);
                }
                bytes += size;
                events.push(event);
                Ok(())
            })();
            std::future::ready(result)
        },
    )
    .await;
    if let Err(code) = outcome
        && !matches!(
            events.last().map(|event| &event.payload),
            Some(StreamPayload::Failed { .. })
        )
    {
        events.push(StreamEvent {
            schema_version: 1,
            stream_id: stream_id.into(),
            sequence: events.len() as u32,
            payload: StreamPayload::Failed { code },
        });
    }
    let result = StreamResult {
        schema_version: 1,
        profile: profile.name.clone(),
        provider: profile.provider,
        model: profile.model.clone(),
        events,
    };
    let reply = match outcome {
        Ok(()) => StreamReply::Completed { result },
        Err(code) => StreamReply::Failed { result, code },
    };
    if reply.validate(authority.2, &profile.name).is_err() {
        return StreamReply::UnknownEffect {
            code: ModelError::Exhausted,
        };
    }
    reply
}
