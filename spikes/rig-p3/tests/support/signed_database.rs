//! Real signed worker/carrier -> native Rig -> signed SQL/OIDC/key providers.
//! Only the external model HTTP protocol is controlled; infrastructure is real.
use super::*;
use fastgentic_contracts::execution::{Request as ExecutionRequest, Response as ExecutionResponse};
use fastgentic_kernel::{
    ExecutionStoreBinding, FileGrant, Kernel, Limits, Principal,
    artifact::{self, Manifest, SignedRelease, TrustRoot, TrustRoots},
    contracts::{ABI, StepResult},
};
use fastgentic_provider_contracts::{
    config_admin,
    value_secrets::{AdminGrant, AdminOperation},
};
use fastgentic_rig_p3_probe::database::signed::{Definition, Mount, ProviderFiles, SignedReads};
use fastgentic_value_secrets::key_route::{KeyBinding, KeyPermission, KeyRoute, SignedKeyBinding};
use rustls::pki_types::{CertificateDer, pem::PemObject};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

#[path = "../../../../crates/value-secrets/tests/support/postgres.rs"]
pub mod postgres;

const EXP: u64 = 4102444800000;
const ACTOR: &str = "native-model-runtime";
const FIRST: &str = "fictional-model-credential-one";
const SECOND: &str = "fictional-model-credential-two";

