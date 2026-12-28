mod discovery;
pub use discovery::inspect_application;
mod prepared;
mod telemetry;
use crate::resources::{Admission, Meter, ResourcePolicy};
use crate::{
    artifact::{self, LoadError, Manifest, TrustRoots},
    contracts::*,
};
pub use prepared::PreparationStats;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use std::{future::Future, pin::Pin};
pub use telemetry::{Observation, RuntimeMetrics};
use tokio::sync::{RwLock, Semaphore};
use tokio_util::sync::CancellationToken;
use wasmtime::component::{
    __internal::{CanonicalAbiInfo, InstanceType, InterfaceType, LiftContext},
    Component, ComponentType, Instance, Lift, Linker, ResourceTable, WasmList,
};
use wasmtime::{Engine, Store};
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};
use wasmtime_wasi_http::{
    Error as HttpError, RequestOptions, WasiBody, WasiHttpCtx, WasiHttpCtxView, WasiHttpHooks,
    WasiHttpView,
};

// Wasmtime runs canonical post-return before call_async returns, so the
// guest list must be inspected and copied during lift.
struct DefinitionExport(Option<Vec<u8>>);

// SAFETY: This host type has the same canonical ABI as list<u8>. Its lift
// delegates all guest memory access and validation to Wasmtime.
unsafe impl ComponentType for DefinitionExport {
    type Lower = <Vec<u8> as ComponentType>::Lower;
    const ABI: CanonicalAbiInfo = <Vec<u8> as ComponentType>::ABI;

    fn typecheck(ty: &InterfaceType, types: &InstanceType<'_>) -> wasmtime::Result<()> {
        <Vec<u8> as ComponentType>::typecheck(ty, types)
    }
}

// SAFETY: Both representations are checked by Wasmtime before the owned
// bytes escape the lift context. Over-limit lists are never copied.
unsafe impl Lift for DefinitionExport {
    fn linear_lift_from_flat(
        cx: &mut LiftContext<'_>,
        ty: InterfaceType,
        src: &Self::Lower,
    ) -> wasmtime::Result<Self> {
        let list = WasmList::<u8>::linear_lift_from_flat(cx, ty, src)?;
        if list.len() > MAX_DEFINITION_BYTES {
            return Ok(Self(None));
        }
        Ok(Self(Some(Vec::<u8>::linear_lift_from_flat(cx, ty, src)?)))
    }

    fn linear_lift_from_memory(
        cx: &mut LiftContext<'_>,
        ty: InterfaceType,
        bytes: &[u8],
    ) -> wasmtime::Result<Self> {
        let list = WasmList::<u8>::linear_lift_from_memory(cx, ty, bytes)?;
        if list.len() > MAX_DEFINITION_BYTES {
            return Ok(Self(None));
        }
        Ok(Self(Some(Vec::<u8>::linear_lift_from_memory(
            cx, ty, bytes,
        )?)))
    }
}

/// Supplied only by the trusted embedding after authentication, never by guests.
#[derive(Clone)]
pub struct Principal {
    pub tenant: String,
    pub actor: String,
    pub scopes: BTreeSet<String>,
}
#[derive(Clone)]
pub struct Limits {
    pub memory: usize,
    pub fuel: u64,
    pub calls: usize,
    pub depth: u32,
    pub timeout: Duration,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            memory: 8 * 1024 * 1024,
            fuel: 10_000_000,
            calls: 32,
            depth: 8,
            timeout: Duration::from_secs(5),
        }
    }
}
/// Operator binding for the WASI store of one signed infrastructure route.
#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderTransport {
    pub route: String,
    pub tenant: String,
    pub capability: String,
    pub contract: String,
    pub sha256: String,
    pub endpoint: std::net::SocketAddr,
    pub required_scopes: std::collections::BTreeSet<String>,
}

#[derive(Clone)]
struct Entry {
    transport: Option<ProviderTransport>,
    plan: prepared::Plan,
    manifest: Manifest,
    release: Arc<artifact::VerifiedRelease>,
    files: Option<Arc<crate::filesystem::OwnedFiles>>,
    admission: Arc<Semaphore>,
    route: String,
}
impl Entry {
    fn version_key(&self) -> (String, String, String) {
        (
            self.route.clone(),
            self.manifest.tenant.clone(),
            self.manifest.sha256.clone(),
        )
    }
}

pub struct PreparedApplication {
    kernel: Kernel,
    entry: Entry,
}

struct Inner {
    roots: RwLock<TrustRoots>,
    routes: RwLock<BTreeMap<String, Entry>>,
    versions: RwLock<BTreeMap<(String, String, String), Entry>>,
    compiled: Arc<prepared::CodeCache>,
    diagnostics: telemetry::Diagnostics,
    limits: Limits,
    resources: Admission,
    infrastructure_fuel: BTreeMap<String, u64>,
}
#[derive(Clone)]
pub struct Kernel(
    Arc<Inner>,
    pub(crate) Option<Arc<dyn crate::access::AccessPolicy>>,
);
struct DispatchBinding {
    origin: String,
    target_digest: String,
    payload: Vec<u8>,
}
struct State {
    journal: Option<crate::execution::Journal>,
    kernel: Kernel,
    context: Context,
    depth: u32,
    cancel: CancellationToken,
    wasi: WasiCtx,
    table: ResourceTable,
    http: WasiHttpCtx,
    hooks: DeniedHttp,
    limits: Meter,
    origin: Entry,
}
impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}
impl WasiHttpView for State {
    fn http(&mut self) -> WasiHttpCtxView<'_> {
        WasiHttpCtxView {
            ctx: &mut self.http,
            table: &mut self.table,
            hooks: &mut self.hooks,
        }
    }
}
struct DeniedHttp;
type HttpResponse = Result<
    (
        http_response::Response,
        Box<dyn Future<Output = Result<(), HttpError>> + Send>,
    ),
    HttpError,
