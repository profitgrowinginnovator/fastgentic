//! Actual Rig SSE conversion with controlled HTTP, never a live inference claim.
#![cfg(feature = "http-tls")]
use fastgentic_provider_contracts::{
    Scope,
    model::{
        Capability, Grant, ModelError, Profile, Provider, SecretReference, StreamOperation,
        StreamRequest,
        protocol::{FinishReason, StreamEvent, StreamPayload},
    },
};
use fastgentic_rig_p3_probe::{native::Endpoint, stream::stream};
use rig_core::serde_json::{Value, json};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

fn profile(provider: Provider) -> (Profile, Grant, StreamRequest) {
    let scope = Scope {
        project: "fixture".into(),
        environment: "test".into(),
        application: "review".into(),
        tenant: "firm".into(),
    };
    (
        Profile {
            schema_version: 1,
            name: "review".into(),
            scope: scope.clone(),
            provider,
            model: "stream-model".into(),
            endpoint_binding: "approved".into(),
            secret_reference: None,
            capabilities: [Capability::Stream].into(),
            max_output_tokens: 128,
            timeout_ms: 2000,
        },
        Grant {
            actor: "worker".into(),
            scope,
            profiles: ["review".into()].into(),
            capabilities: [Capability::Stream].into(),
            secret_handles: Default::default(),
        },
        StreamRequest {
            schema_version: 1,
            operation: StreamOperation::Stream,
            profile: "review".into(),
            prompt: "Tell me a short story".into(),
            max_output_tokens: 64,
        },
    )
}
fn endpoint(provider: Provider, address: std::net::SocketAddr) -> Endpoint {
    let url = if provider == Provider::Ollama {
        format!("http://{address}")
    } else {
        format!("http://{address}/v1")
    };
    Endpoint::new(
        "approved",
        &url,
        &[format!("http://{address}")].into(),
        true,
    )
    .unwrap()
}
async fn accept(listener: &TcpListener) -> TcpStream {
    let (mut socket, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
        .await
        .unwrap()
        .unwrap();
    let mut headers = Vec::new();
    while !headers.ends_with(b"\r\n\r\n") {
        headers.push(socket.read_u8().await.unwrap());
        assert!(headers.len() < 8192);
    }
    let headers = std::str::from_utf8(&headers).unwrap().to_ascii_lowercase();
    assert!(headers.starts_with("post /v1/chat/completions http/1.1"));
    assert!(!headers.contains("authorization:"));
    let length = headers
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "))
        .unwrap()
        .parse::<usize>()
        .unwrap();
    assert!(length < 65536);
    let mut bytes = vec![0; length];
    socket.read_exact(&mut bytes).await.unwrap();
    let body: Value = rig_core::serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["model"], "stream-model");
    assert_eq!(body["stream"], true);
    assert_eq!(body["max_tokens"], 64);
    assert_eq!(body["stream_options"]["include_usage"], true);
    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n").await.unwrap();
    socket
}
async fn sse(socket: &mut TcpStream, body: &str) {
    let message = format!("data: {body}\n\n");
    socket
        .write_all(format!("{:x}\r\n{message}\r\n", message.len()).as_bytes())
        .await
        .unwrap();
}
fn chunk(delta: Value, finish: Value) -> String {
    json!({"id":"stream-response","object":"chat.completion.chunk","created":1,"model":"stream-model","choices":[{"index":0,"delta":delta,"finish_reason":finish}]}).to_string()
}

