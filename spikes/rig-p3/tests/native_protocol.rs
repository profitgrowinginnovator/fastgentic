//! Deterministic local protocol fixture, not a live vendor or inference test.
#![cfg(feature = "http-tls")]
use fastgentic_provider_contracts::{
    Scope,
    model::{Capability, ChatRequest, Grant, Profile, Provider, SecretReference},
};
use fastgentic_rig_p3_probe::native::{Endpoint, chat};
use rig_core::providers::openai::OpenAIConfig;
use std::{
    io::{Read, Write},
    net::TcpListener,
    time::Duration,
};

#[tokio::test]
async fn real_rig_transport_maps_openai_request_and_response() {
    let scope = Scope {
        project: "fixture".into(),
        environment: "test".into(),
        application: "review".into(),
        tenant: "acme".into(),
    };
    let profile = Profile {
        schema_version: 1,
        name: "review".into(),
        scope: scope.clone(),
        provider: Provider::OpenaiCompatible,
        model: "fixture-model".into(),
        endpoint_binding: "local-fixture".into(),
        secret_reference: Some(SecretReference {
            scope: scope.clone(),
            name: "fixture-token".into(),
        }),
        embedding: None,
        capabilities: [Capability::Chat].into(),
        max_output_tokens: 128,
        timeout_ms: 10000,
    };
    let grant = Grant {
        actor: "signed-worker".into(),
        scope: scope.clone(),
        profiles: [profile.name.clone()].into(),
        capabilities: [Capability::Chat].into(),
        secret_handles: ["fixture-token".into()].into(),
    };
    let request = ChatRequest {
        schema_version: 1,
        profile: profile.name.clone(),
        prompt: "hello fixture".into(),
        max_output_tokens: 64,
    };
    profile
        .authorize_chat(&grant, "signed-worker", &scope, &request)
        .unwrap();
    assert!(
        profile
            .authorize_chat(&grant, "foreign-worker", &scope, &request)
            .is_err()
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        for scenario in 0..10 {
            let started = std::time::Instant::now();
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(
                            started.elapsed() < Duration::from_secs(10),
                            "no Rig request"
                        );
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("fixture accept: {error}"),
                }
            };
            // Accepted sockets inherit nonblocking mode on macOS. The fixture's
            // bounded read/write timeouts require a blocking accepted stream.
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            socket
                .set_write_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = Vec::new();
            let header_end = loop {
                let mut bytes = [0; 4096];
                let count = socket.read(&mut bytes).unwrap();
                assert!(count > 0);
                request.extend_from_slice(&bytes[..count]);
                assert!(request.len() < 65536);
                if let Some(end) = request.windows(4).position(|part| part == b"\r\n\r\n") {
                    break end + 4;
                }
            };
            let headers = std::str::from_utf8(&request[..header_end])
                .unwrap()
                .to_ascii_lowercase();
            assert!(headers.starts_with("post /v1/chat/completions http/1.1\r\n"));
            assert!(headers.contains("authorization: bearer fixture-only-credential\r\n"));
            let size: usize = headers
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap()
                .parse()
                .unwrap();
            assert!(size < 65536);
            while request.len() < header_end + size {
                let mut bytes = [0; 4096];
                let count = socket.read(&mut bytes).unwrap();
                assert!(count > 0);
                request.extend_from_slice(&bytes[..count]);
            }
            let body: rig_core::serde_json::Value =
                rig_core::serde_json::from_slice(&request[header_end..header_end + size]).unwrap();
            assert_eq!(body["model"], "fixture-model");
            assert_eq!(body["max_tokens"], 64);
            assert_eq!(body["messages"][0]["role"], "user");
            let reply = br#"{"id":"fixture-response","object":"chat.completion","created":1,"model":"fixture-model","choices":[{"index":0,"message":{"role":"assistant","content":"fixture reply"},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}"#;
            if scenario == 4 {
                write!(socket,"HTTP/1.1 302 Found\r\nLocation: http://{endpoint}/redirect-trap\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                continue;
            }
            if scenario == 5 {
                write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 1048577\r\nConnection: close\r\n\r\n").unwrap();
                continue;
            }
            if scenario == 6 {
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
                for _ in 0..16 {
                    socket.write_all(b"10000\r\n").unwrap();
                    socket.write_all(&vec![b'x'; 65536]).unwrap();
                    socket.write_all(b"\r\n").unwrap();
                }
                let _ = socket.write_all(b"1\r\nx\r\n0\r\n\r\n");
                let _ = socket.shutdown(std::net::Shutdown::Write);
                let _ = socket.read(&mut [0; 1]);
                continue;
            }
            let mut reply: rig_core::serde_json::Value =
                rig_core::serde_json::from_slice(reply).unwrap();
            if scenario == 1 {
                reply["choices"][0]["message"]["content"] = "fixture-only-credential".into();
            }
            if scenario == 2 {
                reply["choices"][0]["message"]["content"] = rig_core::serde_json::Value::Null;
                reply["choices"][0]["message"]["tool_calls"] = rig_core::serde_json::json!([{"id":"fixture-tool-call","type":"function","function":{"name":"unapproved","arguments":"{}"}}]);
                reply["choices"][0]["finish_reason"] = "tool_calls".into();
            }
            if scenario == 3 {
                std::thread::sleep(Duration::from_millis(300));
            }
            if scenario == 7 {
                reply["choices"][0]["finish_reason"] = "length".into();
            }
            if scenario >= 8 {
                let content = if scenario == 8 {
                    r#"{"result":"fixture\u002donly\u002dcredential"}"#
                } else {
                    r#"{"fixture\u002donly\u002dcredential":true}"#
                };
                assert!(!content.contains("fixture-only-credential"));
                reply["choices"][0]["message"]["content"] = content.into();
            }
            let reply = rig_core::serde_json::to_vec(&reply).unwrap();
            let write = (|| -> std::io::Result<()> {
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    reply.len()
                )?;
                socket.write_all(&reply)
            })();
            if scenario != 3 {
                write.unwrap();
            }
        }
        std::thread::sleep(Duration::from_millis(150));
        assert!(
            matches!(listener.accept(),Err(error) if error.kind()==std::io::ErrorKind::WouldBlock),
            "redirect or failure must not cause an extra request"
        );
    });
    let mut config = OpenAIConfig::new("fixture-only-credential");
    config.base_url = format!("http://{endpoint}/v1");
    let exported = rig_core::serde_json::to_string(&config).unwrap();
    assert!(!exported.contains("fixture-only-credential"));
    assert!(!format!("{config:?}").contains("fixture-only-credential"));
    let endpoint = Endpoint::new(
        "local-fixture",
        &format!("http://{endpoint}/v1"),
        &[format!("http://{endpoint}")].into(),
        true,
    )
    .unwrap();
    let mut denied = grant.clone();
    denied.secret_handles.clear();
    let looked_up = std::cell::Cell::new(false);
    let rejected = chat(
        &profile,
        &denied,
        "signed-worker",
        &scope,
        &request,
        &endpoint,
        |_| {
            looked_up.set(true);
            Ok("must-not-resolve".into())
        },
    )
    .await;
    assert_eq!(
        rejected.unwrap_err(),
        fastgentic_provider_contracts::model::ModelError::Denied
    );
    assert!(!looked_up.get());
    // Credential lookup shares the model deadline and is cancelled on expiry.
    // A configured credential may not silently become anonymous after removal
    // or faulty delivery. The server below expects only authorized requests.
    assert_eq!(
        fastgentic_rig_p3_probe::native::chat(
            &profile,
            &grant,
            "signed-worker",
            &scope,
            &request,
            &endpoint,
            |_| Ok(String::new()),
        )
        .await
        .unwrap_err(),
        fastgentic_provider_contracts::model::ModelError::Unavailable,
    );
    // This produces no HTTP model request and never retries the lookup.
    struct LookupDrop(std::sync::Arc<std::sync::atomic::AtomicBool>);
    impl Drop for LookupDrop {
        fn drop(&mut self) {
            self.0.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }
    let dropped = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let observed = dropped.clone();
    let mut short = profile.clone();
    short.timeout_ms = 100;
    let error = fastgentic_rig_p3_probe::native::chat_async(
        &short,
        &grant,
        "signed-worker",
        &scope,
        &request,
        &endpoint,
        |_| async move {
            let _guard = LookupDrop(observed);
            std::future::pending().await
        },
    )
    .await
    .unwrap_err();
    assert_eq!(
        error,
        fastgentic_provider_contracts::model::ModelError::Timeout
    );
    assert!(dropped.load(std::sync::atomic::Ordering::SeqCst));
    // Exercise the authenticated neutral service boundary for the real Rig
    // success. Invalid tokens/profile/extra endpoint fields never reach Rig.
    use fastgentic_provider_contracts::model::{ChatReply, ChatResult, ModelError, Usage};
    use fastgentic_rig_p3_probe::native_service::{
        Binding, EndpointRegistry, RegisteredEndpoint, serve_one_registered_profile,
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let service = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let service_address = service.local_addr().unwrap();
    let mut binding = Binding {
        profile: profile.clone(),
        grant: grant.clone(),
        endpoint: endpoint.clone(),
        token: [b'a'; 64],
    };
    binding.grant.secret_handles.insert("other-key".into());
    let endpoints = EndpointRegistry::with_bindings(vec![
        RegisteredEndpoint::new(
            binding.endpoint.clone(),
            Provider::OpenaiCompatible,
            ["fixture-token".into()].into(),
            false,
        )
        .unwrap(),
        RegisteredEndpoint::new(
            Endpoint::new(
                "anonymous",
                "http://127.0.0.1:9",
                &["http://127.0.0.1:9".into()].into(),
                true,
            )
            .unwrap(),
            Provider::Ollama,
            Default::default(),
            true,
        )
        .unwrap(),
    ])
    .unwrap();
    let credential_lookups = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let lookups = credential_lookups.clone();
    let profile_lookups = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let refreshed = profile_lookups.clone();
    let service_task = tokio::spawn(async move {
        for scenario in 0..16 {
            let (stream, _) = tokio::time::timeout(Duration::from_secs(5), service.accept())
                .await
                .unwrap()
                .unwrap();
            let lookups = &lookups;
            let expected_scope = &binding.profile.scope;
            serve_one_registered_profile(
                stream,
                &binding,
                &endpoints,
                || async {
                    refreshed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let mut profile = binding.profile.clone();
                    match scenario {
                        9 => return Err(ModelError::InvalidProfile),
                        10 => profile.endpoint_binding = "untrusted-endpoint".into(),
                        11 => {
                            profile.secret_reference.as_mut().unwrap().name = "ungranted-key".into()
                        }
                        12 => profile.provider = Provider::Ollama,
                        13 => {
                            profile.provider = Provider::Ollama;
                            profile.endpoint_binding = "anonymous".into();
                        }
                        14 => profile.secret_reference = None,
                        15 => profile.secret_reference.as_mut().unwrap().name = "other-key".into(),
                        _ => {}
                    }
                    Ok(profile)
                },
                |reference| async move {
                    tokio::task::yield_now().await;
                    assert_eq!(reference.name, "fixture-token");
                    assert_eq!(&reference.scope, expected_scope);
                    lookups.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Ok("fixture-only-credential".into())
                },
            )
            .await
            .unwrap();
        }
    });
    for scenario in 0..16 {
        let mut stream = tokio::net::TcpStream::connect(service_address)
            .await
            .unwrap();
        let mut value = rig_core::serde_json::to_value(&request).unwrap();
        if scenario == 1 {
            value["endpoint"] = "http://169.254.169.254/".into();
        }
        if scenario == 2 {
            value["profile"] = "foreign-profile".into();
        }
        let mut envelope = rig_core::serde_json::json!({"schema_version":1,"actor":"signed-worker","scope":scope,"request":value});
        if (3..=6).contains(&scenario) {
            envelope["scope"][["project", "environment", "application", "tenant"][scenario - 3]] =
                "foreign".into();
        }
        if scenario == 7 {
            envelope["actor"] = "foreign-worker".into();
        }
        let bytes = rig_core::serde_json::to_vec(&envelope).unwrap();
        stream
            .write_all(&[if scenario == 0 { b'b' } else { b'a' }; 64])
            .await
            .unwrap();
        stream.write_u32(bytes.len() as u32).await.unwrap();
        stream.write_all(&bytes).await.unwrap();
        let size = stream.read_u32().await.unwrap() as usize;
        assert!(size < 65536);
        let mut bytes = vec![0; size];
        stream.read_exact(&mut bytes).await.unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("fixture-only-credential"));
        // Compare the complete wire reply with a locally constructed fixture.
        // No network-selected enum or unexpected field is accepted by the test.
        let expected = if scenario == 8 {
            ChatReply::Completed {
                result: ChatResult {
                    schema_version: 1,
                    profile: "review".into(),
                    provider: Provider::OpenaiCompatible,
                    model: "fixture-model".into(),
                    text: "fixture reply".into(),
                    response_id: Some("fixture-response".into()),
                    usage: Usage {
                        input_tokens: Some(3),
                        output_tokens: Some(2),
                    },
                },
            }
        } else {
            ChatReply::Rejected {
                code: if scenario == 9 || scenario == 10 {
                    ModelError::InvalidProfile
                } else if scenario == 1 || scenario == 2 {
                    ModelError::InvalidRequest
                } else {
                    ModelError::Denied
                },
            }
        };
        assert_eq!(bytes, rig_core::serde_json::to_vec(&expected).unwrap());
        if scenario < 8 {
            assert_eq!(profile_lookups.load(std::sync::atomic::Ordering::SeqCst), 0);
            assert_eq!(
                credential_lookups.load(std::sync::atomic::Ordering::SeqCst),
                0
            );
        }
    }
    service_task.await.unwrap();
    assert_eq!(profile_lookups.load(std::sync::atomic::Ordering::SeqCst), 8);
    assert_eq!(
        credential_lookups.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    for expected in [ModelError::Unavailable, ModelError::UnsupportedCapability] {
        let error = chat(
            &profile,
            &grant,
            "signed-worker",
            &scope,
            &request,
            &endpoint,
            |_| Ok("fixture-only-credential".into()),
        )
        .await
        .unwrap_err();
        assert_eq!(error, expected);
        assert!(!format!("{error:?}").contains("fixture-only-credential"));
    }
    let mut short = profile.clone();
    short.timeout_ms = 100;
    assert_eq!(
        chat(
            &short,
            &grant,
            "signed-worker",
            &scope,
            &request,
            &endpoint,
            |_| Ok("fixture-only-credential".into())
        )
        .await
        .unwrap_err(),
        ModelError::Timeout
    );
    assert_eq!(
        chat(
            &profile,
            &grant,
            "signed-worker",
            &scope,
            &request,
            &endpoint,
            |_| Ok("fixture-only-credential".into())
        )
        .await
        .unwrap_err(),
        ModelError::Unavailable
    );
    for scenario in [
        "declared body budget",
        "actual body budget",
        "truncated completion",
    ] {
        assert_eq!(
            chat(
                &profile,
                &grant,
                "signed-worker",
                &scope,
                &request,
                &endpoint,
                |_| Ok("fixture-only-credential".into())
            )
            .await
            .unwrap_err(),
            ModelError::Exhausted,
            "{scenario}"
        );
    }
    for _ in 0..2 {
        assert_eq!(
            chat(
                &profile,
                &grant,
                "signed-worker",
                &scope,
                &request,
                &endpoint,
                |_| Ok("fixture-only-credential".into())
            )
            .await
            .unwrap_err(),
            ModelError::Unavailable
        );
    }
    server.join().unwrap();
}

#[tokio::test]
async fn real_rig_ollama_dialect_uses_scoped_profile_without_a_credential() {
    let scope = Scope {
        project: "fixture".into(),
        environment: "test".into(),
        application: "review".into(),
        tenant: "acme".into(),
    };
    let profile = Profile {
        schema_version: 1,
        name: "local-model".into(),
        scope: scope.clone(),
        provider: Provider::Ollama,
        model: "fixture-ollama".into(),
        endpoint_binding: "daemon".into(),
        secret_reference: None,
        embedding: None,
        capabilities: [Capability::Chat].into(),
        max_output_tokens: 64,
        timeout_ms: 5000,
    };
    let grant = Grant {
        actor: "worker".into(),
        scope: scope.clone(),
        profiles: [profile.name.clone()].into(),
        capabilities: [Capability::Chat].into(),
        secret_handles: Default::default(),
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let server = std::thread::spawn(move || {
        let start = std::time::Instant::now();
        let mut socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(start.elapsed() < Duration::from_secs(10));
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("{error}"),
            }
        };
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut request = Vec::new();
        let end = loop {
            let mut bytes = [0; 4096];
            let n = socket.read(&mut bytes).unwrap();
            assert!(n > 0);
            request.extend_from_slice(&bytes[..n]);
            assert!(request.len() < 65536);
            if let Some(end) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                break end + 4;
            }
        };
        let headers = std::str::from_utf8(&request[..end])
            .unwrap()
            .to_ascii_lowercase();
        assert!(headers.starts_with("post /v1/chat/completions http/1.1"));
        assert!(!headers.contains("authorization:"));
        let length: usize = headers
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .unwrap()
            .parse()
            .unwrap();
        assert!(length < 65536);
        while request.len() < end + length {
            let mut bytes = [0; 4096];
            let n = socket.read(&mut bytes).unwrap();
            assert!(n > 0);
            request.extend_from_slice(&bytes[..n]);
        }
        let body: rig_core::serde_json::Value =
            rig_core::serde_json::from_slice(&request[end..end + length]).unwrap();
        assert_eq!(body["model"], "fixture-ollama");
        let body = r#"{"id":"ollama-fixture","object":"chat.completion","created":1,"model":"fixture-ollama","choices":[{"index":0,"message":{"role":"assistant","content":"local fixture answer"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":3,"total_tokens":7}}"#;
        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
    });
    let endpoint = Endpoint::new(
        "daemon",
        &format!("http://{address}"),
        &[format!("http://{address}")].into(),
        true,
    )
    .unwrap();
    let result = chat(
        &profile,
        &grant,
        "worker",
        &scope,
        &ChatRequest {
            schema_version: 1,
            profile: profile.name.clone(),
            prompt: "fixture request".into(),
            max_output_tokens: 32,
        },
        &endpoint,
        |_| panic!("an unauthenticated local profile must not resolve a credential"),
    )
    .await
    .unwrap();
    assert_eq!(result.provider, Provider::Ollama);
    assert_eq!(result.text, "local fixture answer");
    assert_eq!(result.usage.output_tokens, Some(3));
    server.join().unwrap();
}