>;
// The stock WASI HTTP hook is the OS/network boundary. Default profile denies it.
mod http_response {
    pub type Response = http::Response<wasmtime_wasi_http::WasiBody>;
}
impl WasiHttpHooks for DeniedHttp {
    fn send_request(
        &mut self,
        _request: http::Request<WasiBody>,
        _options: Option<RequestOptions>,
        _completion: Box<dyn Future<Output = Result<(), HttpError>> + Send>,
    ) -> Box<dyn Future<Output = HttpResponse> + Send> {
        Box::new(async { Err(HttpError::HttpRequestDenied) })
    }
}
struct Abort(tokio::task::AbortHandle);
impl Drop for Abort {
    fn drop(&mut self) {
        self.0.abort();
    }
}
pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
}
impl Kernel {
    pub fn new(roots: TrustRoots, limits: Limits) -> Result<Self, wasmtime::Error> {
        let policy = ResourcePolicy::local(limits.memory, limits.calls);
        Self::with_policy(roots, limits, policy)
    }
    pub fn with_policy(
        roots: TrustRoots,
        limits: Limits,
        policy: ResourcePolicy,
    ) -> Result<Self, wasmtime::Error> {
        Self::with_infrastructure_fuel(roots, limits, policy, BTreeMap::new())
    }

    /// Configure fuel per infrastructure store while retaining the enclosing execution deadline.
    pub fn with_infrastructure_fuel(
        roots: TrustRoots,
        limits: Limits,
        policy: ResourcePolicy,
        infrastructure_fuel: BTreeMap<String, u64>,
    ) -> Result<Self, wasmtime::Error> {
        Self::with_preparation_source(roots, limits, policy, infrastructure_fuel, None)
    }

    /// Create a fresh admission domain. An isolated validator may reuse only
    /// a compatible resident engine and its bounded, verified code plans.
    pub fn with_preparation_source(
        roots: TrustRoots,
        limits: Limits,
        policy: ResourcePolicy,
        infrastructure_fuel: BTreeMap<String, u64>,
        source: Option<&Self>,
    ) -> Result<Self, wasmtime::Error> {
        wasmtime::ensure!(
            infrastructure_fuel
                .iter()
                .all(|(route, fuel)| policy.infrastructure_routes.contains(route) && *fuel > 0),
            "invalid infrastructure fuel configuration"
        );
        let reservation = policy
            .application
            .store
            .memory_bytes
            .max(policy.infrastructure.store.memory_bytes) as u64;
        let resources = Admission::new(policy)?;
        wasmtime::ensure!(
            limits.calls > 0
                && limits.calls <= 256
                && limits.depth > 0
                && limits.depth <= 64
                && limits.memory > 0
                && limits.memory <= 256 * 1024 * 1024
                && limits.fuel > 0
                && !limits.timeout.is_zero()
                && limits.timeout <= Duration::from_secs(300),
            "invalid limits"
        );
        let compiled = match source {
            Some(kernel) if kernel.0.compiled.reservation == reservation => {
                kernel.0.compiled.clone()
            }
            _ => Arc::new(prepared::CodeCache::new(reservation)?),
        };
        Ok(Self(
            Arc::new(Inner {
                roots: RwLock::new(roots),
                routes: RwLock::new(BTreeMap::new()),
                versions: RwLock::new(BTreeMap::new()),
                compiled,
                diagnostics: telemetry::Diagnostics::default(),
                resources,
                limits,
                infrastructure_fuel,
            }),
            None,
        ))
    }
    pub fn governed(mut self, policy: Arc<dyn crate::access::AccessPolicy>) -> Self {
        self.1 = Some(policy);
        self
    }
    pub(crate) fn execution_lease_ms(&self) -> u64 {
        (self.0.limits.timeout.as_millis() as u64 * 3).clamp(1000, 300_000)
    }
    pub async fn revoke_key(&self, key: &str) {
        if let Some(root) = self.0.roots.write().await.get_mut(key) {
            root.revoked = true;
        }
    }
    pub async fn register(
        &self,
        route: String,
        bytes: Vec<u8>,
        release: Vec<u8>,
    ) -> Result<String, LoadError> {
        self.register_scoped(route, bytes, release, vec![]).await
    }
    pub async fn register_scoped(
        &self,
        route: String,
        bytes: Vec<u8>,
        release: Vec<u8>,
        files: Vec<crate::FileGrant>,
    ) -> Result<String, LoadError> {
        self.register_with_transport(route, bytes, release, files, None)
            .await
    }

    pub async fn register_with_transport(
        &self,
        route: String,
        bytes: Vec<u8>,
        release: Vec<u8>,
        files: Vec<crate::FileGrant>,
        transport: Option<ProviderTransport>,
    ) -> Result<String, LoadError> {
        let start = std::time::Instant::now();
        let (entry, signer) = self
            .prepare_entry(route.clone(), bytes, release, files, transport, None)
            .await?;
        let digest = entry.manifest.sha256.clone();
        // Keep activation lock order and publish both maps together. The bytes,
        // signed release and root keys are immutable. Recheck all time-dependent
        // conditions and revocation after the final await, without rehashing.
        let mut versions = self.0.versions.write().await;
        let roots = self.0.roots.read().await;
        let mut routes = self.0.routes.write().await;
        let now = now();
        let root = roots.get(&signer).ok_or(LoadError::Signature)?;
        if root.revoked || root.valid_until_unix_ms <= now {
            return Err(LoadError::Signature);
        }
        if entry.manifest.valid_until_unix_ms <= now {
            return Err(LoadError::Manifest);
        }
        self.authorize(
            &entry.manifest.tenant,
            "@registry",
            "deploy",
            &route,
            &digest,
            "",
            &[],
        )
        .map_err(|_| LoadError::Manifest)?;
        if entry.files.is_none() && entry.transport.is_none() {
            versions.insert(entry.version_key(), entry.clone());
        }
        routes.insert(route, entry);
        drop(routes);
        drop(roots);
        drop(versions);
        self.stage("admission", start);
        Ok(digest)
    }

    /// Bind verified historical metadata for admission policy only. Revocation and
    /// expiry still apply to every compilation, invocation and presentation read.
    pub async fn inspect_application_metadata(
        &self,
        bytes: &[u8],
        release: &[u8],
    ) -> Result<(Manifest, bool), LoadError> {
        let roots = self.0.roots.read().await;
        let manifest = artifact::verify_historical_metadata(bytes, release, &roots)?;
        let currently_trusted = artifact::verify(bytes, release, &roots, now()).is_ok();
        Ok((manifest, currently_trusted))
    }

    /// Verify a candidate without publishing its code, routes, or retained versions.
    pub async fn stage_application(
        &self,
        route: String,
        bytes: Vec<u8>,
        release: Vec<u8>,
        baseline: &Manifest,
    ) -> Result<PreparedApplication, LoadError> {
        self.stage_application_in_batch(route, bytes, release, baseline, &[])
            .await
    }

