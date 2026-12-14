#![cfg(unix)]
use fastgentic_local_values::{Error, config::LocalConfiguration};
use fastgentic_provider_contracts::{
    ConfigScope, Resolution, RuntimeConfigGrant, Scope,
    config_admin::{Change, Error as AdminError, Grant, Mutation, Operation},
};
use serde_json::json;
fn scope() -> Scope {
    Scope {
        project: "project".into(),
        environment: "local".into(),
        application: "demo".into(),
        tenant: "firm-a".into(),
    }
}
fn layers(scope: &Scope) -> Vec<ConfigScope> {
    vec![
        ConfigScope::Platform {
            project: scope.project.clone(),
        },
        ConfigScope::Environment {
            project: scope.project.clone(),
            environment: scope.environment.clone(),
        },
        ConfigScope::Application {
            project: scope.project.clone(),
            environment: scope.environment.clone(),
            application: scope.application.clone(),
        },
        ConfigScope::TenantApplication {
            project: scope.project.clone(),
            environment: scope.environment.clone(),
            application: scope.application.clone(),
            tenant: scope.tenant.clone(),
        },
    ]
}
fn grant(layer: ConfigScope) -> Grant {
    Grant {
        actor: "operator".into(),
        scope: layer,
        keys: ["model.profile".into(), "another-setting".into()].into(),
        operations: [
            Operation::Add,
            Operation::Update,
            Operation::Remove,
            Operation::List,
        ]
        .into(),
    }
}
fn runtime(scope: Scope) -> RuntimeConfigGrant {
    RuntimeConfigGrant {
        scope,
        allowed_keys: ["model.profile".into()].into(),
    }
}
#[test]
fn actual_scoped_defaults_overrides_tombstones_and_cas() {
    let project = tempfile::tempdir().unwrap();
    let scope = scope();
    let store = LocalConfiguration::open_development(project.path(), scope.clone()).unwrap();
    let layers = layers(&scope);
    for (layer, value) in layers
        .iter()
        .zip(["platform", "environment", "application", "firm-a"])
    {
        let mutation = Mutation {
            schema_version: 1,
            scope: layer.clone(),
            key: "model.profile".into(),
            expected_version: None,
            change: Change::Add {
                value: json!(value),
            },
        };
        assert_eq!(
            store
                .mutate(&grant(layer.clone()), "operator", &mutation)
                .unwrap()
                .version,
            1
        );
    }
    let resolve = |store: &LocalConfiguration, scope: Scope| {
        store.resolve(&runtime(scope), "model.profile").unwrap()
    };
    assert!(
        matches!(resolve(&store,scope.clone()),Resolution::Value{value,source} if value=="firm-a" && source.scope==layers[3] && source.version==1)
    );
    let mut other = scope.clone();
    other.tenant = "firm-b".into();
    let other_store = LocalConfiguration::open_development(project.path(), other.clone()).unwrap();
    assert!(
        matches!(resolve(&other_store,other.clone()),Resolution::Value{value,..} if value=="application")
    );
    other.application = "another-demo".into();
    let other_app = LocalConfiguration::open_development(project.path(), other.clone()).unwrap();
    assert!(
        matches!(resolve(&other_app,other.clone()),Resolution::Value{value,..} if value=="environment")
    );
    other.environment = "test".into();
    let other_environment =
        LocalConfiguration::open_development(project.path(), other.clone()).unwrap();
    assert!(
        matches!(resolve(&other_environment,other.clone()),Resolution::Value{value,..} if value=="platform")
    );
    assert!(matches!(
        store.resolve(&runtime(other), "model.profile"),
        Err(Error::Denied)
    ));
    let mut mutation = Mutation {
        schema_version: 1,
        scope: layers[3].clone(),
        key: "model.profile".into(),
        expected_version: Some(1),
        change: Change::Remove,
    };
    assert_eq!(
        store
            .mutate(&grant(layers[3].clone()), "operator", &mutation)
            .unwrap()
            .version,
        2
    );
    assert!(
        matches!(resolve(&store,scope.clone()),Resolution::Removed{source} if source.version==2)
    );
    mutation.change = Change::Update { value: json!(null) };
    assert!(matches!(
        store.mutate(&grant(layers[3].clone()), "operator", &mutation),
        Err(Error::ConfigAdmin(AdminError::Conflict))
    ));
    mutation.expected_version = Some(2);
    assert_eq!(
        store
            .mutate(&grant(layers[3].clone()), "operator", &mutation)
            .unwrap()
            .version,
        3
    );
    assert!(
        matches!(resolve(&store,scope.clone()),Resolution::Value{value,source} if value.is_null() && source.version==3)
    );
    mutation.key = "another-setting".into();
    mutation.expected_version = None;
    mutation.change = Change::Add {
        value: json!({"safe":"public setting"}),
    };
    store
        .mutate(&grant(layers[3].clone()), "operator", &mutation)
        .unwrap();
    assert_eq!(store.operator_list(&layers[3]).unwrap().len(), 2);
    assert!(matches!(resolve(&store,scope),Resolution::Value{value,..} if value.is_null()));
}
#[test]
fn configuration_cannot_store_credentials_or_cross_admin_authority() {
    let project = tempfile::tempdir().unwrap();
    let scope = scope();
    let layer = layers(&scope).pop().unwrap();
    let store = LocalConfiguration::open_development(project.path(), scope).unwrap();
    let mutation = Mutation {
        schema_version: 1,
        scope: layer.clone(),
        key: "model.profile".into(),
        expected_version: None,
        change: Change::Add {
            value: json!({"api_key":"fictional value must not be stored here"}),
        },
    };
    assert!(matches!(
        store.mutate(&grant(layer.clone()), "operator", &mutation),
        Err(Error::ConfigAdmin(AdminError::Value(
            fastgentic_provider_contracts::ConfigError::SecretDesignatedField
        )))
    ));
    assert!(store.operator_list(&layer).unwrap().is_empty());
    assert!(matches!(
        store.mutate(&grant(layer), "foreign-operator", &mutation),
        Err(Error::ConfigAdmin(AdminError::Denied))
    ));
}

