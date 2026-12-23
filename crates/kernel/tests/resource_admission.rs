mod signed_support;
use fastgentic_kernel::{Kernel, Limits, contracts::ErrorCode};
use signed_support::*;
use std::{path::PathBuf, time::Duration};
use tokio_util::sync::CancellationToken;
#[tokio::test]
async fn trusted_resource_partitions_and_cancellation() {
    use fastgentic_kernel::resources::{Budget, ResourcePolicy};
    let mut policy = ResourcePolicy::local(8 << 20, 2);
    policy.application.tenant_reservations.insert(
        "acme".into(),
        Budget {
            stores: 1,
            memory_bytes: policy.application.store.total_memory_bytes,
            table_elements: policy.application.store.total_table_elements,
        },
    );
    policy.infrastructure_routes.insert("status".into());
    let kernel = Kernel::with_policy(roots(), Limits::default(), policy).unwrap();
    let bytes = fixture();
    for (route, tenant) in [("echo", "acme"), ("foreign", "other"), ("status", "acme")] {
        kernel
            .register(route.into(), bytes.clone(), release(&bytes, tenant))
            .await
            .unwrap();
    }
    let actor = |tenant: &str| {
        let mut p = principal(tenant);
        p.scopes.insert("invoke:status".into());
        p
    };
    let invoke = async |tenant: &str, route: &str, input: &str, token| {
        kernel
            .invoke(
                actor(tenant),
                route.into(),
                "example.echo@1".into(),
                "partition".into(),
                input.as_bytes().to_vec(),
                token,
            )
            .await
    };
    for round in 0..3 {
        let token = CancellationToken::new();
        let pending = invoke("acme", "echo", r#"{"test":"wait"}"#, token.clone());
        tokio::pin!(pending);
        tokio::select! {r=&mut pending=>panic!("wait returned early: {r:?}"),_=tokio::time::sleep(Duration::from_millis(60))=>{}}
        failed(
            invoke("acme", "echo", "{}", Default::default()).await,
            ErrorCode::Exhausted,
        );
        completed(invoke("other", "foreign", "{}", Default::default()).await);
        completed(invoke("acme", "status", "{}", Default::default()).await);
        let start = std::time::Instant::now();
        token.cancel();
        failed(pending.await, ErrorCode::Cancelled);
        let cancel_us = start.elapsed().as_micros();
        completed(invoke("acme", "echo", "{}", Default::default()).await);
        println!(
            "round={round} cancel_us={cancel_us} cancel_and_reuse_us={}",
            start.elapsed().as_micros()
        );
    }
    completed(invoke("acme", "echo", "{}", Default::default()).await);
}

#[tokio::test]
async fn failed_preflight_preserves_working_route_and_reservation() {
    use fastgentic_kernel::resources::ResourcePolicy;
    let mut policy = ResourcePolicy::local(8 << 20, 1);
    policy.application.store.tables = 2;
    let kernel = Kernel::with_policy(roots(), Limits::default(), policy).unwrap();
    let good = fixture();
    kernel
        .register("echo".into(), good.clone(), release(&good, "acme"))
        .await
        .unwrap();
    // Existing PR-06 artifact has multiple actual tables. Re-signing it cannot raise operator limits.
    let large = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/pr-06/application/application.wasm"),
    )
    .unwrap();
    for _ in 0..2 {
        let err = kernel
            .register("echo".into(), large.clone(), release(&large, "acme"))
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            fastgentic_kernel::artifact::LoadError::Resource
        ));
        completed(invoke(&kernel, "{}").await);
    }
}

#[tokio::test]
async fn configured_fifty_store_limit_enforces_backpressure_then_recovers() {
    use fastgentic_kernel::resources::ResourcePolicy;
    let limits = Limits {
        timeout: Duration::from_secs(60),
        ..Default::default()
    };
    let kernel = Kernel::with_policy(roots(), limits, ResourcePolicy::local(8 << 20, 50)).unwrap();
    let bytes = fixture();
    kernel
        .register("echo".into(), bytes.clone(), release(&bytes, "acme"))
        .await
        .unwrap();
    for n in [1, 10, 50] {
        let cancel = CancellationToken::new();
        let mut pending = vec![];
        for i in 0..n {
            let mut call = Box::pin(kernel.invoke(
                principal("acme"),
                "echo".into(),
                "example.echo@1".into(),
                i.to_string(),
                br#"{"test":"wait"}"#.to_vec(),
                cancel.child_token(),
            ));
            // Poll each invocation through admission while retaining all earlier reservations.
            tokio::select! {biased; r=&mut call=>panic!("unexpected early completion {r:?}"),_=std::future::ready(())=>{}}
            pending.push(call);
        }
        if n == 50 {
            failed(invoke(&kernel, "{}").await, ErrorCode::Exhausted);
        }
        let start = std::time::Instant::now();
        cancel.cancel();
        for call in pending {
            failed(call.await, ErrorCode::Cancelled);
        }
        completed(invoke(&kernel, "{}").await);
        println!(
            "simultaneous={n} cancel_all_and_reuse_us={}",
            start.elapsed().as_micros()
        );
    }
}