    /// Reuse compiled code within one unpublished activation batch.
    pub async fn stage_application_in_batch(
        &self,
        route: String,
        bytes: Vec<u8>,
        release: Vec<u8>,
        baseline: &Manifest,
        prepared: &[PreparedApplication],
    ) -> Result<PreparedApplication, LoadError> {
        let (entry, _) = self
            .prepare_entry(
                route,
                bytes,
                release,
                vec![],
                None,
                Some((baseline, prepared)),
            )
            .await?;
        Ok(PreparedApplication {
            kernel: self.clone(),
            entry,
        })
    }

    async fn prepare_entry(
        &self,
        route: String,
        bytes: Vec<u8>,
        release: Vec<u8>,
        files: Vec<crate::FileGrant>,
        transport: Option<ProviderTransport>,
        activation: Option<(&Manifest, &[PreparedApplication])>,
    ) -> Result<(Entry, String), LoadError> {
        if route.is_empty() || route.len() > 256 {
            return Err(LoadError::Manifest);
        }
        let (manifest, signer, release) =
            artifact::VerifiedRelease::admit(&bytes, release, &*self.0.roots.read().await, now())?;
        if let Some((baseline, _)) = activation
            && (self.0.resources.is_infrastructure(&route)
                || manifest.tenant != baseline.tenant
                || manifest.capability != baseline.capability
                || manifest.contract != baseline.contract
                || !manifest.max_grants.is_subset(&baseline.max_grants))
        {
            return Err(LoadError::Manifest);
        }
        if let Some(binding) = &transport
            && (!self.0.resources.is_infrastructure(&route)
                || binding.route != route
                || binding.tenant != manifest.tenant
                || binding.capability != manifest.capability
                || binding.contract != manifest.contract
                || binding.sha256 != manifest.sha256
                || binding.endpoint.ip().is_unspecified()
                || binding.endpoint.ip().is_multicast()
                || binding.endpoint.port() == 0
                || binding.required_scopes.is_empty()
                || !binding.required_scopes.is_subset(&manifest.max_grants)
                || !manifest
                    .max_grants
                    .contains(&format!("tcp:connect:{}", binding.endpoint)))
        {
            return Err(LoadError::Manifest);
        }
        if files
            .iter()
            .any(|grant| !manifest.max_grants.contains(&grant.scope))
        {
            return Err(LoadError::Manifest);
        }
        let owned = crate::filesystem::acquire(files, transport.as_ref())?;
        // Unavailable resource profiles fail before expensive compilation.
        let pool = self.0.resources.pool(&route);
        let _reservation = pool.reserve(&manifest.tenant).ok_or(LoadError::Resource)?;
        let bytes = Arc::new(bytes);
        let staged = activation.and_then(|(_, batch)| {
            batch.iter().find(|candidate| {
                Arc::ptr_eq(&self.0, &candidate.kernel.0)
                    && candidate.entry.manifest.sha256 == manifest.sha256
            })
        });
        let plan = match staged {
            Some(candidate) => candidate.entry.plan.clone(),
            None => {
                self.prepare_verified(&manifest.sha256, bytes.clone())
                    .await?
            }
        };
        let counts = crate::resources::instance_counts(&bytes, &pool.policy)
            .map_err(|_| LoadError::Resource)?;
        crate::resources::inspect(plan.component(), counts, &pool.policy)
            .await
            .map_err(|_| LoadError::Resource)?;
        let admission = Arc::new(Semaphore::new(if owned.is_some() {
            1
        } else {
            Semaphore::MAX_PERMITS
        }));
        Ok((
            Entry {
                transport,
                route,
                plan,
                manifest,
                files: owned,
                admission,
                release: Arc::new(release),
            },
            signer,
        ))
    }

    /// Switch a batch of application routes together. Existing executions keep their pins.
    pub async fn activate_applications(
        &self,
        changes: &[(String, Manifest, String)],
        prepared: Vec<PreparedApplication>,
    ) -> Result<(), LoadError> {
        let mut versions = self.0.versions.write().await;
        let roots = self.0.roots.read().await;
        let mut new_versions = BTreeMap::new();
        for candidate in prepared {
            if !Arc::ptr_eq(&self.0, &candidate.kernel.0) {
                return Err(LoadError::Manifest);
            }
            let entry = candidate.entry;
            entry.release.revalidate(&roots, now())?;
            let key = entry.version_key();
            if versions
                .get(&key)
                .is_some_and(|previous| previous.release != entry.release)
                || new_versions.insert(key, entry).is_some()
            {
                return Err(LoadError::Manifest);
            }
        }
        let mut selected = BTreeMap::new();
        let mut routes = self.0.routes.write().await;
        for (route, baseline, digest) in changes {
            self.authorize(
                &baseline.tenant,
                "@registry",
                "deploy",
                route,
                digest,
                "",
                &[],
            )
            .map_err(|_| LoadError::Manifest)?;
            if self.0.resources.is_infrastructure(route) {
                return Err(LoadError::Manifest);
            }
            let key = (route.clone(), baseline.tenant.clone(), digest.clone());
            let entry = new_versions
                .get(&key)
                .or_else(|| versions.get(&key))
                .ok_or(LoadError::Manifest)?;
            let manifest = entry.release.revalidate(&roots, now())?;
            if manifest.capability != baseline.capability
                || manifest.contract != baseline.contract
                || !manifest.max_grants.is_subset(&baseline.max_grants)
                || selected.insert(route.clone(), entry.clone()).is_some()
            {
                return Err(LoadError::Manifest);
            }
        }
        versions.extend(new_versions);
        routes.extend(selected);
        Ok(())
    }

    pub async fn invoke(
        &self,
        principal: Principal,
        route: String,
        contract: String,
        execution: String,
        input: Vec<u8>,
        cancel: CancellationToken,
    ) -> StepResult {
        let context = Context {
            tenant: principal.tenant,
            actor: principal.actor,
            execution: execution.clone(),
            capability: String::new(),
            deadline_unix_ms: now().saturating_add(self.0.limits.timeout.as_millis() as u64),
            trace: execution.clone(),
            idempotency: execution,
            scopes: principal.scopes.into_iter().collect(),
        };
        self.call(context, 0, cancel, route, contract, input, None, None, None)
            .await
    }
    /// Check whether this principal may invoke the current signed application.
    pub async fn application_available(
        &self,
        principal: &Principal,
        route: &str,
        contract: &str,
    ) -> bool {
        self.application_manifest(principal, route, contract)
            .await
            .is_ok()
    }

