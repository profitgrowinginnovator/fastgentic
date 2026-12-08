//! Trusted deployment budgets. A store reserves its entire growth allowance before running.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use wasmtime::{ResourceLimiter, component::Component};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorePolicy {
    pub memories: usize,
    pub tables: usize,
    pub instances: usize,
    #[serde(default = "default_component_instances")]
    pub component_instances: u32,
    pub memory_bytes: usize,
    pub total_memory_bytes: usize,
    pub table_elements: usize,
    pub total_table_elements: usize,
}
fn default_component_instances() -> u32 {
    512
}
impl Default for StorePolicy {
    fn default() -> Self {
        Self {
            memories: 128,
            tables: 256,
            instances: 512,
            component_instances: default_component_instances(),
            memory_bytes: 8 << 20,
            total_memory_bytes: 128 << 20,
            table_elements: 10_000,
            total_table_elements: 128_000,
        }
    }
}
impl StorePolicy {
    pub fn validate(&self) -> wasmtime::Result<()> {
        wasmtime::ensure!(
            self.memories > 0
                && self.tables > 0
                && self.instances > 0
                && self.component_instances > 0
                && self.memory_bytes > 0
                && self.total_memory_bytes >= self.memory_bytes
                && self.table_elements > 0
                && self.total_table_elements >= self.table_elements,
            "invalid store resource limits"
        );
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub stores: usize,
    pub memory_bytes: usize,
    pub table_elements: usize,
}
impl Budget {
    fn subtract(self, other: Self) -> Option<Self> {
        Some(Self {
            stores: self.stores.checked_sub(other.stores)?,
            memory_bytes: self.memory_bytes.checked_sub(other.memory_bytes)?,
            table_elements: self.table_elements.checked_sub(other.table_elements)?,
        })
    }
    fn capacity(self, policy: &StorePolicy) -> usize {
        self.stores
            .min(self.memory_bytes / policy.total_memory_bytes)
            .min(self.table_elements / policy.total_table_elements)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allocation {
    pub store: StorePolicy,
    pub budget: Budget,
    #[serde(default)]
    pub tenant_reservations: BTreeMap<String, Budget>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourcePolicy {
    pub host: Budget,
    pub application: Allocation,
    pub infrastructure: Allocation,
    #[serde(default)]
    pub infrastructure_routes: BTreeSet<String>,
}
impl ResourcePolicy {
    pub fn local(memory: usize, stores: usize) -> Self {
        let store = StorePolicy {
            memory_bytes: memory,
            total_memory_bytes: (128 << 20).max(memory),
            ..Default::default()
        };
        let make = |n| Allocation {
            budget: Budget {
                stores: n,
                memory_bytes: store.total_memory_bytes.saturating_mul(n),
                table_elements: store.total_table_elements.saturating_mul(n),
            },
            store: store.clone(),
            tenant_reservations: BTreeMap::new(),
        };
        let application = make(stores);
        let infrastructure = make(4);
        let host = make(stores.saturating_add(4)).budget;
        Self {
            host,
            application,
            infrastructure,
            infrastructure_routes: BTreeSet::new(),
        }
    }
}
pub(crate) struct Pool {
    pub policy: StorePolicy,
    common: Arc<Semaphore>,
    tenants: BTreeMap<String, Arc<Semaphore>>,
}
impl Pool {
    fn new(a: Allocation) -> wasmtime::Result<Self> {
        a.store.validate()?;
        wasmtime::ensure!(
            a.budget.capacity(&a.store) > 0 && a.budget.stores <= Semaphore::MAX_PERMITS,
            "invalid workload budget"
        );
        let mut rest = a.budget;
        let mut tenants = BTreeMap::new();
        for (tenant, budget) in a.tenant_reservations {
            rest = rest.subtract(budget).ok_or_else(|| {
                wasmtime::Error::msg("tenant reservations exceed workload budget")
            })?;
            let n = budget.capacity(&a.store);
            wasmtime::ensure!(!tenant.is_empty() && n > 0, "invalid tenant reservation");
            tenants.insert(tenant, Arc::new(Semaphore::new(n)));
        }
        Ok(Self {
            common: Arc::new(Semaphore::new(rest.capacity(&a.store))),
            policy: a.store,
            tenants,
        })
    }
    pub fn reserve(&self, tenant: &str) -> Option<OwnedSemaphorePermit> {
        self.tenants
            .get(tenant)
            .unwrap_or(&self.common)
            .clone()
            .try_acquire_owned()
            .ok()
    }
}
pub(crate) struct Admission {
    application: Pool,
    infrastructure: Pool,
    routes: BTreeSet<String>,
}
impl Admission {
    pub fn new(policy: ResourcePolicy) -> wasmtime::Result<Self> {
        wasmtime::ensure!(
            policy
                .host
                .subtract(policy.application.budget)
                .and_then(|r| r.subtract(policy.infrastructure.budget))
                .is_some(),
            "workload reservations exceed host budget"
        );
        Ok(Self {
            application: Pool::new(policy.application)?,
            infrastructure: Pool::new(policy.infrastructure)?,
            routes: policy.infrastructure_routes,
        })
    }
    pub(crate) fn is_infrastructure(&self, route: &str) -> bool {
        self.routes.contains(route)
    }
    pub fn pool(&self, route: &str) -> &Pool {
        if self.routes.contains(route) {
            &self.infrastructure
        } else {
            &self.application
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Usage {
    pub linear_bytes: usize,
    pub table_elements: usize,
}
pub struct Meter {
    policy: StorePolicy,
    pub usage: Usage,
}
impl Meter {
    pub fn new(policy: StorePolicy) -> Self {
        Self {
            policy,
            usage: Usage::default(),
        }
    }
}
fn charge(
    current: usize,
    desired: usize,
    maximum: Option<usize>,
    limit: usize,
    total: usize,
    used: &mut usize,
) -> bool {
    let Some(delta) = desired.checked_sub(current) else {
        return false;
    };
    if desired > limit
        || maximum.is_some_and(|m| desired > m)
        || delta > total.saturating_sub(*used)
    {
        return false;
    }
    *used += delta;
    true
}
impl ResourceLimiter for Meter {
    fn memory_growing(&mut self, c: usize, d: usize, m: Option<usize>) -> wasmtime::Result<bool> {
        Ok(charge(
            c,
            d,
            m,
            self.policy.memory_bytes,
            self.policy.total_memory_bytes,
            &mut self.usage.linear_bytes,
        ))
    }
    fn table_growing(&mut self, c: usize, d: usize, m: Option<usize>) -> wasmtime::Result<bool> {
        Ok(charge(
            c,
            d,
            m,
            self.policy.table_elements,
            self.policy.total_table_elements,
            &mut self.usage.table_elements,
        ))
    }
    // Wasmtime can report failures before calling *_growing. Never refund an
    // ambiguous debit. Trap and let store teardown release its full reservation.
    fn memory_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        Err(error)
    }
    fn table_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        Err(error)
    }
    fn instances(&self) -> usize {
        self.policy.instances
    }
    fn memories(&self) -> usize {
        self.policy.memories
    }
    fn tables(&self) -> usize {
        self.policy.tables
    }
}
#[derive(Clone, Copy, Serialize)]
pub struct InstanceCounts {
    pub component_instances: u32,
    pub core_instances: u32,
}

// Use the same inliner as the locked engine, including multiplicity of reused components.
// Called only after Wasmtime has validated these exact bytes.
pub fn instance_counts(bytes: &[u8], policy: &StorePolicy) -> wasmtime::Result<InstanceCounts> {
    use wasmtime_environ::{
        ScopeVec, Tunables,
        component::{ComponentTypesBuilder, Translator},
        wasmparser::{Validator, WasmFeatures},
    };
    let scope = ScopeVec::new();
    let mut validator = Validator::new_with_features(WasmFeatures::all());
    let mut types = ComponentTypesBuilder::new(&validator);
    let tunables = Tunables::default_host();
    let (translation, _) =
        Translator::new(&tunables, &mut validator, &mut types, &scope).translate(bytes)?;
    let component = translation.component;
    let counts = InstanceCounts {
        component_instances: component.num_runtime_component_instances,
        core_instances: component.num_runtime_instances,
    };
    wasmtime::ensure!(
        counts.component_instances <= policy.component_instances
            && counts.core_instances as usize <= policy.instances,
        "component exceeds instance policy"
    );
    Ok(counts)
}
#[derive(Serialize)]
pub struct Requirements {
    #[serde(flatten)]
    pub instance_counts: InstanceCounts,
    pub memories: u32,
    pub tables: u32,
    pub largest_initial_memory_pages: Option<u64>,
    pub largest_initial_table_elements: Option<u64>,
    pub observed_initial: Usage,
    pub growth: &'static str,
}
/// No ambient imports during admission. Starting a module is metered and fuel bounded.
pub async fn inspect(
    component: &Component,
    instance_counts: InstanceCounts,
    policy: &StorePolicy,
) -> wasmtime::Result<Requirements> {
    policy.validate()?;
    let r = component
        .resources_required()
        .ok_or_else(|| wasmtime::Error::msg("unresolved imported core module"))?;
    wasmtime::ensure!(
        r.num_memories as usize <= policy.memories && r.num_tables as usize <= policy.tables,
        "component exceeds store counts"
    );
    let mut store = wasmtime::Store::new(component.engine(), Meter::new(policy.clone()));
    store.limiter(|m| m);
    store.set_fuel(5_000_000)?;
    store.fuel_async_yield_interval(Some(100_000))?;
    let mut linker = wasmtime::component::Linker::new(component.engine());
    linker.define_unknown_imports_as_traps(component)?;
    linker.instantiate_async(&mut store, component).await?;
    Ok(Requirements {
        instance_counts,
        memories: r.num_memories,
        tables: r.num_tables,
        largest_initial_memory_pages: r.max_initial_memory_size,
        largest_initial_table_elements: r.max_initial_table_size,
        observed_initial: store.data().usage.clone(),
        growth: "Runtime growth is limited per object and in aggregate by the operator policy.",
    })
}