#[test]
fn warmed_configuration_observes_another_store_and_rechecks_revoked_grants() {
    let project = tempfile::tempdir().unwrap();
    let reader = LocalConfiguration::open_development(project.path(), scope()).unwrap();
    let writer = LocalConfiguration::open_development(project.path(), scope()).unwrap();
    let layer = layers(&scope()).remove(3);
    let mut mutation = Mutation {
        schema_version: 1,
        scope: layer.clone(),
        key: "model.profile".into(),
        expected_version: None,
        change: Change::Add {
            value: json!("first"),
        },
    };
    writer
        .mutate(&grant(layer.clone()), "operator", &mutation)
        .unwrap();
    let read = || reader.resolve(&runtime(scope()), "model.profile");
    assert_eq!(read().unwrap(), read().unwrap());
    let mut denied = runtime(scope());
    denied.allowed_keys.clear();
    assert!(matches!(
        reader.resolve(&denied, "model.profile"),
        Err(Error::Denied)
    ));
    mutation.expected_version = Some(1);
    mutation.change = Change::Update {
        value: json!("second"),
    };
    writer
        .mutate(&grant(layer.clone()), "operator", &mutation)
        .unwrap();
    let updated = serde_json::to_value(read().unwrap()).unwrap();
    assert_eq!(updated["value"], "second");
    assert_eq!(updated["source"]["version"], 2);
    mutation.expected_version = Some(2);
    mutation.change = Change::Remove;
    writer.mutate(&grant(layer), "operator", &mutation).unwrap();
    assert_eq!(
        serde_json::to_value(read().unwrap()).unwrap()["status"],
        "removed"
    );
}