#[tokio::test]
async fn asynchronous_profile_lookup_shares_the_credential_and_inference_deadline() {
    use fastgentic_provider_contracts::model::{AdapterChatRequest, ChatReply, ModelError};
    use fastgentic_rig_p3_probe::native_service::{Binding, serve_one_with_async_profile};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    struct Dropped(Arc<AtomicBool>);
    impl Drop for Dropped {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }
    for scenario in 0..5 {
        let scope = Scope {
            project: "fixture".into(),
            environment: "local".into(),
            application: "review".into(),
            tenant: "acme".into(),
        };
        let model = TcpListener::bind("127.0.0.1:0").unwrap();
        model.set_nonblocking(true).unwrap();
        let address = model.local_addr().unwrap();
        let profile = Profile {
            schema_version: 1,
            name: "review".into(),
            scope: scope.clone(),
            provider: Provider::OpenaiCompatible,
            model: "fixture".into(),
            endpoint_binding: "fixture".into(),
            secret_reference: Some(SecretReference {
                scope: scope.clone(),
                name: "key".into(),
            }),
            embedding: None,
            capabilities: [Capability::Chat].into(),
            max_output_tokens: 64,
            timeout_ms: if scenario == 4 { 1000 } else { 100 },
        };
        let binding = Binding {
            grant: Grant {
                actor: "worker".into(),
                scope: scope.clone(),
                profiles: ["review".into()].into(),
                capabilities: [Capability::Chat].into(),
                secret_handles: ["key".into()].into(),
            },
            endpoint: Endpoint::new(
                "fixture",
                &format!("http://{address}/v1"),
                &[format!("http://{address}")].into(),
                true,
            )
            .unwrap(),
            profile,
            token: [b'a'; 64],
        };
        let service = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let service_address = service.local_addr().unwrap();
        let profiles = AtomicUsize::new(0);
        let keys = AtomicUsize::new(0);
        let profile_dropped = Arc::new(AtomicBool::new(false));
        let key_dropped = Arc::new(AtomicBool::new(false));
        let key_completed = AtomicBool::new(false);
        let serving = async {
            let (stream, _) = service.accept().await.unwrap();
            serve_one_with_async_profile(
                stream,
                &binding,
                || async {
                    profiles.fetch_add(1, Ordering::SeqCst);
                    let _dropped = Dropped(profile_dropped.clone());
                    if scenario == 1 {
                        std::future::pending::<()>().await;
                    }
                    tokio::time::sleep(Duration::from_millis(80)).await;
                    let mut profile = binding.profile.clone();
                    profile.timeout_ms = if scenario == 3 { 1000 } else { 100 };
                    Ok(profile)
                },
                |_| async {
                    keys.fetch_add(1, Ordering::SeqCst);
                    let _dropped = Dropped(key_dropped.clone());
                    tokio::time::sleep(Duration::from_millis(80)).await;
                    key_completed.store(true, Ordering::SeqCst);
                    Ok("fixture-only-key".into())
                },
            )
            .await
            .unwrap();
        };
        let calling = async {
            let mut stream = tokio::net::TcpStream::connect(service_address)
                .await
                .unwrap();
            stream
                .write_all(&[if scenario == 0 { b'b' } else { b'a' }; 64])
                .await
                .unwrap();
            let request = AdapterChatRequest {
                schema_version: 1,
                actor: "worker".into(),
                scope: scope.clone(),
                request: ChatRequest {
                    schema_version: 1,
                    profile: "review".into(),
                    prompt: "bounded lookup".into(),
                    max_output_tokens: 32,
                },
            };
            let bytes = rig_core::serde_json::to_vec(&request).unwrap();
            stream.write_u32(bytes.len() as u32).await.unwrap();
            stream.write_all(&bytes).await.unwrap();
            let length = stream.read_u32().await.unwrap() as usize;
            assert!(length <= 4096);
            let mut bytes = vec![0; length];
            stream.read_exact(&mut bytes).await.unwrap();
            let expected = match scenario {
                0 => ChatReply::Rejected {
                    code: ModelError::Denied,
                },
                1 => ChatReply::Rejected {
                    code: ModelError::Timeout,
                },
                _ => ChatReply::UnknownEffect {
                    code: ModelError::Timeout,
                },
            };
            assert_eq!(bytes, rig_core::serde_json::to_vec(&expected).unwrap());
        };
        tokio::time::timeout(Duration::from_secs(2), async {
            tokio::join!(serving, calling)
        })
        .await
        .unwrap();
        assert_eq!(profiles.load(Ordering::SeqCst), usize::from(scenario != 0));
        assert_eq!(keys.load(Ordering::SeqCst), usize::from(scenario >= 2));
        assert_eq!(profile_dropped.load(Ordering::SeqCst), scenario != 0);
        assert_eq!(key_dropped.load(Ordering::SeqCst), scenario >= 2);
        assert!(!key_completed.load(Ordering::SeqCst));
        assert!(
            matches!(model.accept(),Err(error) if error.kind()==std::io::ErrorKind::WouldBlock),
            "profile/credential lookup exhausted the shared budget before HTTP"
        );
    }
}

