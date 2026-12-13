//! Local qualification process. Not a packaged production secret backend.
use fastgentic_local_values::{LocalSecrets, config::LocalConfiguration};
use fastgentic_provider_contracts::model::{Capability, Grant, ModelError, Profile, Provider};
use fastgentic_provider_contracts::value_secrets::RuntimeGrant;
use fastgentic_provider_contracts::{Resolution, RuntimeConfigGrant, Scope};
use fastgentic_rig_p3_probe::{
    native::Endpoint,
    native_service::{
        Binding, EndpointRegistry, Operations, RegisteredEndpoint, serve_one_registered_operations,
    },
};
use rig_core::serde::Deserialize;
#[cfg(feature = "signed-database")]
#[path = "../database_deployment.rs"]
mod database_deployment;
#[cfg(unix)]
use std::io::Read;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

#[derive(Deserialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
struct Deployment {
    schema_version: u32,
    local_development: bool,
    #[serde(default)]
    structured_schemas: std::collections::BTreeMap<String, rig_core::serde_json::Value>,
    #[serde(default)]
    tool_definitions: std::collections::BTreeMap<String, ToolDefinitionConfiguration>,
    continuation_directory: Option<PathBuf>,
    #[cfg(feature = "signed-database")]
    database_backend: Option<database_deployment::Configuration>,
    profile: Option<Profile>,
    profile_config: Option<ProfileConfiguration>,
    actor: String,
    capabilities: BTreeSet<Capability>,
    secret_handles: BTreeSet<String>,
    endpoint_url: Option<String>,
    allowed_authorities: Option<BTreeSet<String>>,
    endpoint_bindings: Option<Vec<EndpointConfiguration>>,
    token_file: PathBuf,
    credential_file: Option<PathBuf>,
    local_secret_project: Option<PathBuf>,
    listen: std::net::SocketAddr,
}
#[derive(Deserialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
struct ToolDefinitionConfiguration {
    description: String,
    parameters: rig_core::serde_json::Value,
}
struct ConfiguredTools {
    registry: fastgentic_rig_p3_probe::tools::Registry,
    continuations: fastgentic_rig_p3_probe::continuations::Store,
}
fn configured_tools(
    deployment: &mut Deployment,
) -> Result<Option<ConfiguredTools>, Box<dyn std::error::Error>> {
    let definitions = std::mem::take(&mut deployment.tool_definitions);
    match (definitions.is_empty(),deployment.continuation_directory.take()) {
        (true,None)=>Ok(None),
        (false,Some(path))=>{
            if !BTreeSet::from([Capability::Tools,Capability::Continuations]).is_subset(&deployment.capabilities){return Err("tool definitions require tools and continuations permissions".into());}
            let registry=fastgentic_rig_p3_probe::tools::Registry::new(definitions.into_iter().map(|(name,definition)|(name,(definition.description,definition.parameters))).collect())?;
            let continuations=fastgentic_rig_p3_probe::continuations::Store::open(&path)?;
            Ok(Some(ConfiguredTools{registry,continuations}))
        },
        _=>Err("tool operations require both installed definitions and a private continuation directory".into()),
    }
}
#[derive(Deserialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
struct ProfileConfiguration {
    project_root: PathBuf,
    scope: Scope,
    key: String,
}
#[derive(Deserialize)]
#[serde(crate = "rig_core::serde", deny_unknown_fields)]
struct EndpointConfiguration {
    name: String,
    url: String,
    allowed_authorities: BTreeSet<String>,
    provider: Provider,
    secret_handles: BTreeSet<String>,
    allow_anonymous: bool,
    #[serde(default)]
    allow_loopback_http: bool,
}
fn configured_endpoints(
    deployment: &mut Deployment,
    profile: &Profile,
) -> Result<EndpointRegistry, Box<dyn std::error::Error>> {
    match (deployment.schema_version, deployment.endpoint_url.take(),deployment.allowed_authorities.take(),deployment.endpoint_bindings.take()) {
        (1,Some(url),Some(allowed),None)=>Ok(EndpointRegistry::new(vec![Endpoint::new(&profile.endpoint_binding,&url,&allowed,true)?])?),
        (2|3,None,None,Some(bindings)) if !bindings.is_empty() && bindings.len()<=16=> {
            let endpoints=bindings.into_iter().map(|binding| RegisteredEndpoint::new(
                Endpoint::new(&binding.name,&binding.url,&binding.allowed_authorities,deployment.local_development||binding.allow_loopback_http)?,
                binding.provider,binding.secret_handles,binding.allow_anonymous,
            )).collect::<Result<_,ModelError>>()?;
            Ok(EndpointRegistry::with_bindings(endpoints)?)
        }
        _=>Err("use schema 1 for a legacy single endpoint or schema 2/3 with explicit provider/credential policies for endpoint_bindings".into()),
    }
}
struct ConfiguredProfile {
    store: LocalConfiguration,
    grant: RuntimeConfigGrant,
    key: String,
}
impl ConfiguredProfile {
    fn resolve(&self) -> Result<Profile, ModelError> {
        let Resolution::Value { value, .. } = self
            .store
            .resolve(&self.grant, &self.key)
            .map_err(|_| ModelError::InvalidProfile)?
        else {
            return Err(ModelError::InvalidProfile);
        };
        let profile: Profile =
            rig_core::serde_json::from_value(value).map_err(|_| ModelError::InvalidProfile)?;
        if profile.scope != self.grant.scope {
            return Err(ModelError::InvalidProfile);
        }
        profile.validate()?;
        Ok(profile)
    }
}
type SelectedProfile = (Profile, Option<Arc<ConfiguredProfile>>);

