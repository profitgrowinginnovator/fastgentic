use fastgentic_kernel::resources::{Meter, StorePolicy};
use std::{path::PathBuf, process::Command};
use wasmtime::{Engine, Instance, Module, Store};
#[test]
fn actual_wasm_growth_is_bounded_per_object_and_per_store() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let wasm = Command::new(
        PathBuf::from(
            std::env::var("P3_DEV_ROOT")
                .unwrap_or_else(|_| "/private/tmp/fastgentic-p3-qualification".into()),
        )
        .join("wasm-tools-1.264.0-aarch64-macos/wasm-tools"),
    )
    .args(["parse", "crates/kernel/tests/fixtures/growth.wat"])
    .current_dir(root)
    .output()
    .unwrap();
    assert!(wasm.status.success());
    let engine = Engine::default();
    let module = Module::new(&engine, wasm.stdout).unwrap();
    let policy = StorePolicy {
        memory_bytes: 3 * 65536,
        total_memory_bytes: 4 * 65536,
        table_elements: 3,
        total_table_elements: 4,
        ..Default::default()
    };
    let mut store = Store::new(&engine, Meter::new(policy));
    store.limiter(|s| s);
    let instance = Instance::new(&mut store, &module, &[]).unwrap();
    for (a, b) in [("grow-a", "grow-b"), ("grow-x", "grow-y")] {
        let first = instance.get_typed_func::<i32, i32>(&mut store, a).unwrap();
        let second = instance.get_typed_func::<i32, i32>(&mut store, b).unwrap();
        assert_eq!(first.call(&mut store, 3).unwrap(), -1);
        assert_eq!(first.call(&mut store, 2).unwrap(), 1);
        assert_eq!(second.call(&mut store, 1).unwrap(), -1);
    }
    assert_eq!(store.data().usage.linear_bytes, 4 * 65536);
    assert_eq!(store.data().usage.table_elements, 4);
}
