//! Genuine Rig embedding protocol and immutable index compatibility fixtures.
#![cfg(feature = "http-tls")]
use fastgentic_provider_contracts::{
    Scope,
    model::{
        Capability, EmbeddingOperation, EmbeddingPreprocessing, EmbeddingReply, EmbeddingRequest,
        EmbeddingSettings, Grant, ModelError, Profile, Provider, SecretReference,
    },
};
use fastgentic_rig_p3_probe::{embeddings::embed, native::Endpoint};
use rig_core::serde_json::{Value, json};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[tokio::test]
async fn genuine_rig_embeddings_normalize_validate_and_require_explicit_reindex() {
    for provider in [Provider::OpenaiCompatible, Provider::Ollama] {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = server.local_addr().unwrap();
        let scenarios = if provider == Provider::OpenaiCompatible {
            7
        } else {
            5
        };
        let task = tokio::spawn(async move {
            for scenario in 0..scenarios {
                let (mut socket, _) = tokio::time::timeout(Duration::from_secs(5), server.accept())
                    .await
                    .unwrap()
                    .unwrap();
                let mut headers = Vec::new();
                while !headers.ends_with(b"\r\n\r\n") {
                    headers.push(socket.read_u8().await.unwrap());
                    assert!(headers.len() < 8192);
                }
                let headers = std::str::from_utf8(&headers).unwrap().to_ascii_lowercase();
                assert!(headers.starts_with(if provider == Provider::Ollama {
                    "post /api/embed http/1.1"
                } else {
                    "post /v1/embeddings http/1.1"
                }));
                assert!(headers.contains("authorization: bearer fictional-embedding-credential"));
                let length = headers
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length: "))
                    .unwrap()
                    .parse::<usize>()
                    .unwrap();
                assert!(length < 65536);
                let mut bytes = vec![0; length];
                socket.read_exact(&mut bytes).await.unwrap();
                assert!(
                    !std::str::from_utf8(&bytes)
                        .unwrap()
                        .contains("fictional-embedding-credential")
                );
                let request: Value = rig_core::serde_json::from_slice(&bytes).unwrap();
                assert_eq!(request["model"], "embedding-fixture");
                assert_eq!(request["input"], json!(["policy document", "policy query"]));
                assert!(request.get("messages").is_none());
                if provider == Provider::OpenaiCompatible {
                    assert_eq!(request["dimensions"], 3);
                }
                let first = match scenario {
                    1 => vec![3., 4.],
                    2 => vec![0., 0., 0.],
                    _ => vec![3., 4., 0.],
                };
                let body = if scenario == 4 {
                    "provider failed: fictional-embedding-credential".into()
                } else if provider == Provider::Ollama {
                    json!({"model":if scenario==3 {"wrong-model"}else{"embedding-fixture"},"embeddings":[first,vec![0.,0.,2.]],"prompt_eval_count":3,"private":"fictional-embedding-credential"}).to_string()
                } else {
                    // Provider order is intentionally reversed; the real wire must restore input order.
                    let mut body = json!({"object":"list","model":if scenario==3 {"wrong-model"}else{"embedding-fixture"},"data":[{"object":"embedding","index":1,"embedding":[0.,0.,2.]},{"object":"embedding","index":0,"embedding":first}],"usage":{"prompt_tokens":3,"total_tokens":3},"private":"fictional-embedding-credential"});
                    if scenario == 5 {
                        body["data"][0]["index"] = 0.into();
                    }
                    if scenario == 6 {
                        body["data"][0].as_object_mut().unwrap().remove("index");
                    }
                    body.to_string()
                };
                socket.write_all(format!("HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",if scenario==4 {"500 Internal Server Error"}else{"200 OK"},body.len()).as_bytes()).await.unwrap();
            }
            assert!(
                tokio::time::timeout(Duration::from_millis(100), server.accept())
                    .await
                    .is_err(),
                "embedding failure caused an automatic replay"
            );
        });
        let scope = Scope {
            project: "p".into(),
            environment: "test".into(),
            application: "rag".into(),
            tenant: "firm".into(),
        };
        let profile = Profile {
            schema_version: 1,
            name: "policy".into(),
            scope: scope.clone(),
            provider,
            model: "embedding-fixture".into(),
            endpoint_binding: "approved".into(),
            secret_reference: Some(SecretReference {
                scope: scope.clone(),
                name: "embedding-key".into(),
            }),
            embedding: Some(EmbeddingSettings {
                revision: "fixture-r1".into(),
                dimensions: 3,
                preprocessing: EmbeddingPreprocessing::Utf8L2V1,
            }),
            capabilities: [Capability::Embeddings].into(),
            max_output_tokens: 128,
            timeout_ms: 2000,
        };
        let grant = Grant {
            actor: "worker".into(),
            scope: scope.clone(),
            profiles: ["policy".into()].into(),
            capabilities: [Capability::Embeddings].into(),
            secret_handles: ["embedding-key".into()].into(),
        };
        let request = EmbeddingRequest {
            schema_version: 1,
            operation: EmbeddingOperation::Embed,
            profile: "policy".into(),
            identity: profile.embedding_identity().unwrap(),
            inputs: vec!["policy document".into(), "policy query".into()],
        };
        let url = if provider == Provider::Ollama {
            format!("http://{address}")
        } else {
            format!("http://{address}/v1")
        };
        let endpoint = Endpoint::new(
            "approved",
            &url,
            &[format!("http://{address}")].into(),
            true,
        )
        .unwrap();
        assert!(matches!(
            embed(
                &profile,
                (&grant, "foreign", &scope),
                &request,
                &endpoint,
                |_| async { panic!("denied embedding resolved credential") }
            )
            .await,
            EmbeddingReply::Rejected {
                code: ModelError::Denied
            }
        ));
        let mut incompatible = request.clone();
        incompatible.identity.settings.dimensions = 4;
        assert!(matches!(
            embed(
                &profile,
                (&grant, "worker", &scope),
                &incompatible,
                &endpoint,
                |_| async { panic!("reindex mismatch resolved credential") }
            )
            .await,
            EmbeddingReply::ReindexRequired { .. }
        ));
        for scenario in 0..scenarios {
            let reply = embed(
                &profile,
                (&grant, "worker", &scope),
                &request,
                &endpoint,
                |reference| {
                    assert_eq!(reference.name, "embedding-key");
                    std::future::ready(Ok("fictional-embedding-credential".into()))
                },
            )
            .await;
            assert!(
                !rig_core::serde_json::to_string(&reply)
                    .unwrap()
                    .contains("fictional-embedding-credential")
            );
            if scenario == 0 {
                reply.validate(&scope, &request).unwrap();
                let EmbeddingReply::Completed { result } = reply else {
                    panic!("real embedding did not complete")
                };
                assert!((result.vectors[0][0] - 0.6).abs() < 0.0001);
                assert!((result.vectors[0][1] - 0.8).abs() < 0.0001);
                assert_eq!(result.vectors[1], vec![0., 0., 1.]);
                assert_eq!(result.usage.input_tokens, Some(3));
            } else if scenario == 4 {
                assert!(matches!(
                    reply,
                    EmbeddingReply::UnknownEffect {
                        code: ModelError::Unavailable
                    }
                ));
            } else {
                assert!(
                    matches!(reply, EmbeddingReply::InvalidOutput { .. }),
                    "untrusted vectors/model were accepted: {reply:?}"
                );
            }
        }
        task.await.unwrap();
    }
}