fn configured_profile(
    deployment: &mut Deployment,
) -> Result<SelectedProfile, Box<dyn std::error::Error>> {
    match (deployment.profile.take(), deployment.profile_config.take()) {
        (Some(profile), None) => Ok((profile, None)),
        (None, Some(binding)) => {
            let configuration = Arc::new(ConfiguredProfile {
                store: LocalConfiguration::open_development(
                    &binding.project_root,
                    binding.scope.clone(),
                )?,
                grant: RuntimeConfigGrant {
                    scope: binding.scope,
                    allowed_keys: [binding.key.clone()].into(),
                },
                key: binding.key,
            });
            let profile = configuration
                .resolve()
                .map_err(|_| "configured model profile is invalid, missing or removed")?;
            Ok((profile, Some(configuration)))
        }
        _ => Err("select exactly one inline profile or scoped profile_config".into()),
    }
}
#[cfg(unix)]
fn private_file(path: &Path, bound: usize) -> std::io::Result<Vec<u8>> {
    let before = std::fs::symlink_metadata(path)?;
    if !before.is_file() || before.len() > bound as u64 {
        return Err(std::io::Error::other("invalid private file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if before.permissions().mode() & 0o077 != 0 {
            return Err(std::io::Error::other("private file permissions required"));
        }
    }
    let file = std::fs::File::open(path)?;
    let opened = file.metadata()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if before.dev() != opened.dev()
            || before.ino() != opened.ino()
            || opened.mode() & 0o077 != 0
        {
            return Err(std::io::Error::other("private file changed during open"));
        }
    }
    let mut bytes = Vec::new();
    file.take(bound as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > bound {
        return Err(std::io::Error::other(
            "private file exceeds its byte budget",
        ));
    }
    Ok(bytes)
}
#[cfg(not(unix))]
fn private_file(_path: &Path, _bound: usize) -> std::io::Result<Vec<u8>> {
    Err(std::io::Error::other(
        "private file ACL qualification is required on this platform",
    ))
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let config = arguments.next().ok_or("supply private deployment JSON")?;
    if arguments.next().is_some() {
        return Err("supply exactly one private deployment JSON".into());
    }
    let mut deployment: Deployment =
        rig_core::serde_json::from_slice(&private_file(Path::new(&config), 65536)?)
            .map_err(|_| "invalid private adapter deployment")?;
    #[cfg(feature = "signed-database")]
    if deployment.schema_version == 3 {
        return database_deployment::run(deployment).await;
    }
    #[cfg(feature = "signed-database")]
    if deployment.database_backend.is_some() {
        return Err("database_backend requires deployment schema 3".into());
    }
    if !matches!(deployment.schema_version, 1 | 2)
        || !deployment.local_development
        || !deployment.listen.ip().is_loopback()
    {
        return Err("adapter prototype requires explicit local development on loopback".into());
    }
    let (profile, configuration) = configured_profile(&mut deployment)?;
    profile.validate()?;
    fastgentic_provider_contracts::identifier(&deployment.actor)?;
    let token: [u8; 64] = private_file(&deployment.token_file, 64)?
        .try_into()
        .map_err(|_| "invalid service token length")?;
    if !token.iter().all(u8::is_ascii_hexdigit) {
        return Err("invalid service token encoding".into());
    }
    let schemas = Arc::new(fastgentic_rig_p3_probe::structured::Registry::new(
        std::mem::take(&mut deployment.structured_schemas),
    )?);
    let tools = Arc::new(configured_tools(&mut deployment)?);
    let endpoints = Arc::new(configured_endpoints(&mut deployment, &profile)?);
    let endpoint = endpoints.select(&profile)?.clone();
    let original_secret = profile.secret_reference.clone();
    let credential_file = deployment.credential_file;
    if credential_file.is_some() && deployment.local_secret_project.is_some() {
        return Err("select exactly one native credential binding".into());
    }
    let local_secrets = deployment
        .local_secret_project
        .as_ref()
        .map(|path| LocalSecrets::open_development(path, profile.scope.clone()))
        .transpose()?
        .map(Arc::new);
    let binding = Arc::new(Binding {
        grant: Grant {
            actor: deployment.actor,
            scope: profile.scope.clone(),
            profiles: [profile.name.clone()].into(),
            capabilities: deployment.capabilities,
            secret_handles: deployment.secret_handles,
        },
        profile,
        endpoint,
        token,
    });
    let listener = tokio::net::TcpListener::bind(deployment.listen).await?;
    println!(
        "{}",
        rig_core::serde_json::json!({"schema_version":1,"ready":true,"address":listener.local_addr()?,"pid":std::process::id()})
    );
    let mut tasks = tokio::task::JoinSet::new();
    loop {
        while tasks.try_join_next().is_some() {}
        if tasks.len() >= 16 {
            tasks.join_next().await;
            continue;
        }
        let (stream, _) =
            tokio::time::timeout(Duration::from_secs(3600), listener.accept()).await??;
        let binding = binding.clone();
        let endpoints = endpoints.clone();
        let schemas = schemas.clone();
        let tools = tools.clone();
        let credential_file = credential_file.clone();
        let local_secrets = local_secrets.clone();
        let configuration = configuration.clone();
        let original_secret = original_secret.clone();
        tasks.spawn(async move {
            // The service owns scoped identity. The model key is opened only
            // after native authorization, never copied into WASM bindings.
            let operations = Operations {
                schemas: &schemas,
                tools: tools
                    .as_ref()
                    .as_ref()
                    .map(|tools| (&tools.registry, &tools.continuations)),
            };
            let _ = serve_one_registered_operations(
                stream,
                &binding,
                &endpoints,
                &operations,
                || {
                    std::future::ready({
                        configuration
                            .as_ref()
                            .map_or_else(|| Ok(binding.profile.clone()), |config| config.resolve())
                    })
                },
                |reference| {
                    std::future::ready((|| {
                        use fastgentic_provider_contracts::model::ModelError;
                        if reference.scope != binding.profile.scope {
                            return Err(ModelError::Denied);
                        }
                        if let Some(store) = local_secrets.as_ref() {
                            let grant = RuntimeGrant {
                                actor: binding.grant.actor.clone(),
                                scope: binding.grant.scope.clone(),
                                handles: binding.grant.secret_handles.clone(),
                            };
                            return store
                                .resolve(&grant, &binding.grant.actor, &reference.name)
                                .map(|value| value.into_inner())
                                .map_err(|_| ModelError::Unavailable);
                        }
                        if original_secret.as_ref() != Some(&reference) {
                            return Err(ModelError::Denied);
                        }
                        let path = credential_file.as_ref().ok_or(ModelError::Unavailable)?;
                        String::from_utf8(
                            private_file(path, 4096).map_err(|_| ModelError::Unavailable)?,
                        )
                        .map_err(|_| ModelError::Unavailable)
                    })())
                },
            )
            .await;
        });
    }
}
