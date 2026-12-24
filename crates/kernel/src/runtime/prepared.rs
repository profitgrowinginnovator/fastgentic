//! Engine-local code only. A plan must never contain a principal, grants,
//! transport, files, a Store or an instance. The linker obtains these from
//! the fresh State at invocation. The last engine owner drops the cache.
use super::{Kernel, State, validate_application};
use crate::artifact::{self, LoadError};
use std::{collections::VecDeque, sync::Arc, time::Duration};
use tokio::sync::{Mutex, Semaphore};
use wasmtime::component::{Component, InstancePre};
use wasmtime::{Config, Engine};

pub(super) type Plan = Arc<InstancePre<State>>;
const MAX_PLANS: usize = 8;
const MAX_SOURCE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Default)]
struct Plans {
    entries: VecDeque<(String, usize, Plan)>,
    bytes: usize,
    hits: u64,
    compilations: u64,
}

impl Plans {
    fn lookup(&mut self, digest: &str) -> Option<Plan> {
        let index = self.entries.iter().position(|(key, _, _)| key == digest)?;
        let item = self.entries.remove(index)?;
        let plan = item.2.clone();
        self.entries.push_back(item);
        self.hits = self.hits.saturating_add(1);
        Some(plan)
    }

    fn insert(&mut self, digest: String, bytes: usize, plan: Plan) {
        self.compilations = self.compilations.saturating_add(1);
        if bytes > MAX_SOURCE_BYTES {
            return;
        }
        while self.entries.len() >= MAX_PLANS || self.bytes + bytes > MAX_SOURCE_BYTES {
            if let Some((_, size, _)) = self.entries.pop_front() {
                self.bytes -= size;
            }
        }
        self.bytes += bytes;
        self.entries.push_back((digest, bytes, plan));
    }
}

pub(super) struct CodeCache {
    pub(super) engine: Engine,
    // The only variable engine setting. Match every future setting here too.
    pub(super) reservation: u64,
    plans: Mutex<Plans>,
    compiler: Arc<Semaphore>,
}

impl CodeCache {
    pub(super) fn engine_config(reservation: u64) -> Config {
        let mut config = Config::new();
        config
            .memory_reservation(reservation)
            .memory_reservation_for_growth(0)
            .wasm_threads(false)
            .wasm_component_model_async(true)
            .wasm_component_model_threading(true)
            .consume_fuel(true);
        config
    }

    pub(super) fn new(reservation: u64) -> wasmtime::Result<Self> {
        Ok(Self {
            engine: Engine::new(&Self::engine_config(reservation))?,
            reservation,
            plans: Mutex::default(),
            compiler: Arc::new(Semaphore::new(1)),
        })
    }
}

/// Operator diagnostics. Source bytes bound speculative retention, not RSS.
/// Active routes and historical execution pins own their plans separately.
#[derive(Debug, Clone, Copy)]
pub struct PreparationStats {
    pub plans: usize,
    pub source_bytes: usize,
    pub hits: u64,
    pub compilations: u64,
}

impl Kernel {
    pub async fn preparation_stats(&self) -> PreparationStats {
        let cache = self.0.compiled.plans.lock().await;
        PreparationStats {
            plans: cache.entries.len(),
            source_bytes: cache.bytes,
            hits: cache.hits,
            compilations: cache.compilations,
        }
    }

    /// Trusted embedding opt-in. Prepare one verified component without
    /// instantiating it or publishing a route. Readiness still requires
    /// successful admission. A timeout never publishes a late result.
    pub async fn warm_component(
        &self,
        bytes: Vec<u8>,
        release: &[u8],
        budget: Duration,
    ) -> Result<(), LoadError> {
        if budget.is_zero() || budget > Duration::from_secs(300) {
            return Err(LoadError::Resource);
        }
        let start = std::time::Instant::now();
        let deadline = tokio::time::Instant::now() + budget;
        tokio::time::timeout_at(deadline, async {
            let roots = self.0.roots.read().await;
            let manifest = artifact::verify(&bytes, release, &roots, super::now())?;
            drop(roots);
            if tokio::time::Instant::now() >= deadline {
                return Err(LoadError::Resource);
            }
            let bytes = Arc::new(bytes);
            self.prepare_verified(&manifest.sha256, bytes.clone())
                .await?;
            artifact::verify(&bytes, release, &*self.0.roots.read().await, super::now())?;
            // Synchronous verification can overrun a cooperative timeout.
            if tokio::time::Instant::now() >= deadline {
                return Err(LoadError::Resource);
            }
            self.stage("warmup", start);
            Ok(())
        })
        .await
        .map_err(|_| LoadError::Resource)?
    }

