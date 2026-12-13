//! Real private filesystem custody; provider HTTP is qualified by tool tests.
#![cfg(all(feature = "http-tls", unix))]
use fastgentic_provider_contracts::{
    Scope,
    model::{Capability, Grant, ModelError, Profile, Provider},
};
use fastgentic_rig_p3_probe::continuations::{Error, Store};
use rig_core::serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
fn profile() -> (Profile, Grant) {
    let scope = Scope {
        project: "p".into(),
        environment: "test".into(),
        application: "tools".into(),
        tenant: "firm".into(),
    };
    (
        Profile {
            schema_version: 1,
            name: "review".into(),
            scope: scope.clone(),
            provider: Provider::OpenaiCompatible,
            model: "tool-model".into(),
            endpoint_binding: "approved".into(),
            secret_reference: None,
            embedding: None,
            capabilities: [Capability::Tools, Capability::Continuations].into(),
            max_output_tokens: 128,
            timeout_ms: 2000,
        },
        Grant {
            actor: "worker".into(),
            scope,
            profiles: ["review".into()].into(),
            capabilities: [Capability::Tools, Capability::Continuations].into(),
            secret_handles: Default::default(),
        },
    )
}
#[test]
fn protected_state_survives_native_restart_and_reauthorizes_before_one_use() {
    let private = tempfile::tempdir().unwrap();
    std::fs::set_permissions(private.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let (profile, grant) = profile();
    let state = json!({"rig_version":"0.44.0","provider_native":{"signature":"private-provider-state"},"pending":"call-one"});
    let store = Store::open(private.path()).unwrap();
    let reference = store
        .put(&profile, (&grant, "worker", &grant.scope), &state, 30000)
        .unwrap();
    assert!(
        !rig_core::serde_json::to_string(&reference)
            .unwrap()
            .contains("private-provider-state")
    );
    drop(store);
    let store = Store::open(private.path()).unwrap();
    let mut foreign = grant.clone();
    foreign.actor = "foreign".into();
    assert_eq!(
        store
            .consume::<Value>(
                &profile,
                (&foreign, "foreign", &grant.scope),
                &reference,
                |_| Ok(())
            )
            .unwrap_err(),
        Error::Denied
    );
    let mut revoked = grant.clone();
    revoked.capabilities.remove(&Capability::Continuations);
    assert_eq!(
        store
            .consume::<Value>(
                &profile,
                (&revoked, "worker", &grant.scope),
                &reference,
                |_| panic!("revoked lookup inspected private state")
            )
            .unwrap_err(),
        Error::Denied
    );
    let mut changed = profile.clone();
    changed.model = "different-model".into();
    assert_eq!(
        store
            .consume::<Value>(
                &changed,
                (&grant, "worker", &grant.scope),
                &reference,
                |_| panic!("different model inspected private state")
            )
            .unwrap_err(),
        Error::Denied
    );
    let mut altered = reference.clone();
    altered.expires_unix_ms += 1;
    assert_eq!(
        store
            .consume::<Value>(
                &profile,
                (&grant, "worker", &grant.scope),
                &altered,
                |_| Ok(())
            )
            .unwrap_err(),
        Error::Denied
    );
    assert_eq!(
        store
            .consume::<Value>(
                &profile,
                (&grant, "worker", &grant.scope),
                &reference,
                |_| Err(ModelError::InvalidRequest)
            )
            .unwrap_err(),
        Error::Denied
    );
    let consumed: Value = store
        .consume(
            &profile,
            (&grant, "worker", &grant.scope),
            &reference,
            |value: &Value| {
                assert_eq!(value["pending"], "call-one");
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(consumed, state);
    assert_eq!(
        store
            .consume::<Value>(
                &profile,
                (&grant, "worker", &grant.scope),
                &reference,
                |_| Ok(())
            )
            .unwrap_err(),
        Error::Conflict
    );
}
#[test]
fn permission_changes_symlinks_and_untrusted_handle_paths_fail_closed() {
    let private = tempfile::tempdir().unwrap();
    std::fs::set_permissions(private.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let (profile, grant) = profile();
    let store = Store::open(private.path()).unwrap();
    let reference = store
        .put(
            &profile,
            (&grant, "worker", &grant.scope),
            json!({"private":"state"}),
            30000,
        )
        .unwrap();
    let mut bad = reference.clone();
    bad.handle = "../elsewhere".into();
    assert_eq!(
        store
            .consume::<Value>(&profile, (&grant, "worker", &grant.scope), &bad, |_| Ok(()))
            .unwrap_err(),
        Error::Denied
    );
    bad = reference.clone();
    bad.scope.tenant = "foreign".into();
    assert_eq!(
        store
            .consume::<Value>(&profile, (&grant, "worker", &grant.scope), &bad, |_| Ok(()))
            .unwrap_err(),
        Error::Denied
    );
    bad = reference.clone();
    bad.expires_unix_ms = 0;
    assert_eq!(
        store
            .consume::<Value>(&profile, (&grant, "worker", &grant.scope), &bad, |_| Ok(()))
            .unwrap_err(),
        Error::Denied
    );
    let record = private.path().join(format!("{}.json", reference.handle));
    std::fs::set_permissions(&record, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        store
            .consume::<Value>(
                &profile,
                (&grant, "worker", &grant.scope),
                &reference,
                |_| Ok(())
            )
            .unwrap_err(),
        Error::Denied
    );
    std::fs::remove_file(&record).unwrap();
    let external = tempfile::NamedTempFile::new().unwrap();
    std::os::unix::fs::symlink(external.path(), &record).unwrap();
    assert_eq!(
        store
            .consume::<Value>(
                &profile,
                (&grant, "worker", &grant.scope),
                &reference,
                |_| Ok(())
            )
            .unwrap_err(),
        Error::Denied
    );
    std::fs::set_permissions(private.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(Store::open(private.path()), Err(Error::Denied)));
    assert!(matches!(
        store.put(&profile, (&grant, "worker", &grant.scope), json!({}), 30000),
        Err(Error::Denied)
    ));
}

#[test]
fn expired_owned_records_are_pruned_without_deleting_foreign_state() {
    let private = tempfile::tempdir().unwrap();
    std::fs::set_permissions(private.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let (profile, grant) = profile();
    let store = Store::open(private.path()).unwrap();
    let owned = store
        .put(
            &profile,
            (&grant, "worker", &grant.scope),
            json!({"state":"owned"}),
            30000,
        )
        .unwrap();
    let foreign = store
        .put(
            &profile,
            (&grant, "worker", &grant.scope),
            json!({"state":"foreign"}),
            30000,
        )
        .unwrap();
    let rewrite = |handle: &str, actor: &str| {
        let path = private.path().join(format!("{handle}.json"));
        let mut value: Value =
            rig_core::serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        value["expires_unix_ms"] = 0.into();
        value["actor"] = actor.into();
        std::fs::write(path, value.to_string()).unwrap();
    };
    rewrite(&owned.handle, "worker");
    rewrite(&foreign.handle, "different-worker");
    store
        .admit(&profile, (&grant, "worker", &grant.scope))
        .unwrap();
    assert!(
        !private
            .path()
            .join(format!("{}.json", owned.handle))
            .exists()
    );
    assert!(
        private
            .path()
            .join(format!("{}.json", foreign.handle))
            .exists()
    );
}