/// Measure warm identity calls while two signed guests hold real P3 timer waits.
/// This exercises store isolation, not the durable workflow scheduler.
#[tokio::test]
#[ignore = "requires the signed P3 fixture and a quiet minute"]
async fn mixed_tenants_during_signed_waits() {
    use fastgentic_kernel::resources::ResourcePolicy;
    use std::time::Instant;
    let kernel = Kernel::with_policy(
        roots(),
        Limits {
            timeout: Duration::from_secs(30),
            ..Default::default()
        },
        ResourcePolicy::local(8 << 20, 4),
    )
    .unwrap();
    let bytes = fixture();
    for (route, tenant) in [("echo", "acme"), ("foreign", "other")] {
        kernel
            .register(route.into(), bytes.clone(), release(&bytes, tenant))
            .await
            .unwrap();
    }
    let initial = kernel.preparation_stats().await;
    let run = async |tenant: &str, route: &str, id: String, probe: &str, token| {
        let mut actor = principal(tenant);
        actor.actor = id.clone();
        kernel
            .invoke(
                actor,
                route.into(),
                "example.echo@1".into(),
                id,
                serde_json::to_vec(&serde_json::json!({"test": probe})).unwrap(),
                token,
            )
            .await
    };
    let trials = std::env::var("FASTGENTIC_WAIT_TRIALS")
        .map(|n| n.parse::<usize>().expect("integer wait trial count"))
        .unwrap_or(5);
    assert!((5..=360).contains(&trials));
    for trial in 0..trials {
        let start = Instant::now();
        let stop = CancellationToken::new();
        let timer = run(
            "acme",
            "echo",
            format!("timer-{trial}"),
            "wait",
            Default::default(),
        );
        let cancelled = run(
            "other",
            "foreign",
            format!("cancel-{trial}"),
            "wait",
            stop.clone(),
        );
        tokio::pin!(timer, cancelled);
        let load = async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            for round in 0..6 {
                let pair = Instant::now();
                let left = format!("alice-{trial}-{round}");
                let right = format!("bob-{trial}-{round}");
                let (a, b) = tokio::join!(
                    run("acme", "echo", left.clone(), "identity", Default::default()),
                    run(
                        "other",
                        "foreign",
                        right.clone(),
                        "identity",
                        Default::default()
                    )
                );
                assert_eq!(
                    completed(a),
                    serde_json::json!({"tenant":"acme","actor":left})
                );
                assert_eq!(
                    completed(b),
                    serde_json::json!({"tenant":"other","actor":right})
                );
                println!(
                    "trial={trial} round={round} pair_us={}",
                    pair.elapsed().as_micros()
                );
                tokio::time::sleep(Duration::from_millis(600)).await;
            }
        };
        tokio::select! {
            v=&mut timer=>panic!("timer finished during load {v:?}"),
            v=&mut cancelled=>panic!("cancel target finished during load {v:?}"),
            _=load=>{}
        }
        let stopping = Instant::now();
        stop.cancel();
        failed(cancelled.await, ErrorCode::Cancelled);
        let cancel_us = stopping.elapsed().as_micros();
        assert_eq!(completed(timer.await), serde_json::Value::Null);
        assert!(start.elapsed() >= Duration::from_secs(10));
        let stats = kernel.preparation_stats().await;
        assert_eq!(stats.plans, initial.plans);
        assert_eq!(stats.source_bytes, initial.source_bytes);
        assert_eq!(stats.compilations, initial.compilations);
        println!(
            "trial={trial} cancel_us={cancel_us} elapsed_us={} plans={} bytes={}",
            start.elapsed().as_micros(),
            stats.plans,
            stats.source_bytes
        );
    }
}
