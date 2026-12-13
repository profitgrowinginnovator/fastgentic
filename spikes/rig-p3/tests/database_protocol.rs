//! Isolated composition/protocol test. SQL and identity callbacks are fixtures;
//! real signed SQLite/PostgreSQL/Vault qualification lives in value-secrets.
#![cfg(feature = "http-tls")]
use fastgentic_provider_contracts::{
    ConfigRecord, ConfigScope, ConfigState, RuntimeConfigGrant, Scope,
    model::{Capability, ChatRequest, Grant, ModelError, Profile, Provider},
    value_secrets::RuntimeGrant,
};
use fastgentic_rig_p3_probe::{
    database::Bindings,
    native::Endpoint,
    native_service::{EndpointRegistry, RegisteredEndpoint},
};
use fastgentic_value_secrets::{
    Error, Operation, VaultTransit, configuration, model, records, workload::JwtLogin,
};
use rig_core::serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[tokio::test]
async fn database_profiles_reauthorize_refresh_and_share_inference_deadline() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        tokio::time::timeout(Duration::from_secs(10), async move {
            for expected in ["database-model-1", "database-model-2"] {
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
    for scenario in 0..7 {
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
                value: rig_core::serde_json::to_value(profile).unwrap(),
            },
        };
        let reply = json!({"results":[{"rows":[[
            rig_core::serde_json::to_string(&record.scope).unwrap(),record.key,record.version,"value",rig_core::serde_json::to_string(&record).unwrap()
        ]]}]});
        let result = bindings.chat("model.review", &request,
            |query| {
                let reply=reply.clone();
                async move {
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
                assert_eq!(query,json!({"op":"authorize","scopes":[required]}));
                let required=required.clone();
                async move {
                    if scenario==0 { return Err(Error::Denied); }
                    Ok(json!({"contract_version":1,"actor":"runtime","tenant":"firm","scopes":[required],
                        "expires_unix_ms":SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64+30_000}))
                }
            },
            || async { panic!("anonymous profile requested a workload assertion") },
        ).await;
        match scenario {
            0 => assert!(matches!(result, Err(ModelError::Denied))),
            1 => assert!(matches!(result, Err(ModelError::Unavailable))),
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
