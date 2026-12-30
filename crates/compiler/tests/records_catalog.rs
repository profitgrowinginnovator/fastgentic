#[allow(dead_code)]
#[path = "../../kernel/tests/profile_support/mod.rs"]
mod support;
use ed25519_dalek::Signer;
use fastgentic_kernel::{
    FileGrant, Kernel, Limits, ProviderTransport,
    artifact::{Manifest, SignedRelease, TrustRoot, digest},
    contracts::{ABI, ErrorCode, StepResult},
};
use fastgentic_records::catalog::Plan;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use support::*;
fn grant(plan: &Value) -> String {
    let p: Plan = serde_json::from_value(plan.clone()).unwrap();
    p.contract().unwrap();
    p.grant().unwrap()
}
fn op(plan: &Value, operation: Value) -> Value {
    let mut p = plan.clone();
    p["operation"] = operation;
    p
}
fn kernel7() -> Kernel {
    let limits = Limits {
        memory: 32 << 20,
        fuel: 600_000_000,
        timeout: Duration::from_secs(40),
        ..Limits::default()
    };
    let mut policy =
        fastgentic_kernel::resources::ResourcePolicy::local(limits.memory, limits.calls);
    policy.infrastructure_routes.insert("sql".into());
    Kernel::with_policy(
        [(
            "fixture".into(),
            TrustRoot {
                key: key().verifying_key(),
                valid_until_unix_ms: EXP,
                revoked: false,
            },
        )]
        .into(),
        limits,
        policy,
    )
    .unwrap()
}
async fn provider(k: &Kernel, pg: bool, path: PathBuf, plans: &[&Value]) -> Vec<String> {
    let bytes = fs::read(if pg {
        root().join("target/pr-10/postgres/fastgentic-postgres-provider.wasm")
    } else {
        root().join("target/build7/wasm32-wasip3/release/sqlite-provider.wasm")
    })
    .unwrap();
    register_provider(k, pg, path, plans, bytes).await
}
async fn register_provider(
    k: &Kernel,
    pg: bool,
    path: PathBuf,
    plans: &[&Value],
    bytes: Vec<u8>,
) -> Vec<String> {
    let name = if pg {
        "fastgentic-postgres-provider"
    } else {
        "sqlite-provider"
    };
    let mut scopes: Vec<_> = plans.iter().map(|p| grant(p)).collect();
    for plan in plans {
        let parsed: Plan = serde_json::from_value((*plan).clone()).unwrap();
        if let Ok(permission) = parsed.case_grant("shared") {
            scopes.push(permission);
        }
    }
    scopes.push("fs:sql".into());
    let transport = if pg {
        let binding: Value =
            serde_json::from_slice(&fs::read(path.join("config.json")).unwrap()).unwrap();
        let endpoint = binding["endpoint"].as_str().unwrap().parse().unwrap();
        scopes.push(format!("tcp:connect:{endpoint}"));
        Some(ProviderTransport {
            endpoint,
            sha256: digest(&bytes),
            capability: "sql".into(),
            route: "sql".into(),
            tenant: "acme".into(),
            contract: contract("sql"),
            required_scopes: ["fs:sql".into()].into(),
        })
    } else {
        fs::create_dir_all(&path).unwrap();
        None
    };
    println!("{name} {}", digest(&bytes));
    let manifest = serde_json::to_string(&Manifest {
        schema: 1,
        abi: ABI.into(),
        sha256: digest(&bytes),
        tenant: "acme".into(),
        capability: "sql".into(),
        contract: contract("sql"),
        max_grants: scopes.iter().cloned().collect(),
        valid_until_unix_ms: EXP,
    })
    .unwrap();
    let signature = hex::encode(key().sign(manifest.as_bytes()).to_bytes());
    let release = serde_json::to_vec(&SignedRelease {
        key_id: "fixture".into(),
        manifest,
        signature,
    })
    .unwrap();
    k.register_with_transport(
        "sql".into(),
        bytes,
        release,
        vec![FileGrant {
            scope: "fs:sql".into(),
            path,
            guest_path: if pg { "/binding" } else { "/data" }.into(),
            read_only: pg,
        }],
        transport,
    )
    .await
    .unwrap();
    scopes
}
struct Db {
    k: Kernel,
    scopes: Vec<String>,
}
impl Db {
    async fn send(&self, plan: &Value, args: Value) -> StepResult {
        call(
            &self.k,
            "sql",
            &self.scopes,
            json!({"records":plan,"arguments":args}),
        )
        .await
    }
    async fn ok(&self, plan: &Value, args: Value) -> Value {
        value(self.send(plan, args).await)
    }
    async fn fails(&self, plan: &Value, args: Value) {
        let r = self.send(plan, args).await;
        assert!(matches!(r, StepResult::Failed(_)), "{r:?}")
    }
}
#[tokio::test]
#[ignore = "requires the WASI P3 webchat providers"]
async fn guarded_webchat_transitions() {
    exercise_guards(false).await
}

#[tokio::test]
#[ignore = "requires a fresh PG7 TLS fixture and P3 provider"]
async fn postgres_guarded_transitions() {
    exercise_guards(true).await
}

