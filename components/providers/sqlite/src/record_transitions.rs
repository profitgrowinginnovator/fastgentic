//! Provider qualification only. Exercise the exact JSON plans using the production transaction adapter.
use super::*;

fn apply(
    db: &mut Connection,
    plan: &Value,
    args: Value,
    tenant: &str,
    actor: &str,
    permitted: &Value,
) -> Result<Value, Error> {
    let request: Request =
        serde_json::from_value(json!({"records":plan,"arguments":args})).unwrap();
    let approved: fastgentic_records::catalog::Plan =
        serde_json::from_value(permitted.clone()).unwrap();
    let scopes = ["fs:sql".into(), approved.grant()?];
    let mut tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .unwrap();
    let result = request.execute(&mut Local(&mut tx), tenant, actor, &scopes)?;
    tx.commit().unwrap();
    Ok(result)
}
fn run(db: &mut Connection, plan: &Value, args: Value) -> Result<Value, Error> {
    apply(db, plan, args, "tenant", "owner", plan)
}
fn migrate(db: &mut Connection, plan: &Value) {
    let mut schema = plan.clone();
    schema["operation"] = json!({"op":"migrate","dry_run":false});
    apply(db, &schema, json!({}), "tenant", "admin", &schema).unwrap();
}
fn events(db: &Connection, namespace: &str) -> i64 {
    assert!(namespace.bytes().all(|b| b.is_ascii_lowercase()));
    db.query_row(
        &format!(
            "SELECT count(*) FROM fg{}{}_outbox",
            namespace.len(),
            namespace
        ),
        [],
        |r| r.get(0),
    )
    .unwrap()
}
fn insert(db: &mut Connection, plan: &Value, args: Value) {
    let mut initial = plan.clone();
    let change = initial["operation"]["changes"][0].as_object_mut().unwrap();
    change.remove("when");
    change.remove("revision");
    change.remove("finalize");
    run(db, &initial, args).unwrap();
}
#[test]
fn guarded_transitions_bind_grants_owner_revision_and_receipt() {
    let travel: Value =
        serde_json::from_str(include_str!("../../../../examples/travel/records.json")).unwrap();
    let network: Value =
        serde_json::from_str(include_str!("../../../../examples/network/incidents.json")).unwrap();
    for (plan, initial, target) in [
        (
            travel,
            json!({"original_flight":"FG101","preference":"rail","choice":"train-1840","status":"approved","train":true,"flight":false,"reference":""}),
            json!({"status":"booked","reference":"DEMO-case"}),
        ),
        (
            network,
            json!({"node":"leeds","engineer":"alex","link":"edge-a","status":"approved","utilisation":28,"demand":34,"capacity":80}),
            json!({"status":"rerouted","link":"edge-b"}),
        ),
    ] {
        let namespace = plan["namespace"].as_str().unwrap();
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &plan);
        let mut args = initial;
        args["request_id"] = json!("open");
        args["case_id"] = json!("case");
        insert(&mut db, &plan, args.clone());
        args["revision"] = json!(1);
        args["request_id"] = json!("commit");
        assert_eq!(run(&mut db, &plan, args.clone()), Err(Error::Conflict));
        for (key, val) in target.as_object().unwrap() {
            args[key] = val.clone()
        }
        for (tenant, actor) in [("tenant", "other"), ("other", "owner")] {
            assert_eq!(
                apply(&mut db, &plan, args.clone(), tenant, actor, &plan),
                Err(Error::Conflict)
            );
        }
        let mut forged = plan.clone();
        forged["operation"]["changes"][0]["when"] = json!("true");
        assert_eq!(
            apply(&mut db, &forged, args.clone(), "tenant", "owner", &plan),
            Err(Error::Denied)
        );
        let mut invalid = plan.clone();
        invalid["operation"]["changes"][0]["when"] = json!("before_unknown == 0");
        assert_eq!(run(&mut db, &invalid, args.clone()), Err(Error::Invalid));
        // The first write and the outbox receipt must roll back when a second change fails.
        let mut batch = plan.clone();
        batch["operation"]["changes"]
            .as_array_mut()
            .unwrap()
            .push(plan["operation"]["changes"][0].clone());
        assert_eq!(run(&mut db, &batch, args.clone()), Err(Error::Conflict));
        assert_eq!(events(&db, namespace), 1);
        assert_eq!(
            run(&mut db, &plan, args.clone()).unwrap(),
            json!({"committed":true})
        );
        assert!(run(&mut db, &plan, args.clone()).is_ok());
        let mut conflict = args.clone();
        conflict["revision"] = json!(2);
        assert_eq!(run(&mut db, &plan, conflict), Err(Error::Conflict));
        args["request_id"] = json!("stale");
        assert_eq!(run(&mut db, &plan, args), Err(Error::Conflict));
        assert_eq!(events(&db, namespace), 2);
    }
}

#[test]
fn travel_choices_and_release_preserve_the_open_request() {
    let app: Value =
        serde_json::from_str(include_str!("../../../../examples/travel/decisions.json")).unwrap();
    let plan = |id: &str| &app["capabilities"][id]["config"];
    for rail in [true, false] {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, plan("open_record"));
        let mut args = json!({
            "case_id":"FG101", "request_id":"open", "original_flight":"FG101",
            "preference":"rail", "choice":"", "status":"awaiting_choice", "reference":"",
            "flight":true, "train":true
        });
        run(&mut db, plan("open_record"), args.clone()).unwrap();
        let steps = if rail {
            vec![("hold_rail", "approved"), ("release_seat", "released")]
        } else {
            vec![("request_air", "awaiting_manager")]
        };
        args["choice"] = json!(if rail { "train-1840" } else { "flight-1930" });
        for (index, (route, status)) in steps.into_iter().enumerate() {
            let revision = i64::try_from(index).unwrap() + 1;
            args["revision"] = json!(revision);
            args["request_id"] = json!(route);
            args["status"] = json!(status);
            for (key, change) in [
                ("original_flight", json!("FG216")),
                ("preference", json!("other")),
                ("flight", json!(false)),
                ("train", json!(false)),
                (
                    "choice",
                    json!(if rail { "flight-1930" } else { "train-1840" }),
                ),
            ] {
                let mut forged = args.clone();
                forged[key] = change;
                assert_eq!(
                    run(&mut db, plan(route), forged),
                    Err(Error::Conflict),
                    "{route} {key}"
                );
                assert_eq!(events(&db, "journeys"), revision);
            }
            // Reuse the same request and revision after all five denials.
            run(&mut db, plan(route), args.clone()).unwrap();
            run(&mut db, plan(route), args.clone()).unwrap();
            assert_eq!(events(&db, "journeys"), revision + 1);
        }
    }
}

