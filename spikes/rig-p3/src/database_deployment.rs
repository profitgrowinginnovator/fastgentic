//! Schema-3 process bootstrap for actual signed infrastructure. This module is
//! compiled into the external native adapter, never the host/kernel or WASM.
use super::*;
use fastgentic_kernel::artifact::{TrustRoot, TrustRoots};
use fastgentic_rig_p3_probe::database::{
    Bindings,
    signed::{Definition, SignedReads},
};
use fastgentic_value_secrets::{
    VaultTransit, configuration,
    key_route::{KeyPermission, KeyRoute, SignedKeyBinding},
    records,
    workload::{JwtLogin, ProjectedAssertion},
};
use rig_core::serde_json;
use rustls_pki_types::{CertificateDer, pem::PemObject};
use std::{collections::BTreeMap, io::Read};

#[derive(Deserialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
pub(super) struct Configuration {
    reads: Definition,
    roots: BTreeMap<String, Root>,
    config_key: String,
    key: Key,
    workload: Workload,
}
#[derive(Deserialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
struct Root {
    public_key_hex: String,
    valid_until_unix_ms: u64,
    revoked: bool,
}
#[derive(Deserialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
struct Key {
    endpoint: String,
    key_id: String,
    key_version: u32,
    ca_pem: PathBuf,
    artifact: PathBuf,
    release: PathBuf,
    binding: SignedKeyBinding,
}
#[derive(Deserialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
struct Workload {
    root: PathBuf,
    relative: PathBuf,
    mount: String,
    role: String,
    max_lease_seconds: u32,
}

