mod tls;
use futures::future::{BoxFuture, try_join_all};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};
use wasmtime::component::{Component, Instance, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder};
use wasmtime::{Result, ensure};
use wasmtime_wasi::{FsPerms, WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};
use wasmtime_wasi_http::{WasiHttpCtx, WasiHttpCtxView, WasiHttpView};

struct Context {
    engine: Engine,
    component: Component,
    directory: PathBuf,
    port: u16,
    active: AtomicU32,
    max_active: AtomicU32,
    dispatch_slots: Arc<tokio::sync::Semaphore>,
    tls_port: u16,
    ca: Vec<u8>,
}
struct State {
    wasi: WasiCtx,
    http: WasiHttpCtx,
    table: ResourceTable,
    limits: StoreLimits,
    context: Arc<Context>,
    hooks: tls::Hooks,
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
struct AbortChild(tokio::task::AbortHandle);
impl Drop for AbortChild {
    fn drop(&mut self) {
        self.0.abort();
    }
}
struct Active(Arc<Context>);
impl Drop for Active {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, SeqCst);
    }
}

async fn instantiate(context: Arc<Context>, grants: bool) -> Result<(Store<State>, Instance)> {
    let mut wasi = WasiCtxBuilder::new();
    wasi.inherit_stdio();
    if grants {
        wasi.preopened_dir(&context.directory, "/data", FsPerms::ReadWrite)?;
    }
    wasi.allow_tcp(grants);
    let port = context.port;
    wasi.socket_addr_check(move |addr, usage| {
        eprintln!("socket_check {addr} {usage:?} grants={grants}");
        Box::pin(async move {
            use wasmtime_wasi::sockets::SocketAddrUse;
            grants
                && match usage {
                    SocketAddrUse::TcpBind => addr.ip().is_unspecified() && addr.port() == 0,
                    SocketAddrUse::TcpConnect => addr.ip().is_loopback() && addr.port() == port,
                    _ => false,
                }
        })
    });
    let mut roots = rustls::RootCertStore::empty();
    roots.add(rustls::pki_types::CertificateDer::from(context.ca.clone()))?;
    let mut store = Store::new(
        &context.engine,
        State {
            wasi: wasi.build(),
            http: WasiHttpCtx::new(),
            table: ResourceTable::new(),
            limits: StoreLimitsBuilder::new()
                .memory_size(4 * 1024 * 1024)
                .build(),
            context: context.clone(),
            hooks: tls::Hooks {
                port: context.tls_port,
                roots,
                allowed: grants,
            },
        },
    );
    store.limiter(|state| &mut state.limits);
    store.set_fuel(10_000_000)?;
    let mut linker: Linker<State> = Linker::new(&context.engine);
    wasmtime_wasi::p3::add_to_linker(&mut linker)?;
    wasmtime_wasi_http::p3::add_to_linker(&mut linker)?;
    let mut host = linker.instance("fastgentic:probe/host@0.1.0")?;
    host.func_wrap_concurrent("pause", |accessor, (ms,): (u32,)| {
        Box::pin(async move {
            ensure!(ms <= 10_000, "pause exceeds probe limit");
            let context = accessor.with(|mut access| access.data_mut().context.clone());
            let active = context.active.fetch_add(1, SeqCst) + 1;
            context.max_active.fetch_max(active, SeqCst);
            let _active = Active(context);
            tokio::time::sleep(Duration::from_millis(ms as u64)).await;
            Ok(())
        })
    })?;
    host.func_wrap_concurrent("dispatch", |accessor, (depth, payload): (u32, Vec<u8>)| {
        Box::pin(async move {
            if depth > 4 {
                return Ok((Err::<Vec<u8>, _>("depth denied".to_string()),));
            }
            let context = accessor.with(|mut access| access.data_mut().context.clone());
            // Only copied bytes and a depth cross stores. No store access or lock
            // survives await; a separately scheduled task drives the child store.
            if payload.len() > 65_536 {
                return Ok((Err("payload denied".to_owned()),));
            }
            let _slot = context.dispatch_slots.clone().try_acquire_owned()?;
            let mut child = tokio::spawn(nested(context, depth - 1, payload));
            let _abort_on_drop = AbortChild(child.abort_handle());
            let output = tokio::time::timeout(Duration::from_secs(3), &mut child).await???;
            Ok((output,))
        })
    })?;
    let instance = linker
        .instantiate_async(&mut store, &context.component)
        .await?;
    Ok((store, instance))
}
fn nested(
    context: Arc<Context>,
    depth: u32,
    payload: Vec<u8>,
) -> BoxFuture<'static, Result<Result<Vec<u8>, String>>> {
    Box::pin(async move {
        let (mut store, instance) = instantiate(context, false).await?;
        let function = instance
            .get_typed_func::<(u32, Vec<u8>), (Result<Vec<u8>, String>,)>(&mut store, "nested")?;
        store
            .run_concurrent(async |accessor| {
                let (result,) = function.call_concurrent(accessor, (depth, payload)).await?;
                Ok(result)
            })
            .await?
    })
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    tokio::time::timeout(Duration::from_secs(30), suite()).await??;
    Ok(())
}
async fn suite() -> Result<()> {
    use std::io::{Read, Write};
    let args: Vec<_> = std::env::args().collect();
    let path = args
        .get(1)
        .expect("usage: p3-feasibility-host COMPOSED.wasm FIXTURE_DIR");
    let directory = PathBuf::from(args.get(2).expect("fixture directory"));
    std::fs::create_dir_all(&directory)?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    // Test fixture only: serves one bounded echo, with an owned OS thread.
    let server = std::thread::spawn(move || -> std::io::Result<()> {
        listener.set_nonblocking(true)?;
        let start = Instant::now();
        loop {
            match listener.accept() {
                Ok((mut socket, _)) => {
                    socket.set_read_timeout(Some(Duration::from_secs(3)))?;
                    let mut bytes = [0; 2];
                    socket.read_exact(&mut bytes)?;
                    socket.write_all(&bytes)?;
                    return Ok(());
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if start.elapsed() > Duration::from_secs(20) {
                        return Err(std::io::ErrorKind::TimedOut.into());
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => return Err(e),
            }
        }
    });
    let mut config = Config::new();
    config
        .wasm_component_model_async(true)
        .wasm_component_model_threading(true)
        .consume_fuel(true);
    let engine = Engine::new(&config)?;
    let cold = Instant::now();
    let component = Component::from_file(&engine, path)?;
    let context = Arc::new(Context {
        engine,
        component,
        directory,
        port,
        active: AtomicU32::new(0),
        max_active: AtomicU32::new(0),
        dispatch_slots: Arc::new(tokio::sync::Semaphore::new(32)),
        tls_port: args.get(3).expect("TLS port").parse()?,
        ca: std::fs::read(args.get(4).expect("test CA DER path"))?,
    });
    let (mut store, instance) = instantiate(context.clone(), true).await?;
    println!(
        "cold_compile_instantiate_ms={:.3}",
        cold.elapsed().as_secs_f64() * 1000.0
    );
    let run = instance.get_typed_func::<(Vec<u8>,), (Vec<u8>,)>(&mut store, "run")?;
    let start = Instant::now();
    store
        .run_concurrent(async |accessor| -> Result<()> {
            let outputs =
                try_join_all((0..16).map(|i| run.call_concurrent(accessor, (vec![i, 0, 255],))))
                    .await?;
            for (i, (value,)) in outputs.into_iter().enumerate() {
                ensure!(value == vec![i as u8, 0, 255]);
            }
            Ok(())
        })
        .await??;
    println!(
        "PASS concurrent_async_calls=16 elapsed_ms={:.3}",
        start.elapsed().as_secs_f64() * 1000.0
    );
    let concurrent = instance.get_typed_func::<(u32,), (u32,)>(&mut store, "concurrent")?;
    store
        .run_concurrent(async |a| -> Result<()> {
            let outputs =
                try_join_all((0..16).map(|_| concurrent.call_concurrent(a, (20,)))).await?;
            ensure!(outputs.iter().all(|v| v.0 == 20));
            Ok(())
        })
        .await??;
    ensure!(context.max_active.load(SeqCst) >= 2);
    println!(
        "PASS native_async_overlap max_in_flight={}",
        context.max_active.load(SeqCst)
    );
    let mut samples = Vec::new();
    for _ in 0..100 {
        let start = Instant::now();
        ensure!(run.call_async(&mut store, (vec![0, 42, 255],)).await?.0 == vec![0, 42, 255]);
        samples.push(start.elapsed().as_secs_f64() * 1_000_000.0);
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "warm_async_echo_n=100 p50_us={:.3} p95_us={:.3}",
        samples[49], samples[94]
    );
    let stream = instance.get_typed_func::<(u32,), ((u32, u32, u32),)>(&mut store, "streaming")?;
    let ((before, sum, count),) = store
        .run_concurrent(async |a| stream.call_concurrent(a, (32,)).await)
        .await??;
    ensure!(
        before == 0 && sum == 496 && count == 32,
        "backpressure/stream/future: {before} {sum} {count}"
    );
    println!("PASS slow_consumer_backpressure before={before} sum={sum} future_count={count}");
    let cancel = instance.get_typed_func::<(), ((u32, u32),)>(&mut store, "cancel-stream")?;
    let ((sent, active),) = store
        .run_concurrent(async |a| cancel.call_concurrent(a, ()).await)
        .await??;
    ensure!(
        sent == 1 && active == 0,
        "disconnect cleanup: {sent} {active}"
    );
    println!("PASS stream_disconnect_cleanup sent={sent} active={active}");
    let values =
        try_join_all((0..4).map(|i| tokio::spawn(nested(context.clone(), 3, vec![i])))).await?;
    for (i, v) in values.into_iter().enumerate() {
        ensure!(v?.map_err(|e| wasmtime::format_err!("{e}"))? == vec![i as u8]);
    }
    ensure!(nested(context.clone(), 5, vec![]).await?.is_err());
    println!("PASS concurrent_reentrant_dispatch depth=3 calls=4 depth_limit=4");
    let fs = instance.get_typed_func::<(String, bool), (bool,)>(&mut store, "filesystem")?;
    ensure!(
        fs.call_async(&mut store, ("/data/probe".into(), true))
            .await?
            .0
    );
    ensure!(
        !fs.call_async(&mut store, ("/outside/probe".into(), true))
            .await?
            .0
    );
    ensure!(
        !fs.call_async(&mut store, ("/data/../escape".into(), true))
            .await?
            .0
    );
    let tcp = instance.get_typed_func::<(String,), (bool,)>(&mut store, "tcp")?;
    ensure!(
        tcp.call_async(&mut store, (format!("127.0.0.1:{port}"),))
            .await?
            .0
    );
    server.join().expect("echo server panicked")?;
    let (mut denied, other) = instantiate(context.clone(), false).await?;
    let denied_fs = other.get_typed_func::<(String, bool), (bool,)>(&mut denied, "filesystem")?;
    ensure!(
        !denied_fs
            .call_async(&mut denied, ("/data/probe".into(), false))
            .await?
            .0
    );
    let denied_tcp = other.get_typed_func::<(String,), (bool,)>(&mut denied, "tcp")?;
    ensure!(
        !denied_tcp
            .call_async(&mut denied, (format!("127.0.0.1:{port}"),))
            .await?
            .0
    );
    let (mut restored, new_instance) = instantiate(context.clone(), true).await?;
    let fs = new_instance.get_typed_func::<(String, bool), (bool,)>(&mut restored, "filesystem")?;
    ensure!(
        fs.call_async(&mut restored, ("/data/probe".into(), false))
            .await?
            .0
    );
    println!("PASS filesystem_sync_reopen_scopes_traversal TCP_echo_and_denial");
    let iface = instance
        .get_export(&mut store, None, "fastgentic:probe/echo@0.1.0")
        .unwrap()
        .1;
    let index = instance
        .get_export(&mut store, Some(&iface), "mark")
        .unwrap()
        .1;
    let mark = instance.get_typed_func::<(u32,), (u32,)>(&mut store, index)?;
    ensure!(mark.call_async(&mut store, (7,)).await?.0 == 0);
    let iface = other
        .get_export(&mut denied, None, "fastgentic:probe/echo@0.1.0")
        .unwrap()
        .1;
    let index = other
        .get_export(&mut denied, Some(&iface), "mark")
        .unwrap()
        .1;
    let mark_other = other.get_typed_func::<(u32,), (u32,)>(&mut denied, index)?;
    ensure!(mark_other.call_async(&mut denied, (9,)).await?.0 == 0);
    ensure!(mark.call_async(&mut store, (0,)).await?.0 == 7);
    use wasmtime::component::ResourceAny;
    let owner_iface = instance
        .get_export(&mut store, None, "fastgentic:probe/echo@0.1.0")
        .unwrap()
        .1;
    let ctor_index = instance
        .get_export(&mut store, Some(&owner_iface), "[constructor]token")
        .unwrap()
        .1;
    let ctor = instance.get_typed_func::<(u32,), (ResourceAny,)>(&mut store, ctor_index)?;
    let token = ctor.call_async(&mut store, (42,)).await?.0;
    let get_index = instance
        .get_export(&mut store, Some(&owner_iface), "[method]token.get")
        .unwrap()
        .1;
    let get = instance.get_typed_func::<(ResourceAny,), (u32,)>(&mut store, get_index)?;
    ensure!(get.call_async(&mut store, (token,)).await?.0 == 42);
    let wrong_index = other
        .get_export(&mut denied, Some(&iface), "[method]token.get")
        .unwrap()
        .1;
    let wrong = other.get_typed_func::<(ResourceAny,), (u32,)>(&mut denied, wrong_index)?;
    ensure!(wrong.call_async(&mut denied, (token,)).await.is_err());
    ensure!(get.call_async(&mut store, (token,)).await?.0 == 42);
    token.resource_drop_async(&mut store).await?;
    println!("PASS foreign_store_resource_rejected_owner_survives_drop");
    // A trapped component instance is discarded. A fresh store ensures the
    // memory test exercises allocation rather than the earlier resource trap.
    let (mut memory_store, memory_instance) = instantiate(context.clone(), false).await?;
    let memory_iface = memory_instance
        .get_export(&mut memory_store, None, "fastgentic:probe/echo@0.1.0")
        .unwrap()
        .1;
    let index = memory_instance
        .get_export(&mut memory_store, Some(&memory_iface), "allocate")
        .unwrap()
        .1;
    let allocate = memory_instance.get_typed_func::<(u32,), (u32,)>(&mut memory_store, index)?;
    ensure!(allocate.call_async(&mut memory_store, (1024,)).await?.0 == 7168);
    let failure = allocate
        .call_async(&mut memory_store, (16 * 1024 * 1024,))
        .await
        .unwrap_err();
    ensure!(
        !failure.to_string().contains("cannot enter"),
        "not an allocation failure: {failure:?}"
    );
    drop(memory_store);
    ensure!(run.call_async(&mut store, (vec![1, 2],)).await?.0 == vec![1, 2]);
    println!("PASS separate_store_memory_state_and_limit_isolation");
    let https =
        instance.get_typed_func::<(String,), (Result<u16, String>,)>(&mut store, "https")?;
    let good = https
        .call_async(&mut store, (format!("localhost:{}", context.tls_port),))
        .await?
        .0;
    ensure!(good == Ok(200), "trusted TLS: {good:?}");
    let mismatch = https
        .call_async(&mut store, (format!("127.0.0.1:{}", context.tls_port),))
        .await?
        .0;
    ensure!(
        mismatch.as_ref().err().is_some_and(|e| e.contains("Tls")),
        "hostname must fail: {mismatch:?}"
    );
    let (mut untrusted, untrusted_instance) = instantiate(context.clone(), true).await?;
    untrusted.data_mut().hooks.roots = rustls::RootCertStore::empty();
    let https_bad = untrusted_instance
        .get_typed_func::<(String,), (Result<u16, String>,)>(&mut untrusted, "https")?;
    let bad = https_bad
        .call_async(&mut untrusted, (format!("localhost:{}", context.tls_port),))
        .await?
        .0;
    ensure!(
        bad.as_ref().err().is_some_and(|e| e.contains("Tls")),
        "unknown CA must fail: {bad:?}"
    );
    let (mut denied_http, denied_instance) = instantiate(context.clone(), false).await?;
    let https_denied = denied_instance
        .get_typed_func::<(String,), (Result<u16, String>,)>(&mut denied_http, "https")?;
    let bad = https_denied
        .call_async(
            &mut denied_http,
            (format!("localhost:{}", context.tls_port),),
        )
        .await?
        .0;
    ensure!(
        bad.as_ref().err().is_some_and(|e| e.contains("Denied")),
        "ungranted HTTP: {bad:?}"
    );
    println!("PASS P3_HTTP_TLS trusted_CA hostname_mismatch unknown_CA egress_denied");
    let hold = instance.get_typed_func::<(), ()>(&mut store, "hold")?;
    let result = tokio::time::timeout(
        Duration::from_millis(30),
        store.run_concurrent(async |a| hold.call_concurrent(a, ()).await),
    )
    .await;
    ensure!(result.is_err());
    ensure!(
        context.active.load(SeqCst) == 1,
        "timeout did not suspend in host pause"
    );
    drop(store);
    tokio::task::yield_now().await;
    ensure!(
        context.active.load(SeqCst) == 0,
        "host pause resource leaked"
    );
    println!("PASS timeout_store_teardown_cleanup");
    Ok(())
}