async fn exercise_guards(pg: bool) {
    let guest = fs::read(root().join(if pg {
        "target/pr-10/postgres/fastgentic-postgres-provider.wasm"
    } else {
        "target/webchat-providers/sqlite.wasm"
    }))
    .unwrap();
    let base = root().join(format!(
        "target/record-qualification-{}",
        std::process::id()
    ));
    let base = if pg {
        PathBuf::from(env::var_os("PG7").unwrap())
    } else {
        fs::create_dir(&base).unwrap();
        base
    };
    for (source, mut args, next) in [
        (
            include_str!("records/journey-guard.json"),
            json!({"original_flight":"FG101","preference":"rail","choice":"train-1840","status":"approved","reference":"","train":true,"flight":false}),
            json!({"status":"booked","reference":"DEMO-case"}),
        ),
        (
            include_str!("records/incident-guard.json"),
            json!({"node":"leeds","engineer":"alex","link":"edge-a","status":"approved","utilisation":28,"demand":34,"capacity":80}),
            json!({"status":"rerouted","link":"edge-b"}),
        ),
    ] {
        let saved: Value = serde_json::from_str(source).unwrap();
        let mut seed = saved.clone();
        let first = seed["operation"]["changes"][0].as_object_mut().unwrap();
        for key in ["when", "revision", "finalize"] {
            first.remove(key);
        }
        let get = op(
            &saved,
            json!({"op":"get","entity":saved["operation"]["changes"][0]["entity"],
            "projection":{"revision":"revision","status":"status"}}),
        );
        let migrate = op(&saved, json!({"op":"migrate","dry_run":false}));
        let plans = [&migrate, &seed, &get, &saved];
        let k = kernel7();
        let scopes = register_provider(&k, pg, base.clone(), &plans, guest.clone()).await;
        let db = Db { k, scopes };
        db.ok(&migrate, json!({})).await;
        args["request_id"] = json!("open");
        args["case_id"] = json!("case");
        db.ok(&seed, args.clone()).await;
        args["revision"] = json!(1);
        args["request_id"] = json!("commit");
        db.fails(&saved, args.clone()).await;
        let read = json!({"id":"case"});
        assert_eq!(
            db.ok(&get, read.clone()).await,
            json!({"status":"approved","revision":1})
        );
        for (key, value) in next.as_object().unwrap() {
            args[key] = value.clone();
        }
        db.ok(&saved, args.clone()).await;
        drop(db);
        let k = kernel7();
        let scopes = register_provider(&k, pg, base.clone(), &[&get, &saved], guest.clone()).await;
        let resumed = Db { k, scopes };
        resumed.ok(&saved, args.clone()).await;
        args["request_id"] = json!("stale");
        resumed.fails(&saved, args).await;
        assert_eq!(
            resumed.ok(&get, read).await,
            json!({"status":next["status"],"revision":2})
        );
    }
}
#[tokio::test]
#[ignore = "requires P3 providers"]
async fn sqlite() {
    exercise(false).await
}
#[tokio::test]
#[ignore = "requires dedicated PG7 TLS fixture and P3 providers"]
async fn postgres() {
    exercise(true).await
}
async fn exercise(pg: bool) {
    let mut create: Value = serde_json::from_str(include_str!("records/stock.json")).unwrap();
    let ns = format!("stock{}", std::process::id());
    create["namespace"] = json!(ns);
    let migrate = op(&create, json!({"op":"migrate","dry_run":false}));
    let mut update = create.clone();
    update["operation"]["changes"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    let insert = update.clone();
    update["operation"]["changes"][0]["revision"] = json!("expected");
    let mut finalize = update.clone();
    finalize["operation"]["changes"][0]["finalize"] = json!(true);
    let delete = op(
        &create,
        json!({"op":"transaction","changes":[{"entity":"item","id":"id","revision":"expected","delete":true}]}),
    );
    let get = op(
        &create,
        json!({"op":"get","entity":"item","projection":{"sku":"sku","price":"price","revision":"revision","locked":"finalized"}}),
    );
    let list = op(
        &create,
        json!({"op":"list","entity":"item","projection":{"id":"id","code":"sku"},"filters":{"supplier":"vendor"},"search":"sku","sort":"id","descending":false,"size":1}),
    );
    let report = op(
        &create,
        json!({"op":"report","entity":"item","amount":"price","filters":{"supplier":"vendor"}}),
    );
    let mut v2 = migrate.clone();
    let mut next = v2["history"][0].clone();
    next["version"] = json!(2);
    next["backfill"] = json!({"item":{"cost":"price"}});
    next["entities"]["item"]["fields"]["cost"] = json!("integer");
    v2["history"].as_array_mut().unwrap().push(next);
    let dry = op(&v2, json!({"op":"migrate","dry_run":true}));
    let renamed = op(
        &v2,
        json!({"op":"get","entity":"item","projection":{"code":"sku","cost":"cost"}}),
    );
    let path = if pg {
        PathBuf::from(env::var_os("PG7").unwrap())
    } else {
        root().join("target").join(&ns)
    };
    let k = kernel7();
    let scopes = provider(
        &k,
        pg,
        path,
        &[
            &create, &insert, &update, &finalize, &delete, &get, &list, &report, &migrate, &v2,
            &dry, &renamed,
        ],
    )
    .await;
    let db = Db { k, scopes };
    println!("pg={pg} namespace={ns}");
    assert_eq!(db.ok(&migrate, json!({})).await["version"], 1);
    let first = json!({"request_id":"first","id":"a","supplier":"s","name":"factory","price":105,"units":1,"sku":"part1"});
    let mut bad = first.clone();
    bad["units"] = json!(101);
    db.fails(&create, bad).await;
    for _ in 0..2 {
        assert_eq!(
            db.ok(&create, first.clone()).await,
            json!({"committed":true})
        )
    }
    let mut row = first.clone();
    row["price"] = json!(104);
    db.fails(&create, row.clone()).await;
    row.as_object_mut().unwrap().remove("name");
    row["request_id"] = json!("add");
    row["id"] = json!("b");
    db.fails(&insert, row.clone()).await;
    row["sku"] = json!("part2");
    row["supplier"] = json!("other");
    db.fails(&insert, row.clone()).await;
    row["supplier"] = json!("s");
    db.ok(&insert, row.clone()).await;
    let query = json!({"vendor":"s","offset":0,"search":"part"});
    assert_eq!(
        db.ok(&list, query.clone()).await,
        json!({"rows":[{"id":"a","code":"part1"}],"more":true})
    );
    assert_eq!(
        db.ok(&list, json!({"vendor":"s","offset":1,"search":"part"}))
            .await["rows"][0]["id"],
        "b"
    );
    assert_eq!(
        db.ok(&report, json!({"vendor":"s"})).await,
        json!({"total":209,"count":2})
    );
    let args = json!({"id":"b"});
    let body = serde_json::to_vec(&json!({"records":get,"arguments":args})).unwrap();
    for mode in ["actor", "tenant", "grant"] {
        let mut principal = actor("sql", &db.scopes);
        match mode {
            "actor" => principal.actor = "bob".into(),
            "tenant" => principal.tenant = "other".into(),
            _ => {
                principal.scopes.remove(&grant(&get));
                principal.scopes.remove(&grant(&delete));
            }
        }
        let write = serde_json::to_vec(
            &json!({"records":delete,"arguments":{"id":"b","request_id":"denied","expected":1}}),
        )
        .unwrap();
        for payload in [body.clone(), write] {
            let result =
                db.k.invoke(
                    principal.clone(),
                    "sql".into(),
                    contract("sql"),
                    "probe".into(),
                    payload,
                    Default::default(),
                )
                .await;
            assert!(matches!(result, StepResult::Failed(_)));
        }
    }
    row["request_id"] = json!("race1");
    row["expected"] = json!(1);
    row["units"] = json!(0);
    let mut other = row.clone();
    other["request_id"] = json!("race2");
    let (a, b) = tokio::join!(db.send(&update, row.clone()), db.send(&update, other));
    assert_eq!(
        [a, b]
            .iter()
            .filter(|r| matches!(r, StepResult::Completed(_)))
            .count(),
        1
    );
    assert_eq!(db.ok(&get, args.clone()).await["revision"], 2);
    assert_eq!(db.ok(&dry, json!({})).await["pending"], 1);
    db.fails(&renamed, args.clone()).await;
    for _ in 0..2 {
        db.ok(&v2, json!({})).await;
    }
    assert_eq!(
        db.ok(&renamed, args.clone()).await,
        json!({"code":"part2","cost":104})
    );
    row["request_id"] = json!("lock");
    row["expected"] = json!(2);
    db.ok(&finalize, row.clone()).await;
    assert_eq!(db.ok(&get, args).await["locked"], true);
    row["request_id"] = json!("late");
    row["expected"] = json!(3);
    db.fails(&update, row).await;
    db.fails(&delete, json!({"id":"b","request_id":"drop","expected":3}))
        .await;
    db.ok(
        &delete,
        json!({"id":"a","request_id":"remove","expected":1}),
    )
    .await;
    db.fails(
        &insert,
        json!({"id":"a","supplier":"s","sku":"reused","price":1,"units":1,"request_id":"revive"}),
    )
    .await;
    let mut times = Vec::new();
    for _ in 0..20 {
        let start = Instant::now();
        db.ok(&list, query.clone()).await;
        times.push(start.elapsed());
    }
    times.sort();
    println!("pg={pg} signed page p50 {:?} p95 {:?}", times[9], times[18]);
}

#[tokio::test]
#[ignore = "requires WASI P3 registry, compiler tools and providers"]
async fn waiting_invoice() {
    invoice_upgrade(false).await;
}
#[tokio::test]
#[ignore = "requires installed registry, compiler tools and audited P3 guests"]
async fn installed_waiting_invoice() {
    invoice_upgrade(true).await;
}
#[path = "records/lookup.rs"]
mod lookup;
#[path = "records/pagination.rs"]
mod pagination;
#[path = "records/portfolio.rs"]
mod portfolio;

fn records_registry(
    base: &std::path::Path,
    build: &str,
    pins: &str,
    prefix: &str,
    grant: &str,
    target: &str,
) -> PathBuf {
    use fastgentic_compiler::Tools;
    let registry = base.join("registry");
    fs::create_dir_all(&registry).unwrap();
    let seed = PathBuf::from(env::var_os("REGISTRY").unwrap());
    for file in [
        "router.json",
        "capability-router.wasm",
        "sor.extension.json",
        "flow.extension.json",
    ] {
        let bytes = fs::read(seed.join(file)).unwrap();
        assert!(
            pins.lines()
                .any(|l| l == format!("{}  {prefix}{file}", digest(&bytes)))
        );
        fs::write(registry.join(file), bytes).unwrap();
    }
    for kind in ["flow", "sor"] {
        let path = registry.join(format!("{kind}.extension.json"));
        let mut ext: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let permissions = ext["permissions"].as_array_mut().unwrap();
        permissions.push(json!(grant));
        let invoke = json!(format!("invoke:{target}"));
        if kind == "flow" && !permissions.contains(&invoke) {
            permissions.push(invoke);
        }
        for key in ["runtime", "lowering"] {
            let name = ext[key]["path"].as_str().unwrap();
            let file = registry.join(name);
            assert!(
                std::process::Command::new(Tools::qualified().wasm_tools)
                    .arg("strip")
                    .arg(root().join(build).join("wasm32-wasip3/release").join(name))
                    .arg("-o")
                    .arg(&file)
                    .status()
                    .unwrap()
                    .success()
            );
            ext[key]["sha256"] = json!(digest(&fs::read(file).unwrap()));
        }
        fs::write(path, serde_json::to_vec(&ext).unwrap()).unwrap();
    }
    registry
}
async fn invoice_upgrade(installed: bool) {
    let build = if installed {
        "target/pc15-guests"
    } else {
        "target/build7"
    };
    let (pins, prefix) = if installed {
        (
            include_str!("../../../docs/evidence/pc14/portable-inputs.sha256"),
            "./registry/",
        )
    } else {
        (include_str!("../../events/tests/registry.sha256"), "")
    };
    use fastgentic_compiler::{Tools, compile};
    use fastgentic_contracts::execution::Status;
    use fastgentic_kernel::ExecutionStoreBinding;
    let base = root().join(format!(
        "target/invoice-plan-{installed}-{}",
        std::process::id()
    ));
    let save: Value =
        serde_json::from_str(include_str!("../../../examples/invoice/records.json")).unwrap();
    let grant = grant(&save);
    let mut permissions = vec!["invoke:sql".to_owned(), "fs:sql".into(), grant.clone()];
    let mut app: Value = serde_json::from_str(include_str!("records/intake.json")).unwrap();
    app["capabilities"]["save"] =
        json!({"kind":"fastgentic.sor@1","config":save,"permissions":permissions});
    permissions.push("invoke:save".into());
    app["capabilities"]["intake"]["permissions"] = json!(permissions);
    let registry = records_registry(&base, build, pins, prefix, &grant, "save");
    let src = base.join("application.json");
    fs::write(&src, serde_json::to_vec(&app).unwrap()).unwrap();
    let product = compile(&src, &registry, &base.join("out"), &Tools::qualified())
        .await
        .unwrap();
    let pin = digest(&product.component);
    println!("invoice pin={pin}");
    let k = kernel7();
    let migrate = op(&save, json!({"op":"migrate","dry_run":false}));
    let supplier = op(
        &save,
        json!({"op":"transaction","changes":[{"entity":"supplier","id":"id","values":{"label":"label"}}]}),
    );
    let mut upgrade = migrate.clone();
    let mut next = save["history"][0].clone();
    next["version"] = json!(2);
    next["entities"]["invoice"]["fields"]["memo"] = json!("text");
    upgrade["history"].as_array_mut().unwrap().push(next);
    let get = op(
        &upgrade,
        json!({"op":"get","entity":"invoice","projection":{"amount":"total","memo":"memo","locked":"finalized"}}),
    );
    let (path, expected) = if installed {
        (
            "target/pc15-guests/wasm32-wasip3/release/sqlite-provider.wasm",
            "36f39a2468fb0df78d5f1ee52169540003496984813c911f27c47461f95b41bb",
        )
    } else {
        (
            "target/wasm32-wasip3/debug/sqlite-provider.wasm",
            "beef7c5110c2a1c653b1f7558a047b7388a7981aba2dcb98141db81af001b80e",
        )
    };
    let store = fs::read(root().join(path)).unwrap();
    assert_eq!(digest(&store), expected);
    let plans = &[&save, &supplier, &get, &migrate, &upgrade];
    let scopes = if installed {
        register_provider(&k, false, base.join("sql"), plans, store.clone()).await
    } else {
        provider(&k, false, base.join("sql"), plans).await
    };
    let db = Db { k, scopes };
    db.ok(&migrate, json!({})).await;
    db.ok(
        &supplier,
        json!({"request_id":"seed","id":"vendor","label":"example"}),
    )
    .await;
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
        &store,
        &grants,
        Some(&state),
    )
    .await;
    for route in ["save", "intake"] {
        let release = product
            .sign_entry(
                route,
                "fixture".into(),
                &key(),
                "acme".into(),
                contract(route),
                EXP,
            )
            .unwrap();
        db.k.register(route.into(), product.component.clone(), release)
            .await
            .unwrap();
    }
    let caller = actor("intake", &permissions);
    let input = json!({"id":"invoice","supplier":"vendor","total":12345,"request_id":"payment"})
        .to_string();
    db.k.start_execution(
        &binding,
        &caller,
        "work".into(),
        "intake".into(),
        contract("intake"),
        input,
        "test".into(),
    )
    .await
    .unwrap();
    let step = || {
        db.k.drive_step(
            &binding,
            caller.clone(),
            "work".into(),
            "worker".into(),
            Default::default(),
        )
    };
    let waiting = step().await.unwrap();
    assert_eq!(waiting.status, Status::Waiting, "{waiting:?}");
    db.ok(&upgrade, json!({})).await;
    let mut reviewer = actor("intake", &["deliver:review".into()]);
    reviewer.actor = "reviewer".into();
    db.k.deliver_event(
        &binding,
        &reviewer,
        "work".into(),
        waiting.revision,
        "review".into(),
        "approve".into(),
        json!({"choice":"approve"}).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(step().await.unwrap().status, Status::Runnable);
    assert_eq!(step().await.unwrap().status, Status::Runnable);
    let done = step().await.unwrap();
    assert_eq!(done.status, Status::Completed, "{done:?}");
    assert_eq!(done.application_digest, pin);
    assert_eq!(
        db.ok(&get, json!({"id":"invoice"})).await,
        json!({"amount":12345,"memo":"","locked":true})
    );
}

// Check each durable receipt against the winning operation, including the
// paired hold and booking changes. Replays must not create extra receipts.
fn assert_receipts(path: &std::path::Path, query: &str, expected: &[(&str, Value)]) {
    let result = std::process::Command::new("sqlite3")
        .args(["-readonly", "-json"])
        .arg(path.join("business.sqlite"))
        .arg(query)
        .output()
        .unwrap();
    assert!(result.status.success());
    let rows: Vec<Value> = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(rows.len(), expected.len());
    for (request, changes) in expected {
        let mut matching = rows.iter().filter(|row| row["request_id"] == *request);
        let row = matching.next().expect("missing receipt");
        assert!(matching.next().is_none(), "duplicate receipt");
        let payload: Value = serde_json::from_str(row["payload"].as_str().unwrap()).unwrap();
        assert_eq!(
            payload,
            json!({"actor":"alice","case_id":"shared","schema":1,"changes":changes})
        );
    }
}

fn change_receipt(entity: &str, id: &str, previous: Option<u64>, finalize: bool) -> Value {
    json!({"entity":entity,"id":id,"previous":previous,"finalize":finalize,"delete":false})
}

// An independent reader checks persisted rows, indexes and outbox entries.
// Compare logical contents rather than database pages or lock metadata.
fn sqlite_snapshot(path: &std::path::Path) -> String {
    let output = std::process::Command::new("sqlite3")
        .args(["-batch", "-readonly"])
        .arg(path.join("business.sqlite"))
        .arg(".dump")
        .output()
        .unwrap();
    assert!(output.status.success());
    let dump = String::from_utf8(output.stdout).unwrap();
    assert!(dump.contains("_outbox") && dump.trim_end().ends_with("COMMIT;"));
    dump
}

/// Rehearse export and import on the synthetic old invoice profile only.
/// The legacy test assigned these rows to acme/alice at invocation.
#[tokio::test]
#[ignore = "requires the synthetic invoice_restart_and_transactions database and P3 SQLite"]
async fn import_previous_invoice() {
    let source = PathBuf::from(env::var_os("LEGACY_INVOICE_TEST_DB").unwrap());
    let before = digest(&fs::read(&source).unwrap());
    let read = |query: &str| {
        let output = std::process::Command::new("sqlite3")
            .args(["-readonly", "-json"])
            .arg(&source)
            .arg(query)
            .output()
            .unwrap();
        assert!(output.status.success());
        serde_json::from_slice::<Vec<Value>>(&output.stdout).unwrap()
    };
    let suppliers = read("SELECT id FROM supplier ORDER BY id");
    let invoices = read("SELECT id,supplier,total FROM invoice ORDER BY id");
    assert_eq!(suppliers, vec![json!({"id":"synthetic"})]);
    assert_eq!(
        invoices,
        vec![json!({"id":"inv-1","supplier":"synthetic","total":21})]
    );
    let save: Value =
        serde_json::from_str(include_str!("../../../examples/invoice/records.json")).unwrap();
    let migrate = op(&save, json!({"op":"migrate","dry_run":false}));
    let supplier = op(
        &save,
        json!({"op":"transaction","changes":[{"entity":"supplier","id":"id","values":{"label":"id"}}]}),
    );
    let export = op(
        &save,
        json!({"op":"list","entity":"invoice","projection":{"id":"id","supplier":"supplier","total":"total"},"sort":"id","descending":false,"size":25}),
    );
    let k = kernel7();
    let dest = root().join(format!("target/import-{}", std::process::id()));
    fs::create_dir(&dest).unwrap();
    let scopes = provider(&k, false, dest, &[&save, &supplier, &migrate, &export]).await;
    let db = Db { k, scopes };
    db.ok(&migrate, json!({})).await;
    for _ in 0..2 {
        for (plan, rows) in [(&supplier, &suppliers), (&save, &invoices)] {
            for row in rows {
                let mut input = row.clone();
                input["request_id"] = json!(format!("{}-{}", grant(plan), row["id"]));
                db.ok(plan, input).await;
            }
        }
        let page = db.ok(&export, json!({"offset":0})).await;
        assert_eq!(page, json!({"rows":invoices,"more":false}));
    }
    assert_eq!(digest(&fs::read(source).unwrap()), before);
    println!(
        "preserved legacy database {before}, two imports, one supplier and invoice, 21 minor units"
    );
}

#[tokio::test]
#[ignore = "requires P3 SQLite and sqlite3"]
async fn imported_device_projection() {
    let seed = include_str!("../../../examples/embedded-react/release/seed.sql");
    let read_node = include_str!("../../../examples/network/read_node.sql");
    let result = std::process::Command::new("sqlite3")
        .args([
            "-json",
            ":memory:",
            seed,
            ".parameter init",
            ".parameter set ?1 edge-a",
            read_node,
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    let old: Vec<Value> = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(
        old,
        vec![json!({"node":"edge-a","link":"down","engineer":"field-tech"})]
    );
    let get: Value =
        serde_json::from_str(include_str!("../../../examples/network/records.json")).unwrap();
    let migrate = op(&get, json!({"op":"migrate","dry_run":false}));
    let import = op(
        &get,
        json!({"op":"transaction","changes":[{"entity":"device","id":"node","values":{"link":"link","engineer":"engineer"}}]}),
    );
    let k = kernel7();
    let dest = root().join(format!("target/device-import-{}", std::process::id()));
    fs::create_dir(&dest).unwrap();
    let scopes = provider(&k, false, dest, &[&import, &get, &migrate]).await;
    let db = Db { k, scopes };
    db.ok(&migrate, json!({})).await;
    let mut input = old[0].clone();
    input["request_id"] = json!("seed");
    db.ok(&import, input).await;
    assert_eq!(db.ok(&get, json!({"id":"edge-a"})).await, old[0]);
}

#[tokio::test]
#[ignore = "requires a freshly built PC-15.5 SQLite WASI P3 component and sqlite3"]
async fn case_membership_and_active_uniqueness() {
    exercise_cases(false).await
}

#[tokio::test]
#[ignore = "requires a fresh PG7 TLS fixture and signed P3 provider"]
async fn postgres_case_membership_and_active_uniqueness() {
    exercise_cases(true).await
}

async fn exercise_cases(pg: bool) {
    let path = if pg {
        PathBuf::from(env::var_os("PG7").unwrap())
    } else {
        root().join(format!("target/case-qualification-{}", std::process::id()))
    };
    let guest = fs::read(root().join(if pg {
        "target/pr-10/postgres/fastgentic-postgres-provider.wasm"
    } else {
        "target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm"
    }))
    .unwrap();
    fn rejected(result: StepResult, expected: ErrorCode) {
        match result {
            StepResult::Failed(failure) => assert_eq!(failure.code, expected),
            other => panic!("expected {expected:?}, received {other:?}"),
        }
    }
    let k = kernel7();
    let migrate = json!({"namespace":"evidence","history":[{"version":1,"shared_cases":true,"entities":{"item":{"fields":{"subject":"text","edition":"integer","live":"boolean","note":"text","currency":"text","amount":"integer"},"unique_keys":{"current":{"columns":["subject","edition"],"active":"live"}}}}}],"operation":{"op":"migrate","dry_run":false}});
    let write = op(
        &migrate,
        json!({"op":"transaction","changes":[{"entity":"item","id":"item","values":{"subject":"subject","edition":"edition","live":"live","note":"note","currency":"currency","amount":"amount"}}]}),
    );
    let read = op(
        &migrate,
        json!({"op":"get","entity":"item","projection":{"subject":"subject","rev":"revision"}}),
    );
    let report = op(
        &migrate,
        json!({"op":"report","entity":"item","amount":"amount","group":{"by":"subject","unit":"currency","size":1}}),
    );
    let mut close = write.clone();
    close["operation"]["changes"][0]["revision"] = json!("expected");
    // Close and assign in one commit. The successor must not become
    // visible, or release the old key, when the second write conflicts.
    let mut successor_change = write["operation"]["changes"][0].clone();
    successor_change["id"] = json!("successor");
    successor_change["values"]["live"] = json!("enabled");
    let handoff = op(
        &migrate,
        json!({"op":"transaction","changes":[close["operation"]["changes"][0],successor_change]}),
    );
    let scopes = register_provider(
        &k,
        pg,
        path.clone(),
        &[&migrate, &write, &read, &close, &report, &handoff],
        guest,
    )
    .await;
    let db = Db { k, scopes };
    db.ok(&migrate, json!({})).await;
    let first = json!({"case_id":"shared","item":"first","subject":"example","edition":2,"live":true,"note":"private","currency":"GBP","amount":101,"request_id":"a"});
    let mut duplicate = first.clone();
    duplicate["item"] = json!("second");
    duplicate["request_id"] = json!("b");
    let (left, right) = tokio::join!(
        db.send(&write, first.clone()),
        db.send(&write, duplicate.clone())
    );
    let (winner, waiting) = match (left, right) {
        (StepResult::Completed(_), StepResult::Failed(f)) if f.code == ErrorCode::Conflict => {
            (first, duplicate)
        }
        (StepResult::Failed(f), StepResult::Completed(_)) if f.code == ErrorCode::Conflict => {
            (duplicate, first)
        }
        pair => panic!("expected one winner: {pair:?}"),
    };
    let unchanged = || (!pg).then(|| sqlite_snapshot(&path));
    let committed = unchanged();
    db.ok(&write, winner.clone()).await;
    rejected(db.send(&write, waiting.clone()).await, ErrorCode::Conflict);
    let get = json!({"records":read,"arguments":{"case_id":"shared","id":winner["item"]}});
    let mut reader = actor("sql", &db.scopes);
    reader.actor = "independent".into();
    let read_case = serde_json::from_value::<Plan>(read.clone())
        .unwrap()
        .case_grant("shared")
        .unwrap();
    let read_plan = grant(&read);
    reader
        .scopes
        .retain(|s| !s.starts_with("sql:") || s == &read_case || s == &read_plan);
    let request = |principal, payload: &Value| {
        db.k.invoke(
            principal,
            "sql".into(),
            contract("sql"),
            "read".into(),
            serde_json::to_vec(payload).unwrap(),
            Default::default(),
        )
    };
    assert_eq!(
        value(request(reader.clone(), &get).await),
        json!({"subject":"example","rev":1})
    );
    // A grant for the exact plan without its corresponding case permission
    // cannot borrow the reader's membership, even when replaying a known write.
    for (plan, args) in [
        (&write, winner.clone()),
        (&report, json!({"case_id":"shared","offset":0})),
    ] {
        let payload = json!({"records":plan,"arguments":args});
        rejected(request(reader.clone(), &payload).await, ErrorCode::Denied);
        let mut mixed = reader.clone();
        mixed.scopes.insert(grant(plan));
        rejected(request(mixed, &payload).await, ErrorCode::Denied);
    }
    reader.scopes.remove(&read_case);
    rejected(request(reader, &get).await, ErrorCode::Denied);
    rejected(
        db.send(&read, json!({"case_id":"other","id":winner["item"]}))
            .await,
        ErrorCode::Denied,
    );
    assert!(
        unchanged() == committed,
        "denial or replay changed case state"
    );
    let mut release = winner.clone();
    release["expected"] = json!(1);
    release["live"] = json!(false);
    release["request_id"] = json!("close");
    db.ok(&close, release.clone()).await;
    db.ok(&write, waiting.clone()).await;
    let successor = unchanged();
    release["request_id"] = json!("stale");
    rejected(db.send(&close, release).await, ErrorCode::Conflict);
    assert!(unchanged() == successor, "stale close changed case state");
    let mut other = waiting.clone();
    other["item"] = json!("another");
    other["request_id"] = json!("other");
    other["edition"] = json!(3);
    other["currency"] = json!("EUR");
    other["amount"] = json!(99);
    db.ok(&write, other).await;
    for (offset, unit, count, total, more) in [(0, "EUR", 1, 99, true), (1, "GBP", 2, 202, false)] {
        assert_eq!(
            db.ok(&report, json!({"case_id":"shared","offset":offset}))
                .await,
            json!({"rows":[{"group":"example","unit":unit,"count":count,"total":total,"groups":2}],"more":more})
        );
    }
    rejected(
        db.send(&report, json!({"case_id":"other","offset":0}))
            .await,
        ErrorCode::Denied,
    );
    if !pg {
        let item = |id, rev| json!([change_receipt("item", id, rev, false)]);
        assert_receipts(
            &path,
            "SELECT request_id,payload FROM fg8evidence_outbox",
            &[
                ("a", item("first", None)),
                ("b", item("second", None)),
                ("close", item(winner["item"].as_str().unwrap(), Some(1))),
                ("other", item("another", None)),
            ],
        );
    }
    for (item, revision) in [(&winner, 2), (&waiting, 1)] {
        assert_eq!(
            db.ok(&read, json!({"case_id":"shared","id":item["item"]}))
                .await,
            json!({"subject":"example","rev":revision})
        );
    }
    let mut transfer = waiting.clone();
    transfer["expected"] = json!(1);
    transfer["live"] = json!(false);
    transfer["enabled"] = json!(true);
    transfer["request_id"] = json!("transfer");
    transfer["successor"] = winner["item"].clone();
    let before = unchanged();
    rejected(
        db.send(&handoff, transfer.clone()).await,
        ErrorCode::Conflict,
    );
    assert!(
        unchanged() == before,
        "failed handoff changed state or audit"
    );
    assert_eq!(
        db.ok(&read, json!({"case_id":"shared","id":waiting["item"]}))
            .await,
        json!({"subject":"example","rev":1})
    );
    transfer["successor"] = json!("next");
    db.ok(&handoff, transfer.clone()).await;
    let after = unchanged();
    db.ok(&handoff, transfer.clone()).await;
    transfer["request_id"] = json!("stale-transfer");
    rejected(db.send(&handoff, transfer).await, ErrorCode::Conflict);
    assert!(unchanged() == after, "replay changed state or audit");
    for (id, rev) in [(waiting["item"].as_str().unwrap(), 2), ("next", 1)] {
        assert_eq!(
            db.ok(&read, json!({"case_id":"shared","id":id})).await,
            json!({"subject":"example","rev":rev})
        );
    }
    if !pg {
        assert_receipts(
            &path,
            "SELECT request_id,payload FROM fg8evidence_outbox WHERE request_id='transfer'",
            &[(
                "transfer",
                json!([
                    change_receipt("item", waiting["item"].as_str().unwrap(), Some(1), false),
                    change_receipt("item", "next", None, false)
                ]),
            )],
        );
    }
}

#[tokio::test]
#[ignore = "requires fresh signed P3 SQLite component and sqlite3"]
async fn sqlite_migration_recovery() {
    migration_recovery(false).await;
}

#[tokio::test]
#[ignore = "requires fresh PG7 TLS fixture and P3 provider"]
async fn postgres_migration_recovery() {
    migration_recovery(true).await;
}

async fn migration_recovery(pg: bool) {
    let path = if pg {
        PathBuf::from(env::var_os("PG7").unwrap())
    } else {
        root().join(format!("target/migration-recovery-{}", std::process::id()))
    };
    let guest = fs::read(root().join(if pg {
        "target/pr-10/postgres/fastgentic-postgres-provider.wasm"
    } else {
        "target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm"
    }))
    .unwrap();
    let original = json!({"namespace":"slots","history":[{"version":1,"entities":{"slot":{"fields":{"resource":"text","active":"boolean"}}}}],"operation":{"op":"migrate","dry_run":false}});
    let mut first = original.clone();
    first["namespace"] = json!("independent");
    let create = op(
        &original,
        json!({"op":"transaction","changes":[{"entity":"slot","id":"item","values":{"resource":"resource","active":"active"}}]}),
    );
    let mut close = create.clone();
    close["operation"]["changes"][0]["revision"] = json!("expected");
    let mut upgrade = original.clone();
    let mut second = original["history"][0].clone();
    second["version"] = json!(2);
    second["entities"]["slot"]["fields"]["snapshot"] = json!("text");
    second["backfill"] = json!({"slot":{"snapshot":"resource"}});
    upgrade["history"]
        .as_array_mut()
        .unwrap()
        .push(second.clone());
    let projection = json!({"op":"get","entity":"slot","projection":{"snapshot":"snapshot","active":"active","revision":"revision"}});
    let intermediate = op(&upgrade, projection.clone());
    second["version"] = json!(3);
    second.as_object_mut().unwrap().remove("backfill");
    second["entities"]["slot"]["unique_keys"] =
        json!({"reservation":{"columns":["resource"],"active":"active"}});
    upgrade["history"].as_array_mut().unwrap().push(second);
    let read = op(&upgrade, projection);
    let dry = op(&upgrade, json!({"op":"migrate","dry_run":true}));
    let mut drift = original.clone();
    drift["history"][0]["entities"]["slot"]["fields"]["unexpected"] = json!("integer");
    let open = || async {
        let k = kernel7();
        let scopes = register_provider(
            &k,
            pg,
            path.clone(),
            &[
                &original,
                &first,
                &create,
                &close,
                &upgrade,
                &intermediate,
                &read,
                &dry,
                &drift,
            ],
            guest.clone(),
        )
        .await;
        Db { k, scopes }
    };
    let failed = |r: StepResult, code| match r {
        StepResult::Failed(f) => assert_eq!(f.code, code),
        other => panic!("expected {code:?}, received {other:?}"),
    };
    let db = open().await;
    db.ok(&original, json!({})).await;
    for id in ["a", "b"] {
        db.ok(
            &create,
            json!({"item":id,"active":true,"resource":"same","request_id":id}),
        )
        .await;
    }
    // The first namespace commits independently. The second must roll back
    // the new column and backfill when creating its partial index fails.
    db.ok(&first, json!({})).await;
    let snapshot = || (!pg).then(|| sqlite_snapshot(&path));
    let before = snapshot();
    failed(db.send(&upgrade, json!({})).await, ErrorCode::Conflict);
    drop(db);
    let mut db = open().await;
    assert_eq!(
        db.ok(&first, json!({})).await,
        json!({"version":1,"pending":0})
    );
    failed(
        db.send(&intermediate, json!({"id":"a"})).await,
        ErrorCode::Incompatible,
    );
    failed(db.send(&drift, json!({})).await, ErrorCode::Incompatible);
    assert!(
        snapshot() == before,
        "failed migration changed persisted state"
    );
    let repair =
        json!({"item":"b","active":false,"resource":"same","request_id":"close","expected":1});
    db.ok(&close, repair.clone()).await;
    let repaired = snapshot();
    db.ok(&close, repair).await;
    let permission = grant(&upgrade);
    db.scopes.retain(|s| s != &permission);
    failed(db.send(&upgrade, json!({})).await, ErrorCode::Denied);
    db.scopes.push(permission);
    assert_eq!(
        db.ok(&dry, json!({})).await,
        json!({"version":3,"pending":2})
    );
    failed(
        db.send(&intermediate, json!({"id":"a"})).await,
        ErrorCode::Incompatible,
    );
    assert!(
        snapshot() == repaired,
        "replay, denial or dry run changed persisted state"
    );
    for _ in 0..2 {
        assert_eq!(
            db.ok(&upgrade, json!({})).await,
            json!({"version":3,"pending":0})
        );
    }
    for (id, active, revision) in [("a", true, 1), ("b", false, 2)] {
        assert_eq!(
            db.ok(&read, json!({"id":id})).await,
            json!({"snapshot":"same","active":active,"revision":revision})
        );
    }
    failed(db.send(&original, json!({})).await, ErrorCode::Incompatible);
}

#[tokio::test]
#[ignore = "requires signed P3 SQLite guest and sqlite3"]
async fn sqlite_reservation_and_history() {
    reservation_and_history(false).await
}

#[tokio::test]
#[ignore = "requires signed P3 PostgreSQL guest and fresh TLS binding"]
async fn postgres_reservation_and_history() {
    reservation_and_history(true).await
}

async fn reservation_and_history(pg: bool) {
    let path = if pg {
        PathBuf::from(env::var_os("PG7").unwrap())
    } else {
        root().join(format!("target/reservation-{}", std::process::id()))
    };
    let guest = fs::read(root().join(if pg {
        "target/pr-10/postgres/fastgentic-postgres-provider.wasm"
    } else {
        "target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm"
    }))
    .unwrap();
    let schema = json!({"namespace":"holds","history":[{"version":1,"shared_cases":true,"entities":{
        "hold":{"fields":{"seat":"text","day":"integer","active":"boolean","state":"text","pin":"text"},
            "unique_keys":{"occupied":{"columns":["seat","day"],"active":"active"}}},
        "booking":{"fields":{"hold":"text","pin":"text"},"references":{"hold":"hold"},"unique":["hold"]},
        "part":{"fields":{"owner":"text","position":"integer","body":"text","pin":"text","signature":"text"},
            "unique_keys":{"ordered":{"columns":["pin","position"]}}}
    }}],"operation":{"op":"migrate","dry_run":false}});
    let base = json!({"entity":"hold","id":"hold","values":{"seat":"seat","day":"day","active":"active","state":"state","pin":"pin"}});
    let tx = |changes: Value| op(&schema, json!({"op":"transaction","changes":changes}));
    let mut create = base.clone();
    create["when"] = json!("after_active && after_state == \"held\"");
    let reserve = tx(json!([create]));
    let transition = |condition: &str| {
        let mut change = base.clone();
        change["revision"] = json!("expected");
        change["finalize"] = json!(true);
        change["when"] = json!(format!(
            "before_state == \"held\" && before_active && before_seat == after_seat && before_day == after_day && before_pin == after_pin && {condition}"
        ));
        change
    };
    let expire = tx(json!([transition(
        "!after_active && after_state == \"expired\""
    )]));
    let confirm = tx(
        json!([transition("after_active && after_state == \"booked\""),
        {"entity":"booking","id":"order","finalize":true,"values":{"hold":"hold","pin":"pin"}}]),
    );
    let lookup = op(
        &schema,
        json!({"op":"get","entity":"hold","projection":{"state":"state","revision":"revision","locked":"finalized","pin":"pin"}}),
    );
    let receipt = op(
        &schema,
        json!({"op":"get","entity":"booking","projection":{"hold":"hold","locked":"finalized","pin":"pin"}}),
    );
    let append = tx(
        json!([{"entity":"part","id":"part","finalize":true,"values":{"position":"position","body":"body","owner":"owner","pin":"pin","signature":"signature"}}]),
    );
    let export = op(
        &schema,
        json!({"op":"list","entity":"part","projection":{"position":"position","body":"body","owner":"owner","locked":"finalized","signature":"signature"},"filters":{"pin":"pin"},"sort":"position","descending":false,"size":2}),
    );
    let k = kernel7();
    let scopes = register_provider(
        &k,
        pg,
        path.clone(),
        &[
            &schema, &reserve, &expire, &confirm, &lookup, &receipt, &append, &export,
        ],
        guest,
    )
    .await;
    let db = Db { k, scopes };
    db.ok(&schema, json!({})).await;
    // Ordered, immutable, bounded fragments, deliberately inserted out of order.
    let chunks = [
        "α".repeat(200),
        "£".repeat(250),
        "旅".repeat(150),
        "line\n".repeat(96),
    ];
    let original = chunks.concat();
    let pin = digest(original.as_bytes());
    // An independent client's original signature stays opaque to the record provider.
    let owner = ed25519_dalek::SigningKey::from_bytes(&[37; 32]);
    let statement = |name: &str, body: &str| {
        serde_json::to_vec(&("history-v1", "acme", "shared", name, body)).unwrap()
    };
    let signature = hex::encode(owner.sign(&statement("alice", &original)).to_bytes());
    for position in [2, 0, 3, 1] {
        let part = format!("part{position}");
        let args = json!({"request_id":part,"part":part,"case_id":"shared","owner":"alice","position":position,"body":chunks[position],"pin":pin,"signature":signature});
        db.ok(&append, args.clone()).await;
        db.ok(&append, args).await;
    }
    let mut reader = actor("sql", &db.scopes);
    reader.actor = "auditor".into();
    let allowed = grant(&export);
    let membership = serde_json::from_value::<Plan>(export.clone())
        .unwrap()
        .case_grant("shared")
        .unwrap();
    reader
        .scopes
        .retain(|g| !g.starts_with("sql:") || g == &allowed || g == &membership);
    let page = |principal, offset| {
        db.k.invoke(principal,"sql".into(),contract("sql"),"history".into(),
        serde_json::to_vec(&json!({"records":export,"arguments":{"case_id":"shared","pin":pin,"offset":offset}})).unwrap(),Default::default())
    };
    let mut restored = String::new();
    let mut proof = None;
    for offset in [0, 2] {
        let result = value(page(reader.clone(), offset).await);
        assert_eq!(result["more"], offset == 0);
        for (n, row) in result["rows"].as_array().unwrap().iter().enumerate() {
            assert_eq!(row["owner"], "alice");
            let encoded = row["signature"].as_str().unwrap();
            assert_eq!(encoded, signature);
            proof =
                Some(ed25519_dalek::Signature::from_slice(&hex::decode(encoded).unwrap()).unwrap());
            assert_eq!(row["locked"], true);
            assert_eq!(row["position"], offset + n);
            restored.push_str(row["body"].as_str().unwrap());
        }
    }
    assert_eq!(restored, original);
    let proof = proof.unwrap();
    let verifier = owner.verifying_key();
    verifier
        .verify_strict(&statement("alice", &restored), &proof)
        .unwrap();
    assert!(
        verifier
            .verify_strict(&statement("other", &restored), &proof)
            .is_err()
    );
    assert!(
        verifier
            .verify_strict(&statement("alice", restored.trim_end()), &proof)
            .is_err()
    );
    reader.scopes.remove(&membership);
    assert!(matches!(page(reader,2).await,StepResult::Failed(e) if e.code==ErrorCode::Denied));
    let held = |id: &str, day| json!({"hold":id,"request_id":id,"case_id":"shared","seat":"A","day":day,"active":true,"state":"held","pin":pin});
    let winner = |pair| match pair {
        (StepResult::Completed(_), StepResult::Failed(f)) if f.code == ErrorCode::Conflict => true,
        (StepResult::Failed(f), StepResult::Completed(_)) if f.code == ErrorCode::Conflict => false,
        other => panic!("expected exactly one committed revision: {other:?}"),
    };
    let left = winner(tokio::join!(
        db.send(&reserve, held("left", 1)),
        db.send(&reserve, held("right", 1))
    ));
    let id = if left { "left" } else { "right" };
    let booking = |mut args: Value, request: &str, order: &str| {
        args["request_id"] = json!(request);
        args["state"] = json!("booked");
        args["order"] = json!(order);
        args["expected"] = json!(1);
        args
    };
    let read = |id: &str| json!({"id":id,"case_id":"shared"});
    let mut wrong = booking(held(id, 1), "wrong", "first");
    wrong["pin"] = json!("different");
    db.fails(&confirm, wrong).await;
    let first = booking(held(id, 1), "confirmed", "first");
    db.ok(&confirm, first.clone()).await;
    let snapshot = || (!pg).then(|| sqlite_snapshot(&path));
    let confirmed = snapshot();
    db.ok(&confirm, first).await;
    assert!(
        snapshot() == confirmed,
        "confirmation replay changed the store"
    );
    assert_eq!(
        db.ok(&receipt, read("first")).await,
        json!({"locked":true,"hold":id,"pin":pin})
    );
    db.ok(&reserve, held("second", 2)).await;
    let before_collision = snapshot();
    // Booking ID collision in the second change must roll back the first change.
    db.fails(&confirm, booking(held("second", 2), "collision", "first"))
        .await;
    assert_eq!(
        db.ok(&lookup, read("second")).await,
        json!({"locked":false,"revision":1,"state":"held","pin":pin})
    );
    assert!(
        snapshot() == before_collision,
        "collision left a partial write"
    );
    let mut expiry = held("second", 2);
    expiry["state"] = json!("expired");
    expiry["active"] = json!(false);
    expiry["expected"] = json!(1);
    expiry["request_id"] = json!("expires");
    let book = booking(held("second", 2), "confirmed2", "secondorder");
    let booked = winner(tokio::join!(
        db.send(&confirm, book.clone()),
        db.send(&expire, expiry.clone())
    ));
    let state = if booked { "booked" } else { "expired" };
    assert_eq!(
        db.ok(&lookup, read("second")).await,
        json!({"locked":true,"revision":2,"state":state,"pin":pin})
    );
    let final_state = snapshot();
    if booked {
        db.ok(&confirm, book).await;
        assert_eq!(
            db.ok(&receipt, read("secondorder")).await,
            json!({"locked":true,"hold":"second","pin":pin})
        );
    } else {
        db.ok(&expire, expiry).await;
        db.fails(&receipt, read("secondorder")).await;
    }
    assert!(
        snapshot() == final_state,
        "finalization replay changed the store"
    );
    if !pg {
        let part = |id| json!([change_receipt("part", id, None, true)]);
        let hold = |id| json!([change_receipt("hold", id, None, false)]);
        let confirm = |id, order| {
            json!([
                change_receipt("hold", id, Some(1), true),
                change_receipt("booking", order, None, true)
            ])
        };
        let outcome = if booked {
            ("confirmed2", confirm("second", "secondorder"))
        } else {
            (
                "expires",
                json!([change_receipt("hold", "second", Some(1), true)]),
            )
        };
        assert_receipts(
            &path,
            "SELECT request_id,payload FROM fg5holds_outbox",
            &[
                ("part0", part("part0")),
                ("part1", part("part1")),
                ("part2", part("part2")),
                ("part3", part("part3")),
                (id, hold(id)),
                ("confirmed", confirm(id, "first")),
                ("second", hold("second")),
                outcome,
            ],
        );
    }
}

#[tokio::test]
#[ignore = "requires the signed P3 SQLite fixture and sqlite3"]
async fn device_cutover_reopens_and_replays_scoped_records() {
    let base = root().join(format!("target/device-cutover-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    let source = base.join("legacy.sqlite");
    let dest = base.join("records");
    let seed = include_str!("../../../examples/embedded-react/release/seed.sql");
    let lookup = include_str!("../../../examples/network/read_node.sql");
    let created = std::process::Command::new("sqlite3").arg(&source).arg(seed)
        .arg("WITH RECURSIVE n(x) AS (VALUES(0) UNION ALL SELECT x+1 FROM n WHERE x<31)
              INSERT INTO device SELECT 'node-'||x, CASE x%2 WHEN 0 THEN 'up' ELSE 'down' END, 'field-'||(x%4) FROM n;")
        .status().unwrap();
    assert!(created.success());
    let original = fs::read(&source).unwrap();
    let read = |key: &str| {
        let output = std::process::Command::new("sqlite3")
            .args(["-readonly", "-json"])
            .arg(&source)
            .arg(".parameter init")
            .arg(format!(".parameter set ?1 {key}"))
            .arg(lookup)
            .output()
            .unwrap();
        assert!(output.status.success());
        if output.stdout.is_empty() {
            return None;
        }
        let mut rows: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(rows.len(), 1);
        rows.pop()
    };
    let rows: Vec<_> = std::iter::once("edge-a".to_owned())
        .chain((0..32).map(|n| format!("node-{n}")))
        .map(|id| read(&id).unwrap())
        .collect();
    assert!(read("absent").is_none());
    let get: Value =
        serde_json::from_str(include_str!("../../../examples/network/records.json")).unwrap();
    let migrate = op(&get, json!({"op":"migrate","dry_run":false}));
    let import = op(
        &get,
        json!({"op":"transaction","changes":[{"entity":"device","id":"node","values":{"link":"link","engineer":"engineer"}}]}),
    );
    let open = async || {
        let k = kernel7();
        let scopes = register_provider(
            &k,
            false,
            dest.clone(),
            &[&migrate, &import, &get],
            fs::read(root().join("target/webchat-providers/sqlite.wasm")).unwrap(),
        )
        .await;
        Db { k, scopes }
    };
    let input = |row: &Value| {
        let mut data = row.clone();
        data["request_id"] = json!(format!("import-{}", row["node"].as_str().unwrap()));
        data
    };
    let db = open().await;
    db.ok(&migrate, json!({})).await;
    for row in &rows[..11] {
        db.ok(&import, input(row)).await;
    }
    drop(db);
    let db = open().await;
    for row in rows.iter().rev() {
        db.ok(&import, input(row)).await;
    }
    let before = sqlite_snapshot(&dest);
    for row in &rows {
        assert_eq!(db.ok(&get, json!({"id":row["node"]})).await, *row);
        assert_eq!(read(row["node"].as_str().unwrap()).as_ref(), Some(row));
        db.ok(&import, input(row)).await;
    }
    db.fails(&get, json!({"id":"absent"})).await;
    let mut changed = input(&rows[0]);
    changed["engineer"] = json!("replacement");
    db.fails(&import, changed).await;
    for (tenant, user) in [("acme", "bob"), ("other", "alice")] {
        let mut principal = actor("sql", &db.scopes);
        principal.tenant = tenant.into();
        principal.actor = user.into();
        let result =
            db.k.invoke(
                principal,
                "sql".into(),
                contract("sql"),
                "scope".into(),
                serde_json::to_vec(&json!({"records":get,"arguments":{"id":"edge-a"}})).unwrap(),
                Default::default(),
            )
            .await;
        assert!(matches!(result, StepResult::Failed(_)), "{result:?}");
    }
    assert_eq!(sqlite_snapshot(&dest), before);
    assert_eq!(fs::read(&source).unwrap(), original);
}

#[tokio::test]
#[ignore = "requires retained synthetic Travel approval/demo.sh test --resume sessions and P3 SQLite"]
async fn travel_approval_archive_cutover() {
    // Explicit synthetic assignments only. The three independent sessions
    // deliberately have the same DEMO1 identifier and different owners.
    let sessions = PathBuf::from(env::var_os("TRAVEL_APPROVAL_FIXTURES").unwrap());
    let mut exports = Vec::new();
    for (scenario, owner, status, choice, export_pin) in [
        (
            "train",
            "alice",
            "booked",
            "train-1840",
            "c0828f4e0ff07516cf2ab35dd73c18580368c22b61dc405efcd6a7405f384cde",
        ),
        (
            "approve",
            "bob",
            "booked",
            "flight-1930",
            "ae73759e13bb6669e79d95e9b0ce6cffb41b5c12a4d263c6e8001c5d9a0cd8c4",
        ),
        (
            "reject",
            "carol",
            "rejected",
            "flight-1930",
            "29acc2dbe1160acba38d7c4fd49527d3ac4b8b925abf7759007792273a46523c",
        ),
    ] {
        let folder = sessions.join(scenario);
        let session: Value =
            serde_json::from_slice(&fs::read(folder.join("session.json")).unwrap()).unwrap();
        assert_eq!(session["variant"], "approval");
        let dir = session["directory"].as_str().unwrap();
        assert!(
            dir.starts_with("init-") && dir.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        );
        let source = folder.join(dir).join("sql/business.sqlite");
        let before = digest(&fs::read(&source).unwrap());
        let row = itinerary_export(&source, "DEMO1", "fg11itineraries_e_disruption", export_pin);
        assert_eq!(row["status"], status);
        assert_eq!(row["choice"], choice);
        assert_eq!(
            row["reference"],
            if status == "booked" { "DEMO-DEMO1" } else { "" }
        );
        exports.push((owner, row, source, before));
    }
    verify_archive("approval", "DEMO1", exports).await;
}

#[tokio::test]
#[ignore = "requires synthetic Travel Centre recovery snapshots and P3 SQLite"]
async fn travel_centre_archive_cutover() {
    let sessions = PathBuf::from(env::var_os("TRAVEL_CENTRE_SNAPSHOTS").unwrap());
    let mut exports = Vec::new();
    // These are independent immutable snapshots, never a replacement for
    // the live task, its manager grant or its original execution digest.
    for (name, owner, pin) in [
        (
            "pending",
            "alice",
            "6f9836746ff77da6cf56cd8ee9d73892f55324c9d67e782e8f99048a4f87cf45",
        ),
        (
            "recovered",
            "bob",
            "7cd8b564c919406c8497ab6c3018eb771d012bf997daf94fec8091d9447e13dc",
        ),
    ] {
        let source = sessions.join(format!("{name}.sqlite"));
        let before = digest(&fs::read(&source).unwrap());
        let row = itinerary_export(&source, "CRASHNATIVE", "fg6centre_e_disruption", pin);
        assert_eq!(row["original_flight"], "FG216");
        assert_eq!(row["choice"], "flight-1930");
        let mut events = vec![
            "case_opened",
            "research_completed",
            "awaiting_manager:flight-1930",
        ];
        if name == "pending" {
            assert_eq!(row["status"], "awaiting_manager");
            assert_eq!(row["reference"], "");
        } else {
            assert_eq!(row["status"], "booked");
            assert_eq!(row["reference"], "DEMO-CRASHNATIVE");
            events.extend(["approved:flight-1930", "booked:flight-1930"]);
        }
        assert_eq!(
            serde_json::from_str::<Vec<String>>(row["history"].as_str().unwrap()).unwrap(),
            events
        );
        exports.push((owner, row, source, before));
    }
    verify_archive("centre", "CRASHNATIVE", exports).await;
}

fn itinerary_export(source: &std::path::Path, key: &str, table: &str, export_pin: &str) -> Value {
    assert!(matches!(
        table,
        "fg11itineraries_e_disruption" | "fg6centre_e_disruption"
    ));
    assert!(matches!(key, "DEMO1" | "CRASHNATIVE"));
    // Reject an incomplete single-case export before opening the target.
    assert!(fs::metadata(source).unwrap().len() <= 1 << 20);
    // The compatibility oracle reads only reviewed, single-case fixture stores.
    // Refuse mixed stores. Both shapes must reproduce the original byte pin.
    let tables=std::process::Command::new("sqlite3").arg("-readonly").arg(source)
        .arg("SELECT name FROM sqlite_schema WHERE type='table' AND (name='disruption' OR name GLOB 'fg*_e_disruption')").output().unwrap();
    assert!(tables.status.success());
    let (source_table, statement) = if tables.stdout == b"disruption\n" {
        (
            "disruption",
            include_str!("../../../examples/travel/approval/statements/view_itinerary.sql")
                .to_owned(),
        )
    } else {
        assert_eq!(tables.stdout, format!("{table}\n").as_bytes());
        (
            table,
            format!(
                "SELECT c_id AS case_id,c_original_flight AS original_flight,c_preference AS preference,c_choice AS choice,c_status AS status,c_offers AS offers,c_policy AS policy,c_recommendation AS recommendation,c_explanation AS explanation,c_reference AS reference,c_history AS history FROM {table} WHERE tenant='synthetic' AND principal='api' AND c_id=?1"
            ),
        )
    };
    let check = std::process::Command::new("sqlite3")
        .arg("-readonly")
        .arg(source)
        .arg(format!(
            "SELECT count(*) FROM {source_table}; PRAGMA foreign_key_check; PRAGMA integrity_check;"
        ))
        .output()
        .unwrap();
    assert!(check.status.success() && check.stdout == b"1\nok\n");
    let output = std::process::Command::new("sqlite3")
        .args(["-readonly", "-json"])
        .arg(source)
        .args([".parameter init", &format!(".parameter set ?1 {key}")])
        .arg(statement)
        .output()
        .unwrap();
    assert!(output.status.success());
    // Only these reviewed fixture exports may receive synthetic owners.
    assert_eq!(digest(&output.stdout), export_pin);
    let [row]: [Value; 1] = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(row["case_id"], key);

    row
}

async fn verify_archive(label: &str, key: &str, exports: Vec<(&str, Value, PathBuf, String)>) {
    let base = root().join(format!(
        "target/travel-{label}-cutover-{}",
        std::process::id()
    ));
    fs::create_dir(&base).unwrap();
    let dest = base.join("records");
    let expected = exports.len();
    let import: Value =
        serde_json::from_str(include_str!("../../../examples/travel/history-import.json")).unwrap();
    let migrate = op(&import, json!({"op":"migrate","dry_run":false}));
    let mut projection = import["operation"]["changes"][0]["values"].clone();
    projection["case_id"] = json!("id");
    let read = op(
        &import,
        json!({"op":"get","entity":"itinerary","projection":projection}),
    );
    let open = async || {
        let k = kernel7();
        let scopes = register_provider(
            &k,
            false,
            dest.clone(),
            &[&migrate, &import, &read],
            fs::read(root().join("target/webchat-providers/sqlite.wasm")).unwrap(),
        )
        .await;
        Db { k, scopes }
    };
    async fn scoped(db: &Db, tenant: &str, owner: &str, plan: &Value, args: Value) -> StepResult {
        let mut principal = actor("sql", &db.scopes);
        principal.tenant = tenant.into();
        principal.actor = owner.into();
        db.k.invoke(
            principal,
            "sql".into(),
            contract("sql"),
            "archive".into(),
            serde_json::to_vec(&json!({"records":plan,"arguments":args})).unwrap(),
            Default::default(),
        )
        .await
    }
    let args = |row: &Value| {
        let mut args = row.clone();
        args["request_id"] = json!(format!("import-{key}"));
        args
    };
    let db = open().await;
    db.ok(&migrate, json!({})).await;
    value(scoped(&db, "acme", exports[0].0, &import, args(&exports[0].1)).await);
    drop(db);
    let db = open().await;
    for (owner, row, _, _) in exports.iter().rev() {
        value(scoped(&db, "acme", owner, &import, args(row)).await);
    }
    drop(db);
    let db = open().await;
    let before = sqlite_snapshot(&dest);
    let id = json!({"id":key});
    for (owner, row, source, pin) in exports {
        let restored = value(scoped(&db, "acme", owner, &read, id.clone()).await);
        assert_eq!(restored, row);
        value(scoped(&db, "acme", owner, &import, args(&row)).await);
        let mut conflict = args(&row);
        conflict["reference"] = json!("changed");
        assert!(matches!(
            scoped(&db, "acme", owner, &import, conflict).await,
            StepResult::Failed(_)
        ));
        assert_eq!(digest(&fs::read(source).unwrap()), pin);
    }
    for (tenant, owner) in [("other", "alice"), ("acme", "unassigned")] {
        assert!(matches!(
            scoped(&db, tenant, owner, &read, id.clone()).await,
            StepResult::Failed(_)
        ));
    }
    assert!(
        sqlite_snapshot(&dest) == before,
        "archive replay changed committed state"
    );
    let count = std::process::Command::new("sqlite3")
        .arg("-readonly")
        .arg(dest.join("business.sqlite"))
        .arg("SELECT count(*) FROM fg7archive_outbox")
        .output()
        .unwrap();
    assert!(count.status.success());
    assert_eq!(count.stdout, format!("{expected}\n").as_bytes());
}
