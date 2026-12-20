//! Real Rig protocol conversion with deterministic localhost responses, not inference.
#![cfg(feature = "http-tls")]
use fastgentic_provider_contracts::{
    Scope,
    model::{Capability, ChatRequest, Grant, ModelError, Profile, Provider},
};
use fastgentic_rig_p3_probe::{
    native::Endpoint,
    structured::{self, Error, Schema},
};
use rig_core::serde_json::{Value, json};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[tokio::test]
async fn genuine_rig_openai_and_ollama_outputs_must_pass_fastgentic_schema() {
    for provider in [Provider::OpenaiCompatible, Provider::Ollama] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let fixture = tokio::spawn(async move {
            tokio::time::timeout(Duration::from_secs(10),async move {
                for content in [r#"{"approved":true}"#,r#"{"approved":"yes"}"#,r#"{"approved":true,"unexpected":1}"#,"not JSON",r#"{"approved":true,"unexpected":1e100000000}"#,r#"{"approved":true,"unexpected":1e-100000000}"#] {
                    let (mut stream,_)=listener.accept().await.unwrap();
                    let mut bytes=Vec::new();
                    let start=loop {
                        let byte=stream.read_u8().await.unwrap();
                        bytes.push(byte);
                        assert!(bytes.len()<=8192);
                        if bytes.ends_with(b"\r\n\r\n") { break bytes.len(); }
                    };
                    let headers=std::str::from_utf8(&bytes).unwrap().to_ascii_lowercase();
                    assert!(headers.starts_with("post /v1/chat/completions http/1.1"));
                    let length=headers.lines().find_map(|line|line.strip_prefix("content-length: ")).unwrap().parse::<usize>().unwrap();
                    assert!(length<=65536);
                    bytes.resize(start+length,0);
                    stream.read_exact(&mut bytes[start..]).await.unwrap();
                    let request:Value=rig_core::serde_json::from_slice(&bytes[start..]).unwrap();
                    assert_eq!(request["model"],"structured-fixture");
                    assert_eq!(request["max_tokens"],64);
                    assert!(request.get("response_format").is_none());
                    let body=json!({"id":"structured-response","object":"chat.completion","created":1,"model":"structured-fixture","choices":[{"index":0,"message":{"role":"assistant","content":content},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string();
                    stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
                }
            }).await.unwrap();
        });
        let scope = Scope {
            project: "fixture".into(),
            environment: "test".into(),
            application: "review".into(),
            tenant: "firm".into(),
        };
        let profile = Profile {
            schema_version: 1,
            name: "review".into(),
            scope: scope.clone(),
            provider,
            model: "structured-fixture".into(),
            endpoint_binding: "approved".into(),
            secret_reference: None,
            embedding: None,
            capabilities: [Capability::Chat].into(),
            max_output_tokens: 128,
            timeout_ms: 2000,
        };
        let grant = Grant {
            actor: "native-model".into(),
            scope: scope.clone(),
            profiles: ["review".into()].into(),
            capabilities: [Capability::Chat].into(),
            secret_handles: Default::default(),
        };
        let request = ChatRequest {
            schema_version: 1,
            profile: "review".into(),
            prompt: "Return the approval as a JSON object.".into(),
            max_output_tokens: 64,
        };
        let url = match provider {
            Provider::OpenaiCompatible => format!("http://{address}/v1"),
            Provider::Jev => unreachable!(),
            Provider::Ollama => format!("http://{address}"),
        };
        let endpoint = Endpoint::new(
            "approved",
            &url,
            &[format!("http://{address}")].into(),
            true,
        )
        .unwrap();
        let schema=Schema::new(json!({"type":"object","properties":{"approved":{"type":"boolean"}},"required":["approved"],"additionalProperties":false})).unwrap();
        assert!(matches!(
            structured::chat(
                &profile,
                (&grant, "foreign", &scope),
                &request,
                &endpoint,
                &schema,
                |_| async { panic!("denied schema request resolved a key") }
            )
            .await,
            Err(Error::Model(ModelError::Denied))
        ));
        for scenario in 0..6 {
            let result = structured::chat(
                &profile,
                (&grant, "native-model", &scope),
                &request,
                &endpoint,
                &schema,
                |_| async { panic!("anonymous profile resolved a key") },
            )
            .await;
            if scenario == 0 {
                let result = result.unwrap();
                assert_eq!(result.value, json!({"approved":true}));
                assert_eq!(result.response.provider, provider);
                assert_eq!(result.response.model, "structured-fixture");
                assert_eq!(result.response.usage.input_tokens, Some(3));
                assert_eq!(result.response.usage.output_tokens, Some(2));
            } else if scenario < 4 {
                assert!(matches!(result, Err(Error::InvalidOutput)));
            } else {
                assert!(matches!(result, Err(Error::Exhausted)));
            }
        }
        fixture.await.unwrap();
    }
}

#[tokio::test]
async fn structured_wire_enforces_named_schema_and_own_grant_before_lookup() {
    use fastgentic_provider_contracts::model::{
        AdapterStructuredRequest, StructuredOperation, StructuredReply, StructuredRequest,
    };
    use fastgentic_rig_p3_probe::{
        native_service::{Binding, EndpointRegistry, serve_one_registered_schemas},
        structured::Registry,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let scope = Scope {
        project: "fixture".into(),
        environment: "test".into(),
        application: "review".into(),
        tenant: "firm".into(),
    };
    let model = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = model.local_addr().unwrap();
    let endpoint = Endpoint::new(
        "approved",
        &format!("http://{address}/v1"),
        &[format!("http://{address}")].into(),
        true,
    )
    .unwrap();
    let profile = Profile {
        schema_version: 1,
        name: "review".into(),
        scope: scope.clone(),
        provider: Provider::OpenaiCompatible,
        model: "structured-fixture".into(),
        endpoint_binding: "approved".into(),
        secret_reference: None,
        embedding: None,
        capabilities: [Capability::Structured].into(),
        max_output_tokens: 128,
        timeout_ms: 2000,
    };
    let binding = Binding {
        grant: Grant {
            actor: "worker".into(),
            scope: scope.clone(),
            profiles: ["review".into()].into(),
            capabilities: [Capability::Structured].into(),
            secret_handles: Default::default(),
        },
        profile,
        endpoint: endpoint.clone(),
        token: [b'a'; 64],
    };
    let registry = EndpointRegistry::new(vec![endpoint]).unwrap();
    let schemas = Registry::new([("approval".into(), json!({"type":"object","properties":{"approved":{"type":"boolean"}},"required":["approved"],"additionalProperties":false}))].into()).unwrap();
    let model_task = tokio::spawn(async move {
        for content in [
            r#"{"approved":true}"#,
            r#"{"approved":"private-invalid-content"}"#,
            "not JSON",
        ] {
            let (mut stream, _) = tokio::time::timeout(Duration::from_secs(5), model.accept())
                .await
                .unwrap()
                .unwrap();
            let mut bytes = Vec::new();
            while !bytes.ends_with(b"\r\n\r\n") {
                bytes.push(stream.read_u8().await.unwrap());
                assert!(bytes.len() < 8192);
            }
            let length = std::str::from_utf8(&bytes)
                .unwrap()
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .map(str::to_owned)
                })
                .unwrap()
                .parse::<usize>()
                .unwrap();
            assert!(length < 65536);
            let mut body = vec![0; length];
            stream.read_exact(&mut body).await.unwrap();
            let request: Value = rig_core::serde_json::from_slice(&body).unwrap();
            let prompt = request["messages"][0]["content"].as_str().unwrap();
            assert!(prompt.contains("additionalProperties"));
            assert!(prompt.contains("untrusted data"));
            let body=json!({"id":"structured","object":"chat.completion","created":1,"model":"structured-fixture","choices":[{"index":0,"message":{"role":"assistant","content":content},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string();
            stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
        }
        assert!(
            tokio::time::timeout(Duration::from_millis(150), model.accept())
                .await
                .is_err()
        );
    });
    let service = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let service_address = service.local_addr().unwrap();
    let lookups = Arc::new(AtomicUsize::new(0));
    let observed = lookups.clone();
    let service_task = tokio::spawn(async move {
        for _ in 0..7 {
            let (stream, _) = tokio::time::timeout(Duration::from_secs(5), service.accept())
                .await
                .unwrap()
                .unwrap();
            serve_one_registered_schemas(
                stream,
                &binding,
                &registry,
                &schemas,
                || async {
                    observed.fetch_add(1, Ordering::SeqCst);
                    Ok(binding.profile.clone())
                },
                |_| async { panic!("anonymous structured request consumed a credential") },
            )
            .await
            .unwrap();
        }
    });
    for scenario in 0..7 {
        let mut call = AdapterStructuredRequest {
            schema_version: 1,
            actor: "worker".into(),
            scope: scope.clone(),
            request: StructuredRequest {
                schema_version: 1,
                operation: StructuredOperation::Structured,
                profile: "review".into(),
                schema_binding: "approval".into(),
                prompt: "Approve?".into(),
                max_output_tokens: 64,
            },
        };
        if scenario == 1 {
            call.actor = "foreign".into();
        }
        if scenario == 2 {
            call.request.schema_binding = "uninstalled".into();
        }
        if scenario == 3 {
            call.scope.tenant = "foreign".into();
        }
        let mut stream = tokio::net::TcpStream::connect(service_address)
            .await
            .unwrap();
        let bytes = rig_core::serde_json::to_vec(&call).unwrap();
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
        assert!(!String::from_utf8_lossy(&bytes).contains("private-invalid-content"));
        if bytes.len() > 65536 {
            panic!("oversized structured fixture reply");
        }
        let reply: StructuredReply = rig_core::serde_json::from_slice(&bytes).unwrap();
        match (scenario, reply) {
            (
                0..=3,
                StructuredReply::Rejected {
                    code: ModelError::Denied,
                },
            ) => assert_eq!(lookups.load(Ordering::SeqCst), 0),
            (4, StructuredReply::Completed { result }) => {
                assert_eq!(result.value, json!({"approved":true}));
                assert_eq!(result.schema_binding, "approval");
                assert_eq!(result.usage.output_tokens, Some(2));
            }
            (5..=6, StructuredReply::InvalidOutput { usage }) => {
                assert_eq!(usage.output_tokens, Some(2))
            }
            (_, reply) => panic!("unexpected structured reply: {reply:?}"),
        }
    }
    service_task.await.unwrap();
    model_task.await.unwrap();
    assert_eq!(lookups.load(Ordering::SeqCst), 3);
}
