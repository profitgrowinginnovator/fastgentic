//! Run after scripts/probe-routing-capacity.py has generated the four-kind composition.
use std::path::Path;
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Store, StoreLimitsBuilder};

#[tokio::test]
#[ignore = "requires the PR-07 routing-capacity diagnostic artifact"]
async fn compare_limits() {
    let layout = std::env::var("FASTGENTIC_ROUTING_PROBE").unwrap_or_else(|_| "four-kinds".into());
    assert!(matches!(layout.as_str(), "four-kinds" | "flat"));
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/pr-07")
        .join(&layout)
        .join("application.wasm");
    let mut cfg = Config::new();
    cfg.wasm_component_model_async(true)
        .wasm_component_model_threading(true);
    let engine = Engine::new(&cfg).unwrap();
    let component = Component::from_file(&engine, file).unwrap();
    let instantiate = async |memories: usize, tables: usize| {
        let mut store = Store::new(
            &engine,
            StoreLimitsBuilder::new()
                .instances(32)
                .memories(memories)
                .tables(tables)
                .memory_size(8 << 20)
                .build(),
        );
        store.limiter(|s| s);
        let mut linker = Linker::new(&engine);
        linker.define_unknown_imports_as_traps(&component)?;
        let instance = linker.instantiate_async(&mut store, &component).await?;
        Ok::<_, wasmtime::Error>((store, instance))
    };
    let mut minimum = [0, 0];
    for (axis, value) in minimum.iter_mut().enumerate() {
        for n in 1..=16 {
            let (m, t) = if axis == 0 { (n, 16) } else { (16, n) };
            match instantiate(m, t).await {
                Ok(_) => {
                    *value = n;
                    break;
                }
                Err(e) => println!("memories={m} tables={t}: {e:#}"),
            }
        }
        assert_ne!(*value, 0, "no qualifying profile on axis {axis}");
    }
    let [memories, tables] = minimum;
    let (mut store, instance) = instantiate(memories, tables).await.unwrap();
    println!("instances=32 minimum memories={memories} tables={tables}");
    use fastgentic_kernel::contracts::{ABI, Context, StepResult};
    let iface = instance.get_export(&mut store, None, ABI).unwrap().1;
    let index = instance
        .get_export(&mut store, Some(&iface), "step")
        .unwrap()
        .1;
    let step = instance
        .get_typed_func::<(Context, Vec<u8>, Option<Vec<u8>>), (StepResult,)>(&mut store, index)
        .unwrap();
    for i in 0..4 {
        let ctx = Context {
            tenant: "test".into(),
            actor: "probe".into(),
            execution: "one".into(),
            idempotency: "same".into(),
            trace: String::new(),
            scopes: vec![],
            capability: format!("step{i}"),
            deadline_unix_ms: 4102444800000,
        };
        let (reply,) = store
            .run_concurrent(async |s| step.call_concurrent(s, (ctx, b"{}".to_vec(), None)).await)
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(reply,StepResult::Completed(v) if v==br#"{"answer":1}"#));
    }
    println!("all four native async step calls passed");
}
