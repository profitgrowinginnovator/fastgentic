//! Genuine bounded Rig streaming. Dropping this future cancels its one request.
//! Only profiles without credentials are enabled until streamed credential
//! reflection handling is qualified; no chat or anonymous credential fallback.
use crate::native::{Endpoint, connect};
use fastgentic_provider_contracts::{
    Scope,
    model::{
        Grant, ModelError, Profile, StreamRequest, Usage,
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
    mut sink: F,
) -> Result<(), ModelError>
where
    F: FnMut(StreamEvent) -> Fut,
    Fut: Future<Output = Result<(), ModelError>>,
{
    profile.authorize_stream(authority.0, authority.1, authority.2, request)?;
    if profile.secret_reference.is_some() {
        return Err(ModelError::UnsupportedCapability);
    }
    let mut guard = StreamGuard::new(stream_id.into(), authority.2.clone(), profile.name.clone())?;
    let deadline =
        tokio::time::Instant::now() + Duration::from_millis(u64::from(profile.timeout_ms));
    let attempted = Arc::new(AtomicBool::new(false));
    let (model, exceeded) = connect(profile, endpoint, "", Some(attempted.clone()))?;
    let mut sequence = 0u32;
    let mut sink_failed = false;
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
                    // Keep UTF-8 boundaries and the neutral per-event byte budget.
                    let mut text = text.as_str();
                    while !text.is_empty() {
                        let mut end = text.len().min(16384);
                        while !text.is_char_boundary(end) {
                            end -= 1;
                        }
                        emit(
                            (&mut guard, &mut sequence, stream_id, &mut sink_failed),
                            deadline,
                            &mut sink,
                            StreamPayload::Text {
                                text: text[..end].into(),
                            },
                        )
                        .await?;
                        text = &text[end..];
                    }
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