#[test]
fn over_limit_fare_requires_one_current_decision_before_booking() {
    let app: Value =
        serde_json::from_str(include_str!("../../../../examples/travel/decisions.json")).unwrap();
    let plan = |id: &str| &app["capabilities"][id]["config"];
    for approve in [true, false] {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, plan("open_record"));
        let mut args = json!({
            "case_id":"FG101", "request_id":"open", "original_flight":"FG101",
            "preference":"rail", "choice":"", "status":"awaiting_choice", "reference":"",
            "flight":true, "train":true
        });
        run(&mut db, plan("open_record"), args.clone()).unwrap();
        // The same record projection can retain a caller's historical key name.
        let mut status = plan("current_record").clone();
        status["operation"]["key_input"] = json!("case_id");
        let input = json!({"case_id":"FG101"});
        assert_eq!(
            run(&mut db, &status, input.clone()).unwrap(),
            run(&mut db, plan("current_record"), json!({"id":"FG101"})).unwrap()
        );
        assert_eq!(
            apply(
                &mut db,
                &status,
                input,
                "tenant",
                "owner",
                plan("current_record")
            ),
            Err(Error::Denied)
        );
        assert_eq!(
            run(&mut db, &status, json!({"case_id":"FG101","id":"other"})),
            Err(Error::Invalid)
        );
        args["choice"] = json!("flight-1930");
        args["revision"] = json!(1);
        args["request_id"] = json!("request");
        args["status"] = json!("awaiting_manager");
        run(&mut db, plan("request_air"), args.clone()).unwrap();
        args["revision"] = json!(2);
        args["status"] = json!("booked");
        args["reference"] = json!("DEMO-FG101");
        args["request_id"] = json!("book");
        let mut booking = args.clone();
        booking["fare"] = json!(385);
        booking["itinerary"] = json!("Edinburgh to Heathrow");
        assert_eq!(
            run(&mut db, plan("book"), booking.clone()),
            Err(Error::Conflict)
        );
        args["reference"] = json!("");
        args["request_id"] = json!("decision");
        let (first, other) = if approve {
            ("approve_air", "decline_air")
        } else {
            ("decline_air", "approve_air")
        };
        args["status"] = json!(if approve { "approved" } else { "declined" });
        for (tenant, actor) in [("tenant", "other"), ("other", "owner")] {
            assert_eq!(
                apply(
                    &mut db,
                    plan(first),
                    args.clone(),
                    tenant,
                    actor,
                    plan(first)
                ),
                Err(Error::Conflict)
            );
        }
        assert_eq!(events(&db, "journeys"), 2);
        run(&mut db, plan(first), args.clone()).unwrap();
        run(&mut db, plan(first), args.clone()).unwrap();
        args["request_id"] = json!("late");
        args["status"] = json!(if approve { "declined" } else { "approved" });
        assert_eq!(run(&mut db, plan(other), args), Err(Error::Conflict));
        assert_eq!(events(&db, "journeys"), 3);
        booking["revision"] = json!(3);
        if approve {
            // A storage failure after outbox insertion must roll back both writes.
            db.execute_batch("CREATE TEMP TRIGGER fail_booking BEFORE UPDATE ON fg8journeys_e_disruption BEGIN SELECT RAISE(ABORT, 'test outage'); END;").unwrap();
            assert_eq!(
                run(&mut db, plan("book"), booking.clone()),
                Err(Error::Conflict)
            );
            assert_eq!(events(&db, "journeys"), 3);
            db.execute_batch("DROP TRIGGER fail_booking").unwrap();
            run(&mut db, plan("book"), booking.clone()).unwrap();
        }
        let result = run(&mut db, plan("book"), booking);
        if approve {
            result.unwrap();
            assert_eq!(events(&db, "journeys"), 4);
        } else {
            assert_eq!(result, Err(Error::Conflict));
            assert_eq!(events(&db, "journeys"), 3);
        }
    }
}

fn verify_record_calls(app: &Value, steps: &Value) {
    for step in steps.as_array().unwrap() {
        for branch in ["yes", "no", "body"] {
            if let Some(children) = step.get(branch) {
                verify_record_calls(app, children);
            }
        }
        if step["op"] != "call" {
            continue;
        }
        let target = step["target"].as_str().unwrap();
        let cap = &app["capabilities"][target];
        if cap["kind"] != "fastgentic.sor@1" {
            continue;
        }
        let plan: fastgentic_records::catalog::Plan =
            serde_json::from_value(cap["config"].clone()).unwrap();
        let contract = plan.contract().unwrap();
        // A flow variable and a stored field may have different names.
        // The call must bind the plan's actual argument names.
        let actual: std::collections::BTreeSet<_> =
            step["input"].as_object().unwrap().keys().collect();
        assert_eq!(actual, contract.inputs.keys().collect(), "{target}");
    }
}

#[test]
fn webchat_migrations_are_operator_only_and_changes_are_private() {
    for (definition, deployment, session) in [
        (
            include_str!("../../../../examples/network/decisions.json"),
            include_str!("../../../../examples/network/bindings.json"),
            include_str!("../../../../examples/network/webchat.json"),
        ),
        (
            include_str!("../../../../examples/travel/decisions.json"),
            include_str!("../../../../examples/travel/bindings.json"),
            include_str!("../../../../examples/travel/webchat.json"),
        ),
    ] {
        let app: Value = serde_json::from_str(definition).unwrap();
        let binding: Value = serde_json::from_str(deployment).unwrap();
        let session: Value = serde_json::from_str(session).unwrap();
        let profile = &binding["profile"];
        let identities = &binding["deployment"]["identities"];
        let operator = profile["actor"].as_str().unwrap();
        assert!(profile.get("record_migrations").is_none());
        let migration = &session["deployment"]["record_migrations"][0];
        let grant = |plan: &Value| {
            serde_json::from_value::<fastgentic_records::catalog::Plan>(plan.clone())
                .unwrap()
                .grant()
                .unwrap()
        };
        let migration_scope = json!(grant(migration));
        assert!(
            identities[operator]["scopes"]
                .as_array()
                .unwrap()
                .contains(&migration_scope)
        );
        let mut changes = 0;
        for (name, cap) in app["capabilities"].as_object().unwrap() {
            if cap["kind"] == "fastgentic.flow@1" {
                verify_record_calls(&app, &cap["config"]["steps"]);
            }
            if cap["kind"] != "fastgentic.sor@1" {
                continue;
            }
            changes += 1;
            let plan = &cap["config"];
            assert_eq!(plan["history"], migration["history"]);
            assert_eq!(plan["namespace"], migration["namespace"]);
            if plan["operation"]["op"] == "get" {
                assert!(matches!(
                    name.as_str(),
                    "resolution_receipt" | "booking_receipt" | "current_record"
                ));
                assert_eq!(plan["history"].as_array().unwrap().len(), 2);
                assert!(
                    !plan["operation"]["projection"]
                        .as_object()
                        .unwrap()
                        .is_empty()
                );
            } else {
                assert_eq!(plan["operation"]["op"], "transaction");
                assert!(
                    plan["operation"]["changes"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|c| c["when"].is_string())
                );
            }
            assert!(
                cap["permissions"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(grant(plan)))
            );
            assert!(
                profile["public"]
                    .as_object()
                    .unwrap()
                    .values()
                    .all(|route| route[0] != *name && route[0] != "sql")
            );
        }
        assert!(changes > 0);
        for person in session["participants"].as_array().unwrap() {
            let identity = &identities[person.as_str().unwrap()];
            assert_ne!(identity["actor"], identities[operator]["actor"]);
            assert!(
                !identity["scopes"]
                    .as_array()
                    .unwrap()
                    .contains(&migration_scope)
            );
        }
    }
}

