//! Real TLS Vault/JWT/envelope + genuine Rig HTTP, with isolated SQL/identity
//! callback fixtures. This is not the signed SQL/identity integration suite.
#![cfg(all(feature = "http-tls", unix))]
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use fastgentic_provider_contracts::{
    ConfigRecord, ConfigScope, ConfigState, RuntimeConfigGrant, Scope,
    model::{
        AdapterChatRequest, Capability, ChatReply, ChatRequest, Grant, ModelError, Profile,
        Provider, SecretReference,
    },
    value_secrets::{Metadata, RuntimeGrant, State},
};
use fastgentic_rig_p3_probe::{
    database::Bindings,
    native::Endpoint,
    native_service::{Binding, EndpointRegistry, RegisteredEndpoint},
};
use fastgentic_value_secrets::{
    Error, Operation, VaultTransit, configuration, identity, model, records, workload::JwtLogin,
};
use rig_core::serde_json::{Value, json};
use rig_reqwest::reqwest::Client;
use ring::{
    rand::{SecureRandom, SystemRandom},
    signature::{Ed25519KeyPair, KeyPair},
};
use std::{
    process::{Child, Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use zeroize::Zeroizing;

#[cfg(feature = "signed-database")]
#[path = "support/signed_database.rs"]
pub mod signed_database;

struct Vault {
    process: Child,
    _directory: tempfile::TempDir,
    client: Client,
    base: String,
    root: Zeroizing<String>,
    ca: Vec<u8>,
}
impl Drop for Vault {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
impl Vault {
    async fn start() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = socket.local_addr().unwrap();
        drop(socket);
        let mut random = Zeroizing::new([0; 32]);
        SystemRandom::new().fill(&mut *random).unwrap();
        let root = Zeroizing::new(
            random
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
        );
        let process = Command::new(
            std::env::var_os("FASTGENTIC_TEST_VAULT").unwrap_or_else(|| "vault".into()),
        )
        .args(["server", "-dev", "-dev-tls", "-dev-no-store-token"])
        .arg(format!("-dev-listen-address={address}"))
        .arg(format!("-dev-tls-cert-dir={}", directory.path().display()))
        .env("VAULT_DEV_ROOT_TOKEN_ID", root.as_str())
        .current_dir(directory.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
        let base = format!("https://{address}");
        // Own the child immediately, so any readiness assertion cleans it up.
        let mut vault = Self {
            process,
            _directory: directory,
            client: Client::new(),
            base,
            root,
            ca: Vec::new(),
        };
        let started = Instant::now();
        loop {
            assert!(
                started.elapsed() < Duration::from_secs(30),
                "Vault readiness deadline"
            );
            assert!(
                vault.process.try_wait().unwrap().is_none(),
                "disposable Vault exited"
            );
            if let Ok(ca) = std::fs::read(vault._directory.path().join("vault-ca.pem")) {
                let client = Client::builder()
                    .no_proxy()
                    .redirect(rig_reqwest::reqwest::redirect::Policy::none())
                    .retry(rig_reqwest::reqwest::retry::never())
                    .timeout(Duration::from_secs(5))
                    .add_root_certificate(rig_reqwest::reqwest::Certificate::from_pem(&ca).unwrap())
                    .build()
                    .unwrap();
                if client
                    .get(format!("{}/v1/sys/health", vault.base))
                    .send()
                    .await
                    .is_ok_and(|r| r.status().is_success())
                {
                    vault.client = client;
                    vault.ca = ca;
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        vault
    }
    async fn admin(&self, path: &str, body: Value) {
        let response = self
            .client
            .post(format!("{}/v1/{path}", self.base))
            .header("X-Vault-Token", self.root.as_str())
            .json(&body)
            .send()
            .await
            .unwrap();
        assert!(
            response.status().is_success(),
            "fixture setup HTTP {}",
            response.status()
        );
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}
fn assertion(key: &Ed25519KeyPair) -> Zeroizing<String> {
    let head = URL_SAFE_NO_PAD.encode(br#"{"alg":"EdDSA","typ":"JWT"}"#);
    let claims=URL_SAFE_NO_PAD.encode(json!({"iss":"https://fixture.invalid","sub":"fixture-model","aud":"fastgentic-values","iat":now(),"exp":now()+60}).to_string());
    let unsigned = Zeroizing::new(format!("{head}.{claims}"));
    Zeroizing::new(format!(
        "{}.{}",
        unsigned.as_str(),
        URL_SAFE_NO_PAD.encode(key.sign(unsigned.as_bytes()).as_ref())
    ))
}

async fn configure_workload(vault: &Vault) -> Ed25519KeyPair {
    vault
        .admin("sys/mounts/transit", json!({"type":"transit"}))
        .await;
    vault.admin("transit/keys/envelope",json!({"type":"aes256-gcm96","derived":true,"exportable":false,"allow_plaintext_backup":false})).await;
    vault
        .admin("sys/auth/workload", json!({"type":"jwt"}))
        .await;
    let mut seed = Zeroizing::new([0; 32]);
    SystemRandom::new().fill(&mut *seed).unwrap();
    let signing = Ed25519KeyPair::from_seed_unchecked(&*seed).unwrap();
    let mut der = vec![
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
    ];
    der.extend_from_slice(signing.public_key().as_ref());
    let pem = format!(
        "-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n",
        STANDARD.encode(der)
    );
    vault.admin("auth/workload/config",json!({"jwt_validation_pubkeys":[pem],"bound_issuer":"https://fixture.invalid","jwt_supported_algs":["EdDSA"]})).await;
    vault.admin("sys/policies/acl/model-unwrap",json!({"policy":"path \"transit/keys/envelope\" { capabilities=[\"read\"] }\npath \"transit/decrypt/envelope\" { capabilities=[\"update\"] }"})).await;
    vault.admin("auth/workload/role/model-runtime",json!({"role_type":"jwt","user_claim":"sub","bound_subject":"fixture-model","bound_audiences":["fastgentic-values"],"token_policies":["model-unwrap"],"token_no_default_policy":true,"token_ttl":30,"token_max_ttl":30})).await;
    signing
}

#[tokio::test]
#[ignore = "requires disposable real TLS Vault with its JWT plugin; no paid model service"]
async fn real_vault_credentials_rotate_into_genuine_rig_without_inline_tokens() {
    let vault = Vault::start().await;
    let signing = configure_workload(&vault).await;
    let key = VaultTransit::new(&vault.base, "envelope", 1, Some(&vault.ca), false).unwrap();
    let login = JwtLogin::new("workload", "model-runtime", 30).unwrap();
    let scope = Scope {
        project: "fixture".into(),
        environment: "test".into(),
        application: "review".into(),
        tenant: "firm".into(),
    };
    let encrypt = fastgentic_value_secrets::Grant {
        actor: "runtime".into(),
        scope: scope.clone(),
        names: ["model-key".into()].into(),
        operations: [Operation::Encrypt].into(),
    };
    let fixture_credentials = [
        "fictional-model-credential-one",
        "fictional-model-credential-two",
    ];
    let mut envelopes = Vec::new();
    for (index, credential) in fixture_credentials.iter().enumerate() {
        envelopes.push(
            key.seal(
                &encrypt,
                "runtime",
                Metadata {
                    schema_version: 1,
                    scope: scope.clone(),
                    name: "model-key".into(),
                    version: index as u64 + 1,
                    state: State::Present,
                },
                credential,
                || Ok(Zeroizing::new(vault.root.to_string())),
            )
            .await
            .unwrap(),
        );
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        tokio::time::timeout(Duration::from_secs(15),async move {
            for credential in fixture_credentials {
                let (mut socket,_)=listener.accept().await.unwrap();let mut bytes=Vec::new();
                while !bytes.ends_with(b"\r\n\r\n") { bytes.push(socket.read_u8().await.unwrap());assert!(bytes.len()<8192); }
                let headers=std::str::from_utf8(&bytes).unwrap().to_ascii_lowercase();
                assert!(headers.lines().any(|line|line==format!("authorization: bearer {credential}")));
                let length=headers.lines().find_map(|line|line.strip_prefix("content-length: ")).unwrap().parse::<usize>().unwrap();assert!(length<65536);
                let mut body=vec![0;length];socket.read_exact(&mut body).await.unwrap();assert!(!std::str::from_utf8(&body).unwrap().contains(credential));
                let request:Value=rig_core::serde_json::from_slice(&body).unwrap();assert_eq!(request["model"],"database-model");
                let body=json!({"id":"credential-fixture","object":"chat.completion","created":1,"model":"database-model",
                    "choices":[{"index":0,"message":{"role":"assistant","content":"approved"},"finish_reason":"stop"}],
                    "usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string();
                socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
            }
        }).await.unwrap();
    });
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
        secret_handles: ["model-key".into()].into(),
    };
    let secret_grant = RuntimeGrant {
        actor: "runtime".into(),
        scope: scope.clone(),
        handles: ["model-key".into()].into(),
    };
    let decrypt = fastgentic_value_secrets::Grant {
        actor: "runtime".into(),
        scope: scope.clone(),
        names: ["model-key".into()].into(),
        operations: [Operation::Decrypt].into(),
    };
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
            ["model-key".into()].into(),
            false,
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
        decryption_grant: &decrypt,
        actor: "runtime",
        key_provider: &key,
        workload_login: &login,
        endpoints: &endpoints,
        lookup_timeout_ms: 5000,
    };
    let profile = Profile {
        schema_version: 1,
        name: "review".into(),
        scope: scope.clone(),
        provider: Provider::OpenaiCompatible,
        model: "database-model".into(),
        endpoint_binding: "approved".into(),
        secret_reference: Some(SecretReference {
            scope: scope.clone(),
            name: "model-key".into(),
        }),
        embedding: None,
        capabilities: [Capability::Chat].into(),
        max_output_tokens: 128,
        timeout_ms: 5000,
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
        version: 1,
        state: ConfigState::Value {
            value: rig_core::serde_json::to_value(&profile).unwrap(),
        },
    };
    let config_reply = json!({"results":[{"rows":[[rig_core::serde_json::to_string(&record.scope).unwrap(),record.key,1,"value",rig_core::serde_json::to_string(&record).unwrap()]]}]});
    let request = ChatRequest {
        schema_version: 1,
        profile: "review".into(),
        prompt: "Review the fixture".into(),
        max_output_tokens: 64,
    };
    let profile_permission = model::permission(&scope, "model.review", "review").unwrap();
    let secret_permission = identity::permission(&scope, "model-key").unwrap();
    let carrier = Binding {
        profile: profile.clone(),
        grant: model_grant.clone(),
        endpoint: endpoints.select(&profile).unwrap().clone(),
        token: [b'a'; 64],
    };
    for scenario in 0..3 {
        let envelope = &envelopes[scenario.min(1)];
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let carrier_address = listener.local_addr().unwrap();
        let serving = async {
            let (stream, _) = listener.accept().await.unwrap();
            bindings.serve_one(stream, &carrier, "model.review",
            |query|std::future::ready(Ok(match query["statements"][0]["statement"].as_str().unwrap() {
                "configuration_get"=>config_reply.clone(),
                "values_revision"=>json!({"results":[{"rows":[[envelope.metadata.version,envelope.metadata.version,"present"]]}]}),
                "values_get"=>json!({"results":[{"rows":[[envelope.metadata.version,envelope.metadata.version,"present",rig_core::serde_json::to_string(envelope).unwrap()]]}]}),
                _=>panic!("unexpected SQL operation"),
            })),
            |query| {
                let permission=query["scopes"][0].as_str().unwrap();assert!(permission==profile_permission||permission==secret_permission);
                std::future::ready(if scenario==2&&permission==secret_permission {Err(Error::Denied)} else {Ok(json!({"contract_version":1,"actor":"runtime","tenant":"firm","scopes":[permission],"expires_unix_ms":now()*1000+30_000}))})
            },
            ||async {assert_ne!(scenario,2,"revoked identity requested assertion");Ok(assertion(&signing))},
            ).await
        };
        let calling = async {
            let mut stream = TcpStream::connect(carrier_address).await.unwrap();
            let call = AdapterChatRequest {
                schema_version: 1,
                actor: "runtime".into(),
                scope: scope.clone(),
                request: request.clone(),
            };
            let bytes = rig_core::serde_json::to_vec(&call).unwrap();
            stream.write_all(&carrier.token).await.unwrap();
            stream.write_u32(bytes.len() as u32).await.unwrap();
            stream.write_all(&bytes).await.unwrap();
            let size = stream.read_u32().await.unwrap() as usize;
            assert!(size <= 1024 * 1024);
            let mut bytes = vec![0; size];
            stream.read_exact(&mut bytes).await.unwrap();
            if bytes.len() > 1024 * 1024 {
                panic!("oversized Vault fixture reply");
            }
            rig_core::serde_json::from_slice::<ChatReply>(&bytes).unwrap()
        };
        let (served, result) = tokio::join!(serving, calling);
        served.unwrap();
        if scenario == 2 {
            assert!(matches!(
                result,
                ChatReply::Rejected {
                    code: ModelError::Denied
                }
            ));
        } else {
            let ChatReply::Completed { result } = result else {
                panic!("configured model did not complete");
            };
            assert_eq!(result.text, "approved");
            assert_eq!(result.usage.output_tokens, Some(2));
            for credential in fixture_credentials {
                assert!(
                    !rig_core::serde_json::to_string(&result)
                        .unwrap()
                        .contains(credential)
                );
            }
        }
    }
    server.await.unwrap();
}