    pub(crate) async fn application_manifest(
        &self,
        principal: &Principal,
        route: &str,
        contract: &str,
    ) -> Result<Manifest, ErrorCode> {
        if !principal.scopes.contains(&format!("invoke:{route}")) {
            return Err(ErrorCode::Denied);
        }
        let entry = self.entry(route, &principal.tenant).await?;
        if entry.files.is_some() || entry.transport.is_some() || entry.manifest.contract != contract
        {
            return Err(ErrorCode::Incompatible);
        }
        self.authorize(
            &principal.tenant,
            &principal.actor,
            "discover",
            route,
            &entry.manifest.sha256,
            "",
            &[],
        )?;
        Ok(entry.manifest)
    }
    pub async fn export_pinned_definition(
        &self,
        principal: &Principal,
        route: &str,
        contract: &str,
        digest: &str,
    ) -> Result<(String, Vec<u8>), ErrorCode> {
        if !principal.scopes.contains(&format!("invoke:{route}")) {
            return Err(ErrorCode::Denied);
        }
        let entry = self.entry(route, &principal.tenant).await?;
        if entry.files.is_some()
            || entry.transport.is_some()
            || entry.manifest.contract != contract
            || entry.manifest.sha256 != digest
        {
            return Err(ErrorCode::Incompatible);
        }
        let capability = entry.manifest.capability.clone();
        let definition = self
            .export_entry_definition(principal.clone(), entry)
            .await?;
        Ok((capability, definition))
    }

    pub async fn export_definition(
        &self,
        principal: Principal,
        route: String,
    ) -> Result<Vec<u8>, ErrorCode> {
        let entry = self.entry(&route, &principal.tenant).await?;
        if !principal.scopes.contains(&format!("invoke:{route}")) {
            return Err(ErrorCode::Denied);
        }
        self.export_entry_definition(principal, entry).await
    }

    pub async fn authorized_execution_state(
        &self,
        binding: &crate::ExecutionStoreBinding,
        principal: &Principal,
        id: &str,
    ) -> Result<fastgentic_contracts::execution::Execution, ErrorCode> {
        self.authorized_execution_state_with_visibility(binding, principal, id)
            .await
            .map(|(record, _)| record)
    }

    pub async fn authorized_execution_state_with_visibility(
        &self,
        binding: &crate::ExecutionStoreBinding,
        principal: &Principal,
        id: &str,
    ) -> Result<(fastgentic_contracts::execution::Execution, bool), ErrorCode> {
        let record = self.execution_status(binding, principal, id).await?;
        self.saved_receipt_visibility(principal, record).await
    }

    /// Existing executions do not record the original data grants. Limit saved
    /// output to callers who still hold every grant the artifact could use.
    pub async fn authorized_saved_receipt(
        &self,
        principal: &Principal,
        record: fastgentic_contracts::execution::Execution,
    ) -> Result<fastgentic_contracts::execution::Execution, ErrorCode> {
        self.saved_receipt_visibility(principal, record)
            .await
            .map(|(record, _)| record)
    }

    async fn saved_receipt_visibility(
        &self,
        principal: &Principal,
        mut record: fastgentic_contracts::execution::Execution,
    ) -> Result<(fastgentic_contracts::execution::Execution, bool), ErrorCode> {
        if record.actor != principal.actor
            || record.tenant != principal.tenant
            || !principal
                .scopes
                .contains(&format!("invoke:{}", record.route))
        {
            return Err(ErrorCode::Denied);
        }
        self.authorize(
            &principal.tenant,
            &principal.actor,
            "read",
            &record.route,
            &record.application_digest,
            &record.id,
            &[],
        )?;
        let entry = self.authorized_execution_entry(principal, &record).await?;
        let redacted = !entry.manifest.max_grants.is_subset(&principal.scopes)
            && record.output_json.take().is_some();
        Ok((record, redacted))
    }

    async fn authorized_execution_entry(
        &self,
        principal: &Principal,
        record: &fastgentic_contracts::execution::Execution,
    ) -> Result<Entry, ErrorCode> {
        let entry = self
            .retained_entry(&record.route, &principal.tenant, &record.application_digest)
            .await
            .ok_or(ErrorCode::Unavailable)?;
        entry
            .release
            .revalidate(&*self.0.roots.read().await, now())
            .map_err(|_| ErrorCode::Denied)?;
        if entry.manifest.contract != record.contract
            || entry.manifest.capability != record.capability
        {
            return Err(ErrorCode::Incompatible);
        }
        Ok(entry)
    }

    pub async fn export_execution_definition(
        &self,
        binding: &crate::ExecutionStoreBinding,
        principal: Principal,
        id: &str,
    ) -> Result<(fastgentic_contracts::execution::Execution, Vec<u8>), ErrorCode> {
        let record = self.execution_status(binding, &principal, id).await?;
        let entry = self.authorized_execution_entry(&principal, &record).await?;
        let mut record = record;
        if !entry.manifest.max_grants.is_subset(&principal.scopes) {
            record.output_json = None;
        }
        let definition = self.export_entry_definition(principal, entry).await?;
        Ok((record, definition))
    }

    pub async fn conversation_message(
        &self,
        binding: &crate::ExecutionStoreBinding,
        principal: &Principal,
        conversation: &str,
        execution: &str,
        output: bool,
    ) -> Result<Option<String>, ErrorCode> {
        let record = self.execution_status(binding, principal, execution).await?;
        if record.parent.is_some()
            || record.conversation.as_deref().unwrap_or(&record.id) != conversation
        {
            return Err(ErrorCode::Denied);
        }
        self.authorize(
            &principal.tenant,
            &principal.actor,
            "read",
            &record.route,
            &record.application_digest,
            &record.id,
            &[],
        )?;
        let entry = self.authorized_execution_entry(principal, &record).await?;
        if !entry.manifest.max_grants.is_subset(&principal.scopes) {
            return Err(ErrorCode::Denied);
        }
        let definition = self
            .export_entry_definition(principal.clone(), entry)
            .await?;
        let definition: serde_json::Value =
            serde_json::from_slice(&definition).map_err(|_| ErrorCode::Incompatible)?;
        if definition["conversations"][&record.capability]["scope"]
            .as_str()
            .is_none_or(|scope| {
                !scope.starts_with("conversation:") || !principal.scopes.contains(scope)
            })
        {
            return Err(ErrorCode::Denied);
        }
        Ok(if output {
            record.output_json
        } else {
            Some(record.input_json)
        })
    }

