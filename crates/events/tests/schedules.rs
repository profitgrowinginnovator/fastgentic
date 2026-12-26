use ed25519_dalek::{Signer, SigningKey};
use fastgentic_compiler::{Tools, compile};
use fastgentic_events::Journal;
use fastgentic_host::ResidentHost;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
const EXP: u64 = 4102444800000;
fn hash(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}
fn write(p: &Path, v: &Value) {
    fs::write(p, v.to_string()).unwrap()
}
fn example(kind: &str) -> Value {
    serde_json::from_slice(
        &fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/schedules/{kind}.json")),
        )
        .unwrap(),
    )
    .unwrap()
}
fn provider(
    base: &Path,
    key: &SigningKey,
    route: &str,
    contract: &str,
    wasm: &Path,
    grants: &Value,
) -> Value {
    let bytes = fs::read(wasm).unwrap();
    let manifest=json!({"schema":1,"abi":"fastgentic:runtime/application@0.1.0","sha256":hash(&bytes),"tenant":"acme","capability":route,"contract":contract,"max_grants":grants,"valid_until_unix_ms":EXP}).to_string();
    let release = format!("{route}.release");
    write(
        &base.join(&release),
        &json!({"key_id":"test","signature":hex::encode(key.sign(manifest.as_bytes()).to_bytes()),"manifest":manifest}),
    );
    let path = base.join(route);
    fs::create_dir(&path).unwrap();
    json!({"release":release,"component":wasm,"infrastructure":true,"files":[{"scope":format!("fs:{route}"),"guest_path":"/data","path":path,"read_only":false}]})
}
#[tokio::test]
#[ignore = "requires pinned P3 compiler, PC-09 work registry and SQLite guests"]
async fn signed_timer() {
    exercise_timer(false).await
}

#[tokio::test]
#[ignore = "requires current P3 registry, compiler tools and audited SQLite guest"]
async fn current_signed_timer() {
    exercise_timer(true).await
}

// Build the test application from the existing sale declaration. Only the
// registry permissions are adjusted for the fixture's signed policy.
fn current_work(base: &Path) -> PathBuf {
    let source = PathBuf::from(env::var_os("FASTGENTIC_TEST_REGISTRY").unwrap());
    let work = base.join("current");
    let registry = work.join("registry");
    fs::create_dir_all(&registry).unwrap();
    for line in include_str!("schedules/current.sha256").lines() {
        let (expected, name) = line.split_once("  ").unwrap();
        let bytes = fs::read(source.join(name)).unwrap();
        assert_eq!(hash(&bytes), expected, "registry mismatch: {name}");
        fs::write(registry.join(name), bytes).unwrap();
    }
    let mut app: Value =
        serde_json::from_str(include_str!("../../compiler/tests/work/sale.json")).unwrap();
    let cap = &mut app["capabilities"]["review"];
    let policy: fastgentic_records::work::Policy =
        serde_json::from_value(cap["config"]["steps"][0]["policy"].clone()).unwrap();
    cap["permissions"] = json!([
        "fs:workforce",
        format!("workforce:start:{}", policy.digest()),
        "invoke:workforce"
    ]);
    let path = registry.join("flow.extension.json");
    let mut flow: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    flow["permissions"] = cap["permissions"].clone();
    flow["conformance"] = json!(["review"]);
    write(&path, &flow);
    write(&work.join("app.json"), &app);
    work
}

