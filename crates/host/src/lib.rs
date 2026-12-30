mod federated;
pub use federated::{IdentityVerifier, PrincipalKind, Verification, VerifiedPrincipal};
mod events;
pub use events::{EventInvocation, ScheduledAdmission, ScheduledTarget};
mod application_registry;
pub use fastgentic_contracts::conversation::{
    ConversationMessageQuery, ConversationQuery, ConversationTurnInput,
};
pub use fastgentic_contracts::execution_state::{ExecutionStateQuery, ExecutionTransitionsQuery};

use fastgentic_contracts::execution::{Execution, Request, Response, Status};
use fastgentic_contracts::presentation::EventAction;
pub use fastgentic_contracts::presentation::PresentationActionQuery;
use fastgentic_kernel::{
    ExecutionStoreBinding, Kernel, Limits, Principal,
    artifact::{TrustRoot, TrustRoots},
    contracts::StepResult,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
};
use tokio_util::sync::CancellationToken;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Deployment {
    #[serde(default)]
    authorization_required: bool,
    trust_roots: BTreeMap<String, Root>,
    identities: BTreeMap<String, Identity>,
    routes: BTreeMap<String, Route>,
    execution_store: Option<StoreConfig>,
    #[serde(default)]
    execution_stores: BTreeMap<String, StoreConfig>,
    #[serde(default)]
    revocation_file: Option<PathBuf>,
    application_registry: Option<PathBuf>,
    execution_limits: Option<ExecutionLimits>,
    #[serde(default)]
    infrastructure_fuel: BTreeMap<String, u64>,
    resource_policy: Option<fastgentic_kernel::resources::ResourcePolicy>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExecutionLimits {
    fuel: u64,
    deadline_ms: u64,
    dispatch_depth: u32,
}
#[derive(Clone, Deserialize)]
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
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    tenant: String,
    actor: String,
    scopes: BTreeSet<String>,
    authorization: Option<Authorization>,
    #[serde(default)]
    bearer_sha256: Option<String>,
    #[serde(default)]
    expires_unix_ms: Option<u64>,
    #[serde(default)]
    revoked: bool,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Authorization {
    route: String,
    contract: String,
    #[serde(default)]
    accept_oidc_assertion: bool,
}
struct BearerBinding<'a> {
    name: &'a str,
    identity: &'a Identity,
    assertion: Option<&'a str>,
    expiry: Option<tokio::time::Instant>,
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

pub struct PublicCapability {
    pub route: String,
    pub contract: String,
    pub required_scope: Option<String>,
}

/// A bounded set of candidate IDs, never a grant to read them.
#[derive(serde::Serialize)]
pub struct OfferQuery(OfferSource);

#[derive(serde::Serialize)]
enum OfferSource {
    Explicit(Vec<String>),
    Assigned { route: String, subscription: String },
}

impl OfferQuery {
    pub fn parse(value: &Value) -> Option<Self> {
        if let Some(filter) = value.get("executions")?.as_object() {
            if value.as_object()?.len() != 1 || filter.len() != 2 {
                return None;
            }
            let field = |key: &str| {
                let name = filter.get(key)?.as_str()?;
                ((1..=64).contains(&name.len())
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)))
                .then(|| name.to_owned())
            };
            return Some(Self(OfferSource::Assigned {
                route: field("route")?,
                subscription: field("subscription")?,
            }));
        }
        let ids = value.get("executions")?.as_array()?;
        if value.as_object()?.len() != 1 || !(1..=24).contains(&ids.len()) {
            return None;
        }
        let mut candidates = Vec::with_capacity(ids.len());
        for id in ids {
            let id = id.as_str()?;
            if !(1..=160).contains(&id.len())
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                || candidates.iter().any(|seen| seen == id)
            {
                return None;
            }
            candidates.push(id.to_owned());
        }
        Some(Self(OfferSource::Explicit(candidates)))
    }
}

/// An authenticated operation handled by a resident host.
///
/// The operation contains only request data. Identity, artifact and execution
/// authorization remain inside [`ResidentHost`] and are rechecked for every
/// call, including resume and durable-store access.
#[derive(serde::Serialize)]
pub enum HostOperation {
    RecordPage {
        route: String,
        contract: String,
        digest: String,
        after: i64,
    },
    /// Resolve an existing actor-scoped invocation without starting work.
    Lookup {
        route: String,
        contract: String,
        input: Vec<u8>,
        idempotency_key: Option<String>,
    },
    Run {
        route: String,
        contract: String,
        input: Vec<u8>,
        idempotency_key: Option<String>,
    },
    Resume {
        execution: String,
        expected_revision: Option<u64>,
    },
    Status {
        execution: String,
    },
    Presentation {
        execution: String,
    },
    PresentationAction(PresentationActionQuery),
    PresentationOffers(OfferQuery),
    PresentationActions {
        execution: String,
    },
    Conversation(ConversationQuery),
    ConversationMessage(ConversationMessageQuery),
    ConversationTurn {
        query: ConversationTurnInput,
        route: String,
        contract: String,
    },
    ExecutionState {
        execution: String,
        after: Option<u64>,
    },
    ExecutionTransitions {
        execution: String,
        after: Option<String>,
        include_presentation: bool,
    },
    Deliver {
        execution: String,
        revision: u64,
        subscription: String,
        event_id: String,
        payload: String,
    },
    Cancel {
        execution: String,
        revision: u64,
    },
}

fn operation_name(operation: &HostOperation) -> &'static str {
    match operation {
        HostOperation::Run { .. } | HostOperation::Lookup { .. } => "invoke",
        HostOperation::RecordPage { .. } => "record-page",
        HostOperation::Resume { .. } => "resume",
        HostOperation::Status { .. } => "status",
        HostOperation::Presentation { .. } => "presentation",
        HostOperation::PresentationAction(_) => "presentation-action",
        HostOperation::PresentationActions { .. } | HostOperation::PresentationOffers(_) => {
            "presentation-actions"
        }
        HostOperation::Conversation(_) => "conversation",
        HostOperation::ConversationMessage(_) => "conversation-message",
        HostOperation::ConversationTurn { .. } => "conversation-turn",
        HostOperation::ExecutionState { .. } => "execution-state",
        HostOperation::ExecutionTransitions { .. } => "execution-transitions",
        HostOperation::Deliver { .. } => "deliver",
        HostOperation::Cancel { .. } => "cancel",
    }
}

pub fn gateway_access(operation: &HostOperation) -> (&'static str, &str) {
    let target = match operation {
        HostOperation::Run { route, .. }
        | HostOperation::Lookup { route, .. }
        | HostOperation::RecordPage { route, .. }
        | HostOperation::ConversationTurn { route, .. } => route.as_str(),
        _ => "execution",
    };
    (operation_name(operation), target)
}

/// A loaded deployment whose verified components and Wasmtime engine live for
/// the lifetime of the service. Cloning the underlying kernel is unnecessary:
/// callers can share this value behind an `Arc` and dispatch concurrently.
pub struct ResidentHost {
    verifier: Option<Box<dyn IdentityVerifier>>,
    deployment: Deployment,
    kernel: Kernel,
    revocation_file: Option<PathBuf>,
    application_registry: Option<application_registry::Registry>,
}