    // Private to runtime. Only callers that just verified these immutable
    // bytes and their signed manifest may supply a key.
    pub(super) async fn prepare_verified(
        &self,
        digest: &str,
        bytes: Arc<Vec<u8>>,
    ) -> Result<Plan, LoadError> {
        let start = std::time::Instant::now();
        let cache = &self.0.compiled;
        if let Some(plan) = cache.plans.lock().await.lookup(digest) {
            self.stage("cache-hit", start);
            return Ok(plan);
        }
        // Single flight per engine. Cache hits do not wait on unrelated misses.
        let permit = cache
            .compiler
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| LoadError::Resource)?;
        if let Some(plan) = cache.plans.lock().await.lookup(digest) {
            self.stage("cache-hit", start);
            return Ok(plan);
        }
        self.stage("cache-miss", start);
        let compile = std::time::Instant::now();
        let engine = self.0.compiled.engine.clone();
        let len = bytes.len();
        // Hold capacity even if the async waiter is cancelled during compilation.
        let (plan, _permit) = tokio::task::spawn_blocking(move || {
            let component =
                Component::new(&engine, bytes.as_slice()).map_err(|_| LoadError::Component)?;
            validate_application(&component)?;
            let prepared = Self::linker(&engine)
                .and_then(|l| l.instantiate_pre(&component))
                .map_err(|_| LoadError::Abi)?;
            Ok::<_, LoadError>((Arc::new(prepared), permit))
        })
        .await
        .map_err(|_| LoadError::Resource)??;
        cache
            .plans
            .lock()
            .await
            .insert(digest.to_owned(), len, plan.clone());
        self.stage("portable-compile", compile);
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eviction_respects_recency_and_source_budget_without_invalidating_pins() {
        let engine = wasmtime::Engine::default();
        let component = Component::new(&engine, b"\0asm\x0d\0\x01\0").unwrap();
        let link = wasmtime::component::Linker::<State>::new(&engine);
        let plan = Arc::new(link.instantiate_pre(&component).unwrap());
        let mut cache = Plans::default();
        for i in 0..MAX_PLANS {
            cache.insert(i.to_string(), 1, plan.clone());
        }
        let pin = cache.lookup("0").unwrap();
        cache.insert("new".into(), 1, plan.clone());
        assert!(cache.lookup("1").is_none());
        assert!(cache.lookup("0").is_some());
        assert_eq!(cache.entries.len(), MAX_PLANS);
        cache.insert("large".into(), MAX_SOURCE_BYTES, plan.clone());
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.bytes, MAX_SOURCE_BYTES);
        assert!(cache.lookup("0").is_none());
        assert!(Arc::ptr_eq(&pin, &plan));
    }

    // Compare both paths in one process, alternating order. No conditional
    // benchmark switches are compiled into the real invocation path.
    #[tokio::test]
    #[ignore = "requires the signed PC-00 fixture and an idle machine"]
    async fn paired_signed_calls() {
        use crate::{Limits, Principal, contracts::StepResult};
        use std::{fs, time::Instant};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pc01/echo");
        let root: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("trust-root.json")).unwrap()).unwrap();
        let trusted = artifact::TrustRoot::from_hex(
            root["public_key_hex"].as_str().unwrap(),
            root["valid_until_unix_ms"].as_u64().unwrap(),
            root["revoked"].as_bool().unwrap(),
        )
        .unwrap();
        let kernel = Kernel::new(
            [(root["key_id"].as_str().unwrap().to_owned(), trusted)].into(),
            Limits::default(),
        )
        .unwrap();
        let bytes = fs::read(dir.join("application.wasm")).unwrap();
        let signed = fs::read(dir.join("application.release.json")).unwrap();
        let start = Instant::now();
        kernel
            .warm_component(bytes.clone(), &signed, Duration::from_secs(120))
            .await
            .unwrap();
        let preparation = start.elapsed().as_nanos();
        let start = Instant::now();
        kernel.register("echo".into(), bytes, signed).await.unwrap();
        let admission = start.elapsed().as_nanos();
        let original = kernel.0.routes.read().await["echo"].plan.clone();
        let mut rows = Vec::new();
        for i in 0..30 {
            for rebuild in [i % 2 == 0, i % 2 != 0] {
                let mut routes = kernel.0.routes.write().await;
                let entry = routes.get_mut("echo").unwrap();
                let start = Instant::now();
                entry.plan = if rebuild {
                    Arc::new(
                        Kernel::linker(&kernel.0.compiled.engine)
                            .unwrap()
                            .instantiate_pre(original.component())
                            .unwrap(),
                    )
                } else {
                    original.clone()
                };
                let link = start.elapsed().as_nanos();
                drop(routes);
                let result = kernel
                    .invoke(
                        Principal {
                            tenant: "acme".into(),
                            actor: "alice".into(),
                            scopes: ["invoke:echo".into()].into(),
                        },
                        "echo".into(),
                        "example.echo@1".into(),
                        "probe".into(),
                        br#"{"value":42}"#.to_vec(),
                        Default::default(),
                    )
                    .await;
                let elapsed = start.elapsed().as_nanos();
                assert!(
                    matches!(result, StepResult::Completed(output) if output==br#"{"value":42}"#)
                );
                rows.push(serde_json::json!({"rebuild":rebuild,"link_ns":link,"total_ns":elapsed}));
            }
        }
        println!(
            "{}",
            serde_json::json!({"preparation_ns":preparation,"admission_ns":admission,"samples":rows})
        );
    }
}
