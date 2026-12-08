mod profile_support;
use fastgentic_kernel::{
    ExecutionStoreBinding, Kernel,
    contracts::{ErrorCode, StepResult},
};
use profile_support::*;
use serde_json::{Value, json};
#[tokio::test]
async fn invoice_restart_and_transactions() {
    use fastgentic_contracts::execution::Status;
    let dir = root()
        .join("target/pr-06")
        .join(format!("invoice-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    for route in ["execution-store", "sql", "statements"] {
        std::fs::create_dir(dir.join(route)).unwrap();
    }
    let catalogue = root().join("examples/invoice/statements");
    for entry in std::fs::read_dir(catalogue).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), dir.join("statements").join(entry.file_name())).unwrap();
    }
    let canonical = std::fs::read(root().join("target/pr-06/application/definition.json")).unwrap();
    let definition: Value = serde_json::from_slice(&canonical).unwrap();
    let wasm = std::fs::read(root().join("target/pr-06/application/application.wasm")).unwrap();
    let infra = std::fs::read(root().join("target/pr-05/local.wasm")).unwrap();
    let management = vec!["fs:execution-store".into(), "execution-store.manage".into()];
    let sql: Vec<String> = [
        "fs:sql",
        "sql:migrate:1",
        "sql:create_invoice",
        "sql:create_supplier",
        "sql:add_supplier",
        "sql:save_invoice",
        "sql:find_invoice",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let open = async || {
        let k = kernel();
        for route in ["intake", "save", "validate"] {
            let grants: Vec<String> =
                serde_json::from_value(definition["capabilities"][route]["permissions"].clone())
                    .unwrap();
            register_contract(
                &k,
                route,
                format!("invoice.{route}@1"),
                &wasm,
                &grants,
                None,
            )
            .await;
        }
        register(&k, "sql", &infra, &sql, Some(&dir.join("sql"))).await;
        register(
            &k,
            "execution-store",
            &infra,
            &management,
            Some(&dir.join("execution-store")),
        )
        .await;
        k
    };
    let k = open().await;
    assert_eq!(
        k.export_definition(actor("intake", &[]), "intake".into())
            .await
            .unwrap(),
        canonical
    );
    for invalid in [
        json!({"approved":false}),
        json!({"approved":"true"}),
        json!({"approved":true,"extra":0}),
    ] {
        let result = k
            .invoke(
                actor("validate", &[]),
                "validate".into(),
                "invoice.validate@1".into(),
                "probe".into(),
                invalid.to_string().into_bytes(),
                Default::default(),
            )
            .await;
        assert!(matches!(result,StepResult::Failed(f) if f.code==ErrorCode::InvalidInput));
    }
    let denied = k
        .invoke(
            actor("intake", &[]),
            "intake".into(),
            "invoice.intake@1".into(),
            "scoped".into(),
            json!({"id":"denied","supplier":"synthetic","lines":[1],"approved":true})
                .to_string()
                .into_bytes(),
            Default::default(),
        )
        .await;
    assert!(matches!(denied,StepResult::Failed(f) if f.code==ErrorCode::Denied));
    let migration = json!({"schema_version":0,"migrate_to":1,"statements":[
        {"statement":"create_supplier","parameters":[],"read_only":false},
        {"statement":"create_invoice","parameters":[],"read_only":false}]});
    assert_eq!(
        value(call(&k, "sql", &sql, migration.clone()).await)["replayed"],
        false
    );
    assert_eq!(
        value(call(&k, "sql", &sql, migration.clone()).await)["replayed"],
        true
    );
    let mut different = migration;
    different["statements"].as_array_mut().unwrap().reverse();
    assert!(
        matches!(call(&k,"sql",&sql,different).await, StepResult::Failed(f) if f.code == ErrorCode::Incompatible)
    );
    let add = json!({"statement":"add_supplier","parameters":["synthetic"],"read_only":false});
    for (batch, code) in [
        (
            json!({"schema_version":2,"statements":[add]}),
            ErrorCode::Incompatible,
        ),
        (
            json!({"schema_version":1,"statements":[add,add]}),
            ErrorCode::Conflict,
        ),
        (
            json!({"schema_version":1,"statements":[{"statement":"add_supplier","parameters":["synthetic"],"read_only":true}]}),
            ErrorCode::Incompatible,
        ),
    ] {
        assert!(matches!(call(&k,"sql",&sql,batch).await, StepResult::Failed(f) if f.code==code));
    }
    value(call(&k, "sql", &sql, add).await);
    let binding = ExecutionStoreBinding {
        route: "execution-store".into(),
        contract: contract("execution-store"),
        principal: actor("execution-store", &management),
    };
    let scopes: Vec<String> =
        serde_json::from_value(definition["capabilities"]["intake"]["permissions"].clone())
            .unwrap();
    let user = actor("intake", &scopes);
    k.start_execution(
        &binding,
        &user,
        "invoice-test".into(),
        "intake".into(),
        "invoice.intake@1".into(),
        json!({"id":"inv-1","supplier":"synthetic","lines":[7,9,5],"approved":true}).to_string(),
        "local".into(),
    )
    .await
    .unwrap();
    let drive = async |k: &Kernel| {
        k.drive_step(
            &binding,
            user.clone(),
            "invoice-test".into(),
            "worker".into(),
            Default::default(),
        )
        .await
        .unwrap()
    };
    let first = drive(&k).await;
    assert_eq!(first.status, Status::Runnable, "{first:?}");
    drop(k);
    let k = open().await;
    for _ in 0..2 {
        let row = drive(&k).await;
        assert_eq!(row.status, Status::Runnable, "{row:?}");
    }
    let row = drive(&k).await;
    assert_eq!(row.status, Status::Completed, "{row:?}");
    assert_eq!(
        serde_json::from_str::<Value>(row.output_json.as_ref().unwrap()).unwrap(),
        json!({"id":"inv-1","total":21})
    );
}
