//! Isolated worker process per sample so RSS and virtual sizes have an interpretable baseline.
use fastgentic_kernel::{
    contracts::{ABI, Context, StepResult},
    resources::{Meter, StorePolicy},
};
use serde_json::json;
use std::{
    path::PathBuf,
    process::Command,
    sync::{Arc, Barrier},
    time::Instant,
};
use wasmtime::{
    Config, Engine, Store,
    component::{Component, Linker},
};
fn process_memory() -> [u64; 2] {
    let out = Command::new("ps")
        .args(["-o", "rss=,vsz=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: Vec<u64> = std::str::from_utf8(&out.stdout)
        .unwrap()
        .split_whitespace()
        .map(|s| s.parse::<u64>().unwrap() * 1024)
        .collect();
    [v[0], v[1]]
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let dir = PathBuf::from(&args[1]);
    let count: usize = args[2].parse().unwrap();
    let kinds: usize = dir.file_name().unwrap().to_str().unwrap().parse().unwrap();
    let baseline = process_memory();
    let policy = StorePolicy::default();
    let mut cfg = Config::new();
    cfg.wasm_threads(false)
        .wasm_component_model_async(true)
        .wasm_component_model_threading(true)
        .consume_fuel(true)
        .memory_reservation(policy.memory_bytes as u64)
        .memory_reservation_for_growth(0);
    let engine = Engine::new(&cfg).unwrap();
    let start = Instant::now();
    let component = Component::from_file(&engine, dir.join("application.wasm")).unwrap();
    let compile = start.elapsed();
    let mut linker = Linker::new(&engine);
    linker.define_unknown_imports_as_traps(&component).unwrap();
    let pre = linker.instantiate_pre(&component).unwrap();
    let compiled = process_memory();
    let mut rounds = vec![];
    for _ in 0..3 {
        let barrier = Arc::new(Barrier::new(count + 1));
        let mut workers = vec![];
        let start = Instant::now();
        for i in 0..count {
            let (barrier, engine, pre, policy) =
                (barrier.clone(), engine.clone(), pre.clone(), policy.clone());
            workers.push(std::thread::spawn(move||{
                tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(async{
                    let entry=format!("case{:02}",1+i%kinds);
                    let mut store=Store::new(&engine,Meter::new(policy));store.limiter(|s|s);store.set_fuel(10_000_000).unwrap();
                    let at=Instant::now();
                    let instance=pre.instantiate_async(&mut store).await.unwrap();
                    let inst=at.elapsed().as_micros();
                    let iface=instance.get_export(&mut store,None,ABI).unwrap().1;
                    let idx=instance.get_export(&mut store,Some(&iface),"step").unwrap().1;
                    let step=instance.get_typed_func::<(Context,Vec<u8>,Option<Vec<u8>>),(StepResult,)>(&mut store,idx).unwrap();
                    let ctx=Context{tenant:"bench".into(),actor:"test".into(),execution:i.to_string(),capability:entry.clone(),deadline_unix_ms:4102444800000,trace:String::new(),idempotency:String::new(),scopes:vec![]};
                    barrier.wait();barrier.wait();
                    let call=Instant::now();
                    let (r,)=store.run_concurrent(async|s|step.call_concurrent(s,(ctx,b"{}".to_vec(),None)).await).await.unwrap().unwrap();
                    let elapsed=call.elapsed().as_micros();
                    assert!(matches!(r,StepResult::Completed(v) if serde_json::from_slice::<serde_json::Value>(&v).unwrap()==json!({"implementation":entry})));
                    (inst,elapsed,store.data().usage.linear_bytes)
                })
            }));
        }
        barrier.wait();
        let live = process_memory();
        let released = Instant::now();
        barrier.wait();
        let mut timings = workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .collect::<Vec<_>>();
        let end = released.elapsed().as_secs_f64();
        let inclusive = start.elapsed().as_secs_f64();
        timings.sort_by_key(|t| t.1);
        let lat_p50 = timings[(count - 1) / 2].1;
        let lat_p95 = timings[(95 * count).div_ceil(100) - 1].1;
        let logical: usize = timings.iter().map(|t| t.2).sum();
        timings.sort_by_key(|t| t.0);
        rounds.push(json!({"live_rss_vsz_bytes":live,"disposed_rss_vsz_bytes":process_memory(),"logical_bytes_after_call":logical,
        "instantiation_p50_us":timings[(count-1)/2].0,"invocation_p50_us":lat_p50,"invocation_p95_us":lat_p95,
        "calls_per_second_including_teardown":count as f64/end,"cold_calls_per_second_including_sampling":count as f64/inclusive}));
    }
    println!(
        "{}",
        json!({"kinds":kinds,"stores":count,"compile_seconds":compile.as_secs_f64(),"baseline_rss_vsz_bytes":baseline,"compiled_rss_vsz_bytes":compiled,"rounds":rounds})
    );
}