#[tokio::test]
async fn real_rig_streams_ordered_fragments_usage_output_limit_and_partial_failure() {
    for provider in [Provider::OpenaiCompatible, Provider::Ollama] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            for scenario in 0..3 {
                let mut socket = accept(&listener).await;
                sse(
                    &mut socket,
                    &chunk(json!({"role":"assistant","content":"hello "}), Value::Null),
                )
                .await;
                if scenario != 1 {
                    sse(&mut socket, &chunk(json!({"content":"world"}), Value::Null)).await;
                    sse(
                        &mut socket,
                        &chunk(
                            json!({}),
                            json!(if scenario == 2 { "length" } else { "stop" }),
                        ),
                    )
                    .await;
                    sse(&mut socket,&json!({"id":"stream-response","object":"chat.completion.chunk","created":1,"model":"stream-model","choices":[],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string()).await;
                    sse(&mut socket, "[DONE]").await;
                }
                socket.write_all(b"0\r\n\r\n").await.unwrap();
            }
            assert!(
                tokio::time::timeout(Duration::from_millis(150), listener.accept())
                    .await
                    .is_err(),
                "stream must never reconnect"
            );
        });
        let (profile, grant, request) = profile(provider);
        let endpoint = endpoint(provider, address);
        for scenario in 0..3 {
            let mut events = Vec::<StreamEvent>::new();
            let result = stream(
                &profile,
                (&grant, "worker", &grant.scope),
                &request,
                &endpoint,
                "stream-fixture",
                |event| {
                    events.push(event);
                    std::future::ready(Ok(()))
                },
            )
            .await;
            assert_eq!(events[0].sequence, 0);
            assert!(
                events
                    .iter()
                    .enumerate()
                    .all(|(i, event)| event.sequence == i as u32)
            );
            let text = events
                .iter()
                .filter_map(|event| match &event.payload {
                    StreamPayload::Text { text } => Some(text.as_str()),
                    _ => None,
                })
                .collect::<String>();
            if scenario == 1 {
                assert_eq!(result, Err(ModelError::Unavailable));
                assert_eq!(text, "hello ");
                assert!(matches!(
                    events.last().unwrap().payload,
                    StreamPayload::Failed {
                        code: ModelError::Unavailable
                    }
                ));
            } else {
                result.unwrap();
                assert_eq!(text, "hello world");
                let StreamPayload::Completed {
                    reason,
                    usage,
                    continuation,
                } = &events.last().unwrap().payload
                else {
                    panic!("stream did not complete")
                };
                assert_eq!(
                    *reason,
                    if scenario == 2 {
                        FinishReason::OutputLimit
                    } else {
                        FinishReason::Stop
                    }
                );
                assert_eq!(usage.input_tokens, Some(3));
                assert_eq!(usage.output_tokens, Some(2));
                assert!(continuation.is_none());
            }
        }
        server.await.unwrap();
    }
}

#[tokio::test]
async fn credentials_and_missing_stream_authority_never_fall_back_to_chat_or_anonymous() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (mut profile, mut grant, request) = profile(Provider::OpenaiCompatible);
    let endpoint = endpoint(profile.provider, listener.local_addr().unwrap());
    assert_eq!(
        stream(
            &profile,
            (&grant, "foreign", &grant.scope),
            &request,
            &endpoint,
            "s",
            |_| async { panic!("denied call emitted a fragment") }
        )
        .await,
        Err(ModelError::Denied)
    );
    grant.capabilities = [Capability::Chat].into();
    assert_eq!(
        stream(
            &profile,
            (&grant, "worker", &grant.scope),
            &request,
            &endpoint,
            "s",
            |_| async { panic!("chat permission became stream permission") }
        )
        .await,
        Err(ModelError::Denied)
    );
    grant.capabilities = [Capability::Stream].into();
    grant.secret_handles.insert("model-key".into());
    profile.secret_reference = Some(SecretReference {
        scope: grant.scope.clone(),
        name: "model-key".into(),
    });
    assert_eq!(
        stream(
            &profile,
            (&grant, "worker", &grant.scope),
            &request,
            &endpoint,
            "s",
            |_| async { panic!("credentialled streaming fell back to anonymous") }
        )
        .await,
        Err(ModelError::UnsupportedCapability)
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(100), listener.accept())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn cancelling_or_timing_out_a_backpressured_sink_closes_the_one_http_request() {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    struct Dropped(Arc<AtomicBool>);
    impl Drop for Dropped {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }
    for blocked in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let mut socket = accept(&listener).await;
            sse(
                &mut socket,
                &chunk(
                    json!({"role":"assistant","content":"first fragment"}),
                    Value::Null,
                ),
            )
            .await;
            let mut byte = [0; 1];
            let closed = tokio::time::timeout(Duration::from_secs(3), socket.read(&mut byte))
                .await
                .expect("cancelled stream left its model connection open");
            assert!(
                matches!(closed, Ok(0)) || closed.is_err(),
                "consumer caused another request on its stream"
            );
            assert!(
                tokio::time::timeout(Duration::from_millis(100), listener.accept())
                    .await
                    .is_err(),
                "cancelled inference reconnected"
            );
        });
        let (mut profile, grant, request) = profile(Provider::OpenaiCompatible);
        profile.timeout_ms = if blocked { 500 } else { 2000 };
        let endpoint = endpoint(profile.provider, address);
        let (seen, received) = tokio::sync::oneshot::channel();
        let mut seen = Some(seen);
        let dropped = Arc::new(AtomicBool::new(false));
        let observed = dropped.clone();
        let task = tokio::spawn(async move {
            stream(
                &profile,
                (&grant, "worker", &grant.scope),
                &request,
                &endpoint,
                "cancel-fixture",
                |event| {
                    assert!(
                        matches!(event.payload, StreamPayload::Text { .. }),
                        "sink was called again after cancellation"
                    );
                    if let Some(seen) = seen.take() {
                        let _ = seen.send(());
                    }
                    let observed = observed.clone();
                    async move {
                        if blocked {
                            let _guard = Dropped(observed);
                            std::future::pending::<Result<(), ModelError>>().await
                        } else {
                            Ok(())
                        }
                    }
                },
            )
            .await
        });
        tokio::time::timeout(Duration::from_secs(2), received)
            .await
            .unwrap()
            .unwrap();
        if blocked {
            assert_eq!(task.await.unwrap(), Err(ModelError::Timeout));
            assert!(
                dropped.load(Ordering::SeqCst),
                "blocked consumer future was not cancelled"
            );
        } else {
            task.abort();
            assert!(task.await.unwrap_err().is_cancelled());
        }
        server.await.unwrap();
    }
}