enum LoadMode<'a> {
    Serve,
    Validate { resident: Option<&'a ResidentHost> },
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

fn drain_diagnostics(
    mut records: tokio::sync::mpsc::Receiver<fastgentic_kernel::Observation>,
    mut output: impl std::io::Write,
) {
    while let Some(record) = records.blocking_recv() {
        if let Ok(line) = serde_json::to_string(&record)
            && writeln!(output, "{line}").is_err()
        {
            break;
        }
    }
}

enum DispatchMode {
    Normal,
    Provider,
}

impl ResidentHost {
    /// Process-local counters for trusted operators. No principal or workflow labels.
    pub async fn runtime_metrics(&self) -> fastgentic_kernel::RuntimeMetrics {
        self.kernel.runtime_metrics().await
    }

    /// Load and verify a deployment once, retaining its Wasmtime engine and
    /// compiled components for subsequent requests.
    pub async fn load(path: &Path) -> Result<Self, String> {
        Self::load_deployment(path, None, LoadMode::Serve, None).await
    }

    /// Load a frozen deployment copy while resolving the registry from its original directory.
    pub async fn load_relocated(path: &Path, registry_base: &Path) -> Result<Self, String> {
        Self::load_deployment(path, Some(registry_base), LoadMode::Serve, None).await
    }

    pub async fn load_governed(
        path: &Path,
        registry_base: Option<&Path>,
        access: std::sync::Arc<dyn fastgentic_kernel::access::AccessPolicy>,
    ) -> Result<Self, String> {
        Self::load_deployment(path, registry_base, LoadMode::Serve, Some(access)).await
    }

    async fn load_deployment(
        path: &Path,
        registry_base: Option<&Path>,
        mode: LoadMode<'_>,
        access: Option<std::sync::Arc<dyn fastgentic_kernel::access::AccessPolicy>>,
    ) -> Result<Self, String> {
        let mut deployment: Deployment =
            serde_json::from_slice(&read(path, 1_048_576)?).map_err(|_| "invalid deployment")?;
        if deployment.trust_roots.len() > 64
            || deployment.identities.len() > 256
            || deployment.routes.len() > 64
        {
            return Err("deployment exceeds limits".into());
        }
        let mut roots = TrustRoots::new();
        for (name, root) in &deployment.trust_roots {
            roots.insert(
                name.clone(),
                TrustRoot::from_hex(&root.public_key, root.valid_until_unix_ms, root.revoked)
                    .map_err(|e| e.to_string())?,
            );
        }
        let mut limits = Limits::default();
        if let Some(execution) = &deployment.execution_limits {
            limits.timeout = std::time::Duration::from_millis(execution.deadline_ms);
            limits.fuel = execution.fuel;
            limits.depth = execution.dispatch_depth;
        }
        let mut policy = deployment.resource_policy.clone().unwrap_or_else(|| {
            fastgentic_kernel::resources::ResourcePolicy::local(limits.memory, limits.calls)
        });
        policy.infrastructure_routes.extend(
            deployment
                .routes
                .iter()
                .filter(|(_, route)| route.infrastructure)
                .map(|(name, _)| name.clone()),
        );
        policy.infrastructure_routes.extend(
            deployment
                .execution_store
                .iter()
                .chain(deployment.execution_stores.values())
                .map(|binding| binding.route.clone()),
        );
        if deployment.infrastructure_fuel.keys().any(|name| {
            !deployment
                .routes
                .get(name)
                .is_some_and(|route| route.infrastructure)
        }) {
            return Err("fuel override requires a declared infrastructure route".into());
        }
        let kernel = Kernel::with_preparation_source(
            roots,
            limits,
            policy,
            deployment.infrastructure_fuel.clone(),
            match mode {
                LoadMode::Serve => None,
                LoadMode::Validate { resident } => resident.map(|host| &host.kernel),
            },
        )
        .map_err(|e| format!("engine initialization failed: {e}"))?;
        if deployment.authorization_required && access.is_none() {
            return Err("authorization profile required".into());
        }
        let kernel = if let Some(policy) = access {
            let mut subjects = BTreeSet::new();
            if deployment
                .identities
                .values()
                .any(|i| i.actor == "@registry" || !subjects.insert((&i.tenant, &i.actor)))
            {
                return Err("ambiguous policy principal".into());
            }
            kernel.governed(policy)
        } else {
            kernel
        };
        // One bounded channel per host. A blocked collector cannot hold up dispatch.
        if let Ok(rate) = std::env::var("FASTGENTIC_DIAGNOSTICS_EVERY")
            && let Ok(every) = rate.parse::<u32>()
            && let Some(records) = kernel.subscribe_diagnostics(128, every)
        {
            let _ = std::thread::Builder::new()
                .name("diagnostics".into())
                .spawn(move || drain_diagnostics(records, std::io::stderr()));
        }
        let base = path.parent().unwrap_or(Path::new("."));
        let revocation_file = deployment
            .revocation_file
            .as_ref()
            .map(|file| relative_operator_file(base, file))
            .transpose()?;
        for identity in deployment.identities.values() {
            if let Some(digest) = &identity.bearer_sha256
                && (digest.len() != 64 || hex::decode(digest).is_err())
            {
                return Err("invalid bearer identity digest".into());
            }
        }
        for identity in deployment.identities.values() {
            if identity
                .authorization
                .as_ref()
                .is_some_and(|binding| binding.accept_oidc_assertion)
                && (identity.bearer_sha256.is_some() || identity.expires_unix_ms.is_some())
            {
                return Err("OIDC assertion bindings cannot provision a static bearer".into());
            }
            if let Some(binding) = &identity.authorization
                && !deployment
                    .routes
                    .get(&binding.route)
                    .is_some_and(|route| route.infrastructure)
            {
                return Err("identity verifier requires a signed infrastructure route".into());
            }
        }
        let registry_directory = deployment
            .application_registry
            .as_deref()
            .map(|directory| relative_operator_file(registry_base.unwrap_or(base), directory))
            .transpose()?;
        let mut baselines = BTreeMap::new();
        for (name, route) in &mut deployment.routes {
            let registry_application = !route.infrastructure
                && route.files.is_empty()
                && route.provider_transport.is_none()
                && !deployment
                    .execution_store
                    .iter()
                    .chain(deployment.execution_stores.values())
                    .any(|config| config.route == *name);
            if matches!(mode, LoadMode::Validate { .. }) && !registry_application {
                continue;
            }
            if route.retained.len() > 16 || (!route.retained.is_empty() && !route.files.is_empty())
            {
                return Err("invalid retained application list".into());
            }
            if route.provider_transport.is_some()
                && (!route.infrastructure || !route.retained.is_empty())
            {
                return Err("provider transport requires a current infrastructure route".into());
            }
            for archived in &route.retained {
                kernel
                    .register(
                        name.clone(),
                        read(&base.join(&archived.component), 32 * 1024 * 1024)?,
                        read(&base.join(&archived.release), 65_536)?,
                    )
                    .await
                    .map_err(|e| e.to_string())?;
            }
            for file in &mut route.files {
                file.path = base.join(&file.path);
            }
            let component = read(&base.join(&route.component), 32 * 1024 * 1024)?;
            let release = read(&base.join(&route.release), 65_536)?;
            if registry_directory.is_some() && registry_application {
                let (baseline, trusted) = kernel
                    .inspect_application_metadata(&component, &release)
                    .await
                    .map_err(|error| error.to_string())?;
                baselines.insert(name.clone(), baseline);
                if !trusted {
                    continue;
                }
            }
            kernel
                .register_with_transport(
                    name.clone(),
                    component,
                    release,
                    std::mem::take(&mut route.files),
                    route.provider_transport.clone(),
                )
                .await
                .map_err(|e| e.to_string())?;
        }
        let application_registry = registry_directory
            .map(|directory| application_registry::Registry::new(directory, baselines));
        if let Some(registry) = &application_registry {
            registry
                .refresh(&kernel, matches!(mode, LoadMode::Serve))
                .await?;
        }
        Ok(Self {
            verifier: None,
            deployment,
            kernel,
            revocation_file,
            application_registry,
        })
    }

    /// Validate an operator candidate using a separate host before committing its index.
    pub async fn validate_application_index(
        deployment: &Path,
        expected_revision: u64,
        candidate: &[u8],
    ) -> Result<u64, String> {
        Self::validate_application_index_with_source(deployment, expected_revision, candidate, None)
            .await
    }

    /// Watch mode can lend verified code to the isolated validator. It must
    /// never validate by mutating the resident registry before disk commit.
    pub async fn validate_application_index_with_source(
        deployment: &Path,
        expected_revision: u64,
        candidate: &[u8],
        source: Option<&Self>,
    ) -> Result<u64, String> {
        let validator = Self::load_deployment(
            deployment,
            None,
            LoadMode::Validate { resident: source },
            None,
        )
        .await?;
        let registry = validator
            .application_registry
            .as_ref()
            .ok_or("deployment has no application registry")?;
        registry
            .validate_update(&validator.kernel, expected_revision, candidate)
            .await
    }

    async fn refresh_applications(&self) {
        if let Some(registry) = &self.application_registry
            && registry.refresh(&self.kernel, true).await.is_err()
        {
            self.kernel
                .report_host_failure("application-registry-update-rejected");
        }
    }

    /// Authenticate and execute one request without spawning a host process.
    pub async fn dispatch(
        &self,
        identity: &str,
        operation: HostOperation,
    ) -> Result<Vec<u8>, String> {
        self.dispatch_with_scope(identity, operation, None).await
    }

    pub async fn dispatch_with_scope(
        &self,
        identity: &str,
        operation: HostOperation,
        required_scope: Option<&str>,
    ) -> Result<Vec<u8>, String> {
        self.dispatch_scoped(identity, operation, required_scope, DispatchMode::Normal)
            .await
    }

    /// Execute a scoped, signed infrastructure operation in its existing owner.
    /// Applications and execution stores must use the durable dispatch path.
    pub async fn dispatch_provider(
        &self,
        identity: &str,
        operation: HostOperation,
        required_scope: &str,
    ) -> Result<Vec<u8>, String> {
        let HostOperation::Run {
            route,
            idempotency_key: None,
            ..
        } = &operation
        else {
            return Err("expected a direct provider invocation".into());
        };
        if required_scope.is_empty()
            || !self
                .deployment
                .routes
                .get(route)
                .is_some_and(|binding| binding.infrastructure)
            || self
                .deployment
                .execution_store
                .iter()
                .chain(self.deployment.execution_stores.values())
                .any(|binding| binding.route == *route)
        {
            return Err("invalid provider route or scope".into());
        }
        self.dispatch_scoped(
            identity,
            operation,
            Some(required_scope),
            DispatchMode::Provider,
        )
        .await
    }

    async fn dispatch_scoped(
        &self,
        identity: &str,
        operation: HostOperation,
        required_scope: Option<&str>,
        mode: DispatchMode,
    ) -> Result<Vec<u8>, String> {
        let identity = self
            .deployment
            .identities
            .get(identity)
            .ok_or("unknown authenticated identity")?;
        let actor = authenticate(&self.kernel, identity, None).await?;
        if required_scope.is_some_and(|scope| !actor.0.scopes.contains(scope)) {
            return Err("invocation scope denied".into());
        }
        self.dispatch_authenticated(actor, operation, mode).await
    }

    async fn dispatch_authenticated(
        &self,
        (principal, actor_expiry): (Principal, Option<tokio::time::Instant>),
        operation: HostOperation,
        mode: DispatchMode,
    ) -> Result<Vec<u8>, String> {
        let (op, target) = gateway_access(&operation);
        if self.kernel.has_access_policy() {
            let payload = serde_json::to_vec(&operation).map_err(|_| "operation denied")?;
            self.kernel
                .authorize(
                    &principal.tenant,
                    &principal.actor,
                    &format!("gateway:{op}"),
                    target,
                    "",
                    "",
                    &payload,
                )
                .map_err(|_| "operation denied")?;
        }
        self.refresh_applications().await;
        let store_config = if self.deployment.execution_stores.is_empty() {
            self.deployment.execution_store.as_ref()
        } else {
            Some(
                self.deployment
                    .execution_stores
                    .get(&principal.tenant)
                    .ok_or("missing execution store for tenant")?,
            )
        };
        let (store, service_expiry) = if let Some(config) = store_config {
            let (binding, expiry) = self.store_binding(config, &principal.tenant).await?;
            (Some((binding, config.policy_ref.clone())), expiry)
        } else {
            (None, None)
        };
        let store = match mode {
            DispatchMode::Normal => store,
            DispatchMode::Provider => None,
        };
        let command = self.execute(operation, store, principal);
        if let Some(expiry) = actor_expiry.into_iter().chain(service_expiry).min() {
            // A ready future can win timeout_at even after expiry. Check again
            // after loading the registry and authenticating the store.
            if tokio::time::Instant::now() >= expiry {
                return Err("identity grant expired".into());
            }
            tokio::time::timeout_at(expiry, command)
                .await
                .map_err(|_| "identity grant expired")?
        } else {
            command.await
        }
    }

    async fn store_binding(
        &self,
        config: &StoreConfig,
        tenant: &str,
    ) -> Result<(ExecutionStoreBinding, Option<tokio::time::Instant>), String> {
        let service = self
            .deployment
            .identities
            .get(&config.identity)
            .ok_or("missing execution store identity")?;
        let (principal, expiry) = authenticate(&self.kernel, service, None).await?;
        if principal.tenant != tenant {
            return Err("execution store tenant mismatch".into());
        }
        Ok((
            ExecutionStoreBinding {
                route: config.route.clone(),
                contract: config.contract.clone(),
                principal,
            },
            expiry,
        ))
    }

    /// Advance due timers in a single operator-owned execution store. The
    /// caller cannot choose the tenant, supply a clock, or run awakened work.
    pub async fn wake_due_timers(&self) -> Result<(), String> {
        if !self.deployment.execution_stores.is_empty() {
            return Err("timer wake requires one dedicated store".into());
        }
        let config = self
            .deployment
            .execution_store
            .as_ref()
            .ok_or("missing execution store")?;
        let service = self
            .deployment
            .identities
            .get(&config.identity)
            .ok_or("missing store principal")?;
        let (binding, expiry) = self.store_binding(config, &service.tenant).await?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "invalid clock")?
            .as_millis()
            .try_into()
            .map_err(|_| "invalid time")?;
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
        let response = tokio::time::timeout_at(
            expiry.map_or(deadline, |e| e.min(deadline)),
            self.kernel
                .store_request(&binding, &Request::WakeTimers { now }),
        )
        .await
        .map_err(|_| "timer wake expired")?
        .map_err(|_| "timer wake rejected")?;
        if !matches!(response, Response::Ids(_)) {
            return Err("unexpected timer response".into());
        }
        Ok(())
    }

    /// Probe each configured store through the same signed resident provider as execution.
    pub async fn stores_ready(&self) -> Option<bool> {
        if self.deployment.execution_stores.is_empty() {
            let config = self.deployment.execution_store.as_ref()?;
            let Some(service) = self.deployment.identities.get(&config.identity) else {
                return Some(false);
            };
            return Some(self.store_ready(config, &service.tenant).await);
        }
        for (tenant, config) in &self.deployment.execution_stores {
            if !self.store_ready(config, tenant).await {
                return Some(false);
            }
        }
        Some(true)
    }

    async fn store_ready(&self, config: &StoreConfig, tenant: &str) -> bool {
        let Ok((binding, expiry)) = self.store_binding(config, tenant).await else {
            return false;
        };
        let check = async {
            use fastgentic_contracts::health::HealthStatus;
            use fastgentic_kernel::contracts::ErrorCode;

            let Response::Health(report) = self
                .kernel
                .store_request(&binding, &Request::Health)
                .await?
            else {
                return Err(ErrorCode::Incompatible);
            };
            if report.ready
                && (!self.deployment.execution_stores.is_empty()
                    || report.health == HealthStatus::Healthy)
            {
                Ok(())
            } else {
                Err(ErrorCode::Unavailable)
            }
        };
        let result = match expiry {
            Some(expiry) => tokio::time::timeout_at(expiry, check)
                .await
                .unwrap_or(Err(fastgentic_kernel::contracts::ErrorCode::Timeout)),
            None => check.await,
        };
        if result.is_err() {
            self.kernel.report_host_failure("gateway-store-unready");
            return false;
        }
        true
    }

    /// Authenticate a request bearer token against operator-provisioned token
    /// digests, then run the same per-request provider authorization used by
    /// the CLI. An opted-in signed identity verifier may exchange an incoming
    /// OIDC assertion for a request grant. A revocation file is read per request so
    /// operators can revoke a token without restarting the resident host.
    pub async fn dispatch_bearer(
        &self,
        bearer: &str,
        identity_hint: Option<&str>,
        operation: HostOperation,
        admit: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<Vec<u8>, String> {
        let binding = self
            .request_binding(bearer, identity_hint, Some(&operation))
            .await?;
        let action = operation_name(&operation);
        let dispatch = async {
            let actor = authenticate(&self.kernel, binding.identity, binding.assertion).await?;
            admit(binding.name)?;
            self.dispatch_authenticated(actor, operation, DispatchMode::Normal)
                .await
        };
        self.kernel
            .observe_gateway(action, async {
                if let Some(expiry) = binding.expiry {
                    tokio::time::timeout_at(expiry, dispatch)
                        .await
                        .unwrap_or_else(|_| Err("bearer token expired".to_owned()))
                } else {
                    dispatch.await
                }
            })
            .await
    }

    /// Aggregate counters cover the whole host, so only a platform operator
    /// may read them. Tenant inspection alone never grants this capability.
    pub async fn metrics_bearer(
        &self,
        bearer: &str,
        identity_hint: Option<&str>,
        admit: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<fastgentic_kernel::RuntimeMetrics, String> {
        let binding = self.request_binding(bearer, identity_hint, None).await?;
        let read = async {
            let actor = authenticate(&self.kernel, binding.identity, binding.assertion).await?;
            admit(binding.name)?;
            if !actor.0.scopes.contains("platform:metrics") {
                return Err("metrics denied".into());
            }
            self.kernel
                .check_access(&actor.0, "metrics", "platform")
                .map_err(|_| "metrics denied")?;
            let metrics = self.runtime_metrics().await;
            if [actor.1, binding.expiry]
                .into_iter()
                .flatten()
                .any(|expiry| tokio::time::Instant::now() >= expiry)
            {
                return Err("metrics grant expired".into());
            }
            Ok(metrics)
        };
        if let Some(expiry) = binding.expiry {
            tokio::time::timeout_at(expiry, read)
                .await
                .map_err(|_| "bearer token expired".to_owned())?
        } else {
            read.await
        }
    }

    /// Filter the operator's public aliases using the same verified scopes as dispatch.
    pub async fn discover_bearer(
        &self,
        bearer: &str,
        identity_hint: Option<&str>,
        public: &BTreeMap<String, PublicCapability>,
        admit: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<BTreeSet<String>, String> {
        let binding = self.request_binding(bearer, identity_hint, None).await?;
        let discover = async {
            let actor = authenticate(&self.kernel, binding.identity, binding.assertion).await?;
            admit(binding.name)?;
            self.discover(actor, public).await
        };
        if let Some(expiry) = binding.expiry {
            tokio::time::timeout_at(expiry, discover)
                .await
                .map_err(|_| "bearer token expired".to_owned())?
        } else {
            discover.await
        }
    }

    pub async fn discover_as(
        &self,
        identity: &str,
        public: &BTreeMap<String, PublicCapability>,
    ) -> Result<BTreeSet<String>, String> {
        let identity = self
            .deployment
            .identities
            .get(identity)
            .ok_or("unknown authenticated identity")?;
        let actor = authenticate(&self.kernel, identity, None).await?;
        self.discover(actor, public).await
    }

    async fn discover(
        &self,
        (principal, grant_expiry): (Principal, Option<tokio::time::Instant>),
        public: &BTreeMap<String, PublicCapability>,
    ) -> Result<BTreeSet<String>, String> {
        self.kernel
            .check_access(&principal, "catalogue", "platform")
            .map_err(|_| "discovery denied")?;
        if !self.deployment.execution_stores.is_empty()
            && !self
                .deployment
                .execution_stores
                .contains_key(&principal.tenant)
        {
            return Err("missing execution store for tenant".into());
        }
        self.refresh_applications().await;
        let mut available = BTreeSet::new();
        for (alias, capability) in public {
            if capability
                .required_scope
                .as_ref()
                .is_none_or(|scope| principal.scopes.contains(scope))
                && self
                    .kernel
                    .application_available(&principal, &capability.route, &capability.contract)
                    .await
            {
                available.insert(alias.clone());
            }
        }
        if grant_expiry.is_some_and(|expiry| tokio::time::Instant::now() >= expiry) {
            return Err("identity grant expired".into());
        }
        Ok(available)
    }

    fn check_bearer(&self, bearer: &str, digest: &str) -> Result<(), String> {
        if !(16..=8192).contains(&bearer.len())
            || !bearer.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err("invalid bearer token".into());
        }
        if let Some(path) = &self.revocation_file {
            let revoked: BTreeSet<String> = serde_json::from_slice(&read(path, 1_048_576)?)
                .map_err(|_| "invalid revocation list")?;
            if revoked.len() > 4096 || revoked.contains(digest) {
                return Err("bearer token revoked".into());
            }
        }
        Ok(())
    }

    fn bearer_binding<'a>(
        &'a self,
        bearer: &'a str,
        identity_hint: Option<&str>,
    ) -> Result<BearerBinding<'a>, String> {
        let digest = hex::encode(Sha256::digest(bearer.as_bytes()));
        self.check_bearer(bearer, &digest)?;
        if let Some(hint) = identity_hint {
            let (name, identity) = self
                .deployment
                .identities
                .get_key_value(hint)
                .filter(|(_, identity)| {
                    !identity.revoked
                        && identity
                            .authorization
                            .as_ref()
                            .is_some_and(|authorization| authorization.accept_oidc_assertion)
                })
                .ok_or("invalid bearer token binding")?;
            return Ok(BearerBinding {
                name,
                identity,
                assertion: Some(bearer),
                expiry: None,
            });
        }
        let admitted_at = tokio::time::Instant::now();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "invalid clock")?
            .as_millis();
        let mut matched = None;
        for (name, identity) in &self.deployment.identities {
            let Some(expires) = identity.expires_unix_ms else {
                continue;
            };
            if identity.revoked
                || identity.bearer_sha256.as_deref() != Some(digest.as_str())
                || u128::from(expires) <= now
            {
                continue;
            }
            if matched.replace((name.as_str(), expires)).is_some() {
                return Err("ambiguous bearer identity".into());
            }
        }
        let (name, expires) = matched.ok_or("invalid bearer token")?;
        let remaining = expires - now as u64;
        let expiry = admitted_at
            .checked_add(std::time::Duration::from_millis(remaining))
            .ok_or("invalid bearer token expiry")?;
        Ok(BearerBinding {
            name,
            identity: &self.deployment.identities[name],
            assertion: None,
            expiry: Some(expiry),
        })
    }

    async fn execute(
        &self,
        operation: HostOperation,
        store: Option<(ExecutionStoreBinding, String)>,
        principal: Principal,
    ) -> Result<Vec<u8>, String> {
        if let Some((binding, policy_ref)) = store {
            self.kernel
                .require_ready_store(&binding)
                .await
                .map_err(|e| format!("store activation failed {e:?}"))?;
            let worker = worker_id();
            let lookup = matches!(&operation, HostOperation::Lookup { .. });
            let result = match operation {
                HostOperation::ExecutionTransitions {
                    execution,
                    after,
                    include_presentation,
                } => {
                    self.kernel
                        .execution_status(&binding, &principal, &execution)
                        .await
                        .map_err(|error| format!("execution unavailable {error:?}"))?;
                    let Response::Transitions(page) = self
                        .kernel
                        .store_request(
                            &binding,
                            &Request::Transitions {
                                id: execution.clone(),
                                after,
                            },
                        )
                        .await
                        .map_err(|error| format!("execution transitions unavailable {error:?}"))?
                    else {
                        return Err("invalid execution transitions".into());
                    };
                    let head = page
                        .head_revision
                        .ok_or("execution journal revision unavailable")?;
                    let (state, presentation) = if include_presentation && !page.more {
                        let (state, definition) = self
                            .kernel
                            .export_execution_definition(&binding, principal.clone(), &execution)
                            .await
                            .map_err(|_| "execution presentation unavailable")?;
                        let view = presentation_value(&state, &definition, &principal)?;
                        (state, view)
                    } else {
                        let state = self
                            .kernel
                            .authorized_execution_state(&binding, &principal, &execution)
                            .await
                            .map_err(|_| "execution unavailable")?;
                        (state, Value::Null)
                    };
                    if head > state.revision
                        || page
                            .events
                            .iter()
                            .any(|transition| transition.revision > state.revision)
                    {
                        return Err("execution state is behind its transitions".into());
                    }
                    json!({"version":1,"application_digest":state.application_digest,"snapshot":receipt_value(&state),
                        "cursor":page.cursor,"events":page.events,"more":page.more,"reset":page.reset,
                        "presentation":presentation,
                        "caught_up":head == state.revision})
                }
                HostOperation::ExecutionState { execution, after } => {
                    let (state, redacted) = self
                        .kernel
                        .authorized_execution_state_with_visibility(
                            &binding, &principal, &execution,
                        )
                        .await
                        .map_err(|error| format!("execution state unavailable {error:?}"))?;
                    if after.is_some_and(|cursor| cursor > state.revision) {
                        return Err("execution cursor is ahead of durable state".into());
                    }
                    let snapshot = if !redacted && after == Some(state.revision) {
                        serde_json::Value::Null
                    } else {
                        receipt_value(&state)
                    };
                    json!({"version":1,"execution":state.id,
                        "application_digest":state.application_digest,
                        "cursor":state.revision,"snapshot":snapshot,"redacted":redacted})
                }
                HostOperation::Presentation { execution } => {
                    let (record, definition) = self
                        .kernel
                        .export_execution_definition(&binding, principal.clone(), &execution)
                        .await
                        .map_err(|error| format!("presentation unavailable {error:?}"))?;
                    presentation_value(&record, &definition, &principal)?
                }
                HostOperation::ConversationMessage(query) => {
                    let (execution, output) =
                        query.message().ok_or("invalid conversation message")?;
                    let content = self
                        .kernel
                        .conversation_message(
                            &binding,
                            &principal,
                            &query.conversation,
                            execution,
                            output,
                        )
                        .await
                        .map_err(|_| "conversation message unavailable")?;
                    json!({"version":1,"conversation":query.conversation,"reference":query.reference,
                        "content_json":content})
                }
                HostOperation::Conversation(query) => {
                    if !query.valid() {
                        return Err("invalid conversation".into());
                    }
                    let anchor = self
                        .kernel
                        .authorized_execution_state(&binding, &principal, &query.conversation)
                        .await
                        .map_err(|_| "conversation unavailable")?;
                    let Response::Conversation(page) = self
                        .kernel
                        .store_request(
                            &binding,
                            &Request::Conversation {
                                id: query.conversation,
                                after: query.after.clone(),
                            },
                        )
                        .await
                        .map_err(|_| "conversation unavailable")?
                    else {
                        return Err("invalid conversation page".into());
                    };
                    let turns: Vec<_> = page.turns.iter().map(|turn| {
                        let output = (turn.status == Status::Completed).then(|| format!("{}:output", turn.execution));
                        json!({"execution":turn.execution,"status":turn.status,"revision":turn.revision,
                            "input_reference":format!("{}:input",turn.execution),"output_reference":output})
                    }).collect();
                    json!({"version":1,"conversation":page.conversation,"application_digest":anchor.application_digest,
                        "cursor":page.turns.last().map(|turn| &turn.execution).or(query.after.as_ref()),"turns":turns,"more":page.more})
                }
                HostOperation::ConversationTurn {
                    query,
                    route,
                    contract,
                } => {
                    if !query.valid() {
                        return Err("invalid conversation turn".into());
                    }
                    let identity = json!([
                        "fastgentic-conversation-turn@1",
                        principal.tenant,
                        principal.actor,
                        query.conversation,
                        query.key
                    ]);
                    let id = format!(
                        "turn-{}",
                        hex::encode(Sha256::digest(identity.to_string().as_bytes()))
                    );
                    let record = self
                        .kernel
                        .start_conversation_turn(
                            &binding,
                            &principal,
                            &query.conversation,
                            &route,
                            &contract,
                            id,
                            query.input.to_string(),
                        )
                        .await
                        .map_err(|_| "conversation turn unavailable")?;
                    if record.revision != 0 {
                        let saved = self
                            .kernel
                            .authorized_saved_receipt(&principal, record)
                            .await
                            .map_err(|_| "conversation turn unavailable")?;
                        return execution_receipt(&saved);
                    }
                    let result = self
                        .kernel
                        .drive_step_at_revision(
                            &binding,
                            principal,
                            record.id,
                            worker,
                            CancellationToken::new(),
                            Some(0),
                        )
                        .await
                        .map_err(|_| "conversation turn unavailable")?;
                    return serde_json::to_vec(&json!({
                        "execution":result.id,"status":result.status,"revision":result.revision,
                        "subscription":result.subscription,"output_json":result.output_json,"failure":result.failure,
                    })).map_err(|_| "encoding error".into());
                }
                HostOperation::PresentationOffers(OfferQuery(source)) => {
                    let (candidates, filter) = match source {
                        OfferSource::Explicit(ids) => (ids, None),
                        OfferSource::Assigned {
                            route,
                            subscription,
                        } => {
                            if binding.principal.tenant != principal.tenant
                                || !principal
                                    .scopes
                                    .contains(&format!("deliver:{subscription}"))
                                || !principal
                                    .scopes
                                    .contains(&format!("discover:{route}:{subscription}"))
                            {
                                return Err("presentation lookup denied".into());
                            }
                            let request = Request::Waiting {
                                route: route.clone(),
                                subscription: subscription.clone(),
                            };
                            let Response::Ids(ids) = self
                                .kernel
                                .store_request(&binding, &request)
                                .await
                                .map_err(|_| "presentation lookup failed")?
                            else {
                                return Err("invalid presentation candidates".into());
                            };
                            (ids, Some((route, subscription)))
                        }
                    };
                    let mut offers = Vec::new();
                    let mut bytes = 0;
                    for execution in candidates {
                        let Some((record, definition)) = self
                            .kernel
                            .find_delivery_definition(&binding, &principal, &execution)
                            .await
                            .map_err(|_| "presentation lookup failed")?
                        else {
                            continue;
                        };
                        let definition = serde_json::from_slice(&definition)
                            .map_err(|_| "invalid execution presentation")?;
                        let actions =
                            authorized_presentation_actions(&record, &definition, &principal);
                        if !actions.is_empty() {
                            let mut offer = json!({"execution":execution,"revision":record.revision,"actions":actions});
                            if let Some((route, subscription)) = &filter {
                                if record.route != *route
                                    || record.subscription.as_ref() != Some(subscription)
                                {
                                    continue;
                                }
                                offer["submitter"] = json!(record.actor);
                            }
                            bytes += serde_json::to_vec(&offer)
                                .map_err(|_| "encoding error")?
                                .len();
                            if bytes > 240 * 1024 {
                                return Err("presentation offers exceed budget".into());
                            }
                            offers.push(offer);
                        }
                    }
                    json!({"offers":offers})
                }
                HostOperation::PresentationActions { execution } => {
                    let (record, definition) = self
                        .kernel
                        .resolve_delivery_definition(&binding, &principal, &execution)
                        .await
                        .map_err(|_| "presentation actions unavailable")?;
                    let definition = serde_json::from_slice(&definition)
                        .map_err(|_| "invalid execution presentation")?;
                    let actions = authorized_presentation_actions(&record, &definition, &principal);
                    if actions.is_empty() {
                        return Err("presentation actions unavailable".into());
                    }
                    json!({"execution":execution,"revision":record.revision,"actions":actions})
                }
                HostOperation::PresentationAction(query) => {
                    if !query.valid() {
                        return Err("invalid presentation action".into());
                    }
                    let (record, definition) = self
                        .kernel
                        .resolve_delivery_definition(&binding, &principal, &query.execution)
                        .await
                        .map_err(|_| "presentation action unavailable")?;
                    let definition = serde_json::from_slice(&definition)
                        .map_err(|_| "invalid execution presentation")?;
                    let (_, _, action) = presentation_actions(&record, &definition)
                        .into_iter()
                        .find(|(_, reference, action)| {
                            *reference == query.reference
                                && can_redeem_action(&record, action, &principal)
                        })
                        .ok_or("presentation action unavailable")?;
                    let subscription = action.subscription.clone();
                    if let Some(document) = &action.sandbox_document {
                        verify_sandbox_signature(document, &query.reference, query.text.as_deref())
                            .ok_or("invalid sandbox signature")?;
                    }
                    let payload = action
                        .payload_with_text(query.text)
                        .ok_or("invalid action input")?;
                    let record = self
                        .kernel
                        .deliver_event(
                            &binding,
                            &principal,
                            record.id,
                            record.revision,
                            subscription,
                            format!("presentation-{}", query.reference),
                            payload.to_string(),
                        )
                        .await
                        .map_err(|_| "presentation action unavailable")?;
                    json!({"execution":record.id,"status":record.status,"revision":record.revision,
                        "subscription":null,"output_json":null,"failure":null})
                }
                HostOperation::Status { execution } => {
                    let record = self
                        .kernel
                        .authorized_execution_state(&binding, &principal, &execution)
                        .await
                        .map_err(|e| format!("status failed {e:?}"))?;
                    return execution_receipt(&record);
                }
                HostOperation::Cancel {
                    execution,
                    revision,
                } => {
                    let record = self
                        .kernel
                        .cancel_execution(&binding, &principal, execution, revision)
                        .await
                        .map_err(|e| format!("cancel failed {e:?}"))?;
                    json!({"execution":record.id,"status":record.status,"revision":record.revision,
                        "subscription":null,"output_json":null,"failure":null})
                }
                HostOperation::Deliver {
                    execution,
                    revision,
                    subscription,
                    event_id,
                    payload,
                } => {
                    let (capability, definition) = self
                        .kernel
                        .raw_delivery_definition(&binding, &principal, &execution, &subscription)
                        .await
                        .map_err(|_| "event delivery unavailable")?;
                    let definition: Value = serde_json::from_slice(&definition)
                        .map_err(|_| "invalid delivery contract")?;
                    if !definition.is_object()
                        || definition
                            .get("actions")
                            .is_some_and(|actions| !actions.is_object())
                    {
                        return Err("invalid delivery contract".into());
                    }
                    if definition["actions"].as_object().is_some_and(|actions| {
                        actions.values().any(|action| {
                            action["capability"] == capability.as_str()
                                && action["execution_event"]["subscription"]
                                    == subscription.as_str()
                        })
                    }) {
                        return Err("this execution wait requires a presentation action".into());
                    }
                    let record = self
                        .kernel
                        .deliver_event(
                            &binding,
                            &principal,
                            execution,
                            revision,
                            subscription,
                            event_id,
                            payload,
                        )
                        .await
                        .map_err(|e| format!("event delivery failed {e:?}"))?;
                    json!({"execution":record.id,"status":record.status,"revision":record.revision})
                }
                HostOperation::RecordPage {
                    route,
                    contract,
                    digest,
                    after,
                } => {
                    let (capability_id, definition) = self
                        .kernel
                        .export_pinned_definition(&principal, &route, &contract, &digest)
                        .await
                        .map_err(|e| format!("record page denied {e:?}"))?;
                    let definition: Value = serde_json::from_slice(&definition)
                        .map_err(|_| "invalid record page definition")?;
                    let capability = &definition["capabilities"][&capability_id];
                    let config = &capability["config"];
                    if capability["kind"] != "fastgentic.sor@1"
                        || config["page"]["after"] != "after"
                        || config["inputs"]
                            .as_object()
                            .is_none_or(|inputs| inputs.len() != 1)
                        || config["inputs"]["after"] != "integer"
                        || config["statements"].as_array().is_none_or(|statements| {
                            statements.len() != 1 || statements[0]["mode"] != "read"
                        })
                    {
                        return Err("route is not a signed record page".into());
                    }
                    let record = self
                        .kernel
                        .start_pinned_execution(
                            &binding,
                            &principal,
                            worker.clone(),
                            route,
                            contract,
                            &digest,
                            &capability_id,
                            json!({"after":after}).to_string(),
                            policy_ref,
                        )
                        .await
                        .map_err(|e| format!("record page denied {e:?}"))?;
                    let state = self
                        .kernel
                        .drive_step(
                            &binding,
                            principal.clone(),
                            record.id,
                            worker,
                            CancellationToken::new(),
                        )
                        .await
                        .map_err(|e| format!("record page failed {e:?}"))?;
                    let authorized = self
                        .kernel
                        .authorized_execution_state(&binding, &principal, &state.id)
                        .await
                        .map_err(|e| format!("record page unavailable {e:?}"))?;
                    return execution_receipt(&authorized);
                }
                HostOperation::Lookup {
                    route,
                    contract,
                    input,
                    idempotency_key,
                }
                | HostOperation::Run {
                    route,
                    contract,
                    input,
                    idempotency_key,
                } => {
                    if !principal.scopes.contains(&format!("invoke:{route}")) {
                        return Err("invocation scope denied".into());
                    }
                    let input =
                        String::from_utf8(bounded_input(input, 12_000).map_err(|e| e.to_string())?)
                            .map_err(|_| "invalid input")?;
                    let keyed = idempotency_key.is_some();
                    if lookup && !keyed {
                        return Err("missing lookup key".into());
                    }
                    let execution = if let Some(key) = idempotency_key {
                        let id = idempotent_id(&principal, &route, &contract, &key);
                        let request = if lookup {
                            Request::Find { id: id.clone() }
                        } else {
                            Request::Get { id: id.clone() }
                        };
                        match self.kernel.store_request(&binding, &request).await {
                            Ok(Response::Execution(record)) => {
                                if record.actor != principal.actor
                                    || record.route != route
                                    || record.contract != contract
                                    || !same_json_input(&record.input_json, &input)
                                {
                                    return Err("idempotency key conflict".into());
                                }
                                let record = self
                                    .kernel
                                    .authorized_saved_receipt(&principal, *record)
                                    .await
                                    .map_err(|error| {
                                        format!("idempotency receipt denied {error:?}")
                                    })?;
                                return execution_receipt(&record);
                            }
                            Ok(Response::Missing { .. }) if lookup => {
                                return Ok(b"null".to_vec());
                            }
                            Err(fastgentic_kernel::contracts::ErrorCode::Unavailable)
                                if !lookup => {}
                            Err(error) => {
                                return Err(format!("idempotency lookup failed {error:?}"));
                            }
                            Ok(_) => return Err("incompatible idempotency response".into()),
                        }
                        id
                    } else {
                        worker.clone()
                    };
                    let record = match self
                        .kernel
                        .start_execution(
                            &binding,
                            &principal,
                            execution.clone(),
                            route.clone(),
                            contract.clone(),
                            input.clone(),
                            policy_ref,
                        )
                        .await
                    {
                        Ok(record) => record,
                        Err(error) if keyed => {
                            match self
                                .kernel
                                .store_request(
                                    &binding,
                                    &Request::Get {
                                        id: execution.clone(),
                                    },
                                )
                                .await
                            {
                                Ok(Response::Execution(record))
                                    if record.actor == principal.actor
                                        && record.route == route
                                        && record.contract == contract
                                        && same_json_input(&record.input_json, &input) =>
                                {
                                    let record = self
                                        .kernel
                                        .authorized_saved_receipt(&principal, *record)
                                        .await
                                        .map_err(|error| {
                                            format!("idempotency receipt denied {error:?}")
                                        })?;
                                    return execution_receipt(&record);
                                }
                                _ => return Err(format!("create failed {error:?}")),
                            }
                        }
                        Err(error) => return Err(format!("create failed {error:?}")),
                    };
                    let state = self
                        .kernel
                        .drive_step(
                            &binding,
                            principal,
                            record.id,
                            worker,
                            CancellationToken::new(),
                        )
                        .await
                        .map_err(|e| format!("step failed {e:?}"))?;
                    return serde_json::to_vec(&json!({
                        "execution":state.id,
                        "status":state.status,
                        "revision":state.revision,
                        "subscription":state.subscription,
                        "output_json":state.output_json,
                        "failure":state.failure
                    }))
                    .map_err(|_| "encoding error".into());
                }
                HostOperation::Resume {
                    execution,
                    expected_revision,
                } => {
                    let state = self
                        .kernel
                        .drive_step_at_revision(
                            &binding,
                            principal,
                            execution,
                            worker,
                            CancellationToken::new(),
                            expected_revision,
                        )
                        .await
                        .map_err(|e| format!("step failed {e:?}"))?;
                    return serde_json::to_vec(&json!({
                        "execution":state.id,
                        "status":state.status,
                        "revision":state.revision,
                        "subscription":state.subscription,
                        "output_json":state.output_json,
                        "failure":state.failure
                    }))
                    .map_err(|_| "encoding error".into());
                }
            };
            return serde_json::to_vec(&result).map_err(|_| "encoding error".into());
        }

        let HostOperation::Run {
            route,
            contract,
            input,
            idempotency_key: None,
        } = operation
        else {
            return Err("operation requires an execution store".into());
        };
        match self
            .kernel
            .invoke(
                principal,
                route,
                contract,
                worker_id(),
                bounded_input(input, 65_536)?,
                CancellationToken::new(),
            )
            .await
        {
            StepResult::Completed(bytes) => Ok(bytes),
            StepResult::Failed(error) => {
                Err(serde_json::to_string(&error).map_err(|_| "encoding error")?)
            }
            other => serde_json::to_vec(&other).map_err(|_| "encoding error".into()),
        }
    }
}

