use super::*;

#[tokio::test]
#[ignore = "requires PC-15.5 P3 registry, compiler tools and SQLite provider"]
async fn signed_travel_pages() {
    use fastgentic_compiler::{Tools, compile};
    use fastgentic_contracts::execution::Status;
    use fastgentic_kernel::ExecutionStoreBinding;
    let base = root().join(format!("target/travel-pages-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    let schema = json!({"namespace":"travel","history":[{"version":1,"entities":{
        "service":{"fields":{"departure":"integer","destination":"text"}}}}],
        "operation":{"op":"migrate","dry_run":false}});
    let write = op(
        &schema,
        json!({"op":"transaction","changes":[{"entity":"service","id":"id",
        "values":{"departure":"time","destination":"city"}}]}),
    );
    let list = op(
        &schema,
        json!({"op":"list","entity":"service","projection":{"service":"id"},
        "filters":{"destination":"city"},"sort":"departure","descending":false,"size":1,"stable":true}),
    );
    let registry = records_registry(
        &base,
        "target/pc155-guests",
        include_str!("../../../../docs/evidence/pc15-5/registry.sha256"),
        "",
        &grant(&list),
        "departures",
    );
    let permissions = ["invoke:sql".to_string(), "fs:sql".into(), grant(&list)];
    let source = base.join("application.json");
    fs::write(
        &source,
        serde_json::to_vec(&json!({"schema_version":"1.0","application_id":"travel",
        "version":"1.0.0","capabilities":{"departures":{"kind":"fastgentic.sor@1",
        "config":list,"permissions":permissions}},"exports":{"departures":{"protocols":[]}}}))
        .unwrap(),
    )
    .unwrap();
    let product = compile(&source, &registry, &base.join("out"), &Tools::qualified())
        .await
        .unwrap();
    let description: Value = serde_json::from_slice(&product.definition).unwrap();
    let capability = &description["capabilities"]["departures"];
    assert!(
        capability["input_schema"]["required"]
            .as_array()
            .unwrap()
            .contains(&json!("snapshot"))
    );
    assert_eq!(
        capability["output_schema"]["oneOf"][0]["required"],
        json!(["rows", "more", "snapshot", "total", "offset", "limit"])
    );
    println!("travel departures {}", digest(&product.component));
    let k = kernel7();
    let guest =
        fs::read(root().join("target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm"))
            .unwrap();
    let scopes = register_provider(
        &k,
        false,
        base.join("sql"),
        &[&schema, &write, &list],
        guest.clone(),
    )
    .await;
    let db = Db { k, scopes };
    // File-backed child dispatch requires a durable effect journal.
    let state = base.join("state");
    fs::create_dir(&state).unwrap();
    let grants = ["fs:execution-store".into(), "execution-store.manage".into()];
    let binding = ExecutionStoreBinding {
        route: "execution-store".into(),
        contract: "fastgentic.execution-store@1".into(),
        principal: actor("execution-store", &grants),
    };
    register_contract(
        &db.k,
        "execution-store",
        binding.contract.clone(),
        &guest,
        &grants,
        Some(&state),
    )
    .await;
    let release = product
        .sign(
            "fixture".into(),
            &key(),
            "acme".into(),
            contract("departures"),
            EXP,
        )
        .unwrap();
    db.k.register("departures".into(), product.component, release)
        .await
        .unwrap();
    db.ok(&schema, json!({})).await;
    let service = |id: &str, time: i64| json!({"request_id":id,"id":id,"time":time,"city":"Leeds"});
    db.ok(&write, service("late", 11)).await;
    db.ok(&write, service("early", 9)).await;
    let caller = actor("departures", &permissions);
    let read = async |id: &str, args: Value| {
        db.k.start_execution(
            &binding,
            &caller,
            id.into(),
            "departures".into(),
            contract("departures"),
            args.to_string(),
            "test".into(),
        )
        .await
        .unwrap();
        db.k.drive_step(
            &binding,
            caller.clone(),
            id.into(),
            "worker".into(),
            Default::default(),
        )
        .await
        .unwrap()
    };
    let page = |execution: fastgentic_contracts::execution::Execution| {
        assert_eq!(execution.status, Status::Completed, "{execution:?}");
        serde_json::from_str::<Value>(&execution.output_json.unwrap()).unwrap()
    };
    let first = page(read("first", json!({"city":"Leeds","offset":0,"snapshot":""})).await);
    assert_eq!(first["rows"], json!([{"service":"early"}]));
    let next = json!({"city":"Leeds","offset":1,"snapshot":first["snapshot"]});
    assert_eq!(
        page(read("second", next.clone()).await),
        json!({"rows":[{"service":"late"}],"offset":1,
        "limit":1,"more":false,"snapshot":first["snapshot"],"total":2})
    );
    db.ok(&write, service("new", 8)).await;
    assert_eq!(
        page(read("stale", next).await),
        json!({"restart":"conflict"})
    );
    let restart = page(read("restart", json!({"city":"Leeds","offset":0,"snapshot":""})).await);
    assert_eq!(restart["total"], 3);
    assert_eq!(restart["rows"], json!([{"service":"new"}]));
}

