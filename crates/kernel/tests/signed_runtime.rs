mod signed_support;
use fastgentic_kernel::{Kernel, Limits, contracts::ErrorCode};
use fastgentic_kernel::{
    artifact::{self, SignedRelease, TrustRoots},
    contracts::StepResult,
};
use signed_support::*;
use std::{path::PathBuf, time::Duration};
use tokio_util::sync::CancellationToken;
async fn kernel(limits: Limits) -> Kernel {
    let kernel = Kernel::new(roots(), limits).unwrap();
    let bytes = fixture();
    kernel
        .register("echo".into(), bytes.clone(), release(&bytes, "acme"))
        .await
        .unwrap();
    kernel
        .register("foreign".into(), bytes.clone(), release(&bytes, "other"))
        .await
        .unwrap();
    kernel
}
#[test]
fn signatures_and_tampering_fail_closed() {
    let bytes = fixture();
    let signed = release(&bytes, "acme");
    assert!(artifact::verify(&bytes, &signed, &roots(), 1).is_ok());
    let mut corrupt = bytes.clone();
    corrupt[12] ^= 1;
    assert!(matches!(
        artifact::verify(&corrupt, &signed, &roots(), 1),
        Err(artifact::LoadError::Digest)
    ));
    let mut envelope: SignedRelease = serde_json::from_slice(&signed).unwrap();
    envelope.manifest.push(' ');
    assert!(matches!(
        artifact::verify(&bytes, &serde_json::to_vec(&envelope).unwrap(), &roots(), 1),
        Err(artifact::LoadError::Signature)
    ));
    assert!(artifact::verify(&bytes, &signed, &TrustRoots::new(), 1).is_err());
    let mut revoked = roots();
    revoked.values_mut().for_each(|key| key.revoked = true);
    assert!(artifact::verify(&bytes, &signed, &revoked, 1).is_err());
    assert!(artifact::verify(&bytes, &signed, &roots(), EXPIRY).is_err());
}
#[tokio::test]
async fn signed_component_identity_and_boundaries() {
    let kernel = kernel(Limits::default()).await;
    let empty = b"\0asm\x0d\0\x01\0";
    let bad = kernel
        .register("echo".into(), empty.to_vec(), release(empty, "acme"))
        .await;
    assert!(matches!(bad, Err(artifact::LoadError::Abi)));
    assert_eq!(
        completed(invoke(&kernel, r#"{"value":42}"#).await),
        serde_json::json!({"value":42})
    );
    assert_eq!(
        completed(invoke(&kernel, r#"{"test":"dispatch"}"#).await),
        serde_json::json!({"actor":"alice","tenant":"acme"})
    );
    failed(
        invoke(&kernel, r#"{"test":"cross-tenant"}"#).await,
        ErrorCode::Denied,
    );
    failed(
        invoke(&kernel, r#"{"test":"unknown"}"#).await,
        ErrorCode::Unavailable,
    );
    failed(
        kernel
            .invoke(
                principal("acme"),
                "echo".into(),
                "unknown.contract@1".into(),
                "x".into(),
                b"{}".to_vec(),
                CancellationToken::new(),
            )
            .await,
        ErrorCode::Incompatible,
    );
    failed(
        kernel
            .invoke(
                principal("other"),
                "echo".into(),
                "example.echo@1".into(),
                "x".into(),
                b"{}".to_vec(),
                CancellationToken::new(),
            )
            .await,
        ErrorCode::Denied,
    );
    let mut no_scope = principal("acme");
    no_scope.scopes.clear();
    failed(
        kernel
            .invoke(
                no_scope,
                "echo".into(),
                "example.echo@1".into(),
                "x".into(),
                b"{}".to_vec(),
                CancellationToken::new(),
            )
            .await,
        ErrorCode::Denied,
    );
    failed(invoke(&kernel, "not-json").await, ErrorCode::InvalidInput);
    assert_eq!(
        completed(invoke(&kernel, r#"{"test":"network"}"#).await),
        false
    );
    assert_eq!(
        completed(invoke(&kernel, r#"{"test":"filesystem"}"#).await),
        false
    );
    kernel.revoke_key("synthetic-test-only").await;
    failed(invoke(&kernel, "{}").await, ErrorCode::Denied);
}
#[tokio::test]
async fn bounded_reentrancy_fuel_memory_timeout_and_cancel() {
    let kernel = kernel(Limits {
        depth: 2,
        timeout: Duration::from_secs(2),
        ..Limits::default()
    })
    .await;
    failed(
        invoke(&kernel, r#"{"test":"recurse"}"#).await,
        ErrorCode::Denied,
    );
    failed(
        invoke(&kernel, r#"{"test":"fuel"}"#).await,
        ErrorCode::Exhausted,
    );
    // A fresh store is created after every trap, so the next test is meaningful.
    let memory = invoke(&kernel, r#"{"test":"memory"}"#).await;
    assert!(matches!(memory, StepResult::Failed(_)), "{memory:?}");
    assert_eq!(
        completed(invoke(&kernel, "{}").await),
        serde_json::json!({})
    );
    failed(
        invoke(&kernel, r#"{"test":"wait"}"#).await,
        ErrorCode::Timeout,
    );
    let cancel = CancellationToken::new();
    let request = cancel.clone();
    let caller = kernel.clone();
    let task = tokio::spawn(async move {
        caller
            .invoke(
                principal("acme"),
                "echo".into(),
                "example.echo@1".into(),
                "cancelled".into(),
                br#"{"test":"wait"}"#.to_vec(),
                request,
            )
            .await
    });
    tokio::time::sleep(Duration::from_millis(30)).await;
    cancel.cancel();
    failed(
        tokio::time::timeout(Duration::from_secs(1), task)
            .await
            .unwrap()
            .unwrap(),
        ErrorCode::Cancelled,
    );
    assert_eq!(
        completed(invoke(&kernel, "{}").await),
        serde_json::json!({})
    );
}
#[tokio::test]
async fn create_offline_cli_fixture_and_export_definition() {
    let kernel = kernel(Limits::default()).await;
    let definition = kernel
        .export_definition(principal("acme"), "echo".into())
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&definition).unwrap()["application_id"],
        "signed-fixture"
    );
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/pr-02");
    std::fs::create_dir_all(&out).unwrap();
    let bytes = fixture();
    std::fs::write(out.join("fixture.wasm"), &bytes).unwrap();
    std::fs::write(out.join("fixture.release.json"), release(&bytes, "acme")).unwrap();
    let config = serde_json::json!({"trust_roots":{"synthetic-test-only":{"public_key":hex::encode(key().verifying_key().to_bytes()),"valid_until_unix_ms":EXPIRY,"revoked":false}},"identities":{"local-test":{"tenant":"acme","actor":"alice","scopes":scopes()}},"routes":{"echo":{"component":"fixture.wasm","release":"fixture.release.json"}}});
    std::fs::write(
        out.join("deployment.json"),
        serde_json::to_vec_pretty(&config).unwrap(),
    )
    .unwrap();
    std::fs::write(out.join("input.json"), br#"{"test":"dispatch"}"#).unwrap();
}

#[tokio::test]
async fn prepared_code_is_shared_but_identity_and_admission_are_not() {
    use artifact::LoadError;
    let kernel = Kernel::new(roots(), Limits::default()).unwrap();
    let bytes = fixture();
    let signed = release(&bytes, "acme");
    assert_eq!(kernel.preparation_stats().await.plans, 0);
    assert!(matches!(
        kernel
            .warm_component(bytes.clone(), &signed, Duration::ZERO)
            .await,
        Err(LoadError::Resource)
    ));
    assert!(matches!(
        kernel
            .warm_component(bytes.clone(), &signed, Duration::from_nanos(1))
            .await,
        Err(LoadError::Resource)
    ));
    let mut corrupt = bytes.clone();
    corrupt[12] ^= 1;
    assert!(matches!(
        kernel
            .warm_component(corrupt, &signed, Duration::from_secs(30))
            .await,
        Err(LoadError::Digest)
    ));
    assert_eq!(kernel.preparation_stats().await.compilations, 0);
    let start = std::time::Instant::now();
    let (a, b) = tokio::join!(
        kernel.warm_component(bytes.clone(), &signed, Duration::from_secs(120)),
        kernel.warm_component(bytes.clone(), &signed, Duration::from_secs(120))
    );
    a.unwrap();
    b.unwrap();
    let warm = start.elapsed();
    assert!(matches!(invoke(&kernel, "{}").await, StepResult::Failed(_)));
    let start = std::time::Instant::now();
    kernel
        .register("echo".into(), bytes.clone(), signed.clone())
        .await
        .unwrap();
    let admission = start.elapsed();
    let start = std::time::Instant::now();
    assert_eq!(
        completed(invoke(&kernel, r#"{"test":"identity"}"#).await),
        serde_json::json!({"actor":"alice","tenant":"acme"})
    );
    eprintln!(
        "prepared pair {warm:?}, admission {admission:?}, first call {:?}",
        start.elapsed()
    );
    kernel
        .register("foreign".into(), bytes.clone(), release(&bytes, "other"))
        .await
        .unwrap();
    let mut bob = principal("other");
    bob.actor = "bob".into();
    let (local, foreign) = tokio::join!(
        invoke(&kernel, r#"{"test":"identity"}"#),
        kernel.invoke(
            bob,
            "foreign".into(),
            "example.echo@1".into(),
            "other-call".into(),
            br#"{"test":"identity"}"#.to_vec(),
            CancellationToken::new()
        )
    );
    assert_eq!(
        completed(local),
        serde_json::json!({"actor":"alice","tenant":"acme"})
    );
    assert_eq!(
        completed(foreign),
        serde_json::json!({"actor":"bob","tenant":"other"})
    );
    failed(
        invoke(&kernel, r#"{"test":"cross-tenant"}"#).await,
        ErrorCode::Denied,
    );
    let stats = kernel.preparation_stats().await;
    assert_eq!(
        (
            stats.compilations,
            stats.plans,
            stats.hits,
            stats.source_bytes
        ),
        (1, 1, 3, bytes.len())
    );
    kernel.revoke_key("synthetic-test-only").await;
    assert!(matches!(
        kernel
            .warm_component(bytes, &signed, Duration::from_secs(10))
            .await,
        Err(LoadError::Signature)
    ));
    assert!(matches!(invoke(&kernel, "{}").await, StepResult::Failed(_)));
}

#[tokio::test]
async fn revocation_during_preparation_preserves_the_active_route() {
    use ed25519_dalek::{Signer, SigningKey};
    use std::task::Poll;
    let candidate = SigningKey::from_bytes(&[8; 32]);
    let mut trust = roots();
    trust.insert(
        "candidate".into(),
        artifact::TrustRoot {
            key: candidate.verifying_key(),
            valid_until_unix_ms: EXPIRY,
            revoked: false,
        },
    );
    let kernel = Kernel::new(trust, Limits::default()).unwrap();
    let bytes = fixture();
    kernel
        .register("echo".into(), bytes.clone(), release(&bytes, "acme"))
        .await
        .unwrap();

    // A harmless custom section gives the replacement a cold digest.
    let mut changed = bytes;
    changed.extend_from_slice(&[0, 2, 1, b'x']);
    let mut signed: SignedRelease = serde_json::from_slice(&release(&changed, "acme")).unwrap();
    signed.key_id = "candidate".into();
    signed.signature = hex::encode(candidate.sign(signed.manifest.as_bytes()).to_bytes());
    let mut registering = std::pin::pin!(kernel.register(
        "echo".into(),
        changed,
        serde_json::to_vec(&signed).unwrap()
    ));
    // Poll through initial verification and submission to the blocking pool.
    // Keep the future parked regardless of how fast compilation completes.
    std::future::poll_fn(|cx| {
        assert!(registering.as_mut().poll(cx).is_pending());
        Poll::Ready(())
    })
    .await;
    kernel.revoke_key("candidate").await;
    assert!(matches!(
        registering.await,
        Err(artifact::LoadError::Signature)
    ));
    assert_eq!(kernel.preparation_stats().await.compilations, 2);
    assert_eq!(
        completed(invoke(&kernel, r#"{"test":"identity"}"#).await),
        serde_json::json!({"actor":"alice","tenant":"acme"})
    );
}

#[tokio::test]
async fn isolated_validation_shares_only_compatible_verified_code() {
    use fastgentic_kernel::resources::ResourcePolicy;
    let resident = Kernel::new(roots(), Limits::default()).unwrap();
    let validator = |limits: Limits| {
        let policy = ResourcePolicy::local(limits.memory, limits.calls);
        Kernel::with_preparation_source(
            roots(),
            limits,
            policy,
            Default::default(),
            Some(&resident),
        )
        .unwrap()
    };
    let candidate = validator(Limits::default());
    let bytes = fixture();
    let signed = release(&bytes, "acme");
    let admit = |kernel: Kernel| {
        let bytes = bytes.clone();
        let signed = signed.clone();
        async move { kernel.register("echo".into(), bytes, signed).await }
    };
    admit(candidate.clone()).await.unwrap();
    assert!(matches!(
        invoke(&resident, "{}").await,
        StepResult::Failed(_)
    ));
    assert_eq!(resident.preparation_stats().await.compilations, 1);
    let incompatible = validator(Limits {
        memory: 16 << 20,
        ..Default::default()
    });
    assert_eq!(incompatible.preparation_stats().await.plans, 0);

    let mut corrupt = bytes.clone();
    corrupt[12] ^= 1;
    assert!(matches!(
        resident
            .register("echo".into(), corrupt, signed.clone())
            .await,
        Err(artifact::LoadError::Digest)
    ));
    candidate.revoke_key("synthetic-test-only").await;
    assert!(matches!(
        admit(candidate.clone()).await,
        Err(artifact::LoadError::Signature)
    ));
    assert!(matches!(
        invoke(&candidate, "{}").await,
        StepResult::Failed(_)
    ));
    assert_eq!(resident.preparation_stats().await.hits, 0);

    admit(resident.clone()).await.unwrap();
    assert_eq!(
        completed(invoke(&resident, r#"{"test":"identity"}"#).await),
        serde_json::json!({"actor":"alice","tenant":"acme"})
    );
    let stats = resident.preparation_stats().await;
    assert_eq!((stats.hits, stats.compilations), (1, 1));
}

#[tokio::test]
async fn broad_principals_only_pass_signed_grants_to_guests() {
    let kernel = kernel(Limits::default()).await;
    let run = |user| {
        kernel.invoke(
            user,
            "echo".into(),
            "example.echo@1".into(),
            "scope-projection".into(),
            br#"{"test":"scopes"}"#.to_vec(),
            CancellationToken::new(),
        )
    };
    let mut user = principal("acme");
    user.scopes.remove("invoke:foreign");
    for count in [64, 65, 128] {
        while user.scopes.len() < count {
            user.scopes.insert(format!("other:{}", user.scopes.len()));
        }
        assert_eq!(
            completed(run(user.clone()).await),
            serde_json::json!(["invoke:echo", "invoke:missing"])
        );
    }
    user.scopes.insert("extra".into());
    failed(run(user.clone()).await, ErrorCode::Denied);
    user.scopes.remove("invoke:echo");
    failed(run(user).await, ErrorCode::Denied);
}

#[test]
fn signed_manifest_still_limits_guest_grants() {
    use ed25519_dalek::Signer;
    let bytes = fixture();
    let mut signed: SignedRelease = serde_json::from_slice(&release(&bytes, "acme")).unwrap();
    let mut manifest: artifact::Manifest = serde_json::from_str(&signed.manifest).unwrap();
    for count in [64, 65] {
        manifest.max_grants = (0..count).map(|n| format!("grant:{n}")).collect();
        signed.manifest = serde_json::to_string(&manifest).unwrap();
        signed.signature = hex::encode(key().sign(signed.manifest.as_bytes()).to_bytes());
        let result = artifact::verify(&bytes, &serde_json::to_vec(&signed).unwrap(), &roots(), 1);
        if count == 64 {
            assert!(result.is_ok());
        } else {
            assert!(matches!(result, Err(artifact::LoadError::Manifest)));
        }
    }
}