fn presentation_value(
    record: &Execution,
    definition: &[u8],
    principal: &Principal,
) -> Result<Value, String> {
    let definition: serde_json::Value =
        serde_json::from_slice(definition).map_err(|_| "invalid execution presentation")?;
    let view = &definition["ui"][&record.capability];
    let spec = if view.get("text_bindings").is_some() || view.get("observation_bindings").is_some()
    {
        view.get("spec")
            .ok_or("execution presentation spec missing")?
    } else {
        view
    };
    let bindings =
        match view.get("text_bindings") {
            Some(value) => serde_json::from_value::<
                Vec<fastgentic_contracts::presentation::TextBinding>,
            >(value.clone())
            .map_err(|_| "invalid execution presentation binding")?,
            None => Vec::new(),
        };
    if bindings.len() > 32 {
        return Err("execution presentation exceeds binding limits".into());
    }
    let output = record
        .output_json
        .as_deref()
        .and_then(|value| serde_json::from_str::<serde_json::Value>(value).ok())
        .unwrap_or_default();
    let patches: Vec<_> = bindings
        .iter()
        .filter_map(|binding| binding.project(spec, &output))
        .collect();
    use fastgentic_contracts::presentation::ObservationBindings;
    let mut citations = Vec::new();
    let mut notifications = Vec::new();
    let observation: Option<ObservationBindings> = view
        .get("observation_bindings")
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|_| "invalid observation binding")?;
    if let Some(bindings) = &observation {
        if !bindings.valid() {
            return Err("invalid observation binding".into());
        }
        citations = ObservationBindings::project(&bindings.citations, &output);
        notifications = ObservationBindings::project(&bindings.notifications, &output);
    }
    let actions = authorized_presentation_actions(record, &definition, principal);
    Ok(
        json!({"execution":record.id,"application_digest":record.application_digest,
        "revision":record.revision,"spec":spec,"patches":patches,"actions":actions,
        "citations":citations,"notifications":notifications}),
    )
}