#[test]
fn endpoint_registry_rejects_duplicate_names_and_cross_wired_provider_credentials() {
    use fastgentic_rig_p3_probe::native_service::{EndpointRegistry, RegisteredEndpoint};
    let endpoint = |name: &str| {
        Endpoint::new(
            name,
            "http://127.0.0.1:12345/v1",
            &["http://127.0.0.1:12345".into()].into(),
            true,
        )
        .unwrap()
    };
    let anonymous = |name: &str| {
        RegisteredEndpoint::new(endpoint(name), Provider::Ollama, Default::default(), true).unwrap()
    };
    assert!(EndpointRegistry::new(vec![]).is_err());
    assert!(EndpointRegistry::new(vec![endpoint("first"), endpoint("second")]).is_err());
    assert!(EndpointRegistry::with_bindings(vec![anonymous("same"), anonymous("same")]).is_err());
    assert!(
        EndpointRegistry::with_bindings(
            (0..17)
                .map(|i| anonymous(&format!("endpoint-{i}")))
                .collect()
        )
        .is_err()
    );
    assert!(
        RegisteredEndpoint::new(
            endpoint("invalid"),
            Provider::Ollama,
            Default::default(),
            false
        )
        .is_err()
    );
    let registry = EndpointRegistry::with_bindings(vec![
        RegisteredEndpoint::new(
            endpoint("first"),
            Provider::OpenaiCompatible,
            ["key-a".into()].into(),
            false,
        )
        .unwrap(),
        anonymous("second"),
    ])
    .unwrap();
    let scope = Scope {
        project: "project".into(),
        environment: "local".into(),
        application: "review".into(),
        tenant: "acme".into(),
    };
    let mut profile = Profile {
        schema_version: 1,
        name: "review".into(),
        scope: scope.clone(),
        provider: Provider::OpenaiCompatible,
        model: "fixture".into(),
        endpoint_binding: "first".into(),
        secret_reference: Some(SecretReference {
            scope: scope.clone(),
            name: "key-a".into(),
        }),
        embedding: None,
        capabilities: [Capability::Chat].into(),
        max_output_tokens: 64,
        timeout_ms: 1000,
    };
    assert!(registry.select(&profile).is_ok());
    profile.endpoint_binding = "second".into();
    assert!(registry.select(&profile).is_err());
    profile.provider = Provider::Ollama;
    assert!(registry.select(&profile).is_err());
    profile.secret_reference = None;
    assert!(registry.select(&profile).is_ok());
    profile.endpoint_binding = "first".into();
    assert!(registry.select(&profile).is_err());
    profile.provider = Provider::OpenaiCompatible;
    assert!(registry.select(&profile).is_err());
    profile.secret_reference = Some(SecretReference {
        scope,
        name: "key-b".into(),
    });
    assert!(registry.select(&profile).is_err());
    profile.endpoint_binding = "unregistered".into();
    assert!(registry.select(&profile).is_err());
}
