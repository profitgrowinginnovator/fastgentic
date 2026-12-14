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
            embedding: None,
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
    accept_authorized(listener, None).await
}
async fn accept_authorized(listener: &TcpListener, credential: Option<&str>) -> TcpStream {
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
    match credential {
        Some(value) => assert!(headers.contains(&format!("authorization: bearer {value}"))),
        None => assert!(!headers.contains("authorization:")),
    }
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

#[tokio::test]
async fn authenticated_stream_wire_preserves_partial_trace_and_checks_identity_before_lookup() {
    use fastgentic_provider_contracts::model::{AdapterStreamRequest, StreamReply};
    use fastgentic_rig_p3_probe::native_service::{
        Binding, EndpointRegistry, serve_one_registered_profile,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let model = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = model.local_addr().unwrap();
    let http = tokio::spawn(async move {
        for scenario in 0..2 {
            let mut socket = accept(&model).await;
            sse(
                &mut socket,
                &chunk(json!({"role":"assistant","content":"hello"}), Value::Null),
            )
            .await;
            if scenario == 0 {
                sse(&mut socket, &chunk(json!({}), json!("stop"))).await;
                sse(&mut socket, "[DONE]").await;
            }
            socket.write_all(b"0\r\n\r\n").await.unwrap();
        }
        assert!(
            tokio::time::timeout(Duration::from_millis(100), model.accept())
                .await
                .is_err()
        );
    });
    let (profile, mut grant, request) = profile(Provider::OpenaiCompatible);
    grant.secret_handles.insert("model-key".into());
    let scope = grant.scope.clone();
    let endpoint = endpoint(profile.provider, address);
    let binding = Binding {
        profile,
        grant,
        endpoint: endpoint.clone(),
        token: [b'a'; 64],
    };
    let endpoints = EndpointRegistry::new(vec![endpoint]).unwrap();
    let service = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let service_address = service.local_addr().unwrap();
    let lookups = Arc::new(AtomicUsize::new(0));
    let observed = lookups.clone();
    let native = tokio::spawn(async move {
        for scenario in 0..7 {
            let (socket, _) = tokio::time::timeout(Duration::from_secs(5), service.accept())
                .await
                .unwrap()
                .unwrap();
            serve_one_registered_profile(
                socket,
                &binding,
                &endpoints,
                || async {
                    observed.fetch_add(1, Ordering::SeqCst);
                    let mut profile = binding.profile.clone();
                    if scenario == 3 {
                        profile.secret_reference = Some(SecretReference {
                            scope: profile.scope.clone(),
                            name: "model-key".into(),
                        });
                    }
                    Ok(profile)
                },
                |reference| async move {
                    assert_eq!(scenario, 3, "anonymous/denied stream resolved a credential");
                    assert_eq!(reference.name, "model-key");
                    Err(ModelError::Denied)
                },
            )
            .await
            .unwrap();
        }
    });
    for scenario in 0..7 {
        let mut call = AdapterStreamRequest {
            schema_version: 1,
            actor: "worker".into(),
            scope: scope.clone(),
            request: request.clone(),
        };
        if scenario == 1 {
            call.actor = "foreign".into();
        }
        if scenario == 2 {
            call.scope.tenant = "foreign".into();
        }
        let mut value = rig_core::serde_json::to_value(call).unwrap();
        if scenario == 6 {
            value["request"]["endpoint"] = "http://169.254.169.254/".into();
        }
        let bytes = rig_core::serde_json::to_vec(&value).unwrap();
        let mut socket = TcpStream::connect(service_address).await.unwrap();
        socket
            .write_all(&[if scenario == 0 { b'b' } else { b'a' }; 64])
            .await
            .unwrap();
        socket.write_u32(bytes.len() as u32).await.unwrap();
        socket.write_all(&bytes).await.unwrap();
        let size = socket.read_u32().await.unwrap() as usize;
        assert!(size <= 1024 * 1024);
        let mut bytes = vec![0; size];
        socket.read_exact(&mut bytes).await.unwrap();
        if bytes.len() > 1024 * 1024 {
            panic!("oversized streaming fixture reply");
        }
        let reply: StreamReply = rig_core::serde_json::from_slice(&bytes).unwrap();
        reply.validate(&scope, "review").unwrap();
        match (scenario, reply) {
            (
                0..=2,
                StreamReply::Rejected {
                    code: ModelError::Denied,
                },
            ) => assert_eq!(lookups.load(Ordering::SeqCst), 0),
            (
                3,
                StreamReply::Rejected {
                    code: ModelError::Denied,
                },
            ) => {}
            (4, StreamReply::Completed { result }) => assert!(
                matches!(&result.events[0].payload,StreamPayload::Text {text} if text=="hello")
            ),
            (
                5,
                StreamReply::Failed {
                    result,
                    code: ModelError::Unavailable,
                },
            ) => assert!(
                matches!(&result.events[0].payload,StreamPayload::Text {text} if text=="hello")
            ),
            (
                6,
                StreamReply::Rejected {
                    code: ModelError::InvalidRequest,
                },
            ) => {}
            (_, reply) => panic!("unexpected stream reply: {reply:?}"),
        }
    }
    native.await.unwrap();
    http.await.unwrap();
    assert_eq!(lookups.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn signed_wire_disconnect_cancels_its_upstream_stream() {
    use fastgentic_provider_contracts::model::AdapterStreamRequest;
    use fastgentic_rig_p3_probe::native_service::{
        Binding, EndpointRegistry, serve_one_registered_profile,
    };
    let model = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = model.local_addr().unwrap();
    let (sent, first_fragment) = tokio::sync::oneshot::channel();
    let http = tokio::spawn(async move {
        let mut socket = accept(&model).await;
        sse(
            &mut socket,
            &chunk(json!({"role":"assistant","content":"partial"}), Value::Null),
        )
        .await;
        let _ = sent.send(());
        let mut byte = [0; 1];
        let closed = tokio::time::timeout(Duration::from_secs(3), socket.read(&mut byte))
            .await
            .expect("wire cancellation kept upstream inference open");
        assert!(matches!(closed, Ok(0)) || closed.is_err());
        assert!(
            tokio::time::timeout(Duration::from_millis(100), model.accept())
                .await
                .is_err()
        );
    });
    let (profile, grant, request) = profile(Provider::OpenaiCompatible);
    let endpoint = endpoint(profile.provider, address);
    let call = AdapterStreamRequest {
        schema_version: 1,
        actor: grant.actor.clone(),
        scope: grant.scope.clone(),
        request,
    };
    let binding = Binding {
        profile,
        grant,
        endpoint: endpoint.clone(),
        token: [b'a'; 64],
    };
    let endpoints = EndpointRegistry::new(vec![endpoint]).unwrap();
    let service = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let service_address = service.local_addr().unwrap();
    let native = tokio::spawn(async move {
        let (socket, _) = service.accept().await.unwrap();
        let error = serve_one_registered_profile(
            socket,
            &binding,
            &endpoints,
            || async { Ok(binding.profile.clone()) },
            |_| async { panic!("anonymous stream resolved credential") },
        )
        .await
        .unwrap_err();
        assert!(error.to_string().contains("disconnected"));
    });
    let bytes = rig_core::serde_json::to_vec(&call).unwrap();
    let mut socket = TcpStream::connect(service_address).await.unwrap();
    socket.write_all(&[b'a'; 64]).await.unwrap();
    socket.write_u32(bytes.len() as u32).await.unwrap();
    socket.write_all(&bytes).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), first_fragment)
        .await
        .unwrap()
        .unwrap();
    drop(socket);
    native.await.unwrap();
    http.await.unwrap();
}

#[tokio::test]
async fn credentialed_rig_streams_rotate_keys_and_withhold_cross_frame_reflections() {
    use fastgentic_rig_p3_probe::stream::stream_with_credentials;
    const FIRST: &str = "fixture-credential-one";
    const SECOND: &str = "fixture-credential-two";
    for provider in [Provider::OpenaiCompatible, Provider::Ollama] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            for scenario in 0..5 {
                let key = if scenario == 0 { FIRST } else { SECOND };
                let mut socket = accept_authorized(&listener, Some(key)).await;
                let prefix = "safe ".repeat(80);
                sse(
                    &mut socket,
                    &chunk(json!({"role":"assistant","content":prefix}), Value::Null),
                )
                .await;
                if scenario == 2 || scenario == 3 {
                    let reflected = if scenario == 2 {
                        key.to_owned()
                    } else {
                        key.chars()
                            .map(|c| format!("\\u{:04x}", u32::from(c)))
                            .collect()
                    };
                    let split = reflected.len() / 2;
                    sse(
                        &mut socket,
                        &chunk(json!({"content":&reflected[..split]}), Value::Null),
                    )
                    .await;
                    sse(
                        &mut socket,
                        &chunk(json!({"content":&reflected[split..]}), Value::Null),
                    )
                    .await;
                } else if scenario != 4 {
                    sse(
                        &mut socket,
                        &chunk(json!({"content":"answer"}), Value::Null),
                    )
                    .await;
                    sse(&mut socket, &chunk(json!({}), json!("stop"))).await;
                    sse(&mut socket,&json!({"id":"stream-response","object":"chat.completion.chunk","created":1,"model":"stream-model","choices":[],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string()).await;
                    sse(&mut socket, "[DONE]").await;
                }
                let _ = socket.write_all(b"0\r\n\r\n").await;
            }
            assert!(
                tokio::time::timeout(Duration::from_millis(150), listener.accept())
                    .await
                    .is_err(),
                "credentialed stream retried inference"
            );
        });
        let (mut profile, mut grant, request) = profile(provider);
        profile.secret_reference = Some(SecretReference {
            scope: grant.scope.clone(),
            name: "stream-key".into(),
        });
        grant.secret_handles.insert("stream-key".into());
        let endpoint = endpoint(provider, address);
        assert_eq!(
            stream_with_credentials(
                &profile,
                (&grant, "foreign", &grant.scope),
                &request,
                &endpoint,
                "credentialed",
                |_| async { panic!("denied stream resolved a key") },
                |_| std::future::ready(Ok(()))
            )
            .await,
            Err(ModelError::Denied)
        );
        let mut denied = grant.clone();
        denied.secret_handles.clear();
        assert_eq!(
            stream_with_credentials(
                &profile,
                (&denied, "worker", &grant.scope),
                &request,
                &endpoint,
                "credentialed",
                |_| async { panic!("ungranted stream resolved a key") },
                |_| std::future::ready(Ok(()))
            )
            .await,
            Err(ModelError::Denied)
        );
        for scenario in 0..5 {
            let mut events = Vec::new();
            let result = stream_with_credentials(
                &profile,
                (&grant, "worker", &grant.scope),
                &request,
                &endpoint,
                "credentialed",
                |reference| {
                    assert_eq!(reference.name, "stream-key");
                    std::future::ready(Ok(if scenario == 0 { FIRST } else { SECOND }.into()))
                },
                |event| {
                    events.push(event);
                    std::future::ready(Ok(()))
                },
            )
            .await;
            let serialized = rig_core::serde_json::to_string(&events).unwrap();
            assert!(!serialized.contains(FIRST));
            assert!(!serialized.contains(SECOND));
            let text = events
                .iter()
                .filter_map(|event| match &event.payload {
                    StreamPayload::Text { text } => Some(text.as_str()),
                    _ => None,
                })
                .collect::<String>();
            if scenario < 2 {
                result.unwrap();
                assert_eq!(text, "safe ".repeat(80) + "answer");
                assert!(matches!(
                    events.last().unwrap().payload,
                    StreamPayload::Completed { .. }
                ));
            } else {
                assert_eq!(result, Err(ModelError::Unavailable));
                assert!(!text.is_empty());
                assert!(!text.contains("fixture"));
                assert!(!text.contains("\\u"));
                assert!(matches!(
                    events.last().unwrap().payload,
                    StreamPayload::Failed { .. }
                ));
            }
        }
        server.await.unwrap();
    }
}