fn verify_sandbox_signature(document: &str, reference: &str, input: Option<&str>) -> Option<()> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Signature {
        digest: String,
        reference: String,
        public_key: String,
        signature: String,
    }
    let input = input.filter(|value| value.len() <= 512)?;
    let proof: Signature = serde_json::from_str(input).ok()?;
    if proof.reference != reference
        || proof.digest != hex::encode(Sha256::digest(document.as_bytes()))
    {
        return None;
    }
    let mut public_key = [0; 32];
    let mut signature = [0; 64];
    hex::decode_to_slice(proof.public_key, &mut public_key).ok()?;
    hex::decode_to_slice(proof.signature, &mut signature).ok()?;
    let message = format!(
        "fastgentic-sandbox-signature-v1:{}:{}",
        proof.digest, reference
    );
    fastgentic_kernel::artifact::verify_detached_signature(
        &public_key,
        message.as_bytes(),
        &signature,
    )
    .then_some(())
}

fn authorized_presentation_actions(
    record: &Execution,
    definition: &Value,
    principal: &Principal,
) -> Vec<Value> {
    presentation_actions(record, definition)
        .into_iter()
        .filter(|(_, _, action)| can_redeem_action(record, action, principal))
        .map(|(id, reference, action)| {
            let mut offer = json!({"id":id,"label":action.label,"reference":reference});
            if let Some(field) = action.text_input {
                offer["text_input"] = json!(field);
            }
            if let Some(document) = action.sandbox_document {
                offer["sandbox_document"] = json!(document);
            }
            offer
        })
        .collect()
}