#[tokio::test]
async fn a_failing_consumer_is_not_called_again_or_retried() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let mut socket = accept(&listener).await;
        sse(
            &mut socket,
            &chunk(json!({"role":"assistant","content":"first"}), Value::Null),
        )
        .await;
        let mut byte = [0; 1];
        let closed = tokio::time::timeout(Duration::from_secs(2), socket.read(&mut byte))
            .await
            .unwrap();
        assert!(matches!(closed, Ok(0)) || closed.is_err());
        assert!(
            tokio::time::timeout(Duration::from_millis(100), listener.accept())
                .await
                .is_err()
        );
    });
    let (profile, grant, request) = profile(Provider::OpenaiCompatible);
    let endpoint = endpoint(profile.provider, address);
    let mut calls = 0;
    assert_eq!(
        stream(
            &profile,
            (&grant, "worker", &grant.scope),
            &request,
            &endpoint,
            "consumer-fixture",
            |_| {
                calls += 1;
                std::future::ready(Err(ModelError::Cancelled))
            }
        )
        .await,
        Err(ModelError::Cancelled)
    );
    assert_eq!(calls, 1);
    server.await.unwrap();
}

#[tokio::test]
async fn streamed_byte_budget_and_utf8_fragment_limits_fail_without_reconnect() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let mut socket = accept(&listener).await;
        let content = "😀".repeat(5000);
        for _ in 0..60 {
            let body = chunk(json!({"content":content}), Value::Null);
            let message = format!("data: {body}\n\n");
            if socket
                .write_all(format!("{:x}\r\n{message}\r\n", message.len()).as_bytes())
                .await
                .is_err()
            {
                break;
            }
        }
        let _ = socket.shutdown().await;
        assert!(
            tokio::time::timeout(Duration::from_millis(100), listener.accept())
                .await
                .is_err()
        );
    });
    let (profile, grant, request) = profile(Provider::OpenaiCompatible);
    let endpoint = endpoint(profile.provider, address);
    let mut bytes = 0usize;
    let mut terminal = false;
    assert_eq!(
        stream(
            &profile,
            (&grant, "worker", &grant.scope),
            &request,
            &endpoint,
            "budget-fixture",
            |event| {
                match event.payload {
                    StreamPayload::Text { text } => {
                        assert!(text.len() <= 16384);
                        assert!(text.chars().all(|c| c == '😀'));
                        bytes += text.len();
                        assert!(bytes <= 1024 * 1024);
                    }
                    StreamPayload::Failed {
                        code: ModelError::Exhausted,
                    } => terminal = true,
                    _ => panic!("an oversized stream cannot complete"),
                }
                std::future::ready(Ok(()))
            }
        )
        .await,
        Err(ModelError::Exhausted)
    );
    assert!(bytes > 65536);
    assert!(terminal);
    server.await.unwrap();
}
