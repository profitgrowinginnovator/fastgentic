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