fn can_redeem_action(record: &Execution, action: &EventAction, principal: &Principal) -> bool {
    action.actor.as_deref().unwrap_or(&record.actor) == principal.actor
        && principal
            .scopes
            .contains(&format!("deliver:{}", action.subscription))
}

fn presentation_actions<'a>(
    record: &Execution,
    definition: &'a Value,
) -> Vec<(&'a str, String, EventAction)> {
    let Some(subscription) = record
        .subscription
        .as_deref()
        .filter(|_| record.status == Status::Waiting)
    else {
        return Vec::new();
    };
    let view = &definition["ui"][&record.capability];
    let spec = view.get("spec").unwrap_or(view);
    let Some(elements) = spec["elements"].as_object() else {
        return Vec::new();
    };
    let mut ids = BTreeSet::new();
    for element in elements.values() {
        if let Some(events) = element["on"].as_object() {
            for value in events.values() {
                let handlers = value
                    .as_array()
                    .map_or(std::slice::from_ref(value), Vec::as_slice);
                ids.extend(
                    handlers
                        .iter()
                        .filter_map(|handler| handler["action"].as_str()),
                );
            }
        }
    }
    ids.into_iter()
        .filter_map(|id| {
            let declaration = &definition["actions"][id];
            if declaration["capability"].as_str() != Some(record.capability.as_str()) {
                return None;
            }
            let action: EventAction =
                serde_json::from_value(declaration["execution_event"].clone()).ok()?;
            if !action.valid() || action.subscription != subscription {
                return None;
            }
            let envelope = json!([
                "fastgentic-presentation-action@1",
                record.tenant,
                record.id,
                record.application_digest,
                record.revision,
                id
            ]);
            let reference = hex::encode(Sha256::digest(envelope.to_string().as_bytes()));
            Some((id, reference, action))
        })
        .take(32)
        .collect()
}