#[tokio::test]
#[ignore = "requires signed P3 SQLite guest"]
async fn sqlite_stable_pagination() {
    stable_pagination(false).await
}

#[tokio::test]
#[ignore = "requires signed P3 PostgreSQL guest and fresh TLS binding"]
async fn postgres_stable_pagination() {
    stable_pagination(true).await
}

fn rejected(result: StepResult, expected: ErrorCode) {
    match result {
        StepResult::Failed(failure) => assert_eq!(failure.code, expected),
        other => panic!("expected {expected:?}, received {other:?}"),
    }
}

async fn stable_pagination(pg: bool) {
    let path = if pg {
        PathBuf::from(env::var_os("PG7").unwrap())
    } else {
        root().join(format!("target/pages-{}", std::process::id()))
    };
    let guest = fs::read(root().join(if pg {
        "target/pr-10/postgres/fastgentic-postgres-provider.wasm"
    } else {
        "target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm"
    }))
    .unwrap();
    let schema = json!({"namespace":"funds","history":[{"version":1,"shared_cases":true,
        "entities":{"award":{"fields":{"region":"text","currency":"text","amount":"integer","open":"boolean"}}}}],
        "operation":{"op":"migrate","dry_run":false}});
    let write = op(
        &schema,
        json!({"op":"transaction","changes":[{"entity":"award","id":"id",
        "values":{"region":"region","currency":"currency","amount":"amount","open":"open"}}]}),
    );
    let mut edit = write.clone();
    edit["operation"]["changes"][0]["revision"] = json!("expected");
    let list = op(
        &schema,
        json!({"op":"list","entity":"award","projection":{"id":"id","amount":"amount"},
        "sort":"amount","descending":false,"search":"region","filters":{"open":"open"},"size":2,"stable":true}),
    );
    let report = op(
        &schema,
        json!({"op":"report","entity":"award","amount":"amount",
        "group":{"unit":"currency","by":"region","size":1},"filters":{"open":"open"},"stable":true}),
    );
    let k = kernel7();
    let scopes = register_provider(
        &k,
        pg,
        path,
        &[&schema, &write, &edit, &list, &report],
        guest,
    )
    .await;
    let db = Db { k, scopes };
    db.ok(&schema, json!({})).await;
    let award = |id: &str, currency: &str, amount: i64, open: bool| {
        json!({"id":id,"request_id":id,
        "case_id":"shared","amount":amount,"region":"North","currency":currency,"open":open})
    };
    for row in [
        award("b", "GBP", 50, true),
        award("a", "GBP", 50, true),
        award("c", "USD", 75, true),
    ] {
        db.ok(&write, row).await;
    }
    let start = json!({"case_id":"shared","open":true,"offset":0,"snapshot":""});
    let mut query = start.clone();
    query["search"] = json!("Nor");
    let first = db.ok(&list, query.clone()).await;
    let groups = db.ok(&report, start.clone()).await;
    for response in [&first, &groups] {
        assert_eq!(response["snapshot"].as_str().unwrap().len(), 64);
        assert_eq!(response["more"], true);
    }
    assert_eq!(first["total"], 3);
    assert_eq!(
        first["rows"],
        json!([{"id":"a","amount":50},{"id":"b","amount":50}])
    );
    assert_eq!(groups["total"], 2);
    assert_eq!(
        groups["rows"],
        json!([{"unit":"GBP","group":"North","count":2,"total":100,"groups":2}])
    );
    let mut next = query.clone();
    next["offset"] = json!(2);
    rejected(db.send(&list, next.clone()).await, ErrorCode::InvalidInput);
    next["snapshot"] = first["snapshot"].clone();
    let mut next_group = start.clone();
    next_group["offset"] = json!(1);
    next_group["snapshot"] = groups["snapshot"].clone();
    // An excluded write must not reveal activity through the continuation.
    db.ok(&write, award("d", "EUR", 1, false)).await;
    assert_eq!(
        db.ok(&list, next.clone()).await,
        json!({"snapshot":first["snapshot"],"total":3,"offset":2,"limit":2,
        "rows":[{"id":"c","amount":75}],"more":false})
    );
    assert_eq!(
        db.ok(&report, next_group.clone()).await,
        json!({"snapshot":groups["snapshot"],"total":2,"offset":1,"limit":1,
        "rows":[{"unit":"USD","group":"North","count":1,"total":75,"groups":2}],"more":false})
    );
    let mut changed = next.clone();
    changed["search"] = json!("North");
    assert_eq!(db.ok(&list, changed).await, json!({"restart":"conflict"}));
    let invoke = |principal, plan: &Value, args: &Value| {
        db.k.invoke(
            principal,
            "sql".into(),
            contract("sql"),
            "page".into(),
            serde_json::to_vec(&json!({"records":plan,"arguments":args})).unwrap(),
            Default::default(),
        )
    };
    let mut other = actor("sql", &db.scopes);
    other.actor = "independent".into();
    assert_eq!(
        value(invoke(other.clone(), &list, &next).await),
        json!({"restart":"conflict"})
    );
    let mut revoked = actor("sql", &db.scopes);
    revoked.scopes.retain(|s| !s.starts_with("sql:case:"));
    rejected(invoke(revoked, &list, &next).await, ErrorCode::Denied);
    // Another actor changes the unseen row, leaving row and group counts unchanged.
    let mut modification = award("c", "USD", 25, true);
    modification["expected"] = json!(1);
    modification["request_id"] = json!("amend");
    assert_eq!(
        value(invoke(other, &edit, &modification).await),
        json!({"committed":true})
    );
    assert_eq!(db.ok(&list, next).await, json!({"restart":"conflict"}));
    assert_eq!(
        db.ok(&report, next_group).await,
        json!({"restart":"conflict"})
    );
    let fresh = db.ok(&list, query.clone()).await;
    assert_ne!(fresh["snapshot"], first["snapshot"]);
    assert_eq!(fresh["rows"][0], json!({"id":"c","amount":25}));
    let mut restart = start;
    restart["snapshot"] = db.ok(&report, restart.clone()).await["snapshot"].clone();
    restart["offset"] = json!(1);
    assert_eq!(db.ok(&report, restart).await["rows"][0]["total"], 25);
    query["search"] = json!("South");
    let empty = db.ok(&list, query).await;
    assert_eq!(empty["total"], 0);
    assert_eq!(empty["more"], false);
    assert_eq!(empty["rows"], json!([]));
}
