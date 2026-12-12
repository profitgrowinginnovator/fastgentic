//! Deterministic local protocol fixture, not a live vendor or inference test.
#![cfg(feature = "http-tls")]
use fastgentic_provider_contracts::{
    Scope,
    model::{Capability, ChatRequest, Grant, Profile, Provider, SecretReference},
};
use rig_core::{completion::CompletionRequest, providers::openai::OpenAIConfig};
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
        write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", reply.len()).unwrap();
        socket.write_all(reply).unwrap();
    });
    let mut config = OpenAIConfig::new("fixture-only-credential");
    config.base_url = format!("http://{endpoint}/v1");
    let exported = rig_core::serde_json::to_string(&config).unwrap();
    assert!(!exported.contains("fixture-only-credential"));
    assert!(!format!("{config:?}").contains("fixture-only-credential"));
    let response = tokio::time::timeout(
        Duration::from_secs(10),
        config.client().chat(&profile.model).call(
            CompletionRequest::new(&request.prompt)
                .max_tokens(u64::from(request.max_output_tokens)),
        ),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(response.text(), "fixture reply");
    assert_eq!(
        response.origin.response_id.as_deref(),
        Some("fixture-response")
    );
    server.join().unwrap();
}