fn same_json_input(original: &str, incoming: &str) -> bool {
    fn without_formatting(input: &str) -> impl Iterator<Item = u8> + '_ {
        let mut quoted = false;
        let mut escaped = false;
        input.bytes().filter(move |&byte| {
            if quoted {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    quoted = false;
                }
                true
            } else {
                quoted = byte == b'"';
                !matches!(byte, b' ' | b'\n' | b'\r' | b'\t')
            }
        })
    }

    // SDK and ingress serialize parsed input with different whitespace.
    // Preserve exact tokens because the signed guest receives the original bytes.
    original == incoming
        || (serde_json::from_str::<serde_json::Value>(incoming).is_ok()
            && serde_json::from_str::<serde_json::Value>(original).is_ok()
            && without_formatting(original).eq(without_formatting(incoming)))
}

fn idempotent_id(principal: &Principal, route: &str, contract: &str, key: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(principal.tenant.as_bytes());
    hash.update([0]);
    hash.update(principal.actor.as_bytes());
    hash.update([0]);
    hash.update(route.as_bytes());
    hash.update([0]);
    hash.update(contract.as_bytes());
    hash.update([0]);
    hash.update(key.as_bytes());
    format!("gateway-{}", hex::encode(hash.finalize()))
}

fn relative_operator_file(base: &Path, file: &Path) -> Result<PathBuf, String> {
    if file.as_os_str().is_empty()
        || file.is_absolute()
        || file
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return Err("invalid operator file path".into());
    }
    Ok(base.join(file))
}

