#![cfg(unix)]
use fastgentic_local_values::{Error, LocalSecrets};
use fastgentic_provider_contracts::{
    Scope,
    value_secrets::{AdminGrant, AdminOperation, RuntimeGrant, SecretError, State},
};
use std::{
    collections::BTreeSet,
    os::unix::fs::{PermissionsExt, symlink},
};
fn scope() -> Scope {
    Scope {
        project: "project".into(),
        environment: "local".into(),
        application: "demo".into(),
        tenant: "firm-a".into(),
    }
}
fn admin() -> AdminGrant {
    AdminGrant {
        actor: "operator".into(),
        scope: scope(),
        names: ["model-key".into(), "second-key".into()].into(),
        operations: [
            AdminOperation::Add,
            AdminOperation::Update,
            AdminOperation::Remove,
            AdminOperation::List,
        ]
        .into(),
    }
}
fn runtime() -> RuntimeGrant {
    RuntimeGrant {
        actor: "signed-worker".into(),
        scope: scope(),
        handles: ["model-key".into()].into(),
    }
}
fn folder(project: &std::path::Path) -> std::path::PathBuf {
    project.join(".fastgentic/local-values/project/local/demo/firm-a")
}
#[test]
fn actual_private_env_cas_tombstones_escaping_and_authorization() {
    let project = tempfile::tempdir().unwrap();
    let store = LocalSecrets::open_development(project.path(), scope()).unwrap();
    assert!(store.ignored_by_local_rule());
    let value = "fixture secret\nwith Unicode £ and quotes \" $() `literal` ".to_string();
    let first = store
        .mutate(
            &admin(),
            "operator",
            "model-key",
            AdminOperation::Add,
            None,
            Some(value.clone()),
        )
        .unwrap();
    assert_eq!(first.version, 1);
    store
        .mutate(
            &admin(),
            "operator",
            "second-key",
            AdminOperation::Add,
            None,
            Some("second fixture".into()),
        )
        .unwrap();
    assert_eq!(
        store
            .resolve(&runtime(), "signed-worker", "model-key")
            .unwrap()
            .into_inner(),
        value
    );
    let listed = serde_json::to_string(&store.list(&admin(), "operator").unwrap()).unwrap();
    assert!(!listed.contains("fixture secret"));
    assert!(!listed.contains("second fixture"));
    assert!(matches!(
        store.mutate(
            &admin(),
            "operator",
            "model-key",
            AdminOperation::Add,
            None,
            Some("duplicate".into())
        ),
        Err(Error::Secret(SecretError::AlreadyExists))
    ));
    let updated = store
        .mutate(
            &admin(),
            "operator",
            "model-key",
            AdminOperation::Update,
            Some(1),
            Some("new fixture".into()),
        )
        .unwrap();
    assert_eq!(updated.version, 2);
    assert!(matches!(
        store.mutate(
            &admin(),
            "operator",
            "model-key",
            AdminOperation::Update,
            Some(1),
            Some("lost update".into())
        ),
        Err(Error::Secret(SecretError::Conflict))
    ));
    let mut revoked = runtime();
    revoked.handles = BTreeSet::new();
    assert!(matches!(
        store.resolve(&revoked, "signed-worker", "model-key"),
        Err(Error::Secret(SecretError::Denied))
    ));
    assert!(matches!(
        store.resolve(&runtime(), "foreign-worker", "model-key"),
        Err(Error::Secret(SecretError::Denied))
    ));
    let removed = store
        .mutate(
            &admin(),
            "operator",
            "model-key",
            AdminOperation::Remove,
            Some(2),
            None,
        )
        .unwrap();
    assert_eq!((removed.version, removed.state), (3, State::Removed));
    assert!(matches!(
        store.resolve(&runtime(), "signed-worker", "model-key"),
        Err(Error::Secret(SecretError::Missing))
    ));
    assert_eq!(
        store
            .mutate(
                &admin(),
                "operator",
                "model-key",
                AdminOperation::Update,
                Some(3),
                Some("restored".into())
            )
            .unwrap()
            .version,
        4
    );
    let reopened = LocalSecrets::open_development(project.path(), scope()).unwrap();
    assert_eq!(
        reopened
            .resolve(&runtime(), "signed-worker", "model-key")
            .unwrap()
            .into_inner(),
        "restored"
    );
    assert_eq!(reopened.operator_metadata().unwrap().len(), 2);
    let path = folder(project.path()).join("secrets.env");
    assert_eq!(
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777,
        0o600
    );
}
#[test]
fn symlinks_shared_permissions_and_production_fail_closed() {
    let project = tempfile::tempdir().unwrap();
    let store = LocalSecrets::open_development(project.path(), scope()).unwrap();
    let outside = project.path().join("unrelated");
    std::fs::write(&outside, b"preserve unrelated bytes").unwrap();
    symlink(&outside, folder(project.path()).join("secrets.env")).unwrap();
    assert!(matches!(
        store.mutate(
            &admin(),
            "operator",
            "model-key",
            AdminOperation::Add,
            None,
            Some("must not escape".into())
        ),
        Err(Error::Denied)
    ));
    assert_eq!(
        std::fs::read(&outside).unwrap(),
        b"preserve unrelated bytes"
    );
    std::fs::remove_file(folder(project.path()).join("secrets.env")).unwrap();
    std::fs::set_permissions(&outside, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::fs::hard_link(&outside, folder(project.path()).join("secrets.env")).unwrap();
    assert!(matches!(
        store.mutate(
            &admin(),
            "operator",
            "model-key",
            AdminOperation::Add,
            None,
            Some("must not follow a hard link".into())
        ),
        Err(Error::Denied)
    ));
    std::fs::remove_file(folder(project.path()).join("secrets.env")).unwrap();
    std::fs::set_permissions(
        folder(project.path()),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    assert!(matches!(
        store.list(&admin(), "operator"),
        Err(Error::Denied)
    ));
    assert!(matches!(
        LocalSecrets::open_development(project.path(), scope()),
        Err(Error::Denied)
    ));
    let mut production = scope();
    production.environment = "production".into();
    assert!(matches!(
        LocalSecrets::open_development(project.path(), production),
        Err(Error::ProductionForbidden)
    ));
}

#[test]
fn warm_runtime_cache_rechecks_authority_file_changes_removal_and_outage() {
    let project = tempfile::tempdir().unwrap();
    let reader = LocalSecrets::open_development(project.path(), scope()).unwrap();
    let writer = LocalSecrets::open_development(project.path(), scope()).unwrap();
    writer
        .mutate(
            &admin(),
            "operator",
            "model-key",
            AdminOperation::Add,
            None,
            Some("first fixture".into()),
        )
        .unwrap();
    let read = || {
        reader
            .resolve(&runtime(), "signed-worker", "model-key")
            .map(|v| v.into_inner())
    };
    assert_eq!(read().unwrap(), "first fixture");
    assert_eq!(read().unwrap(), "first fixture");
    let mut revoked = runtime();
    revoked.handles.clear();
    assert!(
        reader
            .resolve(&revoked, "signed-worker", "model-key")
            .is_err()
    );
    writer
        .mutate(
            &admin(),
            "operator",
            "model-key",
            AdminOperation::Update,
            Some(1),
            Some("second fixture".into()),
        )
        .unwrap();
    // No notification reaches reader: actual atomic file identity invalidates it.
    assert_eq!(read().unwrap(), "second fixture");
    writer
        .mutate(
            &admin(),
            "operator",
            "model-key",
            AdminOperation::Remove,
            Some(2),
            None,
        )
        .unwrap();
    assert!(matches!(read(), Err(Error::Secret(SecretError::Missing))));
    writer
        .mutate(
            &admin(),
            "operator",
            "model-key",
            AdminOperation::Update,
            Some(3),
            Some("restored fixture".into()),
        )
        .unwrap();
    assert_eq!(read().unwrap(), "restored fixture");
    let path = folder(project.path()).join("secrets.env");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(read(), Err(Error::Denied)));
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(read().unwrap(), "restored fixture");
    std::fs::remove_file(&path).unwrap();
    assert!(matches!(read(), Err(Error::Secret(SecretError::Missing))));
}