struct State {
    carrier: Binding,
    reads: SignedReads,
    configuration: configuration::StoreBinding,
    secrets: records::StoreBinding,
    config_grant: RuntimeConfigGrant,
    model_grant: Grant,
    secret_grant: RuntimeGrant,
    decryption: fastgentic_value_secrets::Grant,
    key: VaultTransit,
    login: JwtLogin,
    assertion: ProjectedAssertion,
    endpoints: EndpointRegistry,
    schemas: fastgentic_rig_p3_probe::structured::Registry,
    tools: Option<super::ConfiguredTools>,
    config_key: String,
}
fn artifact(path: &Path, bound: u64) -> std::io::Result<Vec<u8>> {
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::other(
            "expected regular infrastructure artifact",
        ));
    }
    let mut bytes = Vec::new();
    file.take(bound + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > bound {
        return Err(std::io::Error::other(
            "infrastructure artifact exceeds byte budget",
        ));
    }
    Ok(bytes)
}
pub(super) async fn run(mut deployment: Deployment) -> Result<(), Box<dyn std::error::Error>> {
    if deployment.local_development
        || !deployment.listen.ip().is_loopback()
        || deployment.profile_config.is_some()
        || deployment.credential_file.is_some()
        || deployment.local_secret_project.is_some()
    {
        return Err("schema 3 requires signed infrastructure; inline credential/local-development backends are forbidden".into());
    }
    let config = deployment
        .database_backend
        .take()
        .ok_or("schema 3 requires database_backend")?;
    config.reads.validate()?;
    let (profile, _) = configured_profile(&mut deployment)?;
    profile.validate()?;
    let implemented = [
        Capability::Chat,
        Capability::Structured,
        Capability::Stream,
        Capability::Embeddings,
        Capability::Tools,
        Capability::Continuations,
    ]
    .into();
    if deployment.capabilities.is_empty()
        || !deployment.capabilities.is_subset(&implemented)
        || !deployment.capabilities.is_subset(&profile.capabilities)
    {
        return Err(
            "signed database deployment supports only permitted configured model capabilities"
                .into(),
        );
    }
    if deployment.capabilities.contains(&Capability::Embeddings) {
        profile.embedding_identity()?;
    }
    let schemas = fastgentic_rig_p3_probe::structured::Registry::new(std::mem::take(
        &mut deployment.structured_schemas,
    ))?;
    if deployment.capabilities.contains(&Capability::Structured) && schemas.is_empty() {
        return Err("structured database deployment requires installed schemas".into());
    }
    let tools = super::configured_tools(&mut deployment)?;
    if (deployment.capabilities.contains(&Capability::Tools)
        || deployment.capabilities.contains(&Capability::Continuations))
        && tools.is_none()
    {
        return Err(
            "tool deployment requires installed tools and private continuation custody".into(),
        );
    }
    if config.reads.actor != deployment.actor
        || config.reads.scope != profile.scope
        || config.reads.handles != deployment.secret_handles
        || config.reads.profiles.len() != 1
        || config.reads.profiles.get(&config.config_key) != Some(&profile.name)
        || config.reads.timeout_ms > profile.timeout_ms
        || config.roots.is_empty()
        || config.roots.len() > 16
        || config.key.binding.scope != profile.scope
        || config.key.binding.keys.len() != 1
        || config.key.binding.operations != [KeyPermission::Inspect, KeyPermission::Unwrap].into()
        || config
            .key
            .binding
            .keys
            .get(&config.key.key_id)
            .is_none_or(|key| {
                key.max_version != config.key.key_version || key.names != deployment.secret_handles
            })
    {
        return Err("database, key, profile and carrier authority/budgets disagree".into());
    }
    let roots: TrustRoots = config
        .roots
        .into_iter()
        .map(|(id, root)| {
            fastgentic_provider_contracts::identifier(&id)?;
            Ok((
                id,
                TrustRoot::from_hex(&root.public_key_hex, root.valid_until_unix_ms, root.revoked)?,
            ))
        })
        .collect::<Result<_, Box<dyn std::error::Error>>>()?;
    let endpoints = configured_endpoints(&mut deployment, &profile)?;
    let endpoint = endpoints.select(&profile)?.clone();
    let token: [u8; 64] = private_file(&deployment.token_file, 64)?
        .try_into()
        .map_err(|_| "invalid carrier token length")?;
    if !token.iter().all(u8::is_ascii_hexdigit) {
        return Err("invalid carrier token encoding".into());
    }
    let ca = artifact(&config.key.ca_pem, 65536)?;
    let key = VaultTransit::new(
        &config.key.endpoint,
        &config.key.key_id,
        config.key.key_version,
        Some(&ca),
        false,
    )?;
    let route = KeyRoute::from_signed_provider(
        roots.clone(),
        artifact(&config.key.artifact, 32 << 20)?,
        artifact(&config.key.release, 65536)?,
        config.key.binding,
        CertificateDer::from_pem_slice(&ca)?.as_ref().to_vec(),
    )
    .await?;
    let key = key.with_key_route(route);
    let reads = SignedReads::load(roots, config.reads.clone()).await?;
    let configuration = configuration::StoreBinding::new(profile.scope.clone())?;
    let secrets = records::StoreBinding::with_schema_version(
        profile.scope.clone(),
        records::CachePolicy::default(),
        config.reads.database_schema_version,
    )?;
    let config_grant = RuntimeConfigGrant {
        scope: profile.scope.clone(),
        allowed_keys: [config.config_key.clone()].into(),
    };
    let model_grant = Grant {
        actor: deployment.actor.clone(),
        scope: profile.scope.clone(),
        profiles: [profile.name.clone()].into(),
        capabilities: deployment.capabilities,
        secret_handles: deployment.secret_handles.clone(),
    };
    let secret_grant = RuntimeGrant {
        actor: deployment.actor.clone(),
        scope: profile.scope.clone(),
        handles: deployment.secret_handles.clone(),
    };
    let decryption = fastgentic_value_secrets::Grant {
        actor: deployment.actor,
        scope: profile.scope.clone(),
        names: deployment.secret_handles,
        operations: [fastgentic_value_secrets::Operation::Decrypt].into(),
    };
    let login = JwtLogin::new(
        &config.workload.mount,
        &config.workload.role,
        config.workload.max_lease_seconds,
    )?;
    let assertion = ProjectedAssertion::new(&config.workload.root, &config.workload.relative)?;
    let state = Arc::new(State {
        carrier: Binding {
            profile,
            grant: model_grant.clone(),
            endpoint,
            token,
        },
        reads,
        configuration,
        secrets,
        config_grant,
        model_grant,
        secret_grant,
        decryption,
        key,
        login,
        assertion,
        endpoints,
        schemas,
        tools,
        config_key: config.config_key,
    });
    let listener = tokio::net::TcpListener::bind(deployment.listen).await?;
    println!(
        "{}",
        serde_json::json!({"schema_version":1,"ready":true,"backend":"signed-database","address":listener.local_addr()?,"pid":std::process::id()})
    );
    let shutdown = tokio::signal::ctrl_c();
    tokio::pin!(shutdown);
    let mut tasks = tokio::task::JoinSet::new();
    loop {
        while tasks.try_join_next().is_some() {}
        if tasks.len() >= 16 {
            tokio::select! {_=&mut shutdown=>break,_=tasks.join_next()=>continue}
        }
        let stream = tokio::select! {_=&mut shutdown=>break,result=listener.accept()=>result?.0};
        let state = state.clone();
        tasks.spawn(async move {
            let bindings = Bindings {
                configuration: &state.configuration,
                secrets: &state.secrets,
                config_grant: &state.config_grant,
                model_grant: &state.model_grant,
                secret_grant: &state.secret_grant,
                decryption_grant: &state.decryption,
                actor: &state.model_grant.actor,
                key_provider: &state.key,
                workload_login: &state.login,
                endpoints: &state.endpoints,
                lookup_timeout_ms: state.carrier.profile.timeout_ms,
            };
            let operations = fastgentic_rig_p3_probe::native_service::Operations {
                schemas: &state.schemas,
                tools: state
                    .tools
                    .as_ref()
                    .map(|tools| (&tools.registry, &tools.continuations)),
            };
            if bindings
                .serve_one_operations(
                    stream,
                    &state.carrier,
                    (&state.config_key, &operations),
                    |request| state.reads.sql(request),
                    |request| state.reads.authenticate(request),
                    || async { state.assertion.read() },
                )
                .await
                .is_err()
            {
                eprintln!(
                    "{}",
                    serde_json::json!({"event":"model-connection-failed","code":"unavailable"})
                );
            }
        });
    }
    tasks.abort_all();
    while tasks.join_next().await.is_some() {}
    Ok(())
}