    /// Load the signed definition for an existing delivery grant. Callers use
    /// this to resolve a submitted action and must not expose the definition.
    pub async fn resolve_delivery_definition(
        &self,
        binding: &crate::ExecutionStoreBinding,
        principal: &Principal,
        id: &str,
    ) -> Result<(fastgentic_contracts::execution::Execution, Vec<u8>), ErrorCode> {
        use fastgentic_contracts::execution::{Request, Response};
        if binding.principal.tenant != principal.tenant {
            return Err(ErrorCode::Denied);
        }
        let Response::Execution(record) = self
            .store_request(binding, &Request::Get { id: id.into() })
            .await?
        else {
            return Err(ErrorCode::Incompatible);
        };
        self.delivery_definition(principal, *record).await
    }

    /// Only filter candidates after the store authenticated and answered.
    pub async fn find_delivery_definition(
        &self,
        binding: &crate::ExecutionStoreBinding,
        principal: &Principal,
        id: &str,
    ) -> Result<Option<(fastgentic_contracts::execution::Execution, Vec<u8>)>, ErrorCode> {
        use fastgentic_contracts::execution::{Request, Response};
        if binding.principal.tenant != principal.tenant {
            return Err(ErrorCode::Denied);
        }
        let record = match self
            .store_request(binding, &Request::Find { id: id.into() })
            .await?
        {
            Response::Execution(record) => record,
            Response::Missing { .. } => return Ok(None),
            _ => return Err(ErrorCode::Incompatible),
        };
        match self.delivery_definition(principal, *record).await {
            Ok(value) => Ok(Some(value)),
            Err(ErrorCode::Denied) => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn delivery_definition(
        &self,
        principal: &Principal,
        record: fastgentic_contracts::execution::Execution,
    ) -> Result<(fastgentic_contracts::execution::Execution, Vec<u8>), ErrorCode> {
        use fastgentic_contracts::execution::Status;
        if record.tenant != principal.tenant
            || record.status != Status::Waiting
            || record.subscription.as_ref().is_none_or(|subscription| {
                !principal
                    .scopes
                    .contains(&format!("deliver:{subscription}"))
            })
        {
            return Err(ErrorCode::Denied);
        }
        self.authorize(
            &principal.tenant,
            &principal.actor,
            "read",
            &record.route,
            &record.application_digest,
            &record.id,
            &[],
        )?;
        let entry = self.authorized_execution_entry(principal, &record).await?;
        let definition = self
            .export_entry_definition(principal.clone(), entry)
            .await?;
        Ok((record, definition))
    }

    /// Resolve a pinned definition for a legacy raw producer. The host checks
    /// the action declaration before admitting any caller-supplied payload.
    pub async fn raw_delivery_definition(
        &self,
        binding: &crate::ExecutionStoreBinding,
        principal: &Principal,
        id: &str,
        subscription: &str,
    ) -> Result<(String, Vec<u8>), ErrorCode> {
        use fastgentic_contracts::execution::{Request, Response};
        if binding.principal.tenant != principal.tenant
            || !principal
                .scopes
                .contains(&format!("deliver:{subscription}"))
        {
            return Err(ErrorCode::Denied);
        }
        let Response::Execution(record) = self
            .store_request(binding, &Request::Get { id: id.to_owned() })
            .await?
        else {
            return Err(ErrorCode::Incompatible);
        };
        self.authorize(
            &principal.tenant,
            &principal.actor,
            "read",
            &record.route,
            &record.application_digest,
            &record.id,
            &[],
        )?;
        let entry = self.authorized_execution_entry(principal, &record).await?;
        let definition = self
            .export_entry_definition(principal.clone(), entry)
            .await?;
        Ok((record.capability, definition))
    }

    async fn export_entry_definition(
        &self,
        principal: Principal,
        entry: Entry,
    ) -> Result<Vec<u8>, ErrorCode> {
        self.authorize(
            &principal.tenant,
            &principal.actor,
            "export",
            &entry.route,
            &entry.manifest.sha256,
            "",
            &[],
        )?;
        let _slot = self
            .0
            .resources
            .pool(&entry.route)
            .reserve(&principal.tenant)
            .ok_or(ErrorCode::Exhausted)?;
        let ctx = Context {
            tenant: principal.tenant,
            actor: principal.actor,
            execution: "describe".into(),
            capability: entry.manifest.capability.clone(),
            deadline_unix_ms: now() + 1000,
            trace: String::new(),
            idempotency: String::new(),
            scopes: vec![],
        };
        let future = async {
            let (mut store, instance) = self
                .instantiate(&entry, ctx, 0, CancellationToken::new(), None, None)
                .await
                .map_err(|_| ErrorCode::Incompatible)?;
            let interface = instance
                .get_export(&mut store, None, ABI)
                .ok_or(ErrorCode::Incompatible)?
                .1;
            let export = instance
                .get_export(&mut store, Some(&interface), "export-definition")
                .ok_or(ErrorCode::Incompatible)?
                .1;
            let func = instance
                .get_typed_func::<(), (DefinitionExport,)>(&mut store, export)
                .map_err(|_| ErrorCode::Incompatible)?;
            let (DefinitionExport(bytes),) = func
                .call_async(&mut store, ())
                .await
                .map_err(|_| ErrorCode::Internal)?;
            bytes.ok_or(ErrorCode::InvalidInput)
        };
        tokio::time::timeout(self.0.limits.timeout, future)
            .await
            .map_err(|_| ErrorCode::Timeout)?
    }
    async fn entry(&self, route: &str, tenant: &str) -> Result<Entry, ErrorCode> {
        let entry = self
            .0
            .routes
            .read()
            .await
            .get(route)
            .cloned()
            .ok_or(ErrorCode::Unavailable)?;
        // Revalidate revocation, expiry and digest at every invocation/resume.
        entry
            .release
            .revalidate(&*self.0.roots.read().await, now())
            .map_err(|_| ErrorCode::Denied)?;
        if entry.manifest.tenant != tenant {
            return Err(ErrorCode::Denied);
        }
        Ok(entry)
    }
    async fn retained_entry(&self, route: &str, tenant: &str, digest: &str) -> Option<Entry> {
        self.0
            .versions
            .read()
            .await
            .get(&(route.to_owned(), tenant.to_owned(), digest.to_owned()))
            .cloned()
    }

    async fn dependency_entry(
        &self,
        route: &str,
        tenant: &str,
        origin_digest: &str,
    ) -> Result<Entry, ErrorCode> {
        let Some(entry) = self.retained_entry(route, tenant, origin_digest).await else {
            return self.entry(route, tenant).await;
        };
        entry
            .release
            .revalidate(&*self.0.roots.read().await, now())
            .map_err(|_| ErrorCode::Denied)?;
        Ok(entry)
    }

    pub(crate) async fn delegated_application_manifest(
        &self,
        principal: &Principal,
        route: &str,
        contract: &str,
        origin_digest: &str,
    ) -> Result<Manifest, ErrorCode> {
        if !principal.scopes.contains(&format!("invoke:{route}")) {
            return Err(ErrorCode::Denied);
        }
        let entry = self
            .dependency_entry(route, &principal.tenant, origin_digest)
            .await?;
        if entry.files.is_some() || entry.transport.is_some() || entry.manifest.contract != contract
        {
            return Err(ErrorCode::Incompatible);
        }
        Ok(entry.manifest)
    }

    /// Invoke the signed application version recorded in a claimed execution.
    pub(crate) async fn resume_step(
        &self,
        principal: Principal,
        execution: &fastgentic_contracts::execution::Execution,
        journal: crate::execution::Journal,
        cancel: CancellationToken,
    ) -> StepResult {
        if principal.tenant != execution.tenant || principal.actor != execution.actor {
            return StepResult::failed(ErrorCode::Denied);
        }
        let mut scopes = principal.scopes;
        match (&execution.parent, &execution.delegated_scopes) {
            (_, Some(ceiling)) => scopes.retain(|scope| ceiling.contains(scope)),
            (Some(_), None) => return StepResult::failed(ErrorCode::Denied),
            (None, None) => {}
        }
        let checkpoint = match execution
            .checkpoint_hex
            .as_deref()
            .map(hex::decode)
            .transpose()
        {
            Ok(value) => value,
            Err(_) => return StepResult::failed(ErrorCode::Incompatible),
        };
        let deadline = now().saturating_add(self.0.limits.timeout.as_millis() as u64);
        let context = Context {
            tenant: principal.tenant,
            actor: principal.actor,
            execution: execution.id.clone(),
            capability: String::new(),
            deadline_unix_ms: execution.deadline.unwrap_or(deadline).min(deadline),
            trace: execution.trace_id.clone(),
            idempotency: format!("{}:{}", execution.id, execution.attempt),
            scopes: scopes.into_iter().collect(),
        };
        self.call(
            context,
            0,
            cancel,
            execution.route.clone(),
            execution.contract.clone(),
            execution.next_input_json.as_bytes().to_vec(),
            Some(journal),
            Some((execution.application_digest.clone(), checkpoint)),
            None,
        )
        .await
    }
    #[allow(clippy::too_many_arguments)]
    fn call(
        &self,
        mut context: Context,
        depth: u32,
        cancel: CancellationToken,
        route: String,
        contract: String,
        input: Vec<u8>,
        journal: Option<crate::execution::Journal>,
        resume: Option<(String, Option<Vec<u8>>)>,
        dispatch: Option<DispatchBinding>,
    ) -> Pin<Box<dyn Future<Output = StepResult> + Send + '_>> {
        Box::pin(async move {
            use tracing::Instrument;
            let started = std::time::Instant::now();
            let mut observation = self.0.diagnostics.begin(&context, &route, depth);
            let span = tracing::info_span!(
                "invocation",
                depth,
                trace = observation
                    .as_ref()
                    .map(|r| r.trace.as_str())
                    .unwrap_or_default()
            );
            let result = async {
                if cancel.is_cancelled() {
                    return StepResult::failed(ErrorCode::Cancelled);
                }
                if now() >= context.deadline_unix_ms {
                    return StepResult::failed(ErrorCode::Timeout);
                }
                if depth > self.0.limits.depth {
                    return StepResult::failed(ErrorCode::Denied);
                }
                if input.len() > MAX_PAYLOAD
                    || serde_json::from_slice::<serde_json::Value>(&input).is_err()
                {
                    return StepResult::failed(ErrorCode::InvalidInput);
                }
                if context.actor.is_empty()
                    || context.actor.len() > 128
                    || context.tenant.is_empty()
                    || context.tenant.len() > 128
                    || context.execution.is_empty()
                    || context.execution.len() > 128
                    // An authenticated identity can span multiple applications.
                    // The verified manifest below still caps each guest at 64.
                    || context.scopes.len() > 128
                {
                    return StepResult::failed(ErrorCode::Denied);
                }
                let (resolved, checkpoint) = if let Some((digest, checkpoint)) = resume {
                    let Some(entry) = self.retained_entry(&route, &context.tenant, &digest).await
                    else {
                        return StepResult::failed(ErrorCode::Unavailable);
                    };
                    if entry
                        .release
                        .revalidate(&*self.0.roots.read().await, now())
                        .is_err()
                    {
                        return StepResult::failed(ErrorCode::Denied);
                    }
                    (Ok(entry), checkpoint)
                } else {
                    (self.entry(&route, &context.tenant).await, None)
                };
                let entry = match resolved {
                    Ok(v) => v,
                    Err(e) => return StepResult::failed(e),
                };
                if depth > 0 && entry.files.is_some() && journal.is_none() {
                    return StepResult::failed(ErrorCode::Denied);
                }
                if contract != entry.manifest.contract {
                    return StepResult::failed(ErrorCode::Incompatible);
                }
                if !context.scopes.contains(&format!("invoke:{route}")) {
                    return StepResult::failed(ErrorCode::Denied);
                }
                context
                    .scopes
                    .retain(|scope| entry.manifest.max_grants.contains(scope));
                if let Some(row) = &mut observation { row.digest = Some(entry.manifest.sha256.clone()); }
                context.capability = entry.manifest.capability.clone();
                let Some(_slot) = self.0.resources.pool(&route).reserve(&context.tenant) else {
                    return StepResult::failed(ErrorCode::Exhausted);
                };
                let deadline = Duration::from_millis(context.deadline_unix_ms.saturating_sub(now()));
                // Fresh store per call. The host never holds guest locks across await.
                let endpoint = entry
                    .transport
                    .as_ref()
                    .filter(|binding| {
                        binding
                            .required_scopes
                            .iter()
                            .all(|s| context.scopes.contains(s))
                    })
                    .map(|binding| binding.endpoint);
                let run = async {
                    let _admission = entry
                        .admission
                        .clone()
                        .acquire_owned()
                        .await
                        .map_err(|_| ErrorCode::Unavailable)?;
                    self.authorize(
                        &context.tenant,
                        &context.actor,
                        if depth == 0 { "invoke" } else { "effect" },
                        &route,
                        &entry.manifest.sha256,
                        &context.execution,
                        &input,
                    )?;
                    if let Some(binding) = dispatch {
                        if binding.target_digest != entry.manifest.sha256 {
                            return Err(ErrorCode::Denied);
                        }
                        self.authorize(
                            &context.tenant, &context.actor, "dispatch", &route,
                            &binding.origin, &context.execution, &binding.payload,
                        )?;
                    }
                    let (mut store, instance) = self
                        .instantiate(
                            &entry,
                            context.clone(),
                            depth,
                            cancel.clone(),
                            journal,
                            endpoint,
                        )
                        .await
                        .map_err(|_| ErrorCode::Incompatible)?;
                    let interface = instance
                        .get_export(&mut store, None, ABI)
                        .ok_or(ErrorCode::Incompatible)?
                        .1;
                    let export = instance
                        .get_export(&mut store, Some(&interface), "step")
                        .ok_or(ErrorCode::Incompatible)?
                        .1;
                    let step = instance
                        .get_typed_func::<(Context, Vec<u8>, Option<Vec<u8>>), (StepResult,)>(
                            &mut store, export,
                        )
                        .map_err(|_| ErrorCode::Incompatible)?;
                    let (result,) = store
                        .run_concurrent(async |a| {
                            step.call_concurrent(a, (context, input, checkpoint)).await
                        })
                        .await
                        .map_err(trap_code)?
                        .map_err(trap_code)?;
                    if !result.valid_wire_result() {
                        return Err(ErrorCode::InvalidInput);
                    }
                    Ok(result)
                };
                tokio::select! {
                    biased;
                    _=cancel.cancelled()=>StepResult::failed(ErrorCode::Cancelled),
                    value=tokio::time::timeout(deadline,run)=>match value {Ok(Ok(value))=>value,Ok(Err(code))=>StepResult::failed(code),Err(_)=>StepResult::failed(ErrorCode::Timeout)},
                }
            }.instrument(span).await;
            self.0.diagnostics.finish(observation, started, &result);
            result
        })
    }
    async fn instantiate(
        &self,
        entry: &Entry,
        context: Context,
        depth: u32,
        cancel: CancellationToken,
        journal: Option<crate::execution::Journal>,
        endpoint: Option<std::net::SocketAddr>,
    ) -> wasmtime::Result<(Store<State>, Instance)> {
        let mut wasi = WasiCtxBuilder::new();
        let scopes = context.scopes.clone();
        wasi.allow_tcp(
            endpoint.is_some()
                || scopes
                    .iter()
                    .any(|s| s.starts_with("tcp:connect:") || s.starts_with("tcp:listen:")),
        );
        wasi.socket_addr_check(move |addr, purpose| {
            use wasmtime_wasi::sockets::SocketAddrUse::*;
            let allowed = match purpose {
                TcpConnect => {
                    endpoint == Some(addr) || scopes.contains(&format!("tcp:connect:{addr}"))
                }
                TcpBind if addr.ip().is_unspecified() && addr.port() == 0 => {
                    endpoint.is_some() || scopes.iter().any(|s| s.starts_with("tcp:connect:"))
                }
                TcpBind | TcpListen => {
                    addr.ip().is_loopback()
                        && addr.port() != 0
                        && scopes.contains(&format!("tcp:listen:{addr}"))
                }
                TcpAccept => {
                    addr.ip().is_loopback() && scopes.iter().any(|s| s.starts_with("tcp:listen:"))
                }
                _ => false,
            };
            Box::pin(async move { allowed })
        });
        if let Some(files) = &entry.files {
            for grant in &files.grants {
                if context.scopes.contains(&grant.scope)
                    && (grant.scope.starts_with("fs:") || endpoint.is_some())
                {
                    wasi.preopened_dir(
                        &grant.path,
                        &grant.guest_path,
                        if grant.read_only {
                            wasmtime_wasi::FsPerms::ReadOnly
                        } else {
                            wasmtime_wasi::FsPerms::ReadWrite
                        },
                    )?;
                }
            }
        }
        let mut store = Store::new(
            &self.0.compiled.engine,
            State {
                journal,
                kernel: self.clone(),
                origin: entry.clone(),
                context,
                depth,
                cancel,
                wasi: wasi.build(),
                table: ResourceTable::new(),
                http: WasiHttpCtx::new(),
                hooks: DeniedHttp,
                limits: Meter::new(self.0.resources.pool(&entry.route).policy.clone()),
            },
        );
        store.limiter(|state| &mut state.limits);
        store.set_fuel(
            self.0
                .infrastructure_fuel
                .get(&entry.route)
                .copied()
                .unwrap_or(self.0.limits.fuel),
        )?;
        store.fuel_async_yield_interval(Some(100_000))?;
        let instance = entry.plan.instantiate_async(&mut store).await?;
        Ok((store, instance))
    }
    fn linker(engine: &Engine) -> wasmtime::Result<Linker<State>> {
        let mut linker: Linker<State> = Linker::new(engine);
        wasmtime_wasi::p3::add_to_linker(&mut linker)?;
        wasmtime_wasi_http::p3::add_to_linker(&mut linker)?;
        linker
            .instance("fastgentic:runtime/host@0.1.0")?
            .func_wrap_concurrent(
                "dispatch",
                |a,
                 (grant, target, contract, input, effect): (
                    String,
                    String,
                    String,
                    Vec<u8>,
                    String,
                )| {
                    Box::pin(async move {
                        let (kernel, context, depth, cancel, origin, journal) =
                            a.with(|mut state| {
                                let s = state.data_mut();
                                (
                                    s.kernel.clone(),
                                    s.context.clone(),
                                    s.depth,
                                    s.cancel.child_token(),
                                    s.origin.clone(),
                                    s.journal.clone(),
                                )
                            });
                        // Exclusive resource handlers cannot suspend in a nested
                        // component call while retaining their admission permit.
                        if origin.files.is_some() || depth >= kernel.0.limits.depth {
                            return Ok((StepResult::failed(ErrorCode::Denied),));
                        }
                        if origin
                            .release
                            .revalidate(&*kernel.0.roots.read().await, now())
                            .is_err()
                        {
                            return Ok((StepResult::failed(ErrorCode::Denied),));
                        }
                        if grant != format!("invoke:{target}")
                            || !context.scopes.contains(&grant)
                            || effect.is_empty()
                            || effect.len() > 128
                        {
                            return Ok((StepResult::failed(ErrorCode::Denied),));
                        }
                        let callee = match kernel
                            .dependency_entry(&target, &context.tenant, &origin.manifest.sha256)
                            .await
                        {
                            Ok(entry) => entry,
                            Err(code) => return Ok((StepResult::failed(code),)),
                        };
                        if callee.manifest.contract != contract {
                            return Ok((StepResult::failed(ErrorCode::Incompatible),));
                        }
                        if callee.files.is_some() && journal.is_none() {
                            return Ok((StepResult::failed(ErrorCode::Denied),));
                        }
                        let child = kernel.clone();
                        let mut task = tokio::spawn(async move {
                            // Run the policy engine on the executor stack, outside the guest fiber.
                            if child
                                .authorize(
                                    &context.tenant,
                                    &context.actor,
                                    "effect",
                                    &target,
                                    &callee.manifest.sha256,
                                    &context.execution,
                                    &input,
                                )
                                .is_err()
                            {
                                return StepResult::failed(ErrorCode::Denied);
                            }
                            // Check before the journal can return an already completed effect.
                            let binding = serde_json::to_vec(&(
                                &effect,
                                &contract,
                                &callee.manifest.sha256,
                                crate::artifact::digest(&input),
                            ))
                            .expect("strings");
                            if child
                                .authorize(
                                    &context.tenant,
                                    &context.actor,
                                    "dispatch",
                                    &target,
                                    &origin.manifest.sha256,
                                    &context.execution,
                                    &binding,
                                )
                                .is_err()
                            {
                                return StepResult::failed(ErrorCode::Denied);
                            }
                            let dispatch = DispatchBinding {
                                origin: origin.manifest.sha256,
                                target_digest: callee.manifest.sha256.clone(),
                                payload: binding,
                            };
                            let pin = (callee.files.is_none() && callee.transport.is_none())
                                .then_some((callee.manifest.sha256, None));
                            let action = child.call(
                                context,
                                depth + 1,
                                cancel,
                                target.clone(),
                                contract.clone(),
                                input.clone(),
                                journal.as_ref().map(|j| j.child(&effect)),
                                pin,
                                Some(dispatch),
                            );
                            if let Some(journal) = journal {
                                journal
                                    .dispatch(&child, effect, target, contract, input, action)
                                    .await
                            } else {
                                action.await
                            }
                        });
                        let _abort = Abort(task.abort_handle());
                        let value = (&mut task)
                            .await
                            .map_err(|_| wasmtime::format_err!("dispatch task failed"))?;
                        Ok((value,))
                    })
                },
            )?;
        linker
            .instance("fastgentic:execution/delegation@0.1.0")?
            .func_wrap_concurrent(
                "spawn",
                |access,
                 (target, contract, input, scopes, effect): (
                    String,
                    String,
                    Vec<u8>,
                    Vec<String>,
                    String,
                )| {
                    Box::pin(async move {
                        let (kernel, journal, context, origin, depth) = access.with(|mut state| {
                            let s = state.data_mut();
                            (
                                s.kernel.clone(),
                                s.journal.clone(),
                                s.context.clone(),
                                s.origin.clone(),
                                s.depth,
                            )
                        });
                        let Some(journal) = journal else {
                            return Ok((StepResult::failed(ErrorCode::Denied),));
                        };
                        if origin.files.is_some()
                            || depth >= kernel.0.limits.depth
                            || origin
                                .release
                                .revalidate(&*kernel.0.roots.read().await, now())
                                .is_err()
                        {
                            return Ok((StepResult::failed(ErrorCode::Denied),));
                        }
                        let mut task = tokio::spawn(async move {
                            journal
                                .spawn(
                                    &kernel,
                                    context,
                                    target,
                                    contract,
                                    input,
                                    scopes,
                                    effect,
                                    &origin.manifest.sha256,
                                )
                                .await
                        });
                        let _abort = Abort(task.abort_handle());
                        let result = (&mut task)
                            .await
                            .map_err(|_| wasmtime::format_err!("child start failed"))?;
                        Ok((match result {
                            Ok(id) => StepResult::Completed(id.into_bytes()),
                            Err(code) => StepResult::failed(code),
                        },))
                    })
                },
            )?;
        Ok(linker)
    }
}

// Validate the immutable signed component once, before making a route visible.
fn validate_application(component: &Component) -> Result<(), LoadError> {
    use wasmtime::component::types::ComponentItem;
    let (ComponentItem::ComponentInstance(_), interface) =
        component.get_export(None, ABI).ok_or(LoadError::Abi)?
    else {
        return Err(LoadError::Abi);
    };
    let ty = component.component_type();
    if ty.imports(component.engine()).any(|(name, _)| {
        name.starts_with("wasi:")
            && !name
                .split_once('@')
                .is_some_and(|(_, version)| version.starts_with("0.3."))
    }) {
        return Err(LoadError::Abi);
    }
    for name in ["describe", "export-definition", "step"] {
        let (ComponentItem::ComponentFunc(f), _) = component
            .get_export(Some(&interface), name)
            .ok_or(LoadError::Abi)?
        else {
            return Err(LoadError::Abi);
        };
        if f.async_() != (name == "step") {
            return Err(LoadError::Abi);
        }
        if name == "step" {
            f.typecheck::<(Context, Vec<u8>, Option<Vec<u8>>), (StepResult,)>(&ty.instance_type())
        } else {
            f.typecheck::<(), (Vec<u8>,)>(&ty.instance_type())
        }
        .map_err(|_| LoadError::Abi)?;
    }
    Ok(())
}
fn trap_code(error: wasmtime::Error) -> ErrorCode {
    if error.downcast_ref::<wasmtime::Trap>() == Some(&wasmtime::Trap::OutOfFuel) {
        ErrorCode::Exhausted
    } else {
        ErrorCode::Internal
    }
}