#[tokio::test]
async fn authenticated_embedding_route_refreshes_profile_before_credentials_and_reindex() {
    use fastgentic_provider_contracts::model::AdapterEmbeddingRequest;
    use fastgentic_rig_p3_probe::native_service::{
        Binding, EndpointRegistry, serve_one_registered_profile,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let scope = Scope {
        project: "p".into(),
        environment: "test".into(),
        application: "rag".into(),
        tenant: "firm".into(),
    };
    let upstream = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = upstream.local_addr().unwrap();
    let endpoint = Endpoint::new(
        "approved",
        &format!("http://{address}/v1"),
        &[format!("http://{address}")].into(),
        true,
    )
    .unwrap();
    let profile = Profile {
        schema_version: 1,
        name: "policy".into(),
        scope: scope.clone(),
        provider: Provider::OpenaiCompatible,
        model: "embedding-fixture".into(),
        endpoint_binding: "approved".into(),
        secret_reference: Some(SecretReference {
            scope: scope.clone(),
            name: "embedding-key".into(),
        }),
        embedding: Some(EmbeddingSettings {
            revision: "r1".into(),
            dimensions: 3,
            preprocessing: EmbeddingPreprocessing::Utf8L2V1,
        }),
        capabilities: [Capability::Embeddings].into(),
        max_output_tokens: 128,
        timeout_ms: 2000,
    };
    let request = EmbeddingRequest {
        schema_version: 1,
        operation: EmbeddingOperation::Embed,
        profile: "policy".into(),
        identity: profile.embedding_identity().unwrap(),
        inputs: vec!["policy".into()],
    };
    let binding = Binding {
        grant: Grant {
            actor: "worker".into(),
            scope: scope.clone(),
            profiles: ["policy".into()].into(),
            capabilities: [Capability::Embeddings].into(),
            secret_handles: ["embedding-key".into()].into(),
        },
        profile,
        endpoint: endpoint.clone(),
        token: [b'a'; 64],
    };
    let endpoints = EndpointRegistry::new(vec![endpoint]).unwrap();
    let gateway = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let gateway_address = gateway.local_addr().unwrap();
    let lookups = Arc::new(AtomicUsize::new(0));
    let secrets = Arc::new(AtomicUsize::new(0));
    let lookup_count = lookups.clone();
    let secret_count = secrets.clone();
    let service = tokio::spawn(async move {
        for scenario in 0..6 {
            let (socket, _) = gateway.accept().await.unwrap();
            serve_one_registered_profile(
                socket,
                &binding,
                &endpoints,
                || async {
                    lookup_count.fetch_add(1, Ordering::SeqCst);
                    let mut profile = binding.profile.clone();
                    if scenario == 4 {
                        profile.embedding.as_mut().unwrap().revision = "r2".into();
                    }
                    Ok(profile)
                },
                |reference| {
                    assert_eq!(reference.name, "embedding-key");
                    secret_count.fetch_add(1, Ordering::SeqCst);
                    std::future::ready(if scenario == 5 {
                        Err(ModelError::Denied)
                    } else {
                        Ok("fictional-embedding-credential".into())
                    })
                },
            )
            .await
            .unwrap();
        }
    });
    let model = tokio::spawn(async move {
        let (mut socket, _) = upstream.accept().await.unwrap();
        let mut headers = Vec::new();
        while !headers.ends_with(b"\r\n\r\n") {
            headers.push(socket.read_u8().await.unwrap());
            assert!(headers.len() < 8192);
        }
        let headers = std::str::from_utf8(&headers).unwrap().to_ascii_lowercase();
        assert!(headers.starts_with("post /v1/embeddings "));
        assert!(headers.contains("authorization: bearer fictional-embedding-credential"));
        let length = headers
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .unwrap()
            .parse::<usize>()
            .unwrap();
        assert!(length < 8192);
        let mut body = vec![0; length];
        socket.read_exact(&mut body).await.unwrap();
        let body=json!({"model":"embedding-fixture","data":[{"index":0,"embedding":[1,0,0]}],"usage":{"prompt_tokens":1,"total_tokens":1}}).to_string();
        socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(200), upstream.accept())
                .await
                .is_err()
        );
    });
    for scenario in 0..6 {
        let mut call = AdapterEmbeddingRequest {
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
        let bytes = rig_core::serde_json::to_vec(&call).unwrap();
        let mut socket = tokio::net::TcpStream::connect(gateway_address)
            .await
            .unwrap();
        socket
            .write_all(&[if scenario == 3 { b'b' } else { b'a' }; 64])
            .await
            .unwrap();
        socket.write_u32(bytes.len() as u32).await.unwrap();
        socket.write_all(&bytes).await.unwrap();
        let length = socket.read_u32().await.unwrap() as usize;
        assert!(length < 8192);
        let mut bytes = vec![0; length];
        socket.read_exact(&mut bytes).await.unwrap();
        if bytes.len() > 8192 {
            panic!("oversized embedding fixture reply");
        }
        let reply: EmbeddingReply = rig_core::serde_json::from_slice(&bytes).unwrap();
        match scenario {
            0 => {
                reply.validate(&scope, &request).unwrap();
                assert!(matches!(reply, EmbeddingReply::Completed { .. }));
            }
            4 => assert!(matches!(reply, EmbeddingReply::ReindexRequired { .. })),
            _ => assert!(matches!(
                reply,
                EmbeddingReply::Rejected {
                    code: ModelError::Denied
                }
            )),
        }
    }
    service.await.unwrap();
    model.await.unwrap();
    assert_eq!(lookups.load(Ordering::SeqCst), 3);
    assert_eq!(secrets.load(Ordering::SeqCst), 2);
}