fn execution_receipt(
    record: &fastgentic_contracts::execution::Execution,
) -> Result<Vec<u8>, String> {
    serde_json::to_vec(&receipt_value(record)).map_err(|_| "encoding error".into())
}

fn receipt_value(record: &fastgentic_contracts::execution::Execution) -> serde_json::Value {
    json!({
        "execution": record.id,
        "status": record.status,
        "revision": record.revision,
        "subscription": record.subscription,
        "output_json": record.output_json,
        "failure": record.failure
    })
}

fn bounded_input(input: Vec<u8>, limit: usize) -> Result<Vec<u8>, String> {
    if input.len() > limit {
        return Err("input exceeds limit".into());
    }
    Ok(input)
}

fn worker_id() -> String {
    format!(
        "resident-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default()
    )
}

fn grant_deadline(expires_unix_ms: u64) -> Result<tokio::time::Instant, String> {
    let admitted = tokio::time::Instant::now();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "invalid clock")?
        .as_millis();
    let ttl = u128::from(expires_unix_ms)
        .checked_sub(now)
        .filter(|n| *n > 0)
        .ok_or("identity grant expired")?;
    admitted
        .checked_add(std::time::Duration::from_millis(
            ttl.try_into().map_err(|_| "invalid identity expiry")?,
        ))
        .ok_or_else(|| "invalid identity expiry".into())
}

async fn authenticate(
    kernel: &Kernel,
    identity: &Identity,
    assertion: Option<&str>,
) -> Result<(Principal, Option<tokio::time::Instant>), String> {
    if identity.revoked {
        return Err("identity revoked".into());
    }
    let expiry = identity.expires_unix_ms.map(grant_deadline).transpose()?;
    let principal = Principal {
        tenant: identity.tenant.clone(),
        actor: identity.actor.clone(),
        scopes: identity.scopes.clone(),
    };
    let Some(auth) = &identity.authorization else {
        return Ok((principal, expiry));
    };
    let verifier = Principal {
        tenant: principal.tenant.clone(),
        actor: principal.actor.clone(),
        scopes: [format!("invoke:{}", auth.route), "identity:validate".into()].into(),
    };
    let request = if let Some(assertion) = assertion {
        json!({"op":"exchange","scopes":principal.scopes,"assertion":assertion})
    } else {
        json!({"op":"authorize","scopes":principal.scopes})
    };
    let request = serde_json::to_vec(&request).map_err(|_| "bad scope request")?;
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
    project_grant(principal, expiry, &bytes)
}