async fn exercise_timer(current: bool) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path();
    let work = if current {
        current_work(base)
    } else {
        PathBuf::from(env::var_os("WORK_PROOF").unwrap())
    };
    let key = SigningKey::from_bytes(&[65; 32]);
    let (store, people) = if current {
        let guest = root.join("target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm");
        assert_eq!(
            hash(&fs::read(&guest).unwrap()),
            "a8e7f74d599377f00b7a69651d115b0572b0c77991bc18bda2b1fc7381c17189"
        );
        (guest.clone(), guest)
    } else {
        let store = root.join("target/wasm32-wasip3/debug/sqlite-provider.wasm");
        let people = root.join("target/work9review/wasm32-wasip3/release/sqlite-provider.wasm");
        assert_eq!(
            hash(&fs::read(&store).unwrap()),
            "beef7c5110c2a1c653b1f7558a047b7388a7981aba2dcb98141db81af001b80e"
        );
        assert_eq!(
            hash(&fs::read(&people).unwrap()),
            "88bb2dc4ffd7c2c04366238d002694ba9110c6c3c5feecbbd642ba5d450a9b14"
        );
        (store, people)
    };
    let store_contract = "fastgentic.execution-store@1";
    let store_scopes = json!([
        "fs:execution-store",
        "execution-store.manage",
        "invoke:execution-store"
    ]);
    let mut deployment = json!({"trust_roots":{"test":{"public_key":hex::encode(key.verifying_key().as_bytes()),"valid_until_unix_ms":EXP,"revoked":false}},
 "execution_limits":{"fuel":200000000,"deadline_ms":40000,"dispatch_depth":8},
 "identities":{"store":{"tenant":"acme","actor":"store","scopes":store_scopes}},
 "execution_store":{"route":"execution-store","contract":store_contract,"policy_ref":"policy@1","identity":"store"},
 "routes":{"execution-store":provider(base,&key,"execution-store",store_contract,&store,&store_scopes)}});
    let review: Value = serde_json::from_slice(&fs::read(work.join("app.json")).unwrap()).unwrap();
    let grants = &review["capabilities"]["review"]["permissions"];
    deployment["routes"]["workforce"] = provider(
        base,
        &key,
        "workforce",
        "local.workforce@1",
        &people,
        grants,
    );
    let workforce = base.join("workforce/workforce.db");
    let db = rusqlite::Connection::open(&workforce).unwrap();
    db.execute_batch(include_str!(
        "../../../components/providers/sqlite/workforce/schema.sql"
    ))
    .unwrap();
    db.execute_batch(
        "INSERT INTO worker VALUES('acme','bob','office',2,1),('acme','carol','office',2,1);
 INSERT INTO qualification SELECT tenant,actor,'GB','property' FROM worker;
 INSERT INTO worker_role SELECT tenant,actor,'solicitor' FROM worker;
 INSERT INTO clearance SELECT tenant,actor,'18 Willow Avenue' FROM worker;",
    )
    .unwrap();
    db.execute("INSERT INTO work_evidence VALUES('acme','18 Willow Avenue',?,'Sale contract','Completion on 12 February',1)",[hash(b"Completion on 12 February")]).unwrap();
    drop(db);
    let worker_registry = root.join("target/pc08-install/binroot/libexec/fastgentic/registry");
    let flow_registry = work.join("registry");
    let mut pins = json!({});
    for (route, app) in [
        ("intake", root.join("crates/events/tests/invoice.json")),
        ("review", work.join("app.json")),
        ("analyst", root.join("crates/events/tests/worker.json")),
    ] {
        let prod = compile(
            &app,
            if route == "analyst" && !current {
                &worker_registry
            } else {
                &flow_registry
            },
            &base.join(format!("out-{route}")),
            &Tools::qualified(),
        )
        .await
        .unwrap();
        let pin = hash(&prod.component);
        if route == "review" && !current {
            assert_eq!(
                pin,
                "412e7d75a54b6b8066178b4e871abf10c674dbfca64ca92427cf245c4dbc6535"
            )
        }
        pins[route] = json!(pin);
        let release = format!("{route}.release");
        fs::write(
            base.join(&release),
            prod.sign_entry(
                route,
                "test".into(),
                &key,
                "acme".into(),
                format!("local.{route}@1"),
                EXP,
            )
            .unwrap(),
        )
        .unwrap();
        deployment["routes"][route] =
            json!({"component":format!("out-{route}/application.wasm"),"release":release});
    }
    let mut plans = vec![];
    let mut operator = vec![];
    let mut targets = vec![
        ("flow", None),
        ("business_event", None),
        ("human_work", None),
        ("agentic_worker", current.then_some("analyst_a")),
    ];
    if current {
        targets.push(("agentic_worker", Some("analyst_b")));
    }
    let mut services = std::collections::BTreeMap::new();
    for (target, service) in targets {
        let mut schedule = example(target);
        if service == Some("analyst_b") {
            schedule["id"] = json!("dispatch-check");
            schedule["input"]["prompt"] = json!("Check dispatch capacity");
        }
        let id = schedule["id"].as_str().unwrap();
        let route = if target == "agentic_worker" {
            "analyst"
        } else if target == "human_work" {
            "review"
        } else {
            "intake"
        };
        let mut scopes = vec![
            format!("events:schedule:{id}"),
            format!(
                "events:target:{target}:{}",
                schedule["reference"].as_str().unwrap()
            ),
            format!("events:inspect:{id}"),
            format!("events:consume:{id}"),
            format!("events:replay:{id}"),
            format!("invoke:{route}"),
        ];
        if route == "review" {
            scopes.extend(serde_json::from_value::<Vec<String>>(grants.clone()).unwrap())
        }
        if route == "analyst" {
            scopes.extend(
                [
                    "invoke:model",
                    "model:profile:assistant",
                    "model:tools",
                    "model:continuations",
                ]
                .map(str::to_owned),
            );
        }
        let consumer = if let Some(service) = service {
            services.insert(id.to_owned(), service);
            // Separate scheduler and consumer, even when both target the same WASM.
            let (control, work): (Vec<_>, Vec<_>) = scopes
                .into_iter()
                .partition(|s| s.starts_with("events:") && !s.starts_with("events:consume:"));
            deployment["identities"][service] =
                json!({"actor":service,"tenant":"acme","scopes":work});
            scopes = control;
            service
        } else {
            id
        };
        deployment["identities"][id] = json!({"actor":"alice","tenant":"acme","scopes":scopes});
        let mut fields = json!({});
        let mut mapping = json!({});
        for (k, v) in schedule["input"].as_object().unwrap() {
            fields[k] = json!(if v.is_string() { "text" } else { "integer" });
            mapping[k] = json!(k);
        }
        let plan = json!({"version":1,"tenant":"acme","subscription":id,"revision":1,"consumer":consumer,"emitter":"alice","policy":"policy@1","route":route,"contract":format!("local.{route}@1"),"capability":route,"digest":pins[route],"source":"urn:operator:calendar","kind":"invoice.received","schema":"urn:timer:request:1","fields":fields,"filter":{},"mapping":mapping,"retry_ms":100,"attempts":2,"dead_letter":"investigate","schedule":schedule});
        operator.extend([
            format!("events:schedule:{id}"),
            format!("events:inspect:{id}"),
        ]);
        plans.push((id.to_string(), plan));
    }
    // The consumer remains authorized. Only the original scheduling grant
    // disappears between outbox commit and the first execution attempt.
    let mut before = deployment["identities"]["invoice-import"].clone();
    before["scopes"] = json!([
        "events:schedule:invoice-import",
        "events:target:flow:intake"
    ]);
    write(
        &base.join("before.json"),
        &json!({"trust_roots":{},"routes":{},"identities":{"scheduler":before}}),
    );
    let earlier = ResidentHost::load(&base.join("before.json")).await.unwrap();
    deployment["identities"]["scheduler"] =
        json!({"actor":"alice","tenant":"acme","scopes":["events:schedule:invoice-import"]});
    let config = base.join("deployment.json");
    write(&config, &deployment);
    println!("compiled {pins}");
    let host = ResidentHost::load(&config).await.unwrap();
    let mut denied = plans[0].1.clone();
    denied["revision"] = json!(99);
    let mut old = Journal::open(
        &base.join("old"),
        "acme",
        "invoice-import",
        key.verifying_key(),
    )
    .unwrap();
    let mut unsafe_revision = denied.clone();
    unsafe_revision["revision"] = json!(9_007_199_254_740_992_u64);
    let bytes = serde_json::to_vec(&unsafe_revision).unwrap();
    let signature = key.sign(&[b"fastgentic.subscription.v1\0".as_slice(), &bytes].concat());
    assert!(old.install(&bytes, &signature.to_bytes()).is_err());
    let raw = serde_json::to_vec(&denied).unwrap();
    old.install(
        &raw,
        &key.sign(&[b"fastgentic.subscription.v1\0".as_slice(), &raw].concat())
            .to_bytes(),
    )
    .unwrap();
    let held = old.tick(&earlier, "scheduler").await.unwrap().unwrap();
    assert!(old.transfer_local().unwrap());
    let blocked = old.step(&host).await.unwrap().unwrap();
    assert_eq!(blocked.failures, 1);
    assert!(blocked.execution.is_none());
    let store = rusqlite::Connection::open(base.join("execution-store/executions.sqlite")).unwrap();
    assert_eq!(
        store
            .query_row(
                "SELECT count(*) FROM executions WHERE id=?",
                [format!("evt-{held}")],
                |r| r.get::<_, u32>(0)
            )
            .unwrap(),
        0
    );
    drop(store);
    let mut dispatched = vec![];
    for (name, plan) in plans {
        let open = || Journal::open(&base.join("bus"), "acme", &name, key.verifying_key()).unwrap();
        let mut j = open();
        let bytes = serde_json::to_vec(&plan).unwrap();
        j.install(
            &bytes,
            &key.sign(&[b"fastgentic.subscription.v1\0".as_slice(), &bytes].concat())
                .to_bytes(),
        )
        .unwrap();
        if let Some(service) = services.get(&name) {
            assert!(j.tick(&host, service).await.is_err());
            let permission = format!("events:consume:{name}");
            assert!(
                host.authorize_event(&name, "acme", &permission)
                    .await
                    .is_err()
            );
            for identity in services.values() {
                let access = host.authorize_event(identity, "acme", &permission).await;
                if identity == service {
                    assert_eq!(access.unwrap(), *service)
                } else {
                    assert!(access.is_err())
                }
            }
        }
        let id = j.tick(&host, &name).await.unwrap().unwrap();
        if plan["route"] == "analyst" {
            dispatched.push((
                format!("evt-{id}"),
                services.get(&name).copied().unwrap_or("alice"),
            ));
        }
        drop(j);
        let mut j = open();
        assert!(j.tick(&host, &name).await.unwrap().is_none());
        assert!(j.transfer_local().unwrap());
        if current && name == "invoice-import" {
            // No available consumer. Exhaust the signed attempt budget before
            // restoring the route and obtaining an explicit recovery decision.
            for expected in ["ready", "dead"] {
                let state = j.step(&earlier).await.unwrap().unwrap();
                assert_eq!(state.state, expected);
                assert_eq!(state.reason.as_deref(), Some("unavailable"));
                tokio::time::sleep(std::time::Duration::from_millis(110)).await;
            }
            let dead = j.inspect_dead(&host, &name, 0).await.unwrap();
            assert_eq!(dead.len(), 1);
            assert_eq!(dead[0].1, id);
            assert!(j.replay(&host, "scheduler", &id).await.is_err());
            j.replay(&host, &name, &id).await.unwrap();
            assert!(j.replay(&host, &name, &id).await.is_err());
            let db = rusqlite::Connection::open(base.join("bus")).unwrap();
            for op in ["replay", "replay-denied"] {
                assert_eq!(
                    db.query_row(
                        "SELECT count(*) FROM audit WHERE name=? AND operation=?",
                        [&name, op],
                        |row| row.get::<_, i64>(0)
                    )
                    .unwrap(),
                    1
                );
            }
        }
        if current && name == "sale-review" {
            // Lose the acknowledgement after the signed host committed the
            // human wait. The journal transaction must roll back in full.
            let db = rusqlite::Connection::open(base.join("bus")).unwrap();
            db.execute_batch("CREATE TRIGGER lose_receipt BEFORE INSERT ON audit WHEN NEW.operation='waiting' BEGIN SELECT RAISE(ABORT,'lost receipt'); END;").unwrap();
            let mut lost = false;
            for _ in 0..12 {
                match j.step(&host).await {
                    Ok(Some(result)) => assert_eq!(result.state, "ready"),
                    Err(fastgentic_events::Error::Storage) => {
                        lost = true;
                        break;
                    }
                    other => panic!("unexpected result {other:?}"),
                }
            }
            assert!(lost);
            drop(j);
            db.execute_batch("DROP TRIGGER lose_receipt;").unwrap();
            // Advance only the synthetic lease to avoid a minute-long wait.
            assert_eq!(
                db.execute(
                    "UPDATE deliveries SET due=0 WHERE state='leased' AND id=?",
                    [&id]
                )
                .unwrap(),
                1
            );
            drop(db);
            j = open();
        }
        let expected = if plan["route"] == "analyst" {
            "dead"
        } else if name == "sale-review" {
            "waiting"
        } else {
            "done"
        };
        for _ in 0..12 {
            let result = j.step(&host).await.unwrap().unwrap();
            println!("{name}: {result:?}");
            assert_eq!(result.id, id);
            if result.state == expected {
                break;
            }
            assert_eq!(result.state, "ready");
            assert_eq!(result.failures, 0);
        }
        if current && name == "sale-review" {
            let db = rusqlite::Connection::open(&workforce).unwrap();
            for table in ["work_item", "work_audit"] {
                assert_eq!(
                    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row
                        .get::<_, i64>(0))
                        .unwrap(),
                    1
                );
            }
            assert!(j.replay(&host, &name, &id).await.is_err());
        }
        let status = j.schedule_status(&host, &name).await.unwrap();
        assert_eq!(status.last_result.as_deref(), Some(expected));
        if plan["route"] == "analyst" {
            assert_eq!(status.error.as_deref(), Some("worker_rejected"));
        }
        let view = j.schedule_view(&host, &name).await.unwrap();
        assert_eq!(view.daily.len(), 1);
        assert_eq!(view.daily[0].1, 1);
        assert!(view.history.iter().any(|e| e.operation == "dispatch"));
        // A JSON-only revision changes future runs. The previous receipt
        // stays visible without reassigning the started execution.
        let mut revised = plan.clone();
        revised["revision"] = json!(2);
        revised["schedule"]["trigger"] = json!({"type":"every","unit":if name=="invoice-import"{"hour"}else{"day"},"interval":1,"anchor":"2027-01-01T10:00:00Z","zone":"Europe/London"});
        let raw = serde_json::to_vec(&revised).unwrap();
        j.install(
            &raw,
            &key.sign(&[b"fastgentic.subscription.v1\0".as_slice(), &raw].concat())
                .to_bytes(),
        )
        .unwrap();
        let current = j.schedule_status(&host, &name).await.unwrap();
        assert_eq!(current.revision, 2);
        assert_eq!(current.receipt.as_deref(), Some(id.as_str()));
        assert_eq!(current.last_result, status.last_result);
    }
    if let Some(path) = env::var_os("SCHEDULE_PROFILE") {
        let path = PathBuf::from(path);
        fs::create_dir(&path).unwrap();
        fs::copy(base.join("bus"), path.join("journal.sqlite")).unwrap();
        write(
            &path.join("workspace.json"),
            &json!({"trust_roots":{},"routes":{},"identities":{"manager":{"tenant":"acme","actor":"alice","scopes":operator}}}),
        );
        let mut labels = json!({"invoice-import":"Import invoices","invoice-received":"Publish invoice receipts","sale-review":"Review sale contract","warehouse-check":"Check stock availability"});
        if current {
            labels["dispatch-check"] = json!("Check dispatch capacity");
        }
        write(
            &path.join("profile.json"),
            &json!({"actor":"manager","workspace_deployment":"workspace.json","schedules":{"database":"journal.sqlite","public_key":hex::encode(key.verifying_key().as_bytes()),"tenant":"acme","labels":labels}}),
        );
    }
    // No external model service in this qualification. The signed worker must
    // run and record the unavailable provider rather than invent a response.
    let state = rusqlite::Connection::open(base.join("execution-store/executions.sqlite")).unwrap();
    assert_eq!(dispatched.len(), if current { 2 } else { 1 });
    let mut query = state
        .prepare(
            "SELECT id,json_extract(record,'$.actor'),json_extract(record,'$.output_json')
        FROM executions WHERE json_extract(record,'$.capability')='analyst'",
        )
        .unwrap();
    let actual = query
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(actual.len(), dispatched.len());
    for (execution, actor) in dispatched {
        let (_, owner, out) = actual.iter().find(|(id, _, _)| *id == execution).unwrap();
        assert_eq!(owner, actor);
        assert_eq!(
            serde_json::from_str::<Value>(out).unwrap(),
            json!({"status":"rejected","code":"unavailable"})
        );
    }
    let db = rusqlite::Connection::open(&workforce).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM work_item WHERE terminal=0", [], |r| r
            .get::<_, u32>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM work_audit WHERE action='decide'",
            [],
            |r| r.get::<_, u32>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn schema_and_target_examples() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../schemas/schedule.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for target in ["flow", "business_event", "agentic_worker", "human_work"] {
        let mut sample = example(target);
        assert!(validator.is_valid(&sample));
        sample["trigger"] = json!({"type":"every","unit":"day","interval":1,"anchor":"2026-12-21T10:00:00Z","zone":"Europe/London"});
        assert!(validator.is_valid(&sample));
        for (key, value) in [
            ("at", json!("2026-12-22T10:00:00Z")),
            ("anchor", json!("2026-12-21")),
            ("interval", json!(0)),
            ("unit", json!("quarter")),
        ] {
            let mut invalid = sample.clone();
            invalid["trigger"][key] = value;
            assert!(!validator.is_valid(&invalid));
        }
        sample["input"]["subject"] = json!({"script":"unsupported"});
        assert!(!validator.is_valid(&sample));
    }
}