// Legacy SQL is used solely as a historical reference client. No live
// deployment, production DB or implicit default tenant is consulted.
macro_rules! fixture {
    ($file:literal) => {
        include_str!(concat!("../../../../examples/", $file))
    };
}

#[test]
fn device_projection_matches_the_existing_lookup() {
    use rusqlite::{OpenFlags, params};
    let old = Connection::open_in_memory().unwrap();
    old.execute_batch(fixture!("embedded-react/release/seed.sql"))
        .unwrap();
    // Discover keys from the snapshot, including nodes unknown to the package.
    for n in 0..32 {
        old.execute(
            "INSERT INTO device VALUES(?,?,?)",
            params![
                format!("node-{n}"),
                if n % 2 == 0 { "up" } else { "down" },
                format!("field-{}", n % 4)
            ],
        )
        .unwrap();
    }
    let directory = std::env::temp_dir().join(format!("fg-devices-{}", std::process::id()));
    std::fs::create_dir(&directory).unwrap();
    let source = directory.join("original.sqlite");
    let destination = directory.join("import.sqlite");
    old.execute("VACUUM INTO ?1", params![source.to_str().unwrap()])
        .unwrap();
    let frozen = Connection::open_with_flags(&source, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let read = |db: &Connection, node: &str| {
        db.query_row(fixture!("network/read_node.sql"), [node], |r| {
            Ok(json!({
                "node": r.get::<_, String>(0)?,
                "link": r.get::<_, String>(1)?,
                "engineer": r.get::<_, String>(2)?
            }))
        })
        .unwrap()
    };
    let inventory = |db: &Connection| {
        db.prepare("SELECT node FROM device ORDER BY node")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
            .into_iter()
            .map(|key| read(db, &key))
            .collect::<Vec<_>>()
    };
    let previous = inventory(&frozen);
    assert_eq!(previous.len(), 33);
    let backup = std::fs::read(&source).unwrap();
    let get: Value = serde_json::from_str(fixture!("network/records.json")).unwrap();
    let topology: Value = serde_json::from_str(fixture!("network/topology.json")).unwrap();
    let public_get = &topology["config"];
    let mut create = get.clone();
    create["operation"] = json!({"op":"transaction","changes":[{
       "entity":"device","id":"node","values":{"link":"link","engineer":"engineer"}
    }]});
    let mut target = Connection::open(&destination).unwrap();
    migrate(&mut target, &get);
    let import = |row: &Value| {
        let mut input = row.clone();
        input["request_id"] = json!(format!("import-{}", row["node"].as_str().unwrap()));
        input
    };
    // Simulate an interrupted import, then replay all rows in reverse order.
    for row in previous.iter().take(11) {
        run(&mut target, &create, import(row)).unwrap();
    }
    assert_eq!(events(&target, "devices"), 11);
    drop(target);
    let mut target = Connection::open(&destination).unwrap();
    for row in previous.iter().rev() {
        run(&mut target, &create, import(row)).unwrap();
    }
    drop(target);
    let mut target = Connection::open(&destination).unwrap();
    for row in &previous {
        let mut changed = import(row);
        changed["engineer"] = json!("other");
        assert_eq!(run(&mut target, &create, changed), Err(Error::Conflict));
        let node = json!({"node":row["node"]});
        assert_eq!(&run(&mut target, public_get, node.clone()).unwrap(), row);
        let key = json!({"id":row["node"]});
        for (tenant, actor) in [("other", "owner"), ("tenant", "other")] {
            assert_eq!(
                apply(
                    &mut target,
                    public_get,
                    node.clone(),
                    tenant,
                    actor,
                    public_get
                ),
                Err(Error::Conflict)
            );
            assert_eq!(
                apply(&mut target, &get, key.clone(), tenant, actor, &get),
                Err(Error::Conflict)
            );
        }
        assert_eq!(&run(&mut target, &get, key).unwrap(), row);
    }
    assert_eq!(
        run(&mut target, &get, json!({"id":"missing"})),
        Err(Error::Conflict)
    );
    assert_eq!(events(&target, "devices"), previous.len() as i64);
    drop(target);
    assert_eq!(inventory(&frozen), previous);
    assert_eq!(inventory(&old), previous);
    assert_eq!(std::fs::read(&source).unwrap(), backup);
    drop(frozen);
    std::fs::remove_file(destination).unwrap();
    std::fs::remove_file(source).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[path = "../../../../scripts/inventory/archive_codec.rs"]
mod archive_codec;
#[path = "../../../../scripts/inventory/archive_map.rs"]
mod archive_map;
use archive_codec::{pack_text, restore_text};

#[test]
fn historical_passengers_export_replay_and_rollback() {
    use rusqlite::{OpenFlags, params};
    let scenarios = [
        (false, "train-1840", "within_policy", "booked", false),
        (true, "train-1840", "within_policy", "booked", false),
        (false, "flight-1930", "approve", "booked", false),
        (true, "flight-1930", "approve", "booked", false),
        (false, "flight-1930", "reject", "rejected", false),
        (true, "flight-1930", "reject", "rejected", false),
        (false, "flight-1930", "approve", "booking_failed", false),
        (true, "flight-1930", "approve", "booking_failed", false),
        (true, "flight-1930", "reject", "booked", true),
        (true, "flight-1930", "approve", "booked", true),
        (true, "", "close", "closed", false),
        // Freeze at each open wait as well as after the terminal decisions.
        (false, "", "", "awaiting_choice", false),
        (true, "", "", "awaiting_choice", false),
        (false, "train-1840", "", "choice_recorded", false),
        (true, "train-1840", "", "choice_recorded", false),
        (false, "flight-1930", "", "awaiting_manager", false),
        (true, "flight-1930", "", "awaiting_manager", false),
        (false, "flight-1930", "approve", "approved", false),
        (true, "flight-1930", "approve", "approved", false),
    ];
    // Repeat the two rail scenarios with a full archive argument.
    for (size, (centre, choice, decision, status, retry)) in
        scenarios.into_iter().map(|row| (0, row)).chain(
            [512, 513, 4096]
                .into_iter()
                .flat_map(|size| [scenarios[0], scenarios[1]].map(move |row| (size, row))),
        )
    {
        let old = Connection::open_in_memory().unwrap();
        // The frozen PR-15 fixture applied the centre overrides after the base schema.
        let schema = fixture!("travel/schema.sql");
        old.execute_batch(&schema.replace("FG101", if centre { "FG216" } else { "FG101" }))
            .unwrap();
        old.execute_batch(fixture!("travel/approval/migration.sql"))
            .unwrap();
        if centre {
            old.execute_batch(fixture!("travel/centre/schema.sql"))
                .unwrap();
        }
        let (flight, open, choose, decide, confirm, book) = if centre {
            (
                "FG216",
                fixture!("travel/centre/statements/open_case.sql"),
                fixture!("travel/centre/statements/choose_option.sql"),
                fixture!("travel/centre/statements/record_decision.sql"),
                fixture!("travel/centre/statements/confirm_decision.sql"),
                fixture!("travel/centre/statements/save_booking.sql"),
            )
        } else {
            (
                "FG101",
                fixture!("travel/statements/open_case.sql"),
                fixture!("travel/statements/choose_option.sql"),
                fixture!("travel/approval/statements/record_decision.sql"),
                fixture!("travel/approval/statements/confirm_decision.sql"),
                fixture!("travel/approval/statements/save_booking.sql"),
            )
        };
        let id = "case";
        assert_eq!(old.execute(open, [id, flight, "rail"]).unwrap(), 1);
        let found = |statement: &str, values: &[&str]| {
            old.query_row(statement, rusqlite::params_from_iter(values), |r| {
                r.get::<_, String>(0)
            })
            .unwrap()
        };
        assert_eq!(
            found(
                fixture!("travel/statements/confirm_open.sql"),
                &[id, flight, "rail"]
            ),
            id
        );
        let research = [
            id,
            if decision == "close" {
                "[]"
            } else {
                r#"[{"option":"train-1840"},{"option":"flight-1930"}]"#
            },
            "{}",
            "train-1840",
            "under policy",
        ];
        old.execute(
            fixture!("travel/approval/statements/save_research.sql"),
            research,
        )
        .unwrap();
        assert_eq!(
            found(
                fixture!("travel/approval/statements/confirm_research.sql"),
                &research
            ),
            id
        );
        if !choice.is_empty() {
            assert_eq!(old.execute(choose, [choice, id]).unwrap(), 1);
            assert_eq!(
                found(
                    fixture!("travel/statements/confirm_choice.sql"),
                    &[id, choice]
                ),
                id
            );
        }
        assert_eq!(old.execute(book, [id, "booked", "DEMO-case"]).unwrap(), 0);
        if choice == "flight-1930" {
            assert_eq!(
                old.execute(decide, ["within_policy", id, choice]).unwrap(),
                0
            );
        }
        if !decision.is_empty() {
            assert_eq!(old.execute(decide, [decision, id, choice]).unwrap(), 1);
            assert_eq!(found(confirm, &[id, choice, decision]), id);
            assert_eq!(old.execute(decide, [decision, id, choice]).unwrap(), 0);
        }
        let booking = |outcome, reference| {
            let args = [id, outcome, reference];
            assert_eq!(old.execute(book, args).unwrap(), 1);
            assert_eq!(
                found(
                    fixture!("travel/approval/statements/confirm_booking.sql"),
                    &args
                ),
                id
            );
            assert_eq!(old.execute(book, args).unwrap(), 0);
        };
        if status == "booking_failed" || (retry && decision == "approve") {
            booking("booking_failed", "");
        }
        if retry {
            assert_eq!(old.execute(choose, ["train-1840", id]).unwrap(), 1);
            assert_eq!(
                old.execute(decide, ["within_policy", id, "train-1840"])
                    .unwrap(),
                1
            );
        }
        if status == "booked" {
            booking("booked", "DEMO-case");
        } else if status != "approved" {
            assert_eq!(old.execute(book, [id, "booked", "DEMO-case"]).unwrap(), 0);
        }
        assert_eq!(
            found(fixture!("travel/statements/read_case.sql"), &[id]),
            id
        );

        // Synthetic history at the archive request limit, with independent order
        // and byte accounting (including multibyte UTF-8).
        let mut extra = Vec::new();
        if size > 0 {
            let current: String = old
                .query_row(
                    fixture!("travel/approval/statements/view_itinerary.sql"),
                    [id],
                    |r| r.get(10),
                )
                .unwrap();
            let mut expected: Vec<String> = serde_json::from_str(&current).unwrap();
            for n in 0..(size / 16) {
                extra.push(format!("£-{n:03}"));
            }
            expected.extend(extra.clone());
            let padding = size - serde_json::to_vec(&expected).unwrap().len() - 3;
            extra.push("x".repeat(padding));
            for event in &extra {
                old.execute(
                    "INSERT INTO case_history(case_id,event) VALUES(?1,?2)",
                    params![id, event],
                )
                .unwrap();
            }
        }
        let backup =
            std::env::temp_dir().join(format!("fg-history-{}-{centre}", std::process::id()));
        std::fs::create_dir(&backup).unwrap();
        let file = backup.join("snapshot.sqlite");
        old.execute("VACUUM INTO ?1", params![file.to_str().unwrap()])
            .unwrap();
        let frozen = Connection::open_with_flags(&file, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let export = |db: &Connection| {
            db.query_row(
                fixture!("travel/approval/statements/view_itinerary.sql"),
                [id],
                |r| {
                    let cols = [
                        "case_id",
                        "original_flight",
                        "preference",
                        "choice",
                        "status",
                        "offers",
                        "policy",
                        "recommendation",
                        "explanation",
                        "reference",
                        "history",
                    ];
                    let mut row = json!({});
                    for (n, col) in cols.iter().enumerate() {
                        row[*col] = json!(r.get::<_, String>(n)?);
                    }
                    Ok(row)
                },
            )
            .unwrap()
        };
        let snapshot = export(&frozen);
        if size == 0 {
            // Independently execute the same business inputs against the active
            // plans. Compare all eleven projected fields including ordered history.
            let app: Value = serde_json::from_str(if centre {
                fixture!("travel/centre/application.json")
            } else {
                fixture!("travel/approval/journey.json")
            })
            .unwrap();
            let plans = &app["capabilities"];
            let mut live = Connection::open_in_memory().unwrap();
            migrate(&mut live, &plans["open_case"]["config"]);
            let mut invoke = |name: &str, mut args: Value| {
                args["case_id"] = json!(id);
                let result = run(&mut live, &plans[name]["config"], args).unwrap();
                assert_eq!(result["case_id"], id, "{name} {status} {decision}");
                result
            };
            invoke(
                "open_case",
                json!({"original_flight":flight,"preference":"rail"}),
            );
            invoke(
                "save_research",
                json!({"offers":research[1],"policy":research[2],"recommendation":research[3],"explanation":research[4]}),
            );
            if !choice.is_empty() {
                invoke("choose", json!({"choice":choice}));
            }
            if !decision.is_empty() {
                invoke(
                    "record_decision",
                    json!({"choice":choice,"decision":decision}),
                );
            }
            if status == "booking_failed" || retry && decision == "approve" {
                invoke(
                    "save_booking",
                    json!({"booking_status":"booking_failed","reference":""}),
                );
            }
            if retry {
                invoke("choose", json!({"choice":"train-1840"}));
                invoke(
                    "record_decision",
                    json!({"choice":"train-1840","decision":"within_policy"}),
                );
            }
            if status == "booked" {
                invoke(
                    "save_booking",
                    json!({"booking_status":"booked","reference":"DEMO-case"}),
                );
            }
            assert_eq!(
                invoke("view_itinerary", json!({})),
                snapshot,
                "{centre} {choice} {decision} {status}"
            );
        }
        let log: Vec<String> = serde_json::from_str(snapshot["history"].as_str().unwrap()).unwrap();
        assert_eq!(
            log.len() - extra.len(),
            match (status, retry, decision) {
                ("awaiting_choice", _, _) => 2,
                ("choice_recorded" | "awaiting_manager" | "closed", _, _) => 3,
                ("approved", _, _) => 4,
                ("rejected", _, _) => 4,
                (_, true, "reject") => 7,
                (_, true, _) => 8,
                _ => 5,
            }
        );
        assert_eq!(
            snapshot["choice"],
            if retry { "train-1840" } else { choice }
        );
        assert_eq!(snapshot["status"], status);
        assert_eq!(
            snapshot["reference"],
            if status == "booked" { "DEMO-case" } else { "" }
        );
        assert_eq!(snapshot["original_flight"], flight);

        // Ownership is supplied by an operator-reviewed mapping. A row absent
        // from this mapping must never receive an inferred default owner.
        let mapping = std::collections::BTreeMap::from([("case", ("tenant", "passenger"))]);
        assert!(!mapping.contains_key("unknown"));
        let (tenant, actor) = mapping.get(snapshot["case_id"].as_str().unwrap()).unwrap();
        let segmented = size > 512;
        let plan: Value = serde_json::from_str(if segmented {
            fixture!("travel/history-archive.json")
        } else {
            fixture!("travel/history-import.json")
        })
        .unwrap();
        let namespace = plan["namespace"].as_str().unwrap();
        let mut target = Connection::open_in_memory().unwrap();
        migrate(&mut target, &plan);
        let mut args = snapshot.clone();
        args["request_id"] = json!("import-1");
        if !extra.is_empty() {
            assert!(log.ends_with(&extra));
            let history = snapshot["history"].as_str().unwrap();
            assert_eq!(history.len(), size);
        }
        if segmented {
            args = pack_text(args, "history").unwrap();
        } else if size == 512 {
            let history = snapshot["history"].as_str().unwrap();
            let before = target.total_changes();
            let mut oversized = args.clone();
            oversized["history"] = json!(history.replacen("£-", "££", 1));
            assert_eq!(oversized["history"].as_str().unwrap().len(), 513);
            assert_eq!(
                apply(&mut target, &plan, oversized, tenant, actor, &plan),
                Err(Error::Invalid)
            );
            assert_eq!(target.total_changes(), before);
            assert_eq!(events(&target, namespace), 0);
        }
        apply(&mut target, &plan, args.clone(), tenant, actor, &plan).unwrap();
        // Replay after reopening the imported database, before any reads.
        let archive = backup.join("archive.sqlite");
        target
            .execute("VACUUM INTO ?1", params![archive.to_str().unwrap()])
            .unwrap();
        drop(target);
        let mut target = Connection::open(&archive).unwrap();
        apply(&mut target, &plan, args.clone(), tenant, actor, &plan).unwrap();
        assert_eq!(events(&target, namespace), 1);
        let mut get = plan.clone();
        let mut projection = plan["operation"]["changes"][0]["values"].clone();
        projection["case_id"] = json!("id");
        get["operation"] = json!({"op":"get","entity":"itinerary","projection":projection});
        let restore = |row| {
            if segmented {
                restore_text(row, "history").unwrap()
            } else {
                row
            }
        };
        let key = json!({"id":id});
        let readback = apply(&mut target, &get, key.clone(), tenant, actor, &get).unwrap();
        if segmented {
            use sha2::{Digest, Sha256};
            // Synthetic assignment for this fixture only. Real imports need an
            // operator pin from outside the export and provider.
            let source = snapshot.to_string();
            let mapping = json!({"id":id,"key":"case_id","field":"history",
                "tenant":tenant,"owner":actor,"sha256":hex::encode(Sha256::digest(source.as_bytes()))}).to_string();
            let pin = hex::encode(Sha256::digest(mapping.as_bytes()));
            let envelopes = json!([{"tenant":tenant,"owner":actor,"record":readback}]);
            let bytes = format!("{envelopes}\n");
            assert_eq!(
                archive_map::verify_batch(
                    source.as_bytes(),
                    mapping.as_bytes(),
                    &pin,
                    bytes.as_bytes()
                ),
                Some(1)
            );
        }
        assert_eq!(restore(readback), snapshot);
        assert_eq!(
            apply(&mut target, &get, key, tenant, "other", &get),
            Err(Error::Conflict)
        );
        assert_eq!(
            apply(&mut target, &get, json!({"id":id}), "other", actor, &get),
            Err(Error::Conflict)
        );
        if segmented {
            let mut changed = args.clone();
            changed["part_0"] = json!("changed");
            for request in ["import-1", "import-2"] {
                changed["request_id"] = json!(request);
                assert_eq!(
                    apply(&mut target, &plan, changed.clone(), tenant, actor, &plan),
                    Err(Error::Conflict)
                );
            }
        }
        args["reference"] = json!("wrong");
        assert_eq!(
            apply(&mut target, &plan, args, tenant, actor, &plan),
            Err(Error::Conflict)
        );
        assert_eq!(events(&target, namespace), 1);
        assert_eq!(
            restore(apply(&mut target, &get, json!({"id":id}), tenant, actor, &get).unwrap()),
            snapshot
        );
        // Rollback reads the untouched source, including the original sequence.
        drop(target);
        assert_eq!(export(&old), snapshot);
        assert_eq!(export(&frozen), snapshot);
        // Rehearse rollback on a separate copy. The immutable archive is
        // evidence only and cannot be used to make a pending decision.
        if matches!(
            status,
            "awaiting_choice" | "choice_recorded" | "awaiting_manager" | "approved"
        ) {
            let copy = backup.join("rollback.sqlite");
            std::fs::copy(&file, &copy).unwrap();
            let resumed = Connection::open(&copy).unwrap();
            assert_eq!(export(&resumed), snapshot);
            if status == "awaiting_choice" {
                assert_eq!(resumed.execute(choose, ["flight-1930", id]).unwrap(), 1);
            }
            let selected = if choice.is_empty() {
                "flight-1930"
            } else {
                choice
            };
            let alternative = if selected == "flight-1930" {
                "train-1840"
            } else {
                "flight-1930"
            };
            let waiting = export(&resumed);
            assert_eq!(resumed.execute(choose, [alternative, id]).unwrap(), 0);
            assert_eq!(export(&resumed), waiting);
            if status != "approved" {
                let permit = if selected == "flight-1930" {
                    "approve"
                } else {
                    "within_policy"
                };
                assert_eq!(resumed.execute(decide, [permit, id, selected]).unwrap(), 1);
            }
            assert_eq!(
                resumed.execute(book, [id, "booked", "DEMO-case"]).unwrap(),
                1
            );
            let final_row = export(&resumed);
            assert_eq!(final_row["status"], "booked");
            assert_eq!(final_row["choice"], selected);
            assert_eq!(final_row["reference"], "DEMO-case");
            assert_eq!(
                resumed.execute(book, [id, "booked", "DEMO-case"]).unwrap(),
                0
            );
            assert_eq!(export(&resumed), final_row);
            assert_eq!(export(&frozen), snapshot);
            drop(resumed);
            std::fs::remove_file(copy).unwrap();
        }
        drop(frozen);
        std::fs::remove_file(archive).unwrap();
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(backup).unwrap();
    }
}

#[test]
fn duplicate_open_after_restart_preserves_one_record_and_one_receipt() {
    for (source, mut input, table) in [
        (
            include_str!("../../../../examples/network/decisions.json"),
            json!({"node":"leeds","link":"edge-a","engineer":"alex","status":"alert","utilisation":28,"demand":34,"capacity":80}),
            "fg9incidents_e_incident",
        ),
        (
            include_str!("../../../../examples/travel/decisions.json"),
            json!({"original_flight":"FG101","preference":"rail","choice":"","status":"awaiting_choice","reference":"","flight":true,"train":true}),
            "fg8journeys_e_disruption",
        ),
    ] {
        let app: Value = serde_json::from_str(source).unwrap();
        let plan = &app["capabilities"]["open_record"]["config"];
        let namespace = plan["namespace"].as_str().unwrap();
        let dir =
            std::env::temp_dir().join(format!("fg-replay-{namespace}-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("records.sqlite");
        input["request_id"] = json!("event-1");
        input["case_id"] = json!("case-1");
        let mut db = Connection::open(&path).unwrap();
        migrate(&mut db, plan);
        let first = run(&mut db, plan, input.clone()).unwrap();
        assert_eq!(first, json!({"committed":true}));
        drop(db);
        let mut db = Connection::open(&path).unwrap();
        assert_eq!(run(&mut db, plan, input.clone()).unwrap(), first);
        let projection = &app["capabilities"]["current_record"]["config"];
        let mut expected = input.clone();
        expected.as_object_mut().unwrap().remove("request_id");
        expected.as_object_mut().unwrap().remove("case_id");
        assert_eq!(
            run(&mut db, projection, json!({"id":"case-1"})).unwrap(),
            expected
        );
        let mut changed = input.clone();
        changed["case_id"] = json!("case-2");
        assert_eq!(run(&mut db, plan, changed), Err(Error::Conflict));
        let mut collision = input.clone();
        collision["request_id"] = json!("event-2");
        assert_eq!(run(&mut db, plan, collision), Err(Error::Conflict));
        assert_eq!(events(&db, namespace), 1);
        // Keys are private to each tenant and principal, including after replay.
        for (tenant, actor) in [("tenant", "other"), ("other", "owner")] {
            assert_eq!(
                apply(&mut db, plan, input.clone(), tenant, actor, plan).unwrap(),
                first
            );
        }
        assert_eq!(events(&db, namespace), 3);
        let counts: (i64, i64, i64) = db
            .query_row(
                &format!("SELECT count(*),sum(c_revision),sum(c_id='case-1') FROM {table}"),
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(counts, (3, 3, 3));
        drop(db);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}

#[test]
fn only_authorized_empty_get_can_acknowledge_a_missing_row() {
    for (namespace, entity) in [("inventory", "device"), ("journeys", "passenger")] {
        let mut db = Connection::open_in_memory().unwrap();
        let plan = json!({"namespace":namespace,"history":[{"version":1,"entities":{(entity):{"fields":{"label":"text"}}}}],
            "operation":{"op":"get","entity":entity,"projection":{"label":"label"}}});
        migrate(&mut db, &plan);
        let id = json!({"id":"sample"});
        assert_eq!(run(&mut db, &plan, id.clone()), Err(Error::Conflict));
        let mut request: Request =
            serde_json::from_value(json!({"records":plan,"arguments":id,"missing_as_null":true}))
                .unwrap();
        let scopes = ["fs:sql".to_owned(), request.records.grant().unwrap()];
        let mut tx = db.transaction().unwrap();
        assert_eq!(
            request.execute(&mut Local(&mut tx), "tenant", "owner", &scopes[..1]),
            Err(Error::Denied)
        );
        assert_eq!(
            request.execute(&mut Local(&mut tx), "tenant", "owner", &scopes),
            Ok(Value::Null)
        );
        tx.commit().unwrap();
        assert_eq!(events(&db, namespace), 0);
        let mut insert = plan.clone();
        insert["operation"] = json!({"op":"transaction","changes":[{"entity":entity,"id":"id","values":{"label":"label"}}]});
        let input = json!({"id":"sample","label":"available","request_id":"new"});
        let denied: Request = serde_json::from_value(
            json!({"records":insert,"arguments":input,"missing_as_null":true}),
        )
        .unwrap();
        assert_eq!(
            denied.authorize(&["fs:sql".into(), denied.records.grant().unwrap()]),
            Err(Error::Invalid)
        );
        run(&mut db, &insert, input).unwrap();
        let mut tx = db.transaction().unwrap();
        assert_eq!(
            request.execute(&mut Local(&mut tx), "tenant", "owner", &scopes),
            Ok(json!({"label":"available"}))
        );
        assert_eq!(
            request.execute(&mut Local(&mut tx), "tenant", "foreign", &scopes),
            Ok(Value::Null)
        );
        request.missing_as_null = false;
        assert!(
            serde_json::to_value(&request)
                .unwrap()
                .get("missing_as_null")
                .is_none()
        );
        tx.commit().unwrap();
        assert_eq!(events(&db, namespace), 1);
        db.execute_batch(&format!(
            "DROP TABLE fg{}{}_e_{}",
            namespace.len(),
            namespace,
            entity
        ))
        .unwrap();
        request.missing_as_null = true;
        let mut tx = db.transaction().unwrap();
        assert!(
            request
                .execute(&mut Local(&mut tx), "tenant", "owner", &scopes)
                .is_err()
        );
    }
}

#[test]
fn standalone_transitions_preserve_owner_history_and_replay_after_restart() {
    let app: Value =
        serde_json::from_str(include_str!("../../../../examples/travel/standalone.json")).unwrap();
    let plans = &app["capabilities"];
    let open = &plans["open_case"]["config"];
    let choose = &plans["choose"]["config"];
    let get = &plans["case_status"]["config"];
    let dir = std::env::temp_dir().join(format!("fg-trip-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("store.sqlite");
    let original = json!({"case_id":"one","preference":"Evening","original_flight":"FG101"});
    let selection = json!({"case_id":"one","choice":"flight-1930"});
    let mut db = Connection::open(&file).unwrap();
    migrate(&mut db, open);
    let mut bad = original.clone();
    bad["original_flight"] = json!("FG999");
    assert_eq!(run(&mut db, open, bad), Ok(Value::Null));
    assert_eq!(run(&mut db, choose, selection.clone()), Ok(Value::Null));
    assert_eq!(events(&db, "trips"), 0);
    let pending = run(&mut db, open, original.clone()).unwrap();
    assert_eq!(pending["status"], "awaiting_choice");
    drop(db);
    let mut db = Connection::open(&file).unwrap();
    assert_eq!(run(&mut db, open, original.clone()).unwrap(), pending);
    for (tenant, actor) in [("elsewhere", "owner"), ("tenant", "someone")] {
        assert_eq!(
            apply(&mut db, choose, selection.clone(), tenant, actor, choose),
            Ok(Value::Null)
        );
    }
    assert_eq!(
        apply(&mut db, choose, selection.clone(), "tenant", "owner", open),
        Err(Error::Denied)
    );
    let selected = run(&mut db, choose, selection.clone()).unwrap();
    assert_eq!(selected["status"], "awaiting_manager");
    assert_eq!(run(&mut db, choose, selection).unwrap(), selected);
    assert_eq!(run(&mut db, open, original.clone()).unwrap(), selected);
    let mut other = original;
    other["preference"] = json!("Morning");
    assert_eq!(run(&mut db, open, other), Ok(Value::Null));
    assert_eq!(
        run(
            &mut db,
            choose,
            json!({"case_id":"one","choice":"train-1840"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        run(&mut db, get, json!({"case_id":"one"})).unwrap(),
        selected
    );
    assert_eq!(events(&db, "trips"), 2);
    let history: String = db
        .query_row("SELECT c_history FROM fg5trips_e_disruption", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(history, r#"["case_opened","choice:flight-1930"]"#);
    drop(db);
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn unrelated_stock_intake_rejects_partial_creation_and_overlong_input() {
    let mut db = Connection::open_in_memory().unwrap();
    let mut plan = json!({"namespace":"stockroom","history":[{"version":1,"entities":{"item":{"fields":{"label":"text","events":"text"}}}}],
        "operation":{"op":"transition","spec":{"entity":"item","key":"sku","inputs":{"sku":[1,6],"label":[1,10]},"journal":"events","projection":{"code":"id","name":"label"},"branches":[{"create":true,"when":"arg_label != \"\"","copy":{"label":"label"},"event":"stocked"}]}}});
    migrate(&mut db, &plan);
    let input = json!({"sku":"x42","label":"bolts"});
    assert_eq!(
        run(&mut db, &plan, input.clone()).unwrap(),
        json!({"code":"x42","name":"bolts"})
    );
    assert_eq!(
        run(&mut db, &plan, json!({"sku":"toolong","label":"nuts"})),
        Err(Error::Invalid)
    );
    plan["operation"]["spec"]["branches"][0]["copy"] = json!({});
    assert_eq!(run(&mut db, &plan, input), Err(Error::Invalid));
    assert_eq!(events(&db, "stockroom"), 1);
}

#[test]
fn signed_journeys_bind_decisions_supplier_receipts_and_ordered_history() {
    for (centre, source) in [
        (
            true,
            include_str!("../../../../examples/travel/centre/application.json"),
        ),
        (
            false,
            include_str!("../../../../examples/travel/approval/journey.json"),
        ),
    ] {
        let app: Value = serde_json::from_str(source).unwrap();
        let caps = &app["capabilities"];
        let plan = |name: &str| &caps[name]["config"];
        let mut db = Connection::open_in_memory().unwrap();
        let namespace = plan("open_case")["namespace"].as_str().unwrap();
        migrate(&mut db, plan("open_case"));
        let apply_plan = |db: &mut Connection, name: &str, mut args: Value| {
            args["case_id"] = json!("B2");
            let config = plan(name);
            let approved: fastgentic_records::catalog::Plan =
                serde_json::from_value(config.clone()).unwrap();
            assert!(
                caps[name]["permissions"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(approved.grant().unwrap()))
            );
            run(db, config, args).unwrap()
        };
        let original = if centre { "FG216" } else { "FG101" };
        apply_plan(
            &mut db,
            "open_case",
            json!({"original_flight":original,"preference":"cheap"}),
        );
        let flight = json!({"choice":"flight-1930"});
        if centre {
            assert_eq!(apply_plan(&mut db, "choose", flight.clone()), Value::Null);
        }
        let research = json!({"offers":r#"[{"option":"flight-1930"}]"#,"policy":"{}","recommendation":"flight-1930","explanation":"Available"});
        for _ in 0..2 {
            assert_eq!(
                apply_plan(&mut db, "save_research", research.clone()),
                json!({"case_id":"B2"})
            );
        }
        let mut different = research;
        different["policy"] = json!("other");
        assert_eq!(apply_plan(&mut db, "save_research", different), Value::Null);
        if centre {
            assert_eq!(
                apply_plan(&mut db, "choose", json!({"choice":"train-1840"})),
                Value::Null
            );
        }
        assert_eq!(
            apply_plan(&mut db, "choose", flight)["status"],
            "awaiting_manager"
        );
        let booking = json!({"booking_status":"booked","reference":"DEMO-B2"});
        assert_eq!(
            apply_plan(&mut db, "save_booking", booking.clone()),
            Value::Null
        );
        let decision = |value: &str| json!({"choice":"flight-1930","decision":value});
        assert_eq!(
            apply_plan(&mut db, "record_decision", decision("within_policy")),
            Value::Null
        );
        assert_eq!(events(&db, namespace), 3);
        for _ in 0..2 {
            assert_eq!(
                apply_plan(&mut db, "record_decision", decision("approve"))["status"],
                "approved"
            );
        }
        assert_eq!(
            apply_plan(&mut db, "record_decision", decision("reject")),
            Value::Null
        );
        assert_eq!(
            apply_plan(
                &mut db,
                "save_booking",
                json!({"booking_status":"booked","reference":"DEMO-B3"})
            ),
            Value::Null
        );
        assert_eq!(events(&db, namespace), 4);
        for _ in 0..2 {
            assert_eq!(
                apply_plan(&mut db, "save_booking", booking.clone()),
                json!({"case_id":"B2"})
            );
        }
        let result = apply_plan(&mut db, "view_itinerary", json!({}));
        assert_eq!(result["reference"], "DEMO-B2");
        assert_eq!(result["status"], "booked");
        let expected = if centre {
            json!([
                "case_opened",
                "research_completed",
                "awaiting_manager:flight-1930",
                "approved:flight-1930",
                "booked:flight-1930"
            ])
        } else {
            json!([
                "case_opened",
                "research_completed",
                "choice:flight-1930",
                "decision:approved",
                "booked"
            ])
        };
        assert_eq!(result["history"], expected.to_string());
        assert_eq!(events(&db, namespace), 5);
    }
}

#[test]
fn racing_centre_decisions_commit_one_outcome_and_allow_only_offered_recovery() {
    use std::sync::Barrier;
    let app: Value = serde_json::from_str(include_str!(
        "../../../../examples/travel/centre/application.json"
    ))
    .unwrap();
    let plan = |name: &str| &app["capabilities"][name]["config"];
    let dir = std::env::temp_dir().join(format!("fg-race-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("centre.sqlite");
    let mut db = Connection::open(&file).unwrap();
    migrate(&mut db, plan("open_case"));
    for (case, offers) in [
        (
            "race",
            r#"[{"option":"flight-1930"},{"option":"train-1840"}]"#,
        ),
        ("empty", "[]"),
    ] {
        run(
            &mut db,
            plan("open_case"),
            json!({"case_id":case,"original_flight":"FG216","preference":"late"}),
        )
        .unwrap();
        run(&mut db,plan("save_research"),json!({"case_id":case,"offers":offers,"policy":"{}","recommendation":"","explanation":"Availability"})).unwrap();
    }
    let close = |case: &str| json!({"case_id":case,"choice":"","decision":"close"});
    assert_eq!(
        run(&mut db, plan("record_decision"), close("race")).unwrap(),
        Value::Null
    );
    assert_eq!(
        run(&mut db, plan("record_decision"), close("empty")).unwrap()["status"],
        "closed"
    );
    run(
        &mut db,
        plan("choose"),
        json!({"case_id":"race","choice":"flight-1930"}),
    )
    .unwrap();
    let before = events(&db, "centre");
    let barrier = Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let handles = ["approve", "reject"].map(|decision| {
            scope.spawn({
                let file = &file;
                let barrier = &barrier;
                move || {
                    let mut writer = Connection::open(file).unwrap();
                    writer
                        .busy_timeout(std::time::Duration::from_secs(5))
                        .unwrap();
                    barrier.wait();
                    run(
                        &mut writer,
                        plan("record_decision"),
                        json!({"case_id":"race","choice":"flight-1930","decision":decision}),
                    )
                    .unwrap()
                }
            })
        });
        handles.map(|h| h.join().unwrap())
    });
    assert_eq!(results.iter().filter(|v| v.is_null()).count(), 1);
    assert_eq!(events(&db, "centre"), before + 1);
    let current = run(&mut db, plan("view_itinerary"), json!({"case_id":"race"})).unwrap();
    let status = if results[0].is_null() {
        "rejected"
    } else {
        "approved"
    };
    assert_eq!(current["status"], status);
    let log: Vec<String> = serde_json::from_str(current["history"].as_str().unwrap()).unwrap();
    assert_eq!(log.len(), 4);
    assert_eq!(log[3], format!("{status}:flight-1930"));
    let failure = run(
        &mut db,
        plan("save_booking"),
        json!({"case_id":"race","booking_status":"booking_failed","reference":""}),
    )
    .unwrap();
    assert_eq!(failure.is_null(), status == "rejected");
    let rail = run(
        &mut db,
        plan("choose"),
        json!({"case_id":"race","choice":"train-1840"}),
    )
    .unwrap();
    assert_eq!(rail["status"], "choice_recorded");
    assert_eq!(
        run(
            &mut db,
            plan("record_decision"),
            json!({"case_id":"race","choice":"flight-1930","decision":"approve"})
        )
        .unwrap(),
        Value::Null
    );
    assert_eq!(
        run(
            &mut db,
            plan("record_decision"),
            json!({"case_id":"race","choice":"train-1840","decision":"within_policy"})
        )
        .unwrap()["status"],
        "approved"
    );
    assert_eq!(
        run(
            &mut db,
            plan("save_booking"),
            json!({"case_id":"race","booking_status":"booked","reference":"DEMO-race"})
        )
        .unwrap(),
        json!({"case_id":"race"})
    );
    drop(db);
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
