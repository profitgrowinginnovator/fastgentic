use fastgentic_kernel::{
    Kernel, Limits, Principal,
    artifact::{TrustRoot, TrustRoots},
    contracts::StepResult,
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
};
use tokio_util::sync::CancellationToken;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Deployment {
    trust_roots: BTreeMap<String, Root>,
    identities: BTreeMap<String, Identity>,
    routes: BTreeMap<String, Route>,
    execution_store: Option<StoreConfig>,
    execution_limits: Option<ExecutionLimits>,
    resource_policy: Option<fastgentic_kernel::resources::ResourcePolicy>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExecutionLimits {
    fuel: u64,
    deadline_ms: u64,
    dispatch_depth: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoreConfig {
    route: String,
    contract: String,
    identity: String,
    policy_ref: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Root {
    public_key: String,
    valid_until_unix_ms: u64,
    revoked: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    tenant: String,
    actor: String,
    scopes: BTreeSet<String>,
    authorization: Option<Authorization>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Authorization {
    route: String,
    contract: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantDecision {
    contract_version: u32,
    tenant: String,
    actor: String,
    scopes: BTreeSet<String>,
    expires_unix_ms: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchivedRelease {
    component: PathBuf,
    release: PathBuf,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Route {
    #[serde(default)]
    infrastructure: bool,
    #[serde(default)]
    provider_transport: Option<fastgentic_kernel::ProviderTransport>,
    #[serde(default)]
    retained: Vec<ArchivedRelease>,
    #[serde(default)]
    files: Vec<fastgentic_kernel::FileGrant>,
    component: PathBuf,
    release: PathBuf,
}
fn read(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    std::fs::File::open(path)
        .map_err(|_| "cannot open operator file")?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read operator file")?;
    if bytes.len() as u64 > limit {
        return Err("operator file exceeds limit".into());
    }
    Ok(bytes)
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
async fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 1 || args.get(1).is_some_and(|v| v == "--help") {
        println!(
            "fastgentic-host run DEPLOYMENT.json IDENTITY ROUTE CONTRACT INPUT.json\nfastgentic-host resume DEPLOYMENT.json IDENTITY EXECUTION_ID\nfastgentic-host deliver DEPLOYMENT.json IDENTITY EXECUTION_ID REVISION SUBSCRIPTION EVENT_ID PAYLOAD.json\nfastgentic-host cancel DEPLOYMENT.json IDENTITY EXECUTION_ID REVISION\nOffline deployment configuration is trusted operator input. Authenticate identities before handing requests to this local CLI."
        );
        return Ok(());
    }
    if !matches!(
        (args[1].as_str(), args.len()),
        ("run", 7) | ("resume", 5) | ("deliver", 9) | ("cancel", 6)
    ) {
        return Err("invalid command; use --help".into());
    }
    let path = Path::new(&args[2]);
    let deployment: Deployment =
        serde_json::from_slice(&read(path, 1_048_576)?).map_err(|_| "invalid deployment")?;
    if deployment.trust_roots.len() > 64
        || deployment.identities.len() > 256
        || deployment.routes.len() > 64
    {
        return Err("deployment exceeds limits".into());
    }
    let identity = deployment
        .identities
        .get(&args[3])
        .ok_or("unknown authenticated identity")?;
    let mut roots = TrustRoots::new();
    for (name, root) in deployment.trust_roots {
        roots.insert(
            name,
            TrustRoot::from_hex(&root.public_key, root.valid_until_unix_ms, root.revoked)
                .map_err(|e| e.to_string())?,
        );
    }
    let mut limits = Limits::default();
    if let Some(execution) = deployment.execution_limits {
        limits.timeout = std::time::Duration::from_millis(execution.deadline_ms);
        limits.fuel = execution.fuel;
        limits.depth = execution.dispatch_depth;
    }
    let mut policy = deployment.resource_policy.unwrap_or_else(|| {
        fastgentic_kernel::resources::ResourcePolicy::local(limits.memory, limits.calls)
    });
    policy.infrastructure_routes.extend(
        deployment
            .routes
            .iter()
            .filter(|(_, r)| r.infrastructure)
            .map(|(name, _)| name.clone()),
    );
    if let Some(binding) = &deployment.execution_store {
        policy.infrastructure_routes.insert(binding.route.clone());
    }
    let kernel = Kernel::with_policy(roots, limits, policy)
        .map_err(|e| format!("engine initialization failed: {e}"))?;
    let base = path.parent().unwrap_or(Path::new("."));
    for identity in deployment.identities.values() {
        if let Some(binding) = &identity.authorization
            && !deployment
                .routes
                .get(&binding.route)
                .is_some_and(|route| route.infrastructure)
        {
            return Err("identity verifier requires a signed infrastructure route".into());
        }
    }
    for (name, mut route) in deployment.routes {
        if route.retained.len() > 16 || (!route.retained.is_empty() && !route.files.is_empty()) {
            return Err("invalid retained application list".into());
        }
        if route.provider_transport.is_some()
            && (!route.infrastructure || !route.retained.is_empty())
        {
            return Err("provider transport requires a current infrastructure route".into());
        }
        for archived in route.retained {
            kernel
                .register(
                    name.clone(),
                    read(&base.join(archived.component), 32 * 1024 * 1024)?,
                    read(&base.join(archived.release), 65536)?,
                )
                .await
                .map_err(|e| e.to_string())?;
        }
        for file in &mut route.files {
            file.path = base.join(&file.path);
        }
        kernel
            .register_with_transport(
                name,
                read(&base.join(route.component), 32 * 1024 * 1024)?,
                read(&base.join(route.release), 65_536)?,
                route.files,
                route.provider_transport,
            )
            .await
            .map_err(|e| e.to_string())?;
    }
    let (principal, actor_expiry) = authenticate(&kernel, identity).await?;
    let (store, service_expiry) = if let Some(config) = deployment.execution_store {
        let service = deployment
            .identities
            .get(&config.identity)
            .ok_or("missing execution store identity")?;
        let (principal, expiry) = authenticate(&kernel, service).await?;
        (Some((config, principal)), expiry)
    } else {
        (None, None)
    };
    let command = execute(&args, store, &kernel, principal);
    if let Some(expiry) = actor_expiry.into_iter().chain(service_expiry).min() {
        tokio::time::timeout_at(expiry, command)
            .await
            .map_err(|_| "identity grant expired")?
    } else {
        command.await
    }
}
async fn authenticate(
    kernel: &Kernel,
    identity: &Identity,
) -> Result<(Principal, Option<tokio::time::Instant>), String> {
    let mut principal = Principal {
        tenant: identity.tenant.clone(),
        actor: identity.actor.clone(),
        scopes: identity.scopes.clone(),
    };
    let Some(auth) = &identity.authorization else {
        return Ok((principal, None));
    };
    let verifier = Principal {
        tenant: principal.tenant.clone(),
        actor: principal.actor.clone(),
        scopes: [format!("invoke:{}", auth.route), "identity:validate".into()].into(),
    };
    let request =
        serde_json::to_vec(&serde_json::json!({"op":"authorize","scopes":principal.scopes}))
            .map_err(|_| "bad scope request")?;
    let reply = kernel
        .invoke(
            verifier,
            auth.route.clone(),
            auth.contract.clone(),
            "identity-check".into(),
            request,
            CancellationToken::new(),
        )
        .await;
    let StepResult::Completed(bytes) = reply else {
        return Err("identity verification denied".into());
    };
    let grant: GrantDecision =
        serde_json::from_slice(&bytes).map_err(|_| "incompatible identity response")?;
    if grant.contract_version != 1
        || grant.tenant != principal.tenant
        || grant.actor != principal.actor
        || !grant.scopes.is_subset(&principal.scopes)
    {
        return Err("invalid identity grant".into());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "invalid clock")?
        .as_millis();
    let ttl = u128::from(grant.expires_unix_ms)
        .checked_sub(now)
        .filter(|n| *n > 0)
        .ok_or("identity grant expired")?;
    principal.scopes = grant.scopes;
    Ok((
        principal,
        Some(
            tokio::time::Instant::now()
                .checked_add(std::time::Duration::from_millis(ttl as u64))
                .ok_or("invalid identity expiry")?,
        ),
    ))
}
async fn execute(
    args: &[String],
    store: Option<(StoreConfig, Principal)>,
    kernel: &Kernel,
    principal: Principal,
) -> Result<(), String> {
    if let Some((config, service)) = store {
        let binding = fastgentic_kernel::ExecutionStoreBinding {
            route: config.route,
            contract: config.contract,
            principal: service,
        };
        if binding.principal.tenant != principal.tenant {
            return Err("execution store tenant mismatch".into());
        }
        kernel
            .require_ready_store(&binding)
            .await
            .map_err(|e| format!("store activation failed {e:?}"))?;
        if args[1] == "cancel" {
            let revision = args[5].parse::<u64>().map_err(|_| "invalid revision")?;
            let record = kernel
                .cancel_execution(&binding, &principal, args[4].clone(), revision)
                .await
                .map_err(|e| format!("cancel failed {e:?}"))?;
            println!(
                "{}",
                serde_json::json!({"execution":record.id,"status":record.status,"revision":record.revision})
            );
            return Ok(());
        }
        if args[1] == "deliver" {
            let revision = args[5].parse::<u64>().map_err(|_| "invalid revision")?;
            let payload = String::from_utf8(read(Path::new(&args[8]), 12_000)?)
                .map_err(|_| "invalid event payload")?;
            let record = kernel
                .deliver_event(
                    &binding,
                    &principal,
                    args[4].clone(),
                    revision,
                    args[6].clone(),
                    args[7].clone(),
                    payload,
                )
                .await
                .map_err(|e| format!("event delivery failed {e:?}"))?;
            println!(
                "{}",
                serde_json::json!({"execution":record.id, "status":record.status,"revision":record.revision})
            );
            return Ok(());
        }
        let worker = format!(
            "local-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| "invalid clock")?
                .as_nanos()
        );
        let id = if args[1] == "resume" {
            args[4].clone()
        } else {
            let input = String::from_utf8(read(Path::new(&args[6]), 12000)?)
                .map_err(|_| "invalid input")?;
            let record = kernel
                .start_execution(
                    &binding,
                    &principal,
                    worker.clone(),
                    args[4].clone(),
                    args[5].clone(),
                    input,
                    config.policy_ref,
                )
                .await
                .map_err(|e| format!("create failed {e:?}"))?;
            eprintln!("execution {}", record.id);
            record.id
        };
        let state = kernel
            .drive_step(&binding, principal, id, worker, CancellationToken::new())
            .await
            .map_err(|e| format!("step failed {e:?}"))?;
        println!(
            "{}",
            serde_json::json!({"execution":state.id,"status":state.status,"revision":state.revision,"subscription":state.subscription,"output_json":state.output_json,"failure":state.failure})
        );
        return Ok(());
    }
    if args[1] != "run" {
        return Err("operation requires an execution store".into());
    }
    let result = kernel
        .invoke(
            principal,
            args[4].clone(),
            args[5].clone(),
            format!(
                "local-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|_| "invalid clock")?
                    .as_nanos()
            ),
            read(Path::new(&args[6]), 65_536)?,
            CancellationToken::new(),
        )
        .await;
    match result {
        StepResult::Completed(bytes) => println!(
            "{}",
            String::from_utf8(bytes).map_err(|_| "invalid UTF-8 output")?
        ),
        StepResult::Failed(error) => {
            return Err(serde_json::to_string(&error).map_err(|_| "encoding error")?);
        }
        other => println!(
            "{}",
            serde_json::to_string(&other).map_err(|_| "encoding error")?
        ),
    }
    Ok(())
}