fn project_grant(
    mut principal: Principal,
    expiry: Option<tokio::time::Instant>,
    bytes: &[u8],
) -> Result<(Principal, Option<tokio::time::Instant>), String> {
    let grant: GrantDecision =
        serde_json::from_slice(bytes).map_err(|_| "incompatible identity response")?;
    if grant.contract_version != 1
        || grant.tenant != principal.tenant
        || grant.actor != principal.actor
        || !grant.scopes.is_subset(&principal.scopes)
    {
        return Err("invalid identity grant".into());
    }
    let granted = grant_deadline(grant.expires_unix_ms)?;
    let deadline = expiry.map_or(granted, |local| local.min(granted));
    if deadline <= tokio::time::Instant::now() {
        return Err("identity grant expired".into());
    }
    principal.scopes = grant.scopes;
    Ok((principal, Some(deadline)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offer_candidates_are_bounded_unique_and_unambiguous() {
        assert!(OfferQuery::parse(&json!({"executions":["a","b_2"]})).is_some());
        assert!(
            OfferQuery::parse(&json!({"executions":{"route":"orders","subscription":"review"}}))
                .is_some()
        );
        for invalid in [
            json!([]),
            json!(["a", "a"]),
            json!(["x/"]),
            json!([""]),
            json!([null]),
            json!(["x".repeat(161)]),
            json!(vec!["x"; 25]),
            json!({"route":"orders","subscription":"review","actor":"admin"}),
            json!({"route":"orders","subscription":"review:admin"}),
            json!({"route":"orders","subscription":""}),
        ] {
            assert!(OfferQuery::parse(&json!({"executions":invalid})).is_none());
        }
        assert!(OfferQuery::parse(&json!({"executions":["a"],"execution":"b"})).is_none());
    }

    fn host(identity: Identity) -> ResidentHost {
        ResidentHost {
            verifier: None,
            deployment: Deployment {
                authorization_required: false,
                trust_roots: BTreeMap::new(),
                identities: BTreeMap::from([("user".into(), identity)]),
                routes: BTreeMap::new(),
                execution_store: None,
                execution_stores: BTreeMap::new(),
                revocation_file: None,
                application_registry: None,
                execution_limits: None,
                infrastructure_fuel: BTreeMap::new(),
                resource_policy: None,
            },
            kernel: Kernel::new(TrustRoots::new(), Limits::default()).unwrap(),
            revocation_file: None,
            application_registry: None,
        }
    }

    #[test]
    fn keyed_input_matches_across_json_encodings() {
        assert!(same_json_input(
            "{\n  \"invoice\": \"case\",\n  \"approved\": true\n}\n",
            r#"{"invoice":"case","approved":true}"#
        ));
        assert!(!same_json_input(
            r#"{"approved":true,"invoice":"case"}"#,
            r#"{"approved":false,"invoice":"case"}"#
        ));
        assert!(!same_json_input(r#"{"n":1,"n":2}"#, r#"{"n":2}"#));
        assert!(!same_json_input("1.0000000000000001", "1.0000000000000002"));
        assert!(!same_json_input(r#"{"x":"a b"}"#, r#"{"x":"ab"}"#));
        assert!(!same_json_input("1 2", "12"));
    }

    #[tokio::test]
    async fn failed_log_writer_cannot_change_gateway_result() {
        struct FailedDisk;
        impl std::io::Write for FailedDisk {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::StorageFull.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let token = "synthetic-bearer-token-1234";
        let h = host(Identity {
            tenant: "acme".into(),
            actor: "alice".into(),
            scopes: BTreeSet::new(),
            authorization: None,
            bearer_sha256: Some(hex::encode(Sha256::digest(token.as_bytes()))),
            expires_unix_ms: Some(u64::MAX),
            revoked: false,
        });
        let sink = h.kernel.subscribe_diagnostics(1, 1).unwrap();
        let send = || {
            h.dispatch_bearer(
                token,
                None,
                HostOperation::Status {
                    execution: "sensitive".into(),
                },
                |_| Err("test rejection".into()),
            )
        };
        assert_eq!(send().await.unwrap_err(), "test rejection");
        assert_eq!(send().await.unwrap_err(), "test rejection");
        assert_eq!(h.runtime_metrics().await.dropped, 1);
        tokio::task::spawn_blocking(move || drain_diagnostics(sink, FailedDisk))
            .await
            .unwrap();
        assert_eq!(send().await.unwrap_err(), "test rejection");
        assert_eq!(h.runtime_metrics().await.dropped, 2);
    }

    #[tokio::test]
    async fn host_metrics_require_explicit_platform_grant() {
        let token = "synthetic-bearer-token-1234";
        let mut identity = Identity {
            tenant: "acme".into(),
            actor: "alice".into(),
            scopes: BTreeSet::from(["execution:inspect-tenant".into()]),
            authorization: None,
            bearer_sha256: Some(hex::encode(Sha256::digest(token.as_bytes()))),
            expires_unix_ms: Some(u64::MAX),
            revoked: false,
        };
        assert!(
            host(identity.clone())
                .metrics_bearer(token, None, |_| Ok(()))
                .await
                .is_err()
        );
        identity.scopes.insert("platform:metrics".into());
        let active = host(identity.clone());
        let data = active
            .metrics_bearer(token, None, |_| Ok(()))
            .await
            .unwrap();
        assert_eq!(data.calls, 0);
        let serialized = serde_json::to_string(&data).unwrap();
        assert!(
            !serialized.contains("acme")
                && !serialized.contains("alice")
                && !serialized.contains(token)
        );
        assert!(
            active
                .metrics_bearer(token, None, |_| Err("rate limit exceeded".into()))
                .await
                .is_err()
        );
        identity.revoked = true;
        assert!(
            host(identity)
                .metrics_bearer(token, None, |_| Ok(()))
                .await
                .is_err()
        );
    }
    #[test]
    fn bearer_digest_selects_only_an_active_identity() {
        let token = "synthetic-bearer-token-1234";
        let digest = hex::encode(Sha256::digest(token.as_bytes()));
        let h = host(Identity {
            tenant: "acme".into(),
            actor: "alice".into(),
            scopes: BTreeSet::new(),
            authorization: None,
            bearer_sha256: Some(digest),
            expires_unix_ms: Some(u64::MAX),
            revoked: false,
        });
        assert_eq!(h.bearer_binding(token, None).unwrap().name, "user");
        assert!(h.bearer_binding("wrong-token-1234", None).is_err());
    }

    #[test]
    fn expired_or_revoked_bearer_bindings_fail_closed() {
        let token = "synthetic-bearer-token-1234";
        let digest = hex::encode(Sha256::digest(token.as_bytes()));
        let mut identity = Identity {
            tenant: "acme".into(),
            actor: "alice".into(),
            scopes: BTreeSet::new(),
            authorization: None,
            bearer_sha256: Some(digest),
            expires_unix_ms: Some(0),
            revoked: false,
        };
        assert!(host(identity.clone()).bearer_binding(token, None).is_err());
        identity.expires_unix_ms = Some(u64::MAX);
        identity.revoked = true;
        assert!(host(identity).bearer_binding(token, None).is_err());
    }

    #[tokio::test]
    async fn case_grants_are_reprojected_and_cannot_outlive_the_identity() {
        let case = format!("sql:case:{}", "a".repeat(64));
        let mut identity = Identity {
            tenant: "acme".into(),
            actor: "alice".into(),
            scopes: [case.clone(), "invoke:sql".into()].into(),
            authorization: None,
            bearer_sha256: None,
            expires_unix_ms: Some(0),
            revoked: false,
        };
        let h = host(identity.clone());
        assert_eq!(
            h.dispatch(
                "user",
                HostOperation::Status {
                    execution: "fixture".into()
                }
            )
            .await
            .unwrap_err(),
            "identity grant expired"
        );
        assert_eq!(
            h.discover_as("user", &BTreeMap::new()).await.unwrap_err(),
            "identity grant expired"
        );
        identity.expires_unix_ms = None;
        let (principal, _) = authenticate(&h.kernel, &identity, None).await.unwrap();
        let local = tokio::time::Instant::now() + std::time::Duration::from_secs(60);
        let check = |scopes: Vec<&str>, expiry: u64, tenant: &str| {
            let response = json!({"contract_version":1,"tenant":tenant,"actor":"alice","scopes":scopes,"expires_unix_ms":expiry});
            project_grant(
                principal.clone(),
                Some(local),
                &serde_json::to_vec(&response).unwrap(),
            )
        };
        let (reader, end) = check(vec![&case, "invoke:sql"], u64::MAX, "acme").unwrap();
        assert_eq!(end, Some(local));
        assert!(reader.scopes.contains(&case));
        let (restricted, _) = check(vec!["invoke:sql"], u64::MAX, "acme").unwrap();
        assert!(!restricted.scopes.contains(&case));
        assert!(restricted.scopes.contains("invoke:sql"));
        assert!(check(vec![&case], 0, "acme").is_err());
        assert!(check(vec![&case], u64::MAX, "other").is_err());
        assert!(check(vec!["sql:case:other"], u64::MAX, "acme").is_err());
    }

    #[tokio::test]
    async fn revoked_identity_cannot_use_operator_dispatch_or_discovery() {
        let host = host(Identity {
            tenant: "acme".into(),
            actor: "alice".into(),
            scopes: BTreeSet::new(),
            authorization: None,
            bearer_sha256: None,
            expires_unix_ms: None,
            revoked: true,
        });
        let operation = HostOperation::Status {
            execution: "fixture".into(),
        };
        assert_eq!(
            host.dispatch("user", operation).await.unwrap_err(),
            "identity revoked"
        );
        assert_eq!(
            host.discover_as("user", &BTreeMap::new())
                .await
                .unwrap_err(),
            "identity revoked"
        );
    }

    #[tokio::test]
    async fn direct_provider_requires_infrastructure_scope_and_active_identity() {
        let mut host = host(Identity {
            tenant: "acme".into(),
            actor: "alice".into(),
            scopes: BTreeSet::from(["invoke:queue".into()]),
            authorization: None,
            bearer_sha256: None,
            expires_unix_ms: None,
            revoked: false,
        });
        let run = || HostOperation::Run {
            route: "queue".into(),
            contract: "queue.list@1".into(),
            input: b"{}".to_vec(),
            idempotency_key: None,
        };
        let route = |infrastructure| {
            serde_json::from_value(serde_json::json!({
                "component":"queue.wasm","release":"release.json","infrastructure":infrastructure
            }))
            .unwrap()
        };
        host.deployment.routes.insert("queue".into(), route(false));
        assert_eq!(
            host.dispatch_provider("user", run(), "queue:list")
                .await
                .unwrap_err(),
            "invalid provider route or scope"
        );
        host.deployment.routes.insert("queue".into(), route(true));
        assert_eq!(
            host.dispatch_provider("user", run(), "queue:list")
                .await
                .unwrap_err(),
            "invocation scope denied"
        );
        host.deployment.identities.get_mut("user").unwrap().revoked = true;
        assert_eq!(
            host.dispatch_provider("user", run(), "queue:list")
                .await
                .unwrap_err(),
            "identity revoked"
        );
        host.deployment.execution_store = Some(StoreConfig {
            route: "queue".into(),
            contract: "store@1".into(),
            identity: "store".into(),
            policy_ref: "test".into(),
        });
        assert_eq!(
            host.dispatch_provider("user", run(), "queue:list")
                .await
                .unwrap_err(),
            "invalid provider route or scope"
        );
    }

    #[tokio::test]
    async fn tenant_store_deployment_rejects_an_unmapped_identity() {
        let mut host = host(Identity {
            tenant: "unmapped".into(),
            actor: "alice".into(),
            scopes: BTreeSet::new(),
            authorization: None,
            bearer_sha256: None,
            expires_unix_ms: None,
            revoked: false,
        });
        assert_eq!(host.stores_ready().await, None);
        host.deployment.execution_stores.insert(
            "mapped".into(),
            StoreConfig {
                route: "store".into(),
                contract: "fastgentic.execution-store@1".into(),
                identity: "service".into(),
                policy_ref: "test-policy".into(),
            },
        );
        let error = host
            .dispatch(
                "user",
                HostOperation::Run {
                    route: "test".into(),
                    contract: "test.application@1".into(),
                    input: b"{}".to_vec(),
                    idempotency_key: None,
                },
            )
            .await
            .unwrap_err();
        assert_eq!(error, "missing execution store for tenant");
        assert_eq!(host.stores_ready().await, Some(false));
    }

    #[test]
    fn idempotency_id_is_scoped_to_identity_and_operation() {
        let alice = Principal {
            tenant: "acme".into(),
            actor: "alice".into(),
            scopes: BTreeSet::new(),
        };
        let bob = Principal {
            actor: "bob".into(),
            ..alice.clone()
        };
        assert_eq!(
            idempotent_id(&alice, "travel", "travel@1", "same"),
            idempotent_id(&alice, "travel", "travel@1", "same")
        );
        assert_ne!(
            idempotent_id(&alice, "travel", "travel@1", "same"),
            idempotent_id(&bob, "travel", "travel@1", "same")
        );
    }
}
