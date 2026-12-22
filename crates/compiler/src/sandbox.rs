use crate::Error;
use fastgentic_kernel::contracts::{ABI, Context, StepResult};
use fastgentic_kernel::resources::{
    InstanceCounts, Meter, Requirements, StorePolicy, instance_counts,
};
use std::time::Duration;
use wasmtime::component::{Component, Instance, Linker};
use wasmtime::{Config, Engine, Store};
fn compile(bytes: &[u8]) -> Result<(Engine, Component, StorePolicy, InstanceCounts), Error> {
    let policy = store_policy()?;
    let mut config = Config::new();
    config
        .memory_reservation(policy.memory_bytes as u64)
        .memory_reservation_for_growth(0)
        .wasm_threads(false)
        .wasm_component_model_async(true)
        .wasm_component_model_threading(true)
        .consume_fuel(true);
    // Both ABI inspection and deterministic lowering discard the native
    // code after this build. The resident execution engine is independent.
    config.cranelift_opt_level(wasmtime::OptLevel::None);
    let engine = Engine::new(&config).map_err(|_| Error::Incompatible)?;
    let component = Component::new(&engine, bytes).map_err(|_| Error::Incompatible)?;
    if bytes
        .windows(b"wasi_snapshot_preview1".len())
        .any(|v| v == b"wasi_snapshot_preview1")
        || component
            .component_type()
            .imports(&engine)
            .any(|(name, _)| {
                name.starts_with("wasi:")
                    && !name
                        .split_once('@')
                        .is_some_and(|(_, version)| version.starts_with("0.3."))
            })
    {
        return Err(Error::Incompatible);
    }

    let counts = instance_counts(bytes, &policy).map_err(|_| Error::Incompatible)?;
    Ok((engine, component, policy, counts))
}

async fn instantiate(
    engine: &Engine,
    component: &Component,
    policy: StorePolicy,
) -> Result<(Store<Meter>, Instance), Error> {
    let mut store = Store::new(engine, Meter::new(policy));
    store.limiter(|limits| limits);
    store.set_fuel(5_000_000).map_err(|_| Error::Incompatible)?;
    store
        .fuel_async_yield_interval(Some(100_000))
        .map_err(|_| Error::Incompatible)?;
    let mut linker = Linker::new(engine);
    // Every ambient import traps, including clocks/random, network, files and dispatch.
    linker
        .define_unknown_imports_as_traps(component)
        .map_err(|_| Error::Incompatible)?;
    let instance = linker
        .instantiate_async(&mut store, component)
        .await
        .map_err(|_| Error::Incompatible)?;
    Ok((store, instance))
}
fn store_policy() -> Result<StorePolicy, Error> {
    let Some(path) = std::env::var_os("FASTGENTIC_COMPILER_STORE_POLICY") else {
        return Ok(StorePolicy::default());
    };
    let policy: StorePolicy = serde_json::from_slice(&std::fs::read(path)?)?;
    policy
        .validate()
        .map_err(|_| Error::Invalid("compiler store policy"))?;
    Ok(policy)
}
pub async fn check_abi(bytes: &[u8]) -> Result<Requirements, Error> {
    // This throwaway instance is only used to verify typed exports and
    // resource declarations. Runtime preparation has its own engine.
    let (engine, component, policy, counts) = compile(bytes)?;
    let (mut store, instance) = instantiate(&engine, &component, policy.clone()).await?;
    let iface = instance
        .get_export(&mut store, None, ABI)
        .ok_or(Error::Incompatible)?
        .1;
    for name in ["describe", "export-definition"] {
        let index = instance
            .get_export(&mut store, Some(&iface), name)
            .ok_or(Error::Incompatible)?
            .1;
        instance
            .get_typed_func::<(), (Vec<u8>,)>(&mut store, index)
            .map_err(|_| Error::Incompatible)?;
    }
    let index = instance
        .get_export(&mut store, Some(&iface), "step")
        .ok_or(Error::Incompatible)?
        .1;
    instance
        .get_typed_func::<(Context, Vec<u8>, Option<Vec<u8>>), (StepResult,)>(&mut store, index)
        .map_err(|_| Error::Incompatible)?;
    fastgentic_kernel::resources::inspect(&component, counts, &policy)
        .await
        .map_err(|_| Error::Incompatible)
}
/// Two independently instantiated runs can reuse the same compiled code.
pub(crate) struct Lowerer {
    engine: Engine,
    component: Component,
    policy: StorePolicy,
}

impl Lowerer {
    pub(crate) fn new(bytes: &[u8]) -> Result<Self, Error> {
        let (engine, component, policy, _) = compile(bytes)?;
        Ok(Self {
            engine,
            component,
            policy,
        })
    }

    pub(crate) async fn lower(&self, input: Vec<u8>) -> Result<Vec<u8>, Error> {
        // Native compilation precedes this deadline. Each run gets a fresh
        // store and instance, including fresh fuel and resource budgets.
        let task = async {
            let (mut store, instance) =
                instantiate(&self.engine, &self.component, self.policy.clone()).await?;
            let iface = instance
                .get_export(&mut store, None, ABI)
                .ok_or(Error::Incompatible)?
                .1;
            let index = instance
                .get_export(&mut store, Some(&iface), "step")
                .ok_or(Error::Incompatible)?
                .1;
            let function = instance
                .get_typed_func::<(Context, Vec<u8>, Option<Vec<u8>>), (StepResult,)>(
                    &mut store, index,
                )
                .map_err(|_| Error::Incompatible)?;
            let context = Context {
                tenant: "compiler".into(),
                actor: "compiler".into(),
                execution: "lowering".into(),
                capability: "lowering".into(),
                deadline_unix_ms: 0,
                trace: String::new(),
                idempotency: String::new(),
                scopes: vec![],
            };
            let (result,) = store
                .run_concurrent(async |a| function.call_concurrent(a, (context, input, None)).await)
                .await
                .map_err(|_| Error::Lowering)?
                .map_err(|_| Error::Lowering)?;
            match result {
                StepResult::Completed(value) if value.len() <= 65_536 => Ok(value),
                _ => Err(Error::Lowering),
            }
        };
        tokio::time::timeout(Duration::from_secs(3), task)
            .await
            .map_err(|_| Error::Lowering)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn validation_still_requires_the_typed_application_interface() {
        // An empty component decodes but exports no application interface.
        let empty = b"\0asm\x0d\0\x01\0";
        let lowerer = Lowerer::new(empty).unwrap();
        for _ in 0..2 {
            assert!(matches!(
                lowerer.lower(Vec::new()).await,
                Err(Error::Incompatible)
            ));
        }
        assert!(matches!(Lowerer::new(b"invalid"), Err(Error::Incompatible)));
        assert!(matches!(check_abi(empty).await, Err(Error::Incompatible)));
        assert!(matches!(
            check_abi(b"invalid").await,
            Err(Error::Incompatible)
        ));
    }
}