fn write(path: &Path, bytes: &[u8]) {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
}
fn private_directory(parent: &Path, name: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = parent.join(name);
    std::fs::create_dir(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    path
}
fn roots(key: &Ed25519KeyPair) -> TrustRoots {
    [(
        "fixture".into(),
        TrustRoot::from_hex(&hex::encode(key.public_key().as_ref()), EXP, false).unwrap(),
    )]
    .into()
}
fn release(
    key: &Ed25519KeyPair,
    tenant: &str,
    route: &str,
    contract: &str,
    wasm: &[u8],
    grants: BTreeSet<String>,
) -> Vec<u8> {
    let manifest = rig_core::serde_json::to_string(&Manifest {
        schema: 1,
        abi: ABI.into(),
        sha256: artifact::digest(wasm),
        tenant: tenant.into(),
        capability: route.into(),
        contract: contract.into(),
        max_grants: grants,
        valid_until_unix_ms: EXP,
    })
    .unwrap();
    rig_core::serde_json::to_vec(&SignedRelease {
        key_id: "fixture".into(),
        signature: hex::encode(key.sign(manifest.as_bytes()).as_ref()),
        manifest,
    })
    .unwrap()
}
async fn register(
    kernel: &Kernel,
    key: &Ed25519KeyPair,
    tenant: &str,
    route: (&str, &str),
    wasm: Vec<u8>,
    mounts: Vec<FileGrant>,
    grants: BTreeSet<String>,
) {
    let signed = release(key, tenant, route.0, route.1, &wasm, grants);
    kernel
        .register_scoped(route.0.into(), wasm, signed, mounts)
        .await
        .unwrap();
}
async fn sql(kernel: &Kernel, tenant: &str, grants: &BTreeSet<String>, request: Value) -> Value {
    match kernel
        .invoke(
            Principal {
                actor: "operator".into(),
                tenant: tenant.into(),
                scopes: grants.clone(),
            },
            "sql".into(),
            "local.sql@1".into(),
            "fixture-bootstrap".into(),
            rig_core::serde_json::to_vec(&request).unwrap(),
            Default::default(),
        )
        .await
    {
        StepResult::Completed(bytes) => rig_core::serde_json::from_slice(&bytes).unwrap(),
        other => panic!("real signed SQL fixture failed: {other:?}"),
    }
}
async fn post(vault: &Vault, token: &str, path: &str, body: Value) -> Value {
    let response = vault
        .client
        .post(format!("{}/v1/{path}", vault.base))
        .header("X-Vault-Token", token)
        .json(&body)
        .send()
        .await
        .unwrap();
    assert!(
        response.status().is_success(),
        "OIDC fixture setup rejected"
    );
    let bytes = response.bytes().await.unwrap();
    if bytes.is_empty() {
        Value::Null
    } else {
        rig_core::serde_json::from_slice(&bytes).unwrap()
    }
}
async fn identity_binding(vault: &Vault, scope: &Scope, path: &Path) -> Zeroizing<String> {
    vault
        .admin("identity/oidc/config", json!({"issuer":vault.base}))
        .await;
    vault
        .admin(
            "identity/oidc/key/model-runtime",
            json!({"allowed_client_ids":"*","algorithm":"EdDSA"}),
        )
        .await;
    let permissions = [
        identity::permission(scope, "model-key").unwrap(),
        model::permission(scope, "model.review", "review").unwrap(),
    ];
    let template = json!({"tenant":scope.tenant,"actor":ACTOR,"grants":permissions}).to_string();
    vault
        .admin(
            "identity/oidc/role/model-runtime",
            json!({"key":"model-runtime","ttl":"600s","template":template}),
        )
        .await;
    vault.admin("sys/policies/acl/model-identity",json!({"policy":"path \"identity/oidc/token/model-runtime\" { capabilities=[\"read\"] }\npath \"identity/oidc/introspect\" { capabilities=[\"update\"] }\npath \"auth/token/lookup-self\" { capabilities=[\"read\"] }"})).await;
    vault
        .admin("sys/auth/model-userpass", json!({"type":"userpass"}))
        .await;
    let mut random = Zeroizing::new([0; 32]);
    SystemRandom::new().fill(&mut *random).unwrap();
    let password = Zeroizing::new(hex::encode(*random));
    vault.admin("auth/model-userpass/users/runtime",json!({"password":password.as_str(),"token_policies":"model-identity","token_ttl":"600s"})).await;
    let login = post(
        vault,
        "",
        "auth/model-userpass/login/runtime",
        json!({"password":password.as_str()}),
    )
    .await;
    let session = Zeroizing::new(login["auth"]["client_token"].as_str().unwrap().to_owned());
    let role: Value = vault
        .client
        .get(format!(
            "{}/v1/identity/oidc/role/model-runtime",
            vault.base
        ))
        .header("X-Vault-Token", vault.root.as_str())
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let issued: Value = vault
        .client
        .get(format!(
            "{}/v1/identity/oidc/token/model-runtime",
            vault.base
        ))
        .header("X-Vault-Token", session.as_str())
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let jwt = Zeroizing::new(issued["data"]["token"].as_str().unwrap().to_owned());
    write(&path.join("session"), session.as_bytes());
    write(&path.join("id-token"), jwt.as_bytes());
    write(
        &path.join("ca.der"),
        CertificateDer::from_pem_slice(&vault.ca).unwrap().as_ref(),
    );
    write(&path.join("config.json"),json!({"endpoint":vault.base.trim_start_matches("https://"),"server_name":"localhost","issuer":format!("{}/v1/identity/oidc",vault.base),"audience":role["data"]["client_id"],"subject":login["auth"]["entity_id"],"actor":ACTOR,"tenant":scope.tenant,"max_grants":permissions}).to_string().as_bytes());
    session
}

async fn refresh_identity(vault: &Vault, path: &Path) -> Zeroizing<String> {
    use std::io::Write;
    let mut random = Zeroizing::new([0; 32]);
    SystemRandom::new().fill(&mut *random).unwrap();
    let password = Zeroizing::new(hex::encode(*random));
    vault.admin("auth/model-userpass/users/runtime",json!({"password":password.as_str(),"token_policies":"model-identity","token_ttl":"600s"})).await;
    let login = post(
        vault,
        "",
        "auth/model-userpass/login/runtime",
        json!({"password":password.as_str()}),
    )
    .await;
    let session = Zeroizing::new(login["auth"]["client_token"].as_str().unwrap().to_owned());
    let binding: Value =
        rig_core::serde_json::from_slice(&std::fs::read(path.join("config.json")).unwrap())
            .unwrap();
    assert_eq!(login["auth"]["entity_id"], binding["subject"]);
    let issued: Value = vault
        .client
        .get(format!(
            "{}/v1/identity/oidc/token/model-runtime",
            vault.base
        ))
        .header("X-Vault-Token", session.as_str())
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let jwt = Zeroizing::new(issued["data"]["token"].as_str().unwrap().to_owned());
    for (name, value) in [
        ("session", session.as_bytes()),
        ("id-token", jwt.as_bytes()),
    ] {
        let mut next = tempfile::NamedTempFile::new_in(path).unwrap();
        next.write_all(value).unwrap();
        next.persist(path.join(name)).unwrap();
    }
    session
}
async fn start_adapter(path: &Path) -> (tokio::process::Child, tokio::task::JoinHandle<Vec<u8>>) {
    use tokio::io::{AsyncBufReadExt, BufReader};
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_rig-adapter"))
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let logs = tokio::spawn(async move {
        let mut retained = Vec::new();
        let mut buffer = [0; 1024];
        loop {
            let read = stderr.read(&mut buffer).await.unwrap();
            if read == 0 {
                break;
            }
            let remaining = 32768usize.saturating_sub(retained.len());
            retained.extend_from_slice(&buffer[..read.min(remaining)]);
        }
        retained
    });
    let mut output = BufReader::new(child.stdout.take().unwrap()).take(4097);
    let mut line = String::new();
    let bytes = tokio::time::timeout(Duration::from_secs(240), output.read_line(&mut line))
        .await
        .unwrap()
        .unwrap();
    assert!(
        bytes > 0 && bytes <= 4096,
        "native adapter did not return bounded readiness"
    );
    let ready: Value = rig_core::serde_json::from_str(&line).unwrap();
    assert_eq!(ready["ready"], true);
    assert_eq!(ready["backend"], "signed-database");
    assert_eq!(ready["pid"], child.id().unwrap());
    let configuration: Value =
        rig_core::serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(ready["address"], configuration["listen"]);
    (child, logs)
}

#[tokio::test]
#[ignore = "requires real TLS Vault, task-owned TLS PostgreSQL and actual signed P3 worker/carrier/SQL/identity/key/journal artifacts"]
async fn actual_signed_worker_database_identity_key_and_rig_rotate_without_replaying_effects() {
    tokio::time::timeout(Duration::from_secs(600), exercise(Mode::Chat))
        .await
        .expect("complete signed model database qualification deadline");
}
#[tokio::test]
#[ignore = "requires real TLS Vault, task-owned TLS PostgreSQL and actual signed P3 worker/carrier/SQL/identity/key/journal artifacts"]
async fn actual_signed_structured_database_profile_and_credential_rotation() {
    tokio::time::timeout(Duration::from_secs(600), exercise(Mode::Structured))
        .await
        .expect("complete signed structured database qualification deadline");
}
#[tokio::test]
#[ignore = "requires real TLS Vault, task-owned TLS PostgreSQL and actual signed P3 worker/carrier/SQL/identity/key/journal artifacts"]
async fn actual_signed_stream_database_profile_rotation_and_revocation() {
    tokio::time::timeout(Duration::from_secs(600), exercise(Mode::AnonymousStream))
        .await
        .expect("complete signed stream database qualification deadline");
}
#[tokio::test]
#[ignore = "requires real TLS Vault, task-owned TLS PostgreSQL and actual signed P3 worker/carrier/SQL/identity/key/journal artifacts"]
async fn actual_signed_embeddings_database_profile_and_credential_rotation() {
    tokio::time::timeout(Duration::from_secs(600), exercise(Mode::Embeddings))
        .await
        .expect("complete signed embedding database qualification deadline");
}
#[tokio::test]
#[ignore = "requires real TLS Vault, task-owned TLS PostgreSQL and actual signed P3 worker/carrier/SQL/identity/key/journal artifacts"]
async fn actual_signed_credentialed_stream_database_rotation_and_revocation() {
    tokio::time::timeout(Duration::from_secs(600), exercise(Mode::CredentialedStream))
        .await
        .expect("complete signed credentialed stream database qualification deadline");
}
#[derive(Clone, Copy)]
enum Mode {
    Chat,
    Structured,
    AnonymousStream,
    CredentialedStream,
    Embeddings,
    Tools,
}
#[tokio::test]
#[ignore = "requires real TLS Vault, task-owned TLS PostgreSQL and actual signed P3 worker/carrier/SQL/identity/key/journal artifacts"]
async fn actual_signed_tools_database_rotation_continuation_and_revocation() {
    tokio::time::timeout(Duration::from_secs(600), exercise(Mode::Tools))
        .await
        .expect("complete signed tool database qualification deadline");
}
fn tool_definitions() -> std::collections::BTreeMap<String, (String, Value)> {
    [("lookup-policy".into(),("Read the authorized policy citation".into(),json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"],"additionalProperties":false})))].into()
}
fn embedding_settings() -> fastgentic_provider_contracts::model::EmbeddingSettings {
    use fastgentic_provider_contracts::model::{EmbeddingPreprocessing, EmbeddingSettings};
    EmbeddingSettings {
        revision: "fixture-r1".into(),
        dimensions: 3,
        preprocessing: EmbeddingPreprocessing::Utf8L2V1,
    }
}
async fn model_response(
    stream: &mut TcpStream,
    model: &str,
    content: String,
    streamed: bool,
    embedded: bool,
    tool_state: Option<bool>,
) {
    let (content_type, body) = if let Some(continued) = tool_state {
        let message = if continued {
            json!({"role":"assistant","content":content})
        } else {
            json!({"role":"assistant","content":null,"tool_calls":[{"id":"database-call","type":"function","function":{"name":"lookup-policy","arguments":r#"{"id":"fixture-policy"}"#},"opaque_stamp":"database-private-provider-opaque"}]})
        };
        ("application/json",json!({"id":"database-tools","object":"chat.completion","created":1,"model":model,"choices":[{"index":0,"message":message,"finish_reason":if continued{"stop"}else{"tool_calls"}}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string())
    } else if embedded {
        ("application/json", json!({"model":model,"data":[{"index":0,"embedding":[1.,0.,0.]}],"usage":{"prompt_tokens":3,"total_tokens":3}}).to_string())
    } else if streamed {
        let body=[
            json!({"id":"database-stream","object":"chat.completion.chunk","created":1,"model":model,"choices":[{"index":0,"delta":{"role":"assistant","content":content},"finish_reason":null}]}),
            json!({"id":"database-stream","object":"chat.completion.chunk","created":1,"model":model,"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}),
            json!({"id":"database-stream","object":"chat.completion.chunk","created":1,"model":model,"choices":[],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}),
        ].into_iter().map(|chunk|format!("data: {chunk}\n\n")).collect::<String>()+"data: [DONE]\n\n";
        ("text/event-stream", body)
    } else {
        ("application/json",json!({"id":"database-model","object":"chat.completion","created":1,"model":model,"choices":[{"index":0,"message":{"role":"assistant","content":content},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}).to_string())
    };
    stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
}
fn stream_text(output: &Value) -> String {
    output["result"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|event| event["payload"]["text"].as_str())
        .collect()
}
fn approval_schema() -> Value {
    json!({"type":"object","properties":{"decision":{"type":"string"}},"required":["decision"],"additionalProperties":false})
}
fn model_input(
    structured: bool,
    streamed: bool,
    prompt: &str,
    embedding_model: Option<&str>,
    tool_mode: bool,
) -> Value {
    let mut request =
        json!({"schema_version":1,"profile":"review","prompt":prompt,"max_output_tokens":64});
    if structured {
        request["operation"] = "structured".into();
        request["schema_binding"] = "approval".into();
    }
    if streamed {
        request["operation"] = "stream".into();
    }
    if let Some(model) = embedding_model {
        request = json!({"schema_version":1,"operation":"embed","profile":"review","identity":{"schema_version":1,"provider":"openai-compatible","model":model,"settings":embedding_settings()},"inputs":[prompt]});
    }
    if tool_mode {
        request = json!({"schema_version":1,"operation":"tools","profile":"review","prompt":prompt,"max_output_tokens":64,"tools":["lookup-policy"],"continuation":null,"results":[]});
    }
    json!({"test":"provider-contract","route":"model","request":request})
}
async fn exercise(mode: Mode) {
    let structured = matches!(mode, Mode::Structured);
    let streamed = matches!(mode, Mode::AnonymousStream | Mode::CredentialedStream);
    let embedded = matches!(mode, Mode::Embeddings);
    let credentialed_stream = matches!(mode, Mode::CredentialedStream);
    let tool_mode = matches!(mode, Mode::Tools);
    let capability = if tool_mode {
        Capability::Tools
    } else if embedded {
        Capability::Embeddings
    } else if streamed {
        Capability::Stream
    } else if structured {
        Capability::Structured
    } else {
        Capability::Chat
    };
    let schemas = fastgentic_rig_p3_probe::structured::Registry::new(if structured {
        [("approval".into(), approval_schema())].into()
    } else {
        Default::default()
    })
    .unwrap();

    let vault = Vault::start().await;
    let workload_key = configure_workload(&vault).await;
    vault.admin("transit/keys/envelope/rotate", json!({})).await;
    let private = tempfile::tempdir().unwrap();
    let continuation_directory = private_directory(private.path(), "continuations");
    let tools = if tool_mode {
        Some(fastgentic_rig_p3_probe::tools::Registry::new(tool_definitions()).unwrap())
    } else {
        None
    };
    let continuations = if tool_mode {
        Some(fastgentic_rig_p3_probe::continuations::Store::open(&continuation_directory).unwrap())
    } else {
        None
    };
    let operations = fastgentic_rig_p3_probe::native_service::Operations {
        schemas: &schemas,
        tools: tools.as_ref().zip(continuations.as_ref()),
    };
    let daemon_reference = std::sync::Mutex::new(None::<Value>);
    let identity_path = private_directory(private.path(), "identity");
    let scope = Scope {
        project: "fixture".into(),
        environment: "production".into(),
        application: "review".into(),
        tenant: "firm".into(),
    };
    let session = identity_binding(&vault, &scope, &identity_path).await;
    let signing = Ed25519KeyPair::from_seed_unchecked(&[71; 32]).unwrap();
    let base = records::StoreBinding::new(scope.clone()).unwrap();
    let configuration = configuration::StoreBinding::new(scope.clone()).unwrap();
    let pg = postgres::Postgres::with_configuration(&base, Some(&configuration), &scope.tenant);
    let runtime_sql = private_directory(private.path(), "sql");
    for name in ["password", "ca.der", "config.json"] {
        let bytes = Zeroizing::new(std::fs::read(pg.path().join(name)).unwrap());
        write(&runtime_sql.join(name), &bytes);
    }
    let sql_wasm = std::fs::read(
        std::env::var_os("FASTGENTIC_SQL_POSTGRES_WASM")
            .expect("actual PostgreSQL P3 artifact required"),
    )
    .unwrap();
    let mut admin_scopes: BTreeSet<String> = [
        "invoke:sql",
        "fs:sql",
        "sql:migrate:1",
        "sql:migrate:2",
        "tcp:connect:127.0.0.1:49370",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    admin_scopes.extend(
        records::StoreBinding::statement_names()
            .iter()
            .map(|name| format!("sql:{name}")),
    );
    admin_scopes.extend(
        configuration::StoreBinding::statement_names()
            .iter()
            .map(|name| format!("sql:{name}")),
    );
    let admin_kernel = Kernel::new(
        roots(&signing),
        Limits {
            timeout: Duration::from_secs(60),
            fuel: 600_000_000,
            memory: 64 << 20,
            ..Limits::default()
        },
    )
    .unwrap();
    register(
        &admin_kernel,
        &signing,
        &scope.tenant,
        ("sql", "local.sql@1"),
        sql_wasm.clone(),
        vec![FileGrant {
            scope: "fs:sql".into(),
            path: pg.path().into(),
            guest_path: "/binding".into(),
            read_only: true,
        }],
        admin_scopes.clone(),
    )
    .await;
    sql(
        &admin_kernel,
        &scope.tenant,
        &admin_scopes,
        records::StoreBinding::migration(),
    )
    .await;
    let encryption = fastgentic_value_secrets::Grant {
        actor: "operator".into(),
        scope: scope.clone(),
        names: ["model-key".into()].into(),
        operations: [Operation::Encrypt, Operation::Rewrap].into(),
    };
    let admin = AdminGrant {
        actor: "operator".into(),
        scope: scope.clone(),
        names: ["model-key".into()].into(),
        operations: [
            AdminOperation::Add,
            AdminOperation::Update,
            AdminOperation::Remove,
        ]
        .into(),
    };
    let metadata = Metadata {
        schema_version: 1,
        scope: scope.clone(),
        name: "model-key".into(),
        version: 1,
        state: State::Present,
    };
    let old = VaultTransit::new(&vault.base, "envelope", 1, Some(&vault.ca), false).unwrap();
    let current = VaultTransit::new(&vault.base, "envelope", 2, Some(&vault.ca), false).unwrap();
    let first = old
        .seal(&encryption, "operator", metadata.clone(), FIRST, || {
            Ok(Zeroizing::new(vault.root.to_string()))
        })
        .await
        .unwrap();
    sql(
        &admin_kernel,
        &scope.tenant,
        &admin_scopes,
        base.add(&admin, "operator", &first).unwrap(),
    )
    .await;
    let rewrapped = current
        .rewrap(&encryption, "operator", &metadata, &first, || {
            Ok(Zeroizing::new(vault.root.to_string()))
        })
        .await
        .unwrap();
    sql(
        &admin_kernel,
        &scope.tenant,
        &admin_scopes,
        base.rewrap(&encryption, "operator", 1, &rewrapped).unwrap(),
    )
    .await;
    sql(
        &admin_kernel,
        &scope.tenant,
        &admin_scopes,
        configuration::StoreBinding::migration(1, 2).unwrap(),
    )
    .await;
    let secrets = records::StoreBinding::with_schema_version(
        scope.clone(),
        records::CachePolicy::default(),
        2,
    )
    .unwrap();
    let model_http = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let model_address = model_http.local_addr().unwrap();
    let profile = Profile {
        schema_version: 1,
        name: "review".into(),
        scope: scope.clone(),
        provider: Provider::OpenaiCompatible,
        model: "database-model-one".into(),
        endpoint_binding: "approved".into(),
        secret_reference: if streamed && !credentialed_stream {
            None
        } else {
            Some(SecretReference {
                scope: scope.clone(),
                name: "model-key".into(),
            })
        },
        embedding: if embedded {
            Some(embedding_settings())
        } else {
            None
        },
        capabilities: if tool_mode {
            [Capability::Tools, Capability::Continuations].into()
        } else {
            [capability].into()
        },
        max_output_tokens: 128,
        timeout_ms: 10_000,
    };
    let layer = ConfigScope::TenantApplication {
        project: scope.project.clone(),
        environment: scope.environment.clone(),
        application: scope.application.clone(),
        tenant: scope.tenant.clone(),
    };
    let config_admin = config_admin::Grant {
        actor: "operator".into(),
        scope: layer.clone(),
        keys: ["model.review".into()].into(),
        operations: [
            config_admin::Operation::Add,
            config_admin::Operation::Update,
        ]
        .into(),
    };
    let mutation = config_admin::Mutation {
        schema_version: 1,
        scope: layer.clone(),
        key: "model.review".into(),
        expected_version: None,
        change: config_admin::Change::Add {
            value: rig_core::serde_json::to_value(&profile).unwrap(),
        },
    };
    let (record, request) = configuration
        .change(&config_admin, "operator", &mutation, None, 2)
        .unwrap();
    configuration::StoreBinding::changed(
        &record,
        &sql(&admin_kernel, &scope.tenant, &admin_scopes, request).await,
    )
    .unwrap();

    let sql_artifact = private.path().join("sql.wasm");
    write(&sql_artifact, &sql_wasm);
    let sql_release = private.path().join("sql.release.json");
    let sql_scopes: BTreeSet<String> = [
        "invoke:sql",
        "fs:sql",
        "sql:values_get",
        "sql:values_revision",
        "sql:configuration_get",
        "tcp:connect:127.0.0.1:49370",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    write(
        &sql_release,
        &release(
            &signing,
            &scope.tenant,
            "sql",
            "local.sql@1",
            &sql_wasm,
            sql_scopes,
        ),
    );
    let identity_wasm = std::fs::read(
        std::env::var_os("FASTGENTIC_IDENTITY_WASM").expect("actual identity P3 artifact required"),
    )
    .unwrap();
    let identity_artifact = private.path().join("identity.wasm");
    write(&identity_artifact, &identity_wasm);
    let identity_release = private.path().join("identity.release.json");
    let vault_address: std::net::SocketAddr =
        vault.base.trim_start_matches("https://").parse().unwrap();
    let mut identity_scopes: BTreeSet<String> =
        ["invoke:identity", "fs:identity", "identity:validate"]
            .into_iter()
            .map(str::to_owned)
            .collect();
    identity_scopes.insert(format!("tcp:connect:{vault_address}"));
    identity_scopes.insert(identity::permission(&scope, "model-key").unwrap());
    identity_scopes.insert(model::permission(&scope, "model.review", "review").unwrap());
    write(
        &identity_release,
        &release(
            &signing,
            &scope.tenant,
            "identity",
            "local.identity@1",
            &identity_wasm,
            identity_scopes,
        ),
    );
    let definition = Definition {
        schema_version: 1,
        database_schema_version: 2,
        actor: ACTOR.into(),
        scope: scope.clone(),
        handles: ["model-key".into()].into(),
        profiles: [("model.review".into(), "review".into())].into(),
        timeout_ms: 10_000,
        sql: ProviderFiles {
            artifact: sql_artifact,
            release: sql_release,
            mounts: vec![Mount {
                path: runtime_sql,
                guest_path: "/binding".into(),
                read_only: true,
            }],
            connect: ["127.0.0.1:49370".parse().unwrap()].into(),
        },
        identity: ProviderFiles {
            artifact: identity_artifact,
            release: identity_release,
            mounts: vec![Mount {
                path: identity_path,
                guest_path: "/binding".into(),
                read_only: true,
            }],
            connect: [vault_address].into(),
        },
    };
    let reads = SignedReads::load(roots(&signing), definition.clone())
        .await
        .unwrap();
    let key_wasm = std::fs::read(
        std::env::var_os("FASTGENTIC_ENVELOPE_KEY_WASM")
            .expect("actual envelope-key P3 artifact required"),
    )
    .unwrap();
    let key_scopes: BTreeSet<String> = [
        "invoke:envelope-key",
        "fs:envelope-key",
        "envelope-key:inspect",
        "envelope-key:unwrap",
        "envelope-key:key:envelope",
        "envelope-key:record:model-key",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain([format!("tcp:connect:{vault_address}")])
    .collect();
    let key_release = release(
        &signing,
        &scope.tenant,
        "envelope-key",
        "fastgentic.envelope-key@1",
        &key_wasm,
        key_scopes,
    );
    let key_binding = SignedKeyBinding {
        schema_version: 1,
        actor: "native-model-keys".into(),
        scope: scope.clone(),
        endpoint: vault_address,
        server_name: "localhost".into(),
        keys: [(
            "envelope".into(),
            KeyBinding {
                transit_name: "envelope".into(),
                max_version: 2,
                names: ["model-key".into()].into(),
            },
        )]
        .into(),
        operations: [KeyPermission::Inspect, KeyPermission::Unwrap].into(),
    };
    let key_artifact = private.path().join("key.wasm");
    write(&key_artifact, &key_wasm);
    let key_release_path = private.path().join("key.release.json");
    write(&key_release_path, &key_release);
    let vault_ca_path = private.path().join("vault-ca.pem");
    write(&vault_ca_path, &vault.ca);
    let key_route = KeyRoute::from_signed_provider(
        roots(&signing),
        key_wasm,
        key_release,
        key_binding.clone(),
        CertificateDer::from_pem_slice(&vault.ca)
            .unwrap()
            .as_ref()
            .to_vec(),
    )
    .await
    .unwrap();
    let key = current.with_key_route(key_route);
    let config_grant = RuntimeConfigGrant {
        scope: scope.clone(),
        allowed_keys: ["model.review".into()].into(),
    };
    let model_grant = Grant {
        actor: ACTOR.into(),
        scope: scope.clone(),
        profiles: ["review".into()].into(),
        capabilities: if tool_mode {
            [Capability::Tools, Capability::Continuations].into()
        } else {
            [capability].into()
        },
        secret_handles: ["model-key".into()].into(),
    };
    let secret_grant = RuntimeGrant {
        actor: ACTOR.into(),
        scope: scope.clone(),
        handles: ["model-key".into()].into(),
    };
    let decrypt = fastgentic_value_secrets::Grant {
        actor: ACTOR.into(),
        scope: scope.clone(),
        names: ["model-key".into()].into(),
        operations: [Operation::Decrypt].into(),
    };
    let login = JwtLogin::new("workload", "model-runtime", 30).unwrap();
    let endpoints = EndpointRegistry::with_bindings(vec![
        RegisteredEndpoint::new(
            Endpoint::new(
                "approved",
                &format!("http://{model_address}/v1"),
                &[format!("http://{model_address}")].into(),
                true,
            )
            .unwrap(),
            Provider::OpenaiCompatible,
            ["model-key".into()].into(),
            streamed && !credentialed_stream,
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
        actor: ACTOR,
        key_provider: &key,
        workload_login: &login,
        endpoints: &endpoints,
        lookup_timeout_ms: 10_000,
    };
    let gateway = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let gateway_address = gateway.local_addr().unwrap();
    let mut random = [0; 32];
    SystemRandom::new().fill(&mut random).unwrap();
    let token: [u8; 64] = hex::encode(random).as_bytes().try_into().unwrap();
    let carrier = Binding {
        profile: profile.clone(),
        grant: model_grant.clone(),
        endpoint: Endpoint::new(
            "approved",
            &format!("http://{model_address}/v1"),
            &[format!("http://{model_address}")].into(),
            true,
        )
        .unwrap(),
        token,
    };
    let bridge = private_directory(private.path(), "bridge");
    write(&bridge.join("token"), &token);
    write(&bridge.join("config.json"),json!({"schema_version":1,"actor":ACTOR,"scope":scope,"profiles":["review"],"schemas":if structured {json!(["approval"])}else{json!([])},"tools":if tool_mode {json!(["lookup-policy"])}else{json!([])},"endpoint":gateway_address}).to_string().as_bytes());
    let model_kernel = Kernel::new(
        roots(&signing),
        Limits {
            timeout: Duration::from_secs(30),
            fuel: 600_000_000,
            memory: 64 << 20,
            ..Limits::default()
        },
    )
    .unwrap();
    let guests = PathBuf::from(
        std::env::var_os("FASTGENTIC_MODEL_GUESTS")
            .expect("actual P3 model and worker directory required"),
    );
    let mut allowed: BTreeSet<String> = [
        "invoke:worker",
        "invoke:model",
        "fs:model",
        "model:chat",
        "model:profile:review",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain([format!("tcp:connect:{gateway_address}")])
    .collect();
    if embedded {
        allowed.remove("model:chat");
        allowed.insert("model:embeddings".into());
    }
    if tool_mode {
        allowed.remove("model:chat");
        allowed.extend([
            "model:tools".into(),
            "model:continuations".into(),
            "model:tool:lookup-policy".into(),
        ]);
    }
    if streamed {
        allowed.remove("model:chat");
        allowed.insert("model:stream".into());
    }
    if structured {
        allowed.remove("model:chat");
        allowed.insert("model:structured".into());
        allowed.insert("model:schema:approval".into());
    }
    register(
        &model_kernel,
        &signing,
        &scope.tenant,
        ("model", "local.model@1"),
        std::fs::read(guests.join("fastgentic-model-adapter-provider.wasm")).unwrap(),
        vec![FileGrant {
            scope: "fs:model".into(),
            path: bridge,
            guest_path: "/binding".into(),
            read_only: true,
        }],
        allowed.clone(),
    )
    .await;
    register(
        &model_kernel,
        &signing,
        &scope.tenant,
        ("worker", "fixture.worker@1"),
        std::fs::read(guests.join("kernel-fixture.wasm")).unwrap(),
        vec![],
        allowed.clone(),
    )
    .await;
    let journal = private_directory(private.path(), "journal");
    let store_grants: BTreeSet<String> = [
        "invoke:execution-store",
        "fs:execution-store",
        "execution-store.manage",
        "execution.reconcile",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    register(
        &model_kernel,
        &signing,
        &scope.tenant,
        ("execution-store", "local.execution-store@1"),
        std::fs::read(
            std::env::var_os("FASTGENTIC_CONFIG_STORE_WASM")
                .expect("actual signed SQLite journal artifact required"),
        )
        .unwrap(),
        vec![FileGrant {
            scope: "fs:execution-store".into(),
            path: journal.clone(),
            guest_path: "/data".into(),
            read_only: false,
        }],
        store_grants.clone(),
    )
    .await;
    let store = ExecutionStoreBinding {
        route: "execution-store".into(),
        contract: "local.execution-store@1".into(),
        principal: Principal {
            actor: "journal-service".into(),
            tenant: scope.tenant.clone(),
            scopes: store_grants,
        },
    };
    let principal = Principal {
        actor: ACTOR.into(),
        tenant: scope.tenant.clone(),
        scopes: allowed,
    };
    let sql_calls = AtomicUsize::new(0);
    let assertions = AtomicUsize::new(0);
    let model_calls = Arc::new(AtomicUsize::new(0));
    let http_calls = model_calls.clone();
    let http = async {
        for (index, credential) in if tool_mode {
            vec![FIRST, SECOND, SECOND]
        } else {
            vec![FIRST, SECOND]
        }
        .into_iter()
        .enumerate()
        {
            let (mut stream, _) =
                tokio::time::timeout(Duration::from_secs(40), model_http.accept())
                    .await
                    .unwrap()
                    .unwrap();
            let mut headers = Vec::new();
            while !headers.ends_with(b"\r\n\r\n") {
                headers.push(stream.read_u8().await.unwrap());
                assert!(headers.len() < 8192);
            }
            let headers = std::str::from_utf8(&headers).unwrap().to_ascii_lowercase();
            if streamed && !credentialed_stream {
                assert!(!headers.contains("authorization:"));
            } else {
                assert!(
                    headers
                        .lines()
                        .any(|line| line == format!("authorization: bearer {credential}")),
                    "real Rig used stale or wrong credential"
                );
            }
            let length = headers
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap()
                .parse::<usize>()
                .unwrap();
            assert!(length < 65536);
            let mut bytes = vec![0; length];
            stream.read_exact(&mut bytes).await.unwrap();
            let body: Value = rig_core::serde_json::from_slice(&bytes).unwrap();
            assert_eq!(
                body["model"],
                if index == 0 {
                    "database-model-one"
                } else {
                    "database-model-two"
                }
            );
            assert!(!std::str::from_utf8(&bytes).unwrap().contains(credential));
            http_calls.fetch_add(1, Ordering::SeqCst);
            model_response(
                &mut stream,
                body["model"].as_str().unwrap(),
                if structured {
                    json!({"decision":format!("approved-{index}")}).to_string()
                } else {
                    format!("approved-{index}")
                },
                streamed,
                embedded,
                tool_mode.then(|| {
                    let messages = body["messages"].as_array().unwrap();
                    let continued = messages.iter().any(|message| message["role"] == "tool");
                    if continued {
                        let prior = messages
                            .iter()
                            .find(|message| message["role"] == "assistant")
                            .unwrap();
                        assert_eq!(
                            prior["tool_calls"][0]["opaque_stamp"],
                            "database-private-provider-opaque"
                        );
                    }
                    continued
                }),
            )
            .await;
        }
    };
    let serving = async {
        for _ in 0..if tool_mode { 4 } else { 3 } {
            let (stream, _) = tokio::time::timeout(Duration::from_secs(40), gateway.accept())
                .await
                .unwrap()
                .unwrap();
            bindings
                .serve_one_operations(
                    stream,
                    &carrier,
                    ("model.review", &operations),
                    |request| {
                        sql_calls.fetch_add(1, Ordering::SeqCst);
                        reads.sql(request)
                    },
                    |request| reads.authenticate(request),
                    || async {
                        assertions.fetch_add(1, Ordering::SeqCst);
                        Ok(assertion(&workload_key))
                    },
                )
                .await
                .unwrap();
        }
    };
    let calling = async {
        for index in 0..3 {
            if index == 1 {
                let next = Metadata {
                    version: 2,
                    ..metadata.clone()
                };
                let replacement =
                    VaultTransit::new(&vault.base, "envelope", 2, Some(&vault.ca), false)
                        .unwrap()
                        .seal(&encryption, "operator", next, SECOND, || {
                            Ok(Zeroizing::new(vault.root.to_string()))
                        })
                        .await
                        .unwrap();
                sql(
                    &admin_kernel,
                    &scope.tenant,
                    &admin_scopes,
                    secrets
                        .change(
                            &admin,
                            "operator",
                            2,
                            1,
                            &replacement.metadata,
                            Some(&replacement),
                        )
                        .unwrap(),
                )
                .await;
                let mut updated = profile.clone();
                updated.model = "database-model-two".into();
                let mutation = config_admin::Mutation {
                    schema_version: 1,
                    scope: layer.clone(),
                    key: "model.review".into(),
                    expected_version: Some(1),
                    change: config_admin::Change::Update {
                        value: rig_core::serde_json::to_value(&updated).unwrap(),
                    },
                };
                let (next, query) = configuration
                    .change(&config_admin, "operator", &mutation, Some(&record), 2)
                    .unwrap();
                configuration::StoreBinding::changed(
                    &next,
                    &sql(&admin_kernel, &scope.tenant, &admin_scopes, query).await,
                )
                .unwrap();
            }
            if index == 2 {
                if credentialed_stream || tool_mode {
                    assert_eq!(
                        assertions.load(Ordering::SeqCst),
                        if tool_mode { 3 } else { 2 },
                        "each credentialed stream must obtain fresh workload authority"
                    );
                }
                let replay = model_kernel
                    .drive_step(
                        &store,
                        principal.clone(),
                        "model-case-0".into(),
                        "replay-check".into(),
                        Default::default(),
                    )
                    .await;
                assert!(
                    matches!(
                        replay,
                        Err(fastgentic_kernel::contracts::ErrorCode::Conflict)
                    ),
                    "completed execution unexpectedly became runnable"
                );
                let ExecutionResponse::Execution(replayed) = model_kernel
                    .store_request(
                        &store,
                        &ExecutionRequest::Get {
                            id: "model-case-0".into(),
                        },
                    )
                    .await
                    .unwrap()
                else {
                    panic!("journal did not retain the completed result");
                };
                if embedded || tool_mode {
                    assert!(replayed.output_json.unwrap().contains("database-model-one"));
                } else {
                    assert!(replayed.output_json.unwrap().contains("approved-0"));
                }

                assert_eq!(
                    model_calls.load(Ordering::SeqCst),
                    if tool_mode { 3 } else { 2 }
                );
                vault
                    .admin("auth/token/revoke", json!({"token":session.as_str()}))
                    .await;
                sql_calls.store(0, Ordering::SeqCst);
                assertions.store(0, Ordering::SeqCst);
            }
            let request = model_input(
                structured,
                streamed,
                "review the synthetic case",
                if embedded {
                    Some(if index == 0 {
                        "database-model-one"
                    } else {
                        "database-model-two"
                    })
                } else {
                    None
                },
                tool_mode,
            )
            .to_string();
            let id = format!("model-case-{index}");
            model_kernel
                .start_execution(
                    &store,
                    &principal,
                    id.clone(),
                    "worker".into(),
                    "fixture.worker@1".into(),
                    request.clone(),
                    "fixture-model-policy@1".into(),
                )
                .await
                .unwrap();
            let row = model_kernel
                .drive_step(
                    &store,
                    principal.clone(),
                    id,
                    "model-driver".into(),
                    Default::default(),
                )
                .await
                .unwrap();
            assert!(
                row.output_json.is_some(),
                "signed model status={:?}, failure={:?}",
                row.status,
                row.failure
            );
            let output: Value = rig_core::serde_json::from_str(
                &row.output_json
                    .expect("real signed model effect produced no output"),
            )
            .unwrap();
            if index == 2 {
                assert_eq!(output["kind"], "rejected");
                assert_eq!(output["code"], "denied");
                assert_eq!(sql_calls.load(Ordering::SeqCst), 0);
                assert_eq!(assertions.load(Ordering::SeqCst), 0);
            } else {
                assert_eq!(
                    output["kind"],
                    if tool_mode { "proposed" } else { "completed" }
                );
                if tool_mode {
                    assert_eq!(output["result"]["proposals"][0]["name"], "lookup-policy");
                } else if embedded {
                    assert_eq!(output["result"]["vectors"], json!([[1., 0., 0.]]));
                } else if streamed {
                    assert_eq!(stream_text(&output), format!("approved-{index}"));
                } else if structured {
                    assert_eq!(
                        output["result"]["value"],
                        json!({"decision":format!("approved-{index}")})
                    );
                } else {
                    assert_eq!(output["result"]["text"], format!("approved-{index}"));
                }
                if streamed {
                    assert_eq!(
                        output["result"]["events"]
                            .as_array()
                            .unwrap()
                            .last()
                            .unwrap()["payload"]["usage"]["output_tokens"],
                        2
                    );
                } else {
                    if embedded {
                        assert_eq!(output["result"]["usage"]["input_tokens"], 3);
                    } else {
                        assert_eq!(output["result"]["usage"]["output_tokens"], 2);
                    }
                }
            }
            if tool_mode && index == 1 {
                let mut request =
                    model_input(false, false, "continue the signed tool fixture", None, true);
                request["request"]["continuation"] = output["result"]["continuation"].clone();
                request["request"]["results"] = json!([{"call_id":"database-call","name":"lookup-policy","output":{"citation":"fixture-policy@1"}}]);
                model_kernel
                    .start_execution(
                        &store,
                        &principal,
                        "tool-continuation".into(),
                        "worker".into(),
                        "fixture.worker@1".into(),
                        request.to_string(),
                        "fixture-model-policy@1".into(),
                    )
                    .await
                    .unwrap();
                let row = model_kernel
                    .drive_step(
                        &store,
                        principal.clone(),
                        "tool-continuation".into(),
                        "model-driver".into(),
                        Default::default(),
                    )
                    .await
                    .unwrap();
                let output: Value =
                    rig_core::serde_json::from_str(&row.output_json.unwrap()).unwrap();
                assert_eq!(output["kind"], "completed");
                *daemon_reference.lock().unwrap() = Some(output["result"]["continuation"].clone());
            }
        }
    };
    tokio::join!(serving, http, calling);
    assert_eq!(
        model_calls.load(Ordering::SeqCst),
        if tool_mode { 3 } else { 2 }
    );
    if streamed && !credentialed_stream {
        assert_eq!(
            assertions.load(Ordering::SeqCst),
            0,
            "anonymous streaming consumed a workload assertion"
        );
    }

    // Transfer the infrastructure directories to the actual native process;
    // the generic host's exclusive-preopen ownership remains intact.
    drop(reads);
    drop(gateway);
    let daemon_session = refresh_identity(&vault, &definition.identity.mounts[0].path).await;
    let assertion_root = private_directory(private.path(), "assertions");
    write(
        &assertion_root.join("assertion.jwt"),
        assertion(&workload_key).as_bytes(),
    );
    let deployment_path = private.path().join("adapter.json");
    let deployment = json!({
        "schema_version":3,"local_development":false,"actor":ACTOR,"profile":profile,
        "capabilities":if tool_mode{json!(["tools","continuations"])}else{json!([capability])},"continuation_directory":if tool_mode{json!(continuation_directory)}else{Value::Null},"tool_definitions":if tool_mode{Value::Object(tool_definitions().into_iter().map(|(name,(description,parameters))|(name,json!({"description":description,"parameters":parameters}))).collect())}else{json!({})},"structured_schemas":if structured {json!({"approval":approval_schema()})}else{json!({})},"secret_handles":["model-key"],"listen":gateway_address,
        "token_file":private.path().join("bridge/token"),
        "endpoint_bindings":[{"name":"approved","url":format!("http://{model_address}/v1"),"allowed_authorities":[format!("http://{model_address}")],"provider":"openai-compatible","secret_handles":["model-key"],"allow_anonymous":streamed && !credentialed_stream,"allow_loopback_http":true}],
        "database_backend":{
            "reads":definition,
            "roots":{"fixture":{"public_key_hex":hex::encode(signing.public_key().as_ref()),"valid_until_unix_ms":EXP,"revoked":false}},
            "config_key":"model.review",
            "key":{"endpoint":vault.base,"key_id":"envelope","key_version":2,"ca_pem":vault_ca_path,"artifact":key_artifact,"release":key_release_path,"binding":key_binding},
            "workload":{"root":assertion_root,"relative":"assertion.jwt","mount":"workload","role":"model-runtime","max_lease_seconds":30}
        }
    });
    write(
        &deployment_path,
        rig_core::serde_json::to_string(&deployment)
            .unwrap()
            .as_bytes(),
    );
    let (mut adapter, logs) = start_adapter(&deployment_path).await;
    let daemon_http = async {
        let (mut stream, _) = tokio::time::timeout(Duration::from_secs(40), model_http.accept())
            .await
            .unwrap()
            .unwrap();
        let mut headers = Vec::new();
        while !headers.ends_with(b"\r\n\r\n") {
            headers.push(stream.read_u8().await.unwrap());
            assert!(headers.len() < 8192);
        }
        let headers = std::str::from_utf8(&headers).unwrap().to_ascii_lowercase();
        if streamed && !credentialed_stream {
            assert!(!headers.contains("authorization:"));
        } else {
            assert!(
                headers
                    .lines()
                    .any(|line| line == format!("authorization: bearer {SECOND}"))
            );
        }
        let length = headers
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .unwrap()
            .parse::<usize>()
            .unwrap();
        assert!(length < 65536);
        let mut body = vec![0; length];
        stream.read_exact(&mut body).await.unwrap();
        assert!(!std::str::from_utf8(&body).unwrap().contains(SECOND));
        let request: Value = rig_core::serde_json::from_slice(&body).unwrap();
        assert_eq!(request["model"], "database-model-two");
        model_calls.fetch_add(1, Ordering::SeqCst);
        model_response(
            &mut stream,
            "database-model-two",
            if structured {
                json!({"decision":"approved-daemon"}).to_string()
            } else {
                "approved-daemon".into()
            },
            streamed,
            embedded,
            tool_mode.then(|| {
                let messages = request["messages"].as_array().unwrap();
                assert!(messages.iter().any(|message| message["role"] == "tool"));
                let prior = messages
                    .iter()
                    .find(|message| message["role"] == "assistant")
                    .unwrap();
                assert_eq!(
                    prior["tool_calls"][0]["opaque_stamp"],
                    "database-private-provider-opaque"
                );
                true
            }),
        )
        .await;
    };
    let daemon_calling = async {
        for (id, expected) in [("daemon-case", "completed"), ("daemon-revoked", "rejected")] {
            if expected == "rejected" {
                vault
                    .admin(
                        "auth/token/revoke",
                        json!({"token":daemon_session.as_str()}),
                    )
                    .await;
                std::fs::remove_file(assertion_root.join("assertion.jwt")).unwrap();
            }
            let mut request = model_input(
                structured,
                streamed,
                "review the synthetic daemon case",
                if embedded {
                    Some("database-model-two")
                } else {
                    None
                },
                tool_mode,
            )
            .to_string();
            if tool_mode {
                let mut value: Value = rig_core::serde_json::from_str(&request).unwrap();
                value["request"]["continuation"] =
                    daemon_reference.lock().unwrap().clone().unwrap();
                request = value.to_string();
            }
            model_kernel
                .start_execution(
                    &store,
                    &principal,
                    id.into(),
                    "worker".into(),
                    "fixture.worker@1".into(),
                    request,
                    "fixture-model-policy@1".into(),
                )
                .await
                .unwrap();
            let row = model_kernel
                .drive_step(
                    &store,
                    principal.clone(),
                    id.into(),
                    "daemon-driver".into(),
                    Default::default(),
                )
                .await
                .unwrap();
            assert!(
                row.output_json.is_some(),
                "standalone signed model status={:?}, failure={:?}",
                row.status,
                row.failure
            );
            let output: Value = rig_core::serde_json::from_str(&row.output_json.unwrap()).unwrap();
            assert_eq!(output["kind"], expected);
            if expected == "completed" {
                if tool_mode {
                    assert_eq!(output["result"]["text"], "approved-daemon");
                } else if embedded {
                    assert_eq!(output["result"]["vectors"], json!([[1., 0., 0.]]));
                } else if streamed {
                    assert_eq!(stream_text(&output), "approved-daemon");
                } else if structured {
                    assert_eq!(
                        output["result"]["value"],
                        json!({"decision":"approved-daemon"})
                    );
                } else {
                    assert_eq!(output["result"]["text"], "approved-daemon");
                }
            } else {
                assert_eq!(output["code"], "denied");
            }
        }
    };
    tokio::join!(daemon_http, daemon_calling);
    adapter.kill().await.unwrap();
    adapter.wait().await.unwrap();
    let logs = logs.await.unwrap();
    for forbidden in [
        FIRST.as_bytes(),
        SECOND.as_bytes(),
        vault.root.as_bytes(),
        session.as_bytes(),
        daemon_session.as_bytes(),
        token.as_slice(),
    ] {
        assert!(
            !logs.windows(forbidden.len()).any(|part| part == forbidden),
            "native adapter diagnostics exposed credentials"
        );
    }
    assert_eq!(
        model_calls.load(Ordering::SeqCst),
        if tool_mode { 4 } else { 3 }
    );
    let removed = Metadata {
        version: 3,
        state: State::Removed,
        ..metadata.clone()
    };
    sql(
        &admin_kernel,
        &scope.tenant,
        &admin_scopes,
        secrets
            .change(&admin, "operator", 3, 2, &removed, None)
            .unwrap(),
    )
    .await;
    pg.verify(4, &[FIRST, SECOND]);
    for entry in std::fs::read_dir(journal).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            let bytes = std::fs::read(entry.path()).unwrap();
            for forbidden in [
                FIRST.as_bytes(),
                SECOND.as_bytes(),
                vault.root.as_bytes(),
                session.as_bytes(),
                daemon_session.as_bytes(),
                token.as_slice(),
            ] {
                assert!(
                    !bytes.windows(forbidden.len()).any(|part| part == forbidden),
                    "native credential reached the durable application journal"
                );
            }
        }
    }
    if streamed && !credentialed_stream {
        println!(
            "actual signed worker/carrier/Rig SSE/PostgreSQL/OIDC and schema-3 process passed; fresh profile rotation, no model credential/workload assertion consumption, durable replay conflict, revocation before SQL, usage and plaintext scans verified"
        );
    } else {
        println!(
            "actual signed worker/carrier -> genuine Rig -> signed PostgreSQL and OIDC -> fresh JWT -> signed Vault key provider passed in both library and actual schema-3 process; profile/value rotation, replay without inference, revocation before SQL/assertion, usage and journal/table/WAL/diagnostic plaintext scans passed"
        );
    }
}
