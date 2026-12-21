//! Genuine Rig tool conversion and protected, restartable continuation custody.
#![cfg(all(feature = "http-tls", unix))]
use fastgentic_provider_contracts::{
    Scope,
    model::{
        Capability, Grant, ModelError, Profile, Provider, SecretReference, ToolOperation,
        ToolReply, ToolRequest, ToolResult,
    },
};
use fastgentic_rig_p3_probe::{
    continuations::Store,
    native::Endpoint,
    tools::{self, Bindings, Registry},
};
use rig_core::serde_json::{Value, json};
use std::{os::unix::fs::PermissionsExt, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
const KEY: &str = "fixture-native-tool-credential";
fn registry() -> Registry {
    Registry::new([("lookup-policy".into(),("Read an authorized policy citation".into(),json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"],"additionalProperties":false})))].into()).unwrap()
}
#[tokio::test]
async fn genuine_rig_proposes_validated_tools_and_preserves_private_provider_continuation() {
    for provider in [Provider::OpenaiCompatible, Provider::Ollama] {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = server.local_addr().unwrap();
        let task = tokio::spawn(async move {
            for scenario in 0..5 {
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
                assert!(headers.starts_with("post /v1/chat/completions "));
                assert!(headers.contains(&format!("authorization: bearer {KEY}")));
                let length = headers
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length: "))
                    .unwrap()
                    .parse::<usize>()
                    .unwrap();
                assert!(length < 65536);
                let mut bytes = vec![0; length];
                socket.read_exact(&mut bytes).await.unwrap();
                assert!(!std::str::from_utf8(&bytes).unwrap().contains(KEY));
                let request: Value = rig_core::serde_json::from_slice(&bytes).unwrap();
                assert_eq!(request["tools"][0]["function"]["name"], "lookup-policy");
                assert_eq!(request["model"], "tool-model");
                if scenario == 1 {
                    let messages = request["messages"].as_array().unwrap();
                    let assistant = messages
                        .iter()
                        .find(|message| message["role"] == "assistant")
                        .unwrap();
                    assert_eq!(assistant["tool_calls"][0]["id"], "call-policy");
                    assert_eq!(
                        assistant["tool_calls"][0]["opaque_stamp"],
                        "private-provider-opaque"
                    );
                    let result = messages
                        .iter()
                        .find(|message| message["role"] == "tool")
                        .unwrap();
                    assert_eq!(result["tool_call_id"], "call-policy");
                    assert!(result["content"].as_str().unwrap().contains("citation"));
                }
                let body = if scenario == 4 {
                    "unavailable".into()
                } else {
                    let message = if scenario == 1 {
                        json!({"role":"assistant","content":"The policy citation is ready."})
                    } else {
                        json!({"role":"assistant","content":null,"tool_calls":[{"id":"call-policy","type":"function","function":{"name":if scenario==2 {"pay-invoice"}else{"lookup-policy"},"arguments":if scenario==3 {r#"{"id":123}"#}else{r#"{"id":"policy"}"#}},"opaque_stamp":"private-provider-opaque"}]})
                    };
                    json!({"id":"tool-response","object":"chat.completion","created":1,"model":"tool-model","choices":[{"index":0,"message":message,"finish_reason":if scenario==1 {"stop"}else{"tool_calls"}}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string()
                };
                socket.write_all(format!("HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",if scenario==4{"500 Internal Server Error"}else{"200 OK"},body.len()).as_bytes()).await.unwrap();
            }
            assert!(
                tokio::time::timeout(Duration::from_millis(100), server.accept())
                    .await
                    .is_err(),
                "tool model turn retried inference"
            );
        });
        let scope = Scope {
            project: "p".into(),
            environment: "test".into(),
            application: "tools".into(),
            tenant: "firm".into(),
        };
        let profile = Profile {
            schema_version: 1,
            name: "review".into(),
            scope: scope.clone(),
            provider,
            model: "tool-model".into(),
            endpoint_binding: "approved".into(),
            secret_reference: Some(SecretReference {
                scope: scope.clone(),
                name: "tool-key".into(),
            }),
            embedding: None,
            capabilities: [Capability::Tools, Capability::Continuations].into(),
            max_output_tokens: 128,
            timeout_ms: 2000,
        };
        let grant = Grant {
            actor: "worker".into(),
            scope: scope.clone(),
            profiles: ["review".into()].into(),
            capabilities: profile.capabilities.clone(),
            secret_handles: ["tool-key".into()].into(),
        };
        let endpoint = Endpoint::new(
            "approved",
            &if provider == Provider::Ollama {
                format!("http://{address}")
            } else {
                format!("http://{address}/v1")
            },
            &[format!("http://{address}")].into(),
            true,
        )
        .unwrap();
        let private = tempfile::tempdir().unwrap();
        std::fs::set_permissions(private.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        let store = Store::open(private.path()).unwrap();
        let registry = registry();
        let bindings = Bindings {
            endpoint: &endpoint,
            registry: &registry,
            continuations: &store,
            schemas: None,
        };
        let mut request = ToolRequest {
            schema_version: 1,
            operation: ToolOperation::Tools,
            profile: "review".into(),
            prompt: "Find the policy citation".into(),
            max_output_tokens: 64,
            tools: ["lookup-policy".into()].into(),
            continuation: None,
            schema_binding: None,
            results: vec![],
        };
        // Local evidence must not reach external providers, even if the
        // ordinary profile has a permitted credential and a valid tool grant.
        let mut local = request.clone();
        local.operation = ToolOperation::LocalTools;
        assert!(matches!(
            tools::turn(
                &profile,
                (&grant, "worker", &scope),
                &local,
                &bindings,
                |_| async { panic!("local evidence resolved an external credential") }
            )
            .await,
            ToolReply::Rejected {
                code: ModelError::Denied
            }
        ));
        assert!(matches!(
            tools::turn(
                &profile,
                (&grant, "foreign", &scope),
                &request,
                &bindings,
                |_| async { panic!("foreign tool actor resolved a credential") }
            )
            .await,
            ToolReply::Rejected {
                code: ModelError::Denied
            }
        ));
        let mut denied = grant.clone();
        denied.capabilities.remove(&Capability::Tools);
        assert!(matches!(
            tools::turn(
                &profile,
                (&denied, "worker", &scope),
                &request,
                &bindings,
                |_| async { panic!("ungranted tool request resolved a credential") }
            )
            .await,
            ToolReply::Rejected {
                code: ModelError::Denied
            }
        ));
        let first = tools::turn(
            &profile,
            (&grant, "worker", &scope),
            &request,
            &bindings,
            |_| std::future::ready(Ok(KEY.into())),
        )
        .await;
        let public = rig_core::serde_json::to_string(&first).unwrap();
        assert!(!public.contains("opaque_stamp"));
        assert!(!public.contains("private-provider-opaque"));
        assert!(!public.contains(KEY));
        let ToolReply::Proposed { result } = first else {
            panic!("real Rig tool proposal was rejected")
        };
        assert_eq!(result.proposals.len(), 1);
        assert_eq!(result.proposals[0].call_id, "call-policy");
        assert_eq!(result.proposals[0].arguments, json!({"id":"policy"}));
        assert_eq!(result.usage.output_tokens, Some(2));
        let protected = std::fs::read_to_string(
            private
                .path()
                .join(format!("{}.json", result.continuation.handle)),
        )
        .unwrap();
        assert!(protected.contains("private-provider-opaque"));
        request.continuation = Some(result.continuation);
        request.results = vec![ToolResult {
            call_id: "wrong-call".into(),
            name: "lookup-policy".into(),
            output: json!({"citation":"policy@1"}),
        }];
        assert!(matches!(
            tools::turn(
                &profile,
                (&grant, "worker", &scope),
                &request,
                &bindings,
                |_| async { panic!("unmatched tool result resolved credential") }
            )
            .await,
            ToolReply::Rejected {
                code: ModelError::Denied
            }
        ));
        request.results[0].call_id = "call-policy".into();
        // Reopen the private store just as a native process restart would.
        drop(store);
        let store = Store::open(private.path()).unwrap();
        let bindings = Bindings {
            endpoint: &endpoint,
            registry: &registry,
            continuations: &store,
            schemas: None,
        };
        let reply = tools::turn(
            &profile,
            (&grant, "worker", &scope),
            &request,
            &bindings,
            |_| std::future::ready(Ok(KEY.into())),
        )
        .await;
        let ToolReply::Completed { result } = reply else {
            panic!("protected Rig tool continuation did not complete")
        };
        assert_eq!(result.text, "The policy citation is ready.");
        assert!(matches!(
            tools::turn(
                &profile,
                (&grant, "worker", &scope),
                &request,
                &bindings,
                |_| async { panic!("consumed continuation resolved credential") }
            )
            .await,
            ToolReply::Rejected {
                code: ModelError::Denied
            }
        ));
        request.continuation = None;
        request.results.clear();
        for scenario in 2..5 {
            let reply = tools::turn(
                &profile,
                (&grant, "worker", &scope),
                &request,
                &bindings,
                |_| std::future::ready(Ok(KEY.into())),
            )
            .await;
            if scenario == 4 {
                assert!(matches!(
                    reply,
                    ToolReply::UnknownEffect {
                        code: ModelError::Unavailable
                    }
                ));
            } else {
                assert!(matches!(reply, ToolReply::InvalidOutput { .. }));
            }
        }
        task.await.unwrap();
    }
}

#[tokio::test]
async fn tool_mode_validates_final_schema_with_its_own_grant_and_no_provider_enforcement_claim() {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = server.local_addr().unwrap();
    let fixture = tokio::spawn(async move {
        for content in [r#"{"approved":true}"#, r#"{"approved":"yes"}"#, "not-json"] {
            let (mut socket, _) = server.accept().await.unwrap();
            let mut headers = Vec::new();
            while !headers.ends_with(b"\r\n\r\n") {
                headers.push(socket.read_u8().await.unwrap());
                assert!(headers.len() < 8192);
            }
            let headers = std::str::from_utf8(&headers).unwrap().to_ascii_lowercase();
            let length = headers
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap()
                .parse::<usize>()
                .unwrap();
            assert!(length < 65536);
            let mut bytes = vec![0; length];
            socket.read_exact(&mut bytes).await.unwrap();
            let request: Value = rig_core::serde_json::from_slice(&bytes).unwrap();
            assert!(request.get("response_format").is_none());
            assert!(
                request["messages"][0]["content"]
                    .as_str()
                    .unwrap()
                    .contains("additionalProperties")
            );
            let body=json!({"id":"structured-tool","object":"chat.completion","created":1,"model":"tool-model","choices":[{"index":0,"message":{"role":"assistant","content":content},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string();
            socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
        }
        assert!(
            tokio::time::timeout(Duration::from_millis(100), server.accept())
                .await
                .is_err()
        );
    });
    let scope = Scope {
        project: "p".into(),
        environment: "test".into(),
        application: "tools".into(),
        tenant: "firm".into(),
    };
    let profile = Profile {
        schema_version: 1,
        name: "review".into(),
        scope: scope.clone(),
        provider: Provider::OpenaiCompatible,
        model: "tool-model".into(),
        endpoint_binding: "approved".into(),
        secret_reference: None,
        embedding: None,
        capabilities: [
            Capability::Tools,
            Capability::Continuations,
            Capability::Structured,
        ]
        .into(),
        max_output_tokens: 128,
        timeout_ms: 2000,
    };
    let grant = Grant {
        actor: "worker".into(),
        scope: scope.clone(),
        profiles: ["review".into()].into(),
        capabilities: profile.capabilities.clone(),
        secret_handles: Default::default(),
    };
    let endpoint = Endpoint::new(
        "approved",
        &format!("http://{address}/v1"),
        &[format!("http://{address}")].into(),
        true,
    )
    .unwrap();
    let private = tempfile::tempdir().unwrap();
    std::fs::set_permissions(private.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let store = Store::open(private.path()).unwrap();
    let registry = registry();
    let schemas=fastgentic_rig_p3_probe::structured::Registry::new([("approval".into(),json!({"type":"object","properties":{"approved":{"type":"boolean"}},"required":["approved"],"additionalProperties":false}))].into()).unwrap();
    let bindings = Bindings {
        endpoint: &endpoint,
        registry: &registry,
        continuations: &store,
        schemas: Some(&schemas),
    };
    let request = ToolRequest {
        schema_version: 1,
        operation: ToolOperation::Tools,
        profile: "review".into(),
        prompt: "Return the approval".into(),
        max_output_tokens: 64,
        tools: ["lookup-policy".into()].into(),
        continuation: None,
        schema_binding: Some("approval".into()),
        results: vec![],
    };
    let mut denied = grant.clone();
    denied.capabilities.remove(&Capability::Structured);
    assert!(matches!(
        tools::turn(
            &profile,
            (&denied, "worker", &scope),
            &request,
            &bindings,
            |_| async { panic!("ungranted structured tool resolved credential") }
        )
        .await,
        ToolReply::Rejected {
            code: ModelError::Denied
        }
    ));
    for scenario in 0..3 {
        let reply = tools::turn(
            &profile,
            (&grant, "worker", &scope),
            &request,
            &bindings,
            |_| async { panic!("anonymous tool request resolved credential") },
        )
        .await;
        if scenario == 0 {
            let ToolReply::Completed { result } = reply else {
                panic!("valid final tool JSON was rejected")
            };
            assert_eq!(result.value, Some(json!({"approved":true})));
            assert_eq!(result.schema_binding.as_deref(), Some("approval"));
        } else {
            assert!(matches!(reply, ToolReply::InvalidOutput { .. }));
        }
    }
    fixture.await.unwrap();
}
