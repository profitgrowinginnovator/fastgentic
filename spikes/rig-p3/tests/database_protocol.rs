//! Isolated composition/protocol test. SQL and identity callbacks are fixtures;
//! real signed SQLite/PostgreSQL/Vault qualification lives in value-secrets.
#![cfg(feature = "http-tls")]
use fastgentic_provider_contracts::{
    ConfigRecord, ConfigScope, ConfigState, RuntimeConfigGrant, Scope,
    model::{
        AdapterChatRequest, Capability, ChatReply, ChatRequest, Grant, ModelError, Profile,
        Provider,
    },
    value_secrets::RuntimeGrant,
};
use fastgentic_rig_p3_probe::{
    database::Bindings,
    native::Endpoint,
    native_service::{Binding, EndpointRegistry, RegisteredEndpoint},
};
use fastgentic_value_secrets::{
    Error, Operation, VaultTransit, configuration, model, records, workload::JwtLogin,
};
use rig_core::serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

#[tokio::test]
async fn chat_only_database_wire_refuses_other_modes_before_the_backend() {
    let scope = Scope {
        project: "p".into(),
        environment: "production".into(),
        application: "a".into(),
        tenant: "t".into(),
    };
    let binding = Binding {
        profile: Profile {
            schema_version: 1,
            name: "review".into(),
            scope: scope.clone(),
            provider: Provider::OpenaiCompatible,
            model: "fixture".into(),
            endpoint_binding: "approved".into(),
            secret_reference: None,
            embedding: None,
            capabilities: [Capability::Chat, Capability::Stream, Capability::Structured].into(),
            max_output_tokens: 64,
            timeout_ms: 1000,
        },
        grant: Grant {
            actor: "runtime".into(),
            scope: scope.clone(),
            profiles: ["review".into()].into(),
            capabilities: [Capability::Chat, Capability::Stream, Capability::Structured].into(),
            secret_handles: Default::default(),
        },
        endpoint: Endpoint::new(
            "approved",
            "http://127.0.0.1:1/v1",
            &["http://127.0.0.1:1".into()].into(),
            true,
        )
        .unwrap(),
        token: [b'a'; 64],
    };
    for (operation, actor, expected) in [
        ("discover", "runtime", "unsupported-capability"),
        ("stream", "runtime", "unsupported-capability"),
        ("structured", "runtime", "unsupported-capability"),
        ("discover", "foreign", "denied"),
        ("stream", "foreign", "denied"),
        ("structured", "foreign", "denied"),
    ] {
        let request = if operation == "structured" {
            json!({"schema_version":1,"actor":actor,"scope":scope,"request":{"schema_version":1,"operation":"structured","schema_binding":"approval","profile":"review","prompt":"no downgrade","max_output_tokens":16}})
        } else if operation == "stream" {
            json!({"schema_version":1,"actor":actor,"scope":scope,"request":{"schema_version":1,"operation":"stream","profile":"review","prompt":"no downgrade","max_output_tokens":16}})
        } else {
            json!({"schema_version":1,"actor":actor,"scope":scope,"capabilities":["chat"],"request":{"schema_version":1,"operation":"discover","profile":"review"}})
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let serving = async {
            let (stream, _) = listener.accept().await.unwrap();
            fastgentic_rig_p3_probe::native_service::serve_one_backend(
                stream,
                &binding,
                |_| async { panic!("unsupported mode reached the database/model backend") },
            )
            .await
            .unwrap();
        };
        let calling = async {
            let mut stream = TcpStream::connect(address).await.unwrap();
            let bytes = rig_core::serde_json::to_vec(&request).unwrap();
            stream.write_all(&binding.token).await.unwrap();
            stream.write_u32(bytes.len() as u32).await.unwrap();
            stream.write_all(&bytes).await.unwrap();
            let size = stream.read_u32().await.unwrap();
            assert!(size < 1024);
            let mut bytes = vec![0; size as usize];
            stream.read_exact(&mut bytes).await.unwrap();
            if bytes.len() > 1024 {
                panic!("oversized database fixture reply");
            }
            let reply: Value = rig_core::serde_json::from_slice(&bytes).unwrap();
            assert_eq!(reply["kind"], "rejected");
            assert_eq!(reply["code"], expected);
        };
        tokio::time::timeout(Duration::from_secs(3), async {
            tokio::join!(serving, calling);
        })
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn database_profiles_reauthorize_refresh_and_share_inference_deadline() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        tokio::time::timeout(Duration::from_secs(10), async move {
            for (index, expected) in ["database-model-1", "database-model-2", "database-model-1"].into_iter().enumerate() {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = Vec::new();
                while !bytes.ends_with(b"\r\n\r\n") {
                    bytes.push(socket.read_u8().await.unwrap());
                    assert!(bytes.len() <= 8192);
                }
                let headers = std::str::from_utf8(&bytes).unwrap().to_ascii_lowercase();
                assert!(headers.starts_with("post /v1/chat/completions http/1.1"));
                assert!(!headers.contains("authorization:"));
                let length = headers.lines().find_map(|line| line.strip_prefix("content-length: ")).unwrap().parse::<usize>().unwrap();
                assert!(length < 65536);
                let mut body = vec![0; length];
                socket.read_exact(&mut body).await.unwrap();
                let request: Value = rig_core::serde_json::from_slice(&body).unwrap();
                assert_eq!(request["model"], expected);
                assert_eq!(request["max_tokens"], 64);
                if index == 2 {
                    socket.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
                    continue;
                }
                let body = json!({"id":"database-fixture","object":"chat.completion","created":1,
                    "model":expected,"choices":[{"index":0,"message":{"role":"assistant","content":"approved"},"finish_reason":"stop"}],
                    "usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string();
                socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
            }
        }).await.unwrap();
    });
    let scope = Scope {
        project: "fixture".into(),
        environment: "test".into(),
        application: "review".into(),
        tenant: "firm".into(),
    };
    let configuration = configuration::StoreBinding::new(scope.clone()).unwrap();
    let secrets = records::StoreBinding::new(scope.clone()).unwrap();
    let config_grant = RuntimeConfigGrant {
        scope: scope.clone(),
        allowed_keys: ["model.review".into()].into(),
    };
    let model_grant = Grant {
        actor: "runtime".into(),
        scope: scope.clone(),
        profiles: ["review".into()].into(),
        capabilities: [Capability::Chat].into(),
        secret_handles: Default::default(),
    };
    let secret_grant = RuntimeGrant {
        actor: "runtime".into(),
        scope: scope.clone(),
        handles: Default::default(),
    };
    let decryption = fastgentic_value_secrets::Grant {
        actor: "runtime".into(),
        scope: scope.clone(),
        names: Default::default(),
        operations: [Operation::Decrypt].into(),
    };
    let key = VaultTransit::new("https://vault.invalid/", "envelope", 1, None, false).unwrap();
    let login = JwtLogin::new("workload", "runtime", 2).unwrap();
    let endpoints = EndpointRegistry::with_bindings(vec![
        RegisteredEndpoint::new(
            Endpoint::new(
                "approved",
                &format!("http://{address}/v1"),
                &[format!("http://{address}")].into(),
                true,
            )
            .unwrap(),
            Provider::OpenaiCompatible,
            Default::default(),
            true,
        )
        .unwrap(),
    ])
    .unwrap();
    let bindings = Bindings {
        configuration: &configuration,
        secrets: &secrets,
        config_grant: &config_grant,
        model_grant: &model_grant,
        secret_grant: &secret_grant,
        decryption_grant: &decryption,
        actor: "runtime",
        key_provider: &key,
        workload_login: &login,
        endpoints: &endpoints,
        lookup_timeout_ms: 500,
    };
    let request = ChatRequest {
        schema_version: 1,
        profile: "review".into(),
        prompt: "Review the fixture".into(),
        max_output_tokens: 64,
    };
    let required = model::permission(&scope, "model.review", "review").unwrap();
    // Denied identity, SQL outage, removed/missing profile and elapsed lookup
    // budgets must never issue inference or request a workload assertion.
    for scenario in 0..11 {
        let profile = Profile {
            schema_version: 1,
            name: "review".into(),
            scope: scope.clone(),
            provider: Provider::OpenaiCompatible,
            model: if scenario == 6 {
                "database-model-2"
            } else {
                "database-model-1"
            }
            .into(),
            endpoint_binding: "approved".into(),
            secret_reference: None,
            embedding: None,
            capabilities: [Capability::Chat].into(),
            max_output_tokens: 128,
            timeout_ms: if scenario == 3 { 100 } else { 1000 },
        };
        let record = ConfigRecord {
            schema_version: 1,
            key: "model.review".into(),
            scope: ConfigScope::TenantApplication {
                project: scope.project.clone(),
                environment: scope.environment.clone(),
                application: scope.application.clone(),
                tenant: scope.tenant.clone(),
            },
            version: if scenario == 6 { 2 } else { 1 },
            state: ConfigState::Value {
                value: rig_core::serde_json::to_value(&profile).unwrap(),
            },
        };
        let reply = json!({"results":[{"rows":[[
            rig_core::serde_json::to_string(&record.scope).unwrap(),record.key,record.version,"value",rig_core::serde_json::to_string(&record).unwrap()
        ]]}]});
        let mut ceiling = profile.clone();
        ceiling.model = "never-use-inline-fallback".into();
        ceiling.timeout_ms = 1000;
        let carrier = Binding {
            profile: ceiling,
            grant: model_grant.clone(),
            endpoint: endpoints.select(&profile).unwrap().clone(),
            token: [b'a'; 64],
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let carrier_address = listener.local_addr().unwrap();
        let serving = async {
            let (stream, _) = listener.accept().await.unwrap();
            bindings.serve_one(stream, &carrier, "model.review",
            |query| {
                let reply=reply.clone();
                async move {
                    assert!(scenario < 8, "unauthorized carrier reached SQL");
                    assert_ne!(scenario,0,"denied identity reached SQL");
                    assert_eq!(query["schema_version"],2);
                    if scenario==1 { return Err(Error::Unavailable); }
                    if scenario==2 { return Ok(json!({"results":[{"rows":[]}]})); }
                    if scenario==3 { tokio::time::sleep(Duration::from_millis(150)).await; }
                    if scenario==4 { tokio::time::sleep(Duration::from_millis(650)).await; }
                    Ok(reply)
                }
            },
            |query| {
                assert!(scenario < 8, "unauthorized carrier reached identity");
                assert_eq!(query,json!({"op":"authorize","scopes":[required]}));
                let required=required.clone();
                async move {
                    if scenario==0 { return Err(Error::Denied); }
                    Ok(json!({"contract_version":1,"actor":"runtime","tenant":"firm","scopes":[required],
                        "expires_unix_ms":SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64+30_000}))
                }
            },
            || async { panic!("anonymous profile requested a workload assertion") },
            ).await
        };
        let calling = async {
            let mut stream = TcpStream::connect(carrier_address).await.unwrap();
            let mut call = AdapterChatRequest {
                schema_version: 1,
                actor: "runtime".into(),
                scope: scope.clone(),
                request: request.clone(),
            };
            if scenario == 9 {
                call.actor = "foreign".into();
            }
            if scenario == 10 {
                call.scope.tenant = "foreign".into();
            }
            let bytes = rig_core::serde_json::to_vec(&call).unwrap();
            stream
                .write_all(if scenario == 8 {
                    &[b'b'; 64]
                } else {
                    &carrier.token
                })
                .await
                .unwrap();
            stream.write_u32(bytes.len() as u32).await.unwrap();
            stream.write_all(&bytes).await.unwrap();
            let size = stream.read_u32().await.unwrap() as usize;
            assert!(size <= 1024 * 1024);
            let mut bytes = vec![0; size];
            stream.read_exact(&mut bytes).await.unwrap();
            if bytes.len() > 1024 * 1024 {
                panic!("oversized database fixture reply");
            }
            rig_core::serde_json::from_slice::<ChatReply>(&bytes).unwrap()
        };
        let (served, outcome) = tokio::join!(serving, calling);
        served.unwrap();
        let result = match outcome {
            ChatReply::Completed { result } => Ok(result),
            ChatReply::Rejected { code } => {
                assert!(
                    !(5..8).contains(&scenario),
                    "a dispatched model failure cannot be a known rejection"
                );
                Err(code)
            }
            ChatReply::UnknownEffect { code } => {
                assert_eq!(
                    scenario, 7,
                    "pre-inference rejection cannot be an uncertain model effect"
                );
                Err(code)
            }
        };
        match scenario {
            0 | 8..=10 => assert!(matches!(result, Err(ModelError::Denied))),
            1 | 7 => assert!(matches!(result, Err(ModelError::Unavailable))),
            2 => assert!(matches!(result, Err(ModelError::InvalidProfile))),
            3 | 4 => assert!(matches!(result, Err(ModelError::Timeout))),
            _ => {
                let result = result.unwrap();
                assert_eq!(result.text, "approved");
                assert_eq!(
                    result.model,
                    if scenario == 6 {
                        "database-model-2"
                    } else {
                        "database-model-1"
                    }
                );
                assert_eq!(result.usage.output_tokens, Some(2));
            }
        }
    }
    server.await.unwrap();
}
