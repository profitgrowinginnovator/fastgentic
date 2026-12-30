use super::*;
fn policy(queue: &str) -> Policy {
    let src = if queue == "sale" {
        include_str!("../../../../crates/compiler/tests/work/sale.json")
    } else {
        include_str!("../../../../crates/compiler/tests/work/discount.json")
    };
    let definition: Value = serde_json::from_str(src).unwrap();
    serde_json::from_value(
        definition["capabilities"]["review"]["config"]["steps"][0]["policy"].clone(),
    )
    .unwrap()
}
fn ctx(actor: &str, p: &Policy) -> Context {
    Context {
        tenant: "acme".into(),
        actor: actor.into(),
        capability: "workforce".into(),
        execution: "parent".into(),
        trace: "trace".into(),
        idempotency: "test".into(),
        deadline_unix_ms: u64::MAX,
        scopes: vec![
            "fs:workforce".into(),
            format!("workforce:start:{}", p.digest()),
            format!("workforce:review:{}", p.queue),
            format!("workforce:delegate:{}", p.queue),
            format!("workforce:revise:{}", p.queue),
            format!("workforce:cancel:{}", p.queue),
        ],
    }
}
fn setup(db: &Connection, p: &Policy) {
    db.execute_batch(include_str!("../workforce/schema.sql"))
        .unwrap();

    db.execute(
        "INSERT INTO work_evidence VALUES('acme','record',?,'Proposal','Verified version',1)",
        [hex::encode(Sha256::digest("Verified version"))],
    )
    .unwrap();
    for actor in ["alice", "bob", "chris", "drew", "manager"] {
        db.execute("INSERT INTO worker VALUES('acme',?,'office',1,1)", [actor])
            .unwrap();
        db.execute(
            "INSERT INTO qualification VALUES('acme',?,'GB',?)",
            params![actor, p.skill],
        )
        .unwrap();
        db.execute("INSERT INTO clearance VALUES('acme',?,'record')", [actor])
            .unwrap();
        db.execute(
            "INSERT INTO worker_role VALUES('acme',?,?)",
            params![
                actor,
                if actor == "manager" {
                    "manager"
                } else {
                    &p.role
                }
            ],
        )
        .unwrap();
    }
}
fn call(db: &mut Connection, c: &Context, v: Value, now: i64) -> Result<Value> {
    let bytes = transaction(db, c, &serde_json::to_vec(&v).unwrap(), || Ok(now))?;
    Ok(serde_json::from_slice(&bytes).unwrap())
}
fn start(db: &mut Connection, p: &Policy) -> Value {
    let field = p.fields.keys().next().unwrap();
    call(db,&ctx("alice",p),json!({"work":"start","step":0,"policy":p,"proposal":{"subject":"record","document":hex::encode(Sha256::digest("Verified version")),"effect":"b".repeat(64),"facts":{(field):15}}}),1).unwrap()
}
fn act(item: &Value, action: Value) -> Value {
    json!({"work":"act","task":item["task"],"revision":item["revision"],"binding":item["binding"],"action":action})
}
fn claim(item: &Value) -> Value {
    act(item, json!({"op":"claim"}))
}
fn approve(item: &Value) -> Value {
    act(item, json!({"op":"decide","choice":"approve","form":{}}))
}
#[test]
fn restart_races_and_quorum() {
    use std::sync::{Arc, Barrier};
    let p = policy("sale");
    let path = std::env::temp_dir().join(format!(
        "pc09-{}-{}.sqlite",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut db = Connection::open(&path).unwrap();
    setup(&db, &p);
    let item = start(&mut db, &p);
    assert_eq!(start(&mut db, &p), item);
    assert!(call(&mut db, &ctx("alice", &p), claim(&item), 2).is_err());
    let mut other = ctx("bob", &p);
    other.tenant = "elsewhere".into();
    assert!(call(&mut db, &other, claim(&item), 2).is_err());
    drop(db);
    let race = |actors: [&str; 2], request: Value| {
        let barrier = Arc::new(Barrier::new(2));
        std::thread::scope(|s| {
            let jobs = actors.map(|actor| {
                let mut db = Connection::open(&path).unwrap();
                let b = barrier.clone();
                let c = ctx(actor, &p);
                let v = request.clone();
                s.spawn(move || {
                    b.wait();
                    call(&mut db, &c, v, 5).ok()
                })
            });
            let mut winners: Vec<_> = jobs.into_iter().filter_map(|j| j.join().unwrap()).collect();
            assert_eq!(winners.len(), 1);
            winners.pop().unwrap()
        })
    };
    let won = race(["bob", "chris"], claim(&item));
    let owner = won["owner"].as_str().unwrap();
    let first = race([owner, owner], approve(&won));
    assert_eq!(first["votes"], 1);
    assert!(first["outcome"].is_null());
    let mut db = Connection::open(&path).unwrap();
    assert!(call(&mut db, &ctx(owner, &p), claim(&first), 6).is_err());
    let second = call(&mut db, &ctx("drew", &p), claim(&first), 7).unwrap();
    let complete = race(["drew", "drew"], approve(&second));
    assert_eq!(complete["outcome"], "approve");
    for (table, count) in [("work_audit", 5), ("work_event", 1)] {
        assert_eq!(
            db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                .get::<_, i32>(0))
                .unwrap(),
            count
        )
    }
    drop(db);
    std::fs::remove_file(path).unwrap();
}
#[test]
fn delegation_replacement_and_expiry() {
    for queue in ["sale", "discount"] {
        let p = policy(queue);
        let mut db = Connection::open_in_memory().unwrap();
        setup(&db, &p);
        let item = start(&mut db, &p);
        let bob = ctx("bob", &p);
        let chris = ctx("chris", &p);
        let held = call(&mut db, &bob, claim(&item), 2).unwrap();
        assert!(call(&mut db, &chris, approve(&held), 3).is_err());
        let moved = call(
            &mut db,
            &bob,
            act(&held, json!({"op":"reassign","to":"chris"})),
            4,
        )
        .unwrap();
        assert!(call(&mut db, &bob, approve(&moved), 5).is_err());
        let mut proposal = item["proposal"].clone();
        proposal["document"] = json!(hex::encode(Sha256::digest("Revised text")));
        db.execute("UPDATE work_evidence SET current=0", [])
            .unwrap();
        assert!(call(&mut db, &chris, approve(&moved), 6).is_err());
        db.execute(
            "INSERT INTO work_evidence VALUES('acme','record',?,'Revision','Revised text',1)",
            [hex::encode(Sha256::digest("Revised text"))],
        )
        .unwrap();
        let changed = call(
            &mut db,
            &ctx("alice", &p),
            act(&moved, json!({"op":"replace","proposal":proposal})),
            6,
        )
        .unwrap();
        assert!(call(&mut db, &chris, approve(&moved), 7).is_err());
        assert_eq!(changed["votes"], 0);
        assert_eq!(changed["outcome"], "cancelled");
        let mut db = Connection::open_in_memory().unwrap();
        setup(&db, &p);
        start(&mut db, &p);
        let list = json!({"work":"list","history":false,"queue":queue});
        assert_eq!(
            call(&mut db, &bob, list.clone(), 3600001).unwrap()["items"],
            json!([])
        );
        let manager = ctx("manager", &p);
        let inbox = call(&mut db, &manager, list, 3600002).unwrap();
        let claimed = call(&mut db, &manager, claim(&inbox["items"][0]), 3600003).unwrap();
        assert!(call(&mut db, &manager, approve(&claimed), 7200001).is_err());
        let receipt = call(
            &mut db,
            &ctx("alice", &p),
            json!({"work":"collect","step":0,"policy_digest":p.digest()}),
            7200002,
        )
        .unwrap();
        assert_eq!(receipt["outcome"], "expired");
    }
}

fn offered(screen: &Value, label: &str) -> Value {
    screen["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["label"] == label)
        .unwrap()["reference"]
        .clone()
}
#[test]
fn screen_reauthorizes_and_binds_current_decision() {
    let p = policy("discount");
    let mut db = Connection::open_in_memory().unwrap();
    setup(&db, &p);
    start(&mut db, &p);
    let bob = ctx("bob", &p);
    let mut screen = json!({"work":"screen","queues":["discount"],"history":false,"page":0});
    let list = call(&mut db, &bob, screen.clone(), 2).unwrap();
    screen["submit"] = json!({"reference":offered(&list,"Open & claim")});
    let held = call(&mut db, &bob, screen.clone(), 3).unwrap();
    assert!(call(&mut db, &bob, screen, 4).is_err());
    let mut reject = held["page"].clone();
    reject["work"] = json!("screen");
    reject["submit"] = json!({"reference":offered(&held,"Reject")});
    assert!(call(&mut db, &bob, reject.clone(), 4).is_err());
    reject["submit"]["text"] = json!("Check the term");
    assert!(call(&mut db, &ctx("chris", &p), reject.clone(), 4).is_err());
    db.execute("UPDATE worker SET active=0 WHERE actor='bob'", [])
        .unwrap();
    assert!(call(&mut db, &bob, reject.clone(), 5).is_err());
    db.execute("UPDATE worker SET active=1 WHERE actor='bob'", [])
        .unwrap();
    let result = call(&mut db, &bob, reject.clone(), 6).unwrap();
    assert_eq!(result["actions"].as_array().unwrap().len(), 1);
    assert!(call(&mut db, &bob, reject, 7).is_err());
    let history = call(
        &mut db,
        &bob,
        json!({"work":"screen","queues":["discount"],"history":true,"page":0}),
        8,
    )
    .unwrap();
    assert!(offered(&history, "View decision").is_string());
}
#[test]
fn change_invalidates_prior_vote_and_cancellation_closes_once() {
    let p = policy("sale");
    let mut db = Connection::open_in_memory().unwrap();
    setup(&db, &p);
    let requester = ctx("alice", &p);
    let item = start(&mut db, &p);
    let bob = ctx("bob", &p);
    let held = call(&mut db, &bob, claim(&item), 2).unwrap();
    let voted = call(&mut db, &bob, approve(&held), 3).unwrap();
    let mut proposal = item["proposal"].clone();
    proposal["effect"] = json!("d".repeat(64));
    let revised = call(
        &mut db,
        &requester,
        act(&voted, json!({"op":"replace","proposal":proposal})),
        4,
    )
    .unwrap();
    assert_eq!(revised["votes"], 0);
    assert!(call(&mut db, &ctx("chris", &p), claim(&voted), 5).is_err());
    assert_eq!(revised["outcome"], "cancelled");
    let mut db = Connection::open_in_memory().unwrap();
    setup(&db, &p);
    let cancel = act(&start(&mut db, &p), json!({"op":"cancel"}));
    assert!(call(&mut db, &bob, cancel.clone(), 6).is_err());
    let cancelled = call(&mut db, &requester, cancel.clone(), 7).unwrap();
    assert_eq!(cancelled["outcome"], "cancelled");
    assert!(call(&mut db, &requester, cancel, 8).is_err());
    assert!(call(&mut db, &bob, claim(&cancelled), 9).is_err());
}
#[test]
fn tampering_revocation_and_replay_never_release() {
    let p = policy("sale");
    let mut db = Connection::open_in_memory().unwrap();
    setup(&db, &p);
    let bob = ctx("bob", &p);
    let chris = ctx("chris", &p);
    let item = start(&mut db, &p);
    let held = call(&mut db, &bob, claim(&item), 2).unwrap();
    db.execute("UPDATE work_evidence SET preview='Different'", [])
        .unwrap();
    assert!(call(&mut db, &bob, approve(&held), 3).is_err());
    db.execute("UPDATE work_evidence SET preview='Verified version'", [])
        .unwrap();
    let voted = call(&mut db, &bob, approve(&held), 4).unwrap();
    let second = call(&mut db, &chris, claim(&voted), 5).unwrap();
    db.execute("UPDATE worker SET active=0 WHERE actor='bob'", [])
        .unwrap();
    assert!(call(&mut db, &chris, approve(&second), 6).is_err());
    db.execute("UPDATE worker SET active=1 WHERE actor='bob'", [])
        .unwrap();
    call(&mut db, &chris, approve(&second), 7).unwrap();
    let read = json!({"work":"collect","step":0,"policy_digest":p.digest()});
    let requester = ctx("alice", &p);
    let receipt = call(&mut db, &requester, read.clone(), 8).unwrap();
    for (k, v) in [
        ("approvals", json!(["chris", "chris"])),
        ("approvals", json!(["alice", "chris"])),
        ("revision", json!(999)),
        ("binding", json!("a".repeat(64))),
    ] {
        let mut broken = receipt.clone();
        broken[k] = v;
        let r: fastgentic_records::work::Receipt = serde_json::from_value(broken).unwrap();
        assert!(!r.verify(&p, "parent.0", "alice"))
    }
    db.execute("UPDATE worker SET active=0 WHERE actor='chris'", [])
        .unwrap();
    assert!(call(&mut db, &requester, read, 9).is_err());
}
#[test]
fn eligibility_precedes_paging() {
    let p = policy("sale");
    let mut db = Connection::open_in_memory().unwrap();
    setup(&db, &p);
    start(&mut db, &p);
    db.execute_batch("WITH RECURSIVE hidden(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM hidden WHERE n<510)
 INSERT INTO work_item SELECT tenant,'hidden'||n,queue,'bob',revision,assignee,due,expiry,terminal,json_set(state,'$.requester','bob','$.task','hidden'||n) FROM work_item,hidden WHERE task='parent.0';").unwrap();
    let bob = ctx("bob", &p);
    let list = call(
        &mut db,
        &bob,
        json!({"work":"list","queue":"sale","history":false}),
        2,
    )
    .unwrap();
    assert!(list["next"].is_null());
    assert_eq!(list["items"][0]["task"], "parent.0");
    let inbox = call(
        &mut db,
        &bob,
        json!({"work":"screen","queues":["sale"],"history":false,"page":0}),
        2,
    )
    .unwrap();
    assert!(offered(&inbox, "Open & claim").is_string());
}

/// Test-only browser transport. It uses the same transaction and renderer
/// as the guest, but fixes the authenticated reviewer and clock.
#[test]
#[ignore = "requires Node, Playwright and axe-core"]
fn browser_work() {
    let mut db = Connection::open_in_memory().unwrap();
    let sale = policy("sale");
    let discount = policy("discount");
    setup(&db, &sale);
    db.execute_batch("UPDATE worker SET capacity=3;INSERT INTO qualification VALUES('acme','bob','GB','pricing');INSERT INTO worker_role VALUES('acme','bob','lead');").unwrap();
    let mut reviewer = ctx("bob", &sale);
    reviewer.scopes.extend(ctx("bob", &discount).scopes);
    let now = 4_680_000;
    for (p, subject, name, preview, value, created) in [
        (
            &sale,
            "18 Willow Avenue",
            "Sale contract · v4",
            "Clause 7 · Completion is due by 14:00 on 12 February. The buyer must transfer the balance to the seller’s conveyancer on completion.",
            625000,
            now - 4_680_000,
        ),
        (
            &discount,
            "Northstar Studio",
            "Renewal quote · v2",
            "Annual billing for 24 months. The discount applies to the first year only. The standard annual fee is £24,000.",
            15,
            now - 1_080_000,
        ),
    ] {
        let doc = hex::encode(Sha256::digest(preview));
        db.execute(
            "INSERT INTO work_evidence VALUES('acme',?,?,?,?,1)",
            params![subject, doc, name, preview],
        )
        .unwrap();
        db.execute("INSERT INTO clearance VALUES('acme','bob',?)", [subject])
            .unwrap();
        let mut owner = ctx("alice", p);
        owner.execution = p.queue.clone();
        let field = p.fields.keys().next().unwrap();
        let item=call(&mut db,&owner,json!({"work":"start","step":0,"policy":p,"proposal":{"subject":subject,"document":doc,"effect":digest(&subject).unwrap(),"facts":{(field):value}}}),created).unwrap();
        if p.queue == "discount" {
            call(&mut db, &reviewer, claim(&item), created + 1).unwrap();
        }
    }
    db.execute("INSERT INTO worker_role VALUES('acme','bob','manager')", [])
        .unwrap();
    exercise_browser(&mut db, &reviewer, now, &[]);
    assert_eq!(
        db.query_row("select count(*) from work_event", [], |r| r
            .get::<_, u32>(0))
            .unwrap(),
        1
    );
}

#[test]
fn direct_assignment_and_structured_form() {
    let mut p = policy("discount");
    p.assign_to = Some("bob".into());
    p.decisions.get_mut("approve").unwrap().form =
        serde_json::from_value(json!({"count":"integer","confirmed":"boolean","note":"text"}))
            .unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    setup(&db, &p);
    let item = start(&mut db, &p);
    assert_eq!(item["owner"], "bob");
    let bob = ctx("bob", &p);
    let mut request =
        json!({"work":"screen","queues":["discount"],"task":item["task"],"history":false,"page":0});
    let response = call(&mut db, &bob, request.clone(), 3).unwrap();
    let reference = offered(&response, "Approve");
    request["submit"] = json!({"reference":reference,"text":"{}"});
    assert!(call(&mut db, &bob, request.clone(), 4).is_err());
    request["submit"]["text"] =
        json!(json!({"f0":"true","f1":"7","f2":"Approved terms"}).to_string());
    call(&mut db, &bob, request, 5).unwrap();
    let receipt = call(
        &mut db,
        &ctx("alice", &p),
        json!({"work":"collect","step":0,"policy_digest":p.digest()}),
        6,
    )
    .unwrap();
    assert_eq!(receipt["outcome"], "approve");
}

#[test]
fn collection_matches_the_committed_event_to_state_and_audit() {
    let p = policy("discount");
    let mut db = Connection::open_in_memory().unwrap();
    setup(&db, &p);
    let bob = ctx("bob", &p);
    let item = start(&mut db, &p);
    let held = call(&mut db, &bob, claim(&item), 2).unwrap();
    call(
        &mut db,
        &bob,
        act(
            &held,
            json!({"op":"decide","choice":"reject","form":{"reason":"Revise terms"}}),
        ),
        3,
    )
    .unwrap();
    let read = json!({"work":"collect","step":0,"policy_digest":p.digest()});
    let requester = ctx("alice", &p);
    let original = call(&mut db, &requester, read.clone(), 4).unwrap();
    for change in [
        json!({"reviewer":"chris"}),
        json!({"outcome":"approve","approvals":["bob"]}),
        json!({"proposal":{"subject":"other"}}),
    ] {
        db.execute(
            "UPDATE work_event SET receipt=json_patch(?,?)",
            params![encode(&original).unwrap(), encode(&change).unwrap()],
        )
        .unwrap();
        assert!(call(&mut db, &requester, read.clone(), 5).is_err());
    }
}

#[test]
fn discover_eligible_work_on_refresh_and_recheck_grants() {
    for name in ["discount", "sale"] {
        let p = policy(name);
        let mut db = Connection::open_in_memory().unwrap();
        setup(&db, &p);
        let mut reader = ctx("bob", &p);
        let mut page = json!({"work":"screen","queues":["@authorized"],"history":false,"page":0});
        let before = call(&mut db, &reader, page.clone(), 1).unwrap();
        start(&mut db, &p);
        let after = call(&mut db, &reader, page.clone(), 2).unwrap();
        assert_ne!(before["spec"], after["spec"]);
        assert_eq!(after["page"]["queues"], json!(["@authorized"]));
        let mut unrelated = ctx("bob", &p);
        unrelated.tenant = "elsewhere".into();
        let hidden = call(&mut db, &unrelated, page.clone(), 2).unwrap();
        assert_eq!(before["spec"], hidden["spec"]);
        page["submit"] = json!({"reference":offered(&after,"Open & claim")});
        reader
            .scopes
            .retain(|s| !s.starts_with("workforce:review:"));
        assert!(call(&mut db, &reader, page.clone(), 3).is_err());
        let mut restored = ctx("bob", &p);
        restored.scopes.push("workforce:review:unrelated".into());
        db.execute("DELETE FROM clearance WHERE actor='bob'", [])
            .unwrap();
        assert!(call(&mut db, &restored, page, 4).is_err());
    }
}

#[test]
fn directory_seed_is_bound_atomic_and_never_restores_revoked_access() {
    let mut db = Connection::open_in_memory().unwrap();
    let mut context = ctx("admin", &policy("sale"));
    let mut data = json!({"workers":[{"actor":"bob","firm":"local","capacity":1,"roles":["reviewer"],"qualifications":[["GB","credit"]],"clearance":["case"]}],"evidence":[{"subject":"case","title":"Evidence","preview":""}]});
    let apply = |db: &mut Connection, c: &Context, d: &Value| {
        transaction(
            db,
            c,
            &serde_json::to_vec(&json!({"work":"initialize","directory":d})).unwrap(),
            || Ok(1),
        )
    };
    assert!(matches!(apply(&mut db, &context, &data), Err(E::Denied)));
    context
        .scopes
        .push(format!("workforce:initialize:{}", digest(&data).unwrap()));
    assert!(matches!(
        apply(&mut db, &context, &data),
        Err(E::InvalidInput)
    ));
    data["evidence"][0]["preview"] = json!("verified");
    assert!(matches!(apply(&mut db, &context, &data), Err(E::Denied)));
    context
        .scopes
        .push(format!("workforce:initialize:{}", digest(&data).unwrap()));
    let receipt = apply(&mut db, &context, &data).unwrap();
    db.execute("DELETE FROM clearance", []).unwrap();
    assert_eq!(apply(&mut db, &context, &data).unwrap(), receipt);
    assert_eq!(
        db.query_row("SELECT count(*) FROM clearance", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        0
    );
    context.tenant = "other".into();
    assert!(matches!(apply(&mut db, &context, &data), Err(E::Conflict)));
}

#[test]
fn navigation_rechecks_the_visible_page_after_another_connection_writes() {
    for queue in ["sale", "discount"] {
        let uri = format!("file:inbox-{queue}?mode=memory&cache=shared");
        let mut db = Connection::open(&uri).unwrap();
        let p = policy(queue);
        setup(&db, &p);
        start(&mut db, &p);
        let writer = Connection::open(&uri).unwrap();
        let insert = |task: &str| {
            writer.execute("INSERT INTO work_item SELECT tenant,?1,queue,requester,revision,assignee,due,expiry,terminal,json_set(state,'$.task',?1) FROM work_item WHERE task='parent.0'",[task]).unwrap();
        };
        for index in 1..=8 {
            insert(&format!("task{index}"));
        }
        let reader = ctx("bob", &p);
        let page = json!({"work":"screen","queues":["@authorized"],"history":false,"page":0});
        let before = call(&mut db, &reader, page.clone(), 2).unwrap();
        let mut next = page.clone();
        next["submit"] = json!({"reference":offered(&before,"Next page")});
        insert("ahead");
        assert!(matches!(
            call(&mut db, &reader, next.clone(), 3),
            Err(E::Conflict)
        ));
        drop(db);
        let mut db = Connection::open(&uri).unwrap();
        let fresh = call(&mut db, &reader, page, 4).unwrap();
        next["submit"] = json!({"reference":offered(&fresh,"Next page")});
        let second = call(&mut db, &reader, next, 5).unwrap();
        assert_eq!(second["page"]["page"], 1);
        let offers = |v: &Value| {
            v["actions"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|a| a["label"] == "Open & claim")
                .map(|a| a["reference"].clone())
                .collect::<Vec<_>>()
        };
        let first = offers(&fresh);
        let last = offers(&second);
        assert_eq!((first.len(), last.len()), (8, 2));
        assert!(last.iter().all(|r| !first.contains(r)));
    }
}

fn directory_command(actor: &str, p: &Policy, change: Value) -> (Context, Value) {
    let mut service = ctx(actor, p);
    let pin = digest(&json!([service.tenant, actor, change])).unwrap();
    service.scopes = vec!["fs:workforce".into(), format!("workforce:change:{pin}")];
    (service, json!({"work":"directory_change","change":change}))
}

#[test]
fn directory_changes_drop_pending_votes_and_roll_back_on_failure() {
    let p = policy("sale");
    let mut db = Connection::open_in_memory().unwrap();
    setup(&db, &p);
    let first = start(&mut db, &p);
    let bob = ctx("bob", &p);
    let claimed = call(&mut db, &bob, claim(&first), 2).unwrap();
    let voted = call(&mut db, &bob, approve(&claimed), 3).unwrap();
    assert_eq!(voted["votes"], 1);
    let (mut admin, revoke) = directory_command(
        "directory",
        &p,
        json!({"op":"revoke","worker":"bob","subject":"record"}),
    );
    assert!(matches!(
        call(&mut db, &bob, revoke.clone(), 4),
        Err(E::Denied)
    ));
    admin.tenant = "other".into();
    assert!(matches!(
        call(&mut db, &admin, revoke.clone(), 4),
        Err(E::Denied)
    ));
    admin.tenant = "acme".into();
    admin.actor = "other".into();
    assert!(matches!(
        call(&mut db, &admin, revoke.clone(), 4),
        Err(E::Denied)
    ));
    admin.actor = "directory".into();
    db.execute_batch("CREATE TRIGGER stop_receipt BEFORE INSERT ON review_receipt BEGIN SELECT RAISE(ABORT,'interrupt'); END;").unwrap();
    assert!(matches!(
        call(&mut db, &admin, revoke.clone(), 4),
        Err(E::Unavailable)
    ));
    let read = |db: &Connection| load(db, "acme", "parent.0").unwrap().unwrap();
    let prior = read(&db);
    assert!(prior.allowed(&db, "acme", "bob", false, 5).unwrap());
    assert_eq!(prior.view().unwrap(), voted);
    db.execute_batch("DROP TRIGGER stop_receipt").unwrap();
    let receipt = call(&mut db, &admin, revoke.clone(), 6).unwrap();
    assert_eq!(receipt["affected"], 1);
    assert_eq!(call(&mut db, &admin, revoke, 7).unwrap(), receipt);
    assert_eq!(read(&db).revision, prior.revision + 1);
    assert!(read(&db).votes.is_empty());
    assert!(matches!(
        call(&mut db, &ctx("drew", &p), claim(&voted), 8),
        Err(E::Conflict)
    ));
    let previous = first["proposal"]["document"].clone();
    for (doc, preview) in [
        (previous.clone(), "Verified version"),
        (json!("0".repeat(64)), "other"),
    ] {
        let (publisher, command) = directory_command(
            "publisher",
            &p,
            json!({"op":"supersede","subject":"record","previous":doc,"title":"new","preview":preview}),
        );
        assert!(matches!(
            call(&mut db, &publisher, command, 9),
            Err(E::Conflict)
        ));
        assert_eq!(
            evidence(&db, "acme", &prior.proposal, true).unwrap().1,
            "Verified version"
        );
    }
}

#[test]
fn authorized_inbox_rechecks_reassignment_and_revised_evidence_after_reconnect() {
    for queue in ["sale", "discount"] {
        let uri = format!("file:revision-{queue}?mode=memory&cache=shared");
        let mut operator = Connection::open(&uri).unwrap();
        let mut client = Connection::open(&uri).unwrap();
        let p = policy(queue);
        setup(&operator, &p);
        let bob = ctx("bob", &p);
        let chris = ctx("chris", &p);
        let page = json!({"work":"screen","queues":["@authorized"],"history":false,"page":0});
        let submit = |screen: &Value, label: &str| {
            let mut command = screen["page"].clone();
            command["work"] = json!("screen");
            command["submit"] = json!({"reference":offered(screen,label)});
            command
        };
        let empty = call(&mut client, &chris, page.clone(), 1).unwrap();
        let item = start(&mut operator, &p);
        let list = call(&mut client, &bob, page.clone(), 2).unwrap();
        let held = call(&mut client, &bob, submit(&list, "Open & claim"), 3).unwrap();
        let mut transfer = submit(&held, "Reassign");
        transfer["submit"]["text"] = json!("chris");
        call(&mut client, &bob, transfer, 4).unwrap();
        assert!(matches!(
            call(&mut client, &bob, submit(&held, "Approve"), 5),
            Err(E::Conflict)
        ));
        drop(client);
        let mut client = Connection::open(&uri).unwrap();
        let list = call(&mut client, &chris, page.clone(), 6).unwrap();
        let moved = call(&mut client, &chris, submit(&list, "Review request"), 7).unwrap();
        assert!(moved["spec"].to_string().contains("Verified version"));
        let stale = submit(&moved, "Approve");
        let (admin, revoke) = directory_command(
            "directory",
            &p,
            json!({"op":"revoke","worker":"chris","subject":"record"}),
        );
        assert_eq!(
            call(&mut operator, &admin, revoke, 8).unwrap()["affected"],
            1
        );
        let hidden = call(&mut client, &chris, page.clone(), 8).unwrap();
        assert_eq!(hidden["spec"], empty["spec"]);
        assert_eq!(hidden["actions"], empty["actions"]);
        assert!(matches!(
            call(&mut client, &chris, stale.clone(), 9),
            Err(E::Denied)
        ));
        let drew = ctx("drew", &p);
        let list = call(&mut client, &drew, page.clone(), 9).unwrap();
        let reclaimed = call(&mut client, &drew, submit(&list, "Open & claim"), 9).unwrap();
        let stale = submit(&reclaimed, "Approve");
        let (publisher, replace) = directory_command(
            "publisher",
            &p,
            json!({"op":"supersede","subject":"record",
            "previous":item["proposal"]["document"],"title":"Revision","preview":"Revised text"}),
        );
        let receipt = call(&mut operator, &publisher, replace.clone(), 9).unwrap();
        assert_eq!(receipt["affected"], 1);
        assert_eq!(
            call(&mut operator, &publisher, replace, 9).unwrap(),
            receipt
        );
        assert_eq!(call(&mut client, &drew, page.clone(), 9).unwrap(), empty);
        assert!(matches!(
            call(&mut client, &drew, stale.clone(), 9),
            Err(E::Conflict)
        ));
        let digest = hex::encode(Sha256::digest("Revised text"));
        let current = load(&operator, "acme", item["task"].as_str().unwrap())
            .unwrap()
            .unwrap()
            .view()
            .unwrap();
        let mut proposal = item["proposal"].clone();
        proposal["document"] = json!(digest);
        let cancelled = call(
            &mut operator,
            &ctx("alice", &p),
            act(&current, json!({"op":"replace","proposal":proposal})),
            10,
        )
        .unwrap();
        assert_eq!(cancelled["outcome"], "cancelled");
        assert!(matches!(
            call(&mut client, &drew, stale, 11),
            Err(E::Conflict)
        ));
        assert_eq!(
            call(&mut client, &chris, page.clone(), 12).unwrap()["spec"],
            empty["spec"]
        );
        // A new execution, with its own evidence binding, is required after replacement.
        let mut requester = ctx("alice", &p);
        requester.execution = "replacement".into();
        call(
            &mut operator,
            &requester,
            json!({"work":"start","step":0,"policy":p,"proposal":proposal}),
            13,
        )
        .unwrap();
        assert_eq!(call(&mut client, &chris, page.clone(), 14).unwrap(), empty);
        let list = call(&mut client, &drew, page, 14).unwrap();
        let fresh = call(&mut client, &drew, submit(&list, "Open & claim"), 15).unwrap();
        let shown = fresh["spec"].to_string();
        assert!(shown.contains("Revised text") && !shown.contains("Verified version"));
        assert_ne!(offered(&fresh, "Approve"), offered(&moved, "Approve"));
    }
}

#[test]
fn changed_authority_after_decision_requires_a_fresh_parent() {
    let p = policy("discount");
    let original = hex::encode(Sha256::digest("Verified version"));
    for (change, current) in [
        (
            json!({"op":"revoke","worker":"bob","subject":"record"}),
            original.clone(),
        ),
        (
            json!({"op":"supersede","subject":"record","previous":original,"title":"Updated","preview":"New terms"}),
            hex::encode(Sha256::digest("New terms")),
        ),
    ] {
        let mut db = Connection::open_in_memory().unwrap();
        setup(&db, &p);
        let item = start(&mut db, &p);
        let bob = ctx("bob", &p);
        let held = call(&mut db, &bob, claim(&item), 2).unwrap();
        call(&mut db, &bob, approve(&held), 3).unwrap();
        let (admin, command) = directory_command("operator", &p, change);
        assert_eq!(call(&mut db, &admin, command, 4).unwrap()["affected"], 0);
        let read = json!({"work":"collect","step":0,"policy_digest":p.digest()});
        let mut requester = ctx("alice", &p);
        for t in [5, 6] {
            assert!(call(&mut db, &requester, read.clone(), t).is_err());
        }
        // Only a new execution can request a fresh decision. No cancellation
        // or retry can rewrite the signed parent's original terminal event.
        requester.execution = "replacement".into();
        let new = call(&mut db, &requester, json!({"work":"start","step":0,"policy":p,"proposal":{"subject":"record","document":current,"effect":"c".repeat(64),"facts":{"percentage":18}}}),7).unwrap();
        assert_ne!(new["task"], item["task"]);
        assert_eq!(
            db.query_row("SELECT count(*) FROM work_event", [], |r| r
                .get::<_, u32>(0))
                .unwrap(),
            1
        );
        let chris = ctx("chris", &p);
        let held = call(&mut db, &chris, claim(&new), 8).unwrap();
        call(&mut db, &chris, approve(&held), 9).unwrap();
        let receipt = call(&mut db, &requester, read.clone(), 10).unwrap();
        assert_eq!(receipt["approvals"], json!(["chris"]));
        assert_eq!(receipt["proposal"]["document"], current);
        assert!(call(&mut db, &ctx("alice", &p), read, 11).is_err());
    }
}

#[test]
fn activation_is_bound_to_one_case_release_and_distinct_live_actors() {
    for kind in ["sale", "discount"] {
        let p = policy(kind);
        let mut db = Connection::open_in_memory().unwrap();
        setup(&db, &p);
        let original = start(&mut db, &p);
        let mut workers = vec![json!({"actor":"bob","firm":"office","policy":p.digest()})];
        if kind == "sale" {
            db.execute("UPDATE worker SET firm='other' WHERE actor='chris'", [])
                .unwrap();
            workers.push(json!({"actor":"chris","firm":"other","policy":"a".repeat(64)}));
        }
        let instruction = json!({"controller":"dispatcher","subject":"record","release":"d".repeat(64),"expires_ms":1000,"workers":workers});
        let pin = digest(&json!(["acme", instruction])).unwrap();
        let identity = |name: &str, permission: &str| {
            let mut c = ctx(name, &p);
            c.scopes = vec![
                "fs:workforce".into(),
                format!("workforce:{permission}:{pin}"),
            ];
            c
        };
        let controller = identity("dispatcher", "activate");
        let worker = identity("bob", "observe");
        let toggle = |expected, active| json!({"work":"activation","instruction":instruction,"expected":expected,"active":active});
        let check = |generation| json!({"work":"check_activation","instruction":instruction,"generation":generation});
        let enrollment: activation::Instruction =
            serde_json::from_value(instruction.clone()).unwrap();
        assert!(matches!(
            call(&mut db, &controller, toggle(0, true), 2),
            Err(E::Denied)
        ));
        assert!(matches!(enrollment.enroll(&db, "acme"), Err(E::Denied)));
        for binding in instruction["workers"].as_array().unwrap() {
            let actor = binding["actor"].as_str().unwrap();
            db.execute(
                "DELETE FROM worker_role WHERE tenant='acme' AND actor=?",
                [actor],
            )
            .unwrap();
            assert!(matches!(enrollment.enroll(&db, "acme"), Err(E::Denied)));
            db.execute(
                "DELETE FROM qualification WHERE tenant='acme' AND actor=?",
                [actor],
            )
            .unwrap();
        }
        enrollment.enroll(&db, "acme").unwrap();
        assert!(matches!(
            call(&mut db, &worker, check(1), 2),
            Err(E::Denied)
        ));
        for unauthorized in [
            &worker,
            &identity("dispatcher", "observe"),
            &identity("bob", "activate"),
        ] {
            assert!(matches!(
                call(&mut db, unauthorized, toggle(0, true), 2),
                Err(E::Denied)
            ));
        }
        // Even an otherwise matching grant cannot start a different enrollment.
        let mut alternate = toggle(0, true);
        alternate["instruction"]["release"] = json!("b".repeat(64));
        let mut other = identity("dispatcher", "activate");
        other.scopes = vec![
            "fs:workforce".into(),
            format!(
                "workforce:activate:{}",
                digest(&json!(["acme", alternate["instruction"]])).unwrap()
            ),
        ];
        assert!(matches!(
            call(&mut db, &other, alternate, 2),
            Err(E::Denied)
        ));
        let first = call(&mut db, &controller, toggle(0, true), 3).unwrap();
        assert_eq!(
            first,
            call(&mut db, &controller, toggle(0, true), 4).unwrap()
        );
        let mut stale = identity("dispatcher", "activate");
        stale.execution = "second".into();
        assert!(call(&mut db, &stale, toggle(0, true), 4).is_err());
        assert_eq!(
            call(&mut db, &worker, check(1), 4).unwrap()["policy"],
            p.digest()
        );
        assert!(call(&mut db, &worker, claim(&original), 4).is_err());
        assert!(
            call(&mut db, &identity("chris", "observe"), check(1), 4).is_ok() == (kind == "sale")
        );
        let mut foreign = identity("bob", "observe");
        foreign.tenant = "foreign".into();
        assert!(call(&mut db, &foreign, check(1), 4).is_err());
        for field in ["release", "subject", "controller"] {
            let mut forged = check(1);
            forged["instruction"][field] = json!("a".repeat(64));
            assert!(call(&mut db, &worker, forged, 4).is_err());
        }
        call(&mut db, &controller, toggle(1, false), 5).unwrap();
        assert!(call(&mut db, &worker, check(1), 5).is_err());
        assert!(call(&mut db, &controller, toggle(0, true), 5).is_err());
        call(&mut db, &controller, toggle(2, true), 6).unwrap();
        assert!(call(&mut db, &worker, check(1), 6).is_err());
        assert!(call(&mut db, &worker, check(3), 6).is_ok());
        assert!(call(&mut db, &worker, check(3), 1000).is_err());
        let (admin, revoke) = directory_command(
            "directory",
            &p,
            json!({"op":"revoke","worker":"bob","subject":"record"}),
        );
        call(&mut db, &admin, revoke, 7).unwrap();
        assert!(call(&mut db, &worker, check(3), 8).is_err());
        call(&mut db, &controller, toggle(3, false), 9).unwrap();
        assert!(call(&mut db, &controller, toggle(4, true), 10).is_err());
        let current = load(&db, "acme", original["task"].as_str().unwrap())
            .unwrap()
            .unwrap();
        assert!(current.owner.is_none() && current.votes.is_empty() && current.outcome.is_none());
    }
}

#[test]
fn controller_screen_revalidates_each_click_and_directory_clearance() {
    let (mut db, mut operator, init, seed) = activation_fixture("record");
    let p = policy("sale");
    let screen = json!({"work":"screen","queues":["@authorized"],"history":false,"page":0});
    let submit = |page: &Value, label: &str| {
        let mut request = screen.clone();
        request["submit"] = json!({"reference":offered(page,label)});
        request
    };
    let initial = call(&mut db, &operator, screen.clone(), 1).unwrap();
    let start = submit(&initial, "Start automation");
    let active = call(&mut db, &operator, start.clone(), 2).unwrap();
    assert!(matches!(
        call(&mut db, &operator, start, 2),
        Err(E::Conflict)
    ));
    let pause = submit(&active, "Pause automation");
    let paused = call(&mut db, &operator, pause, 3).unwrap();
    let resume = submit(&paused, "Resume automation");
    let (admin, revoke) = directory_command(
        "directory",
        &p,
        json!({"op":"revoke","worker":"analyst_b","subject":"record"}),
    );
    call(&mut db, &admin, revoke, 4).unwrap();
    call(&mut db, &init, seed, 5).unwrap();
    assert!(matches!(
        call(&mut db, &operator, resume, 6),
        Err(E::Denied)
    ));
    let latest = call(&mut db, &operator, screen.clone(), 6).unwrap();
    assert_eq!(latest["actions"], json!([]));
    operator.scopes.pop();
    assert!(matches!(
        call(&mut db, &operator, screen, 7),
        Err(E::Denied)
    ));
}

fn exercise_browser(db: &mut Connection, reviewer: &Context, now: i64, mode: &[&str]) {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command as Process, Stdio};
    let mut child = Process::new("node")
        .current_dir("../../../sdk")
        .arg("tests/work-browser.mjs")
        .args(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = child.stdin.take().unwrap();
    for line in BufReader::new(child.stdout.take().unwrap())
        .lines()
        .take(120)
    {
        let request: Value = serde_json::from_str(&line.unwrap()).unwrap();
        assert_eq!(request["work"], "screen");
        let answer = call(db, reviewer, request, now).unwrap();
        writeln!(out, "{answer}").unwrap();
    }
    drop(out);
    assert!(child.wait().unwrap().success());
}

fn activation_fixture(subject: &str) -> (Connection, Context, Context, Value) {
    let mut db = Connection::open_in_memory().unwrap();
    let p = policy("sale");
    let instruction = json!({"controller":"operator","subject":subject,"release":"c".repeat(64),"expires_ms":999,
      "workers":[{"actor":"analyst_a","firm":"east","policy":p.digest()},{"actor":"analyst_b","firm":"west","policy":policy("discount").digest()}]});
    let directory = json!({"activation":instruction,"evidence":[],"workers":[
        {"actor":"analyst_a","firm":"east","capacity":1,"roles":[],"qualifications":[],"clearance":[subject]},
        {"actor":"analyst_b","firm":"west","capacity":1,"roles":[],"qualifications":[],"clearance":[subject]}]});
    let mut init = ctx("directory", &p);
    init.scopes = vec![
        "fs:workforce".into(),
        format!("workforce:initialize:{}", digest(&directory).unwrap()),
    ];
    let seed = json!({"work":"initialize","directory":directory});
    call(&mut db, &init, seed.clone(), 1).unwrap();
    let mut operator = ctx("operator", &p);
    operator.scopes = vec![
        "fs:workforce".into(),
        format!(
            "workforce:activate:{}",
            digest(&json!(["acme", instruction])).unwrap()
        ),
    ];
    (db, operator, init, seed)
}

#[test]
#[ignore = "requires Node, Playwright and axe-core"]
fn browser_activation() {
    let (mut db, operator, _, _) = activation_fixture("18 Willow Avenue");
    exercise_browser(&mut db, &operator, 3, &["--activation"]);
    let count: u32 = db
        .query_row(
            "SELECT COUNT(*) FROM review_receipt WHERE request_id GLOB 'activation:*:*'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 3);
}

fn advice_fixture(db: &mut Connection, p: &Policy) -> (Value, Context, Value) {
    let instruction = json!({"controller":"operator","subject":"record","release":"c".repeat(64),"expires_ms":9999999,
        "workers":(["analyst_a","analyst_b"]).map(|actor| json!({"actor":actor,"firm":p.firm,"policy":p.digest()}))});
    let mut workers:Vec<_>=["analyst_a","analyst_b"].into_iter().map(|actor|json!({"actor":actor,"firm":p.firm,"capacity":1,"qualifications":[],"roles":[],"clearance":["record"]})).collect();
    workers.push(json!({"actor":"reviewer","firm":p.firm,"capacity":1,"roles":[p.role],"qualifications":[["GB",p.skill]],"clearance":["record"]}));
    let directory = json!({"activation":instruction,"workers":workers,"evidence":[{"subject":"record","title":"Terms","preview":"Verified version","source":{"original":"d".repeat(64),"extraction":"e".repeat(64)}}]});
    let mut init = ctx("directory", p);
    init.scopes = vec![
        "fs:workforce".into(),
        format!("workforce:initialize:{}", digest(&directory).unwrap()),
    ];
    call(
        db,
        &init,
        json!({"work":"initialize","directory":directory}),
        1,
    )
    .unwrap();
    let mut operator = ctx("operator", p);
    operator.scopes = vec![
        "fs:workforce".into(),
        format!(
            "workforce:activate:{}",
            digest(&json!(["acme", instruction])).unwrap()
        ),
    ];
    call(
        db,
        &operator,
        json!({"work":"activation","instruction":instruction,"expected":0,"active":true}),
        1,
    )
    .unwrap();
    (instruction, operator, start(db, p))
}

fn advice_request(
    p: &Policy,
    actor: &str,
    instruction: &Value,
    item: &Value,
    request: &str,
    generation: u32,
) -> (Context, Value) {
    let mut worker = ctx(actor, p);
    worker.execution = format!("job-{request}");
    let ticket = json!({"generation":generation,"request":request,"task":item["task"],"revision":item["revision"],"binding":item["binding"],"original":"d".repeat(64),"extraction":"e".repeat(64)});
    let pin = digest(&json!(["acme", instruction])).unwrap();
    let authorization = serde_json::from_value::<advice::Ticket>(ticket.clone())
        .unwrap()
        .grant_pin(&worker, &pin)
        .unwrap();
    worker.scopes = vec![
        "fs:workforce".into(),
        format!("workforce:observe:{pin}"),
        format!("workforce:reserve:{authorization}"),
    ];
    (
        worker,
        json!({"work":"advice","instruction":instruction,"ticket":ticket,"action":{"op":"reserve"}}),
    )
}

#[test]
fn advice_race_recovery_and_human_priority() {
    for name in ["sale", "discount"] {
        let p = policy(name);
        let path = std::env::temp_dir().join(format!(
            "advice-{}-{}.sqlite",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut db = Connection::open(&path).unwrap();
        let (instruction, _, item) = advice_fixture(&mut db, &p);
        let snapshot = |db: &Connection| {
            db.query_row("SELECT state FROM work_item", [], |r| r.get::<_, String>(0))
                .unwrap()
        };
        let initial = snapshot(&db);
        drop(db);
        let barrier = std::sync::Barrier::new(2);
        let winner = std::thread::scope(|scope| {
            let handles = ["analyst_a", "analyst_b"].map(|actor| {
                let (worker, v) = advice_request(&p, actor, &instruction, &item, "first", 1);
                let mut db = Connection::open(&path).unwrap();
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    (actor, call(&mut db, &worker, v, 2))
                })
            });
            let mut winners = vec![];
            for h in handles {
                let (actor, result) = h.join().unwrap();
                match result {
                    Ok(v) => {
                        assert_eq!(v["status"], "reserved");
                        assert_eq!(v.as_object().unwrap().len(), 2);
                        winners.push(actor)
                    }
                    Err(E::Conflict) => {}
                    _ => panic!("unexpected reservation result"),
                }
            }
            assert_eq!(winners.len(), 1);
            winners[0]
        });
        let mut db = Connection::open(&path).unwrap();
        let (mut worker, mut v) = advice_request(&p, winner, &instruction, &item, "first", 1);
        assert_eq!(
            call(&mut db, &worker, v.clone(), 3).unwrap()["status"],
            "pending"
        );
        worker.execution.push('x');
        assert!(matches!(
            call(&mut db, &worker, v.clone(), 3),
            Err(E::Conflict)
        ));
        worker.execution.pop();
        let mut tampered = v.clone();
        tampered["ticket"]["original"] = json!("a".repeat(64));
        assert!(matches!(
            call(&mut db, &worker, tampered, 3),
            Err(E::Denied)
        ));
        worker.tenant = "foreign".into();
        assert!(matches!(
            call(&mut db, &worker, v.clone(), 3),
            Err(E::Denied)
        ));
        worker.tenant = "acme".into();
        assert_eq!(snapshot(&db), initial);
        assert!(matches!(
            call(&mut db, &worker, v.clone(), item["due"].as_i64().unwrap()),
            Err(E::Conflict)
        ));
        call(&mut db, &ctx("reviewer", &p), claim(&item), 4).unwrap();
        v["action"] = json!({"op":"propose","digest":"f".repeat(64)});
        assert!(matches!(call(&mut db, &worker, v, 5), Err(E::Conflict)));
        drop(db);
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn advice_generation_capacity_and_reconciliation() {
    let p = policy("sale");
    let mut db = Connection::open_in_memory().unwrap();
    let (instruction, mut op, item) = advice_fixture(&mut db, &p);
    let (worker, mut v) = advice_request(&p, "analyst_a", &instruction, &item, "first", 1);
    let reserved = call(&mut db, &worker, v.clone(), 2).unwrap();
    let toggle = |expected, active| json!({"work":"activation","instruction":instruction,"expected":expected,"active":active});
    call(&mut db, &op, toggle(1, false), 3).unwrap();
    v["action"] = json!({"op":"refer"});
    assert!(matches!(
        call(&mut db, &worker, v.clone(), 4),
        Err(E::Denied)
    ));
    call(&mut db, &op, toggle(2, true), 5).unwrap();
    assert!(matches!(call(&mut db, &worker, v, 6), Err(E::Denied)));
    let (other, attempt) = advice_request(&p, "analyst_b", &instruction, &item, "second", 3);
    assert!(matches!(
        call(&mut db, &other, attempt, 6),
        Err(E::Conflict)
    ));
    let mut requester = ctx("alice", &p);
    requester.execution = "later".into();
    let next = call(
        &mut db,
        &requester,
        json!({"work":"start","step":0,"policy":p,"proposal":item["proposal"]}),
        7,
    )
    .unwrap();
    let (worker, mut request) = advice_request(&p, "analyst_a", &instruction, &next, "later", 3);
    assert!(matches!(
        call(&mut db, &worker, request.clone(), 8),
        Err(E::Exhausted)
    ));
    let reconcile = json!({"work":"reconcile_advice","instruction":instruction,"reservation":reserved["reservation"]});
    assert!(matches!(
        call(&mut db, &op, reconcile.clone(), 9),
        Err(E::Denied)
    ));
    op.scopes.push(format!(
        "workforce:reconcile:{}",
        reserved["reservation"].as_str().unwrap()
    ));
    call(&mut db, &op, reconcile.clone(), 10).unwrap();
    assert!(matches!(
        call(&mut db, &op, reconcile, 10),
        Err(E::Conflict)
    ));
    assert_eq!(
        call(&mut db, &worker, request.clone(), 11).unwrap()["status"],
        "reserved"
    );
    request["action"] = json!({"op":"propose","digest":"a".repeat(64)});
    assert_eq!(
        call(&mut db, &worker, request.clone(), 12).unwrap()["status"],
        "closed"
    );
    assert_eq!(
        call(&mut db, &worker, request.clone(), 13).unwrap()["status"],
        "closed"
    );
    request["action"] = json!({"op":"refer"});
    assert!(matches!(
        call(&mut db, &worker, request.clone(), 14),
        Err(E::Conflict)
    ));
    assert_eq!(
        db.query_row("SELECT count(*) FROM work_event", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    db.execute_batch("DROP TABLE work_advice").unwrap();
    assert!(matches!(
        call(&mut db, &worker, request, 15),
        Err(E::Incompatible)
    ));
}

#[test]
fn advice_rechecks_current_evidence_and_revocation() {
    let p = policy("discount");
    for change in [
        json!({"op":"revoke","worker":"analyst_a","subject":"record"}),
        json!({"op":"supersede","subject":"record","previous":hex::encode(Sha256::digest("Verified version")),"title":"Updated","preview":"Changed"}),
    ] {
        let mut db = Connection::open_in_memory().unwrap();
        let (instruction, mut operator, item) = advice_fixture(&mut db, &p);
        let (worker, mut request) =
            advice_request(&p, "analyst_a", &instruction, &item, "first", 1);
        let reserved = call(&mut db, &worker, request.clone(), 2).unwrap();
        let (admin, v) = directory_command("directory", &p, change);
        call(&mut db, &admin, v, 3).unwrap();
        request["action"] = json!({"op":"refer"});
        assert!(matches!(
            call(&mut db, &worker, request, 4),
            Err(E::Denied | E::Conflict)
        ));
        operator.scopes.push(format!(
            "workforce:reconcile:{}",
            reserved["reservation"].as_str().unwrap()
        ));
        call(&mut db,&operator,json!({"work":"reconcile_advice","instruction":instruction,"reservation":reserved["reservation"]}),5).unwrap();
    }
}

#[test]
fn advice_requires_directory_source_even_with_exact_grant() {
    let p = policy("sale");
    let mut db = Connection::open_in_memory().unwrap();
    let (instruction, _, item) = advice_fixture(&mut db, &p);
    let (mut worker, v) = advice_request(&p, "analyst_a", &instruction, &item, "first", 1);
    let pin = digest(&json!(["acme", instruction])).unwrap();
    for field in ["original", "extraction"] {
        let mut altered = v.clone();
        altered["ticket"][field] = json!("f".repeat(64));
        let ticket: advice::Ticket = serde_json::from_value(altered["ticket"].clone()).unwrap();
        worker.scopes.push(format!(
            "workforce:reserve:{}",
            ticket.grant_pin(&worker, &pin).unwrap()
        ));
        assert!(matches!(
            call(&mut db, &worker, altered, 2),
            Err(E::Conflict)
        ));
    }
    call(&mut db, &worker, v.clone(), 2).unwrap();
    db.execute("DELETE FROM work_source", []).unwrap();
    assert!(matches!(call(&mut db, &worker, v, 3), Err(E::Conflict)));
}

#[test]
fn older_ledger_allows_reconciliation_only() {
    let p = policy("discount");
    let mut db = Connection::open_in_memory().unwrap();
    let (instruction, mut op, item) = advice_fixture(&mut db, &p);
    let (worker, v) = advice_request(&p, "analyst_a", &instruction, &item, "first", 1);
    let receipt = call(&mut db, &worker, v.clone(), 2).unwrap();
    db.execute_batch("DROP TABLE work_source").unwrap();
    assert!(matches!(call(&mut db, &worker, v, 3), Err(E::Incompatible)));
    let command = json!({"work":"reconcile_advice","instruction":instruction,"reservation":receipt["reservation"]});
    assert!(matches!(
        call(&mut db, &op, command.clone(), 4),
        Err(E::Denied)
    ));
    op.scopes.push(format!(
        "workforce:reconcile:{}",
        receipt["reservation"].as_str().unwrap()
    ));
    assert_eq!(
        call(&mut db, &op, command, 5).unwrap()["status"],
        "reconciled"
    );
}

#[test]
fn prepare_advice_requires_exact_event_and_never_reissues_reserved_work() {
    for name in ["sale", "discount"] {
        let p = policy(name);
        let mut db = Connection::open_in_memory().unwrap();
        let (instruction, _, item) = advice_fixture(&mut db, &p);
        let (mut worker, reserve) =
            advice_request(&p, "analyst_a", &instruction, &item, "first", 1);
        let cmd = json!({"work":"prepare_advice","instruction":instruction,"generation":1,"task":item["task"],"revision":item["revision"],"request":"first"});
        // Exercise the same signed request projection as a flow guest.
        let request = json!({"work":"prepare_advice","instruction":{"controller":"operator","subject":"record",
            "release":{"$field":"release"},"expires_ms":9999999,"workers":[
                {"actor":"analyst_a","firm":{"$field":"firm"},"policy":{"$field":"policy"}},
                {"actor":"analyst_b","firm":{"$field":"firm"},"policy":{"$field":"policy"}}]},
            "generation":{"$field":"generation"},"task":{"$field":"task"},"revision":{"$field":"revision"},"request":"first"});
        let vars = serde_json::from_value(
            json!({"release":instruction["release"],"firm":p.firm,"policy":p.digest(),
            "generation":1,"task":item["task"],"revision":item["revision"]}),
        )
        .unwrap();
        let bytes =
            fastgentic_records::flow::call_bytes(&Default::default(), Some(&request), &vars)
                .unwrap();
        let projected: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(projected, cmd);
        let cmd = projected;
        assert!(matches!(
            call(&mut db, &worker, cmd.clone(), 2),
            Err(E::Denied)
        ));
        let pin = digest(&json!(["acme", instruction])).unwrap();
        let key = digest(&json!([
            "prepare-v1",
            "acme",
            "analyst_a",
            pin,
            1,
            item["task"],
            item["revision"],
            "first"
        ]))
        .unwrap();
        let reserve_scope = worker.scopes.pop().unwrap();
        worker.scopes.push(format!("workforce:prepare:{key}"));
        for field in ["task", "request", "generation", "revision"] {
            let mut changed = cmd.clone();
            changed[field] = if changed[field].is_string() {
                json!("other")
            } else {
                json!(2)
            };
            assert!(matches!(call(&mut db, &worker, changed, 2), Err(E::Denied)));
        }
        let result = call(&mut db, &worker, cmd.clone(), 2).unwrap();
        assert_eq!(result, json!({"ticket":reserve["ticket"]}));
        assert!(matches!(
            call(&mut db, &worker, reserve.clone(), 2),
            Err(E::Denied)
        ));
        worker.scopes.push(reserve_scope);
        call(&mut db, &worker, reserve, 2).unwrap();
        assert!(matches!(call(&mut db, &worker, cmd, 3), Err(E::Conflict)));
    }
}

#[test]
fn discover_only_live_authorized_unreserved_work() {
    for name in ["sale", "discount"] {
        let p = policy(name);
        let mut db = Connection::open_in_memory().unwrap();
        let (instruction, operator, item) = advice_fixture(&mut db, &p);
        let (mut actor, reserve) = advice_request(&p, "analyst_a", &instruction, &item, "first", 1);
        let query =
            json!({"work":"next_advice","instruction":instruction,"generation":1,"policy":p});
        assert_eq!(call(&mut db, &actor, query.clone(), 2), Err(E::Denied));
        let pin = digest(&json!(["acme", instruction])).unwrap();
        let key = digest(&("discover-v1", "acme", "analyst_a", pin, 1)).unwrap();
        actor.scopes.push(format!("workforce:discover:{key}"));
        assert_eq!(
            call(&mut db, &actor, query.clone(), 2).unwrap(),
            json!({"available":true,"task":item["task"],"revision":item["revision"]})
        );
        actor.actor = "analyst_b".into();
        assert_eq!(call(&mut db, &actor, query.clone(), 2), Err(E::Denied));
        actor.actor = "analyst_a".into();
        call(&mut db, &actor, reserve, 3).unwrap();
        assert_eq!(
            call(&mut db, &actor, query.clone(), 4).unwrap(),
            json!({"available":false,"task":"","revision":0})
        );
        call(
            &mut db,
            &operator,
            json!({"work":"activation","instruction":instruction,"expected":1,"active":false}),
            5,
        )
        .unwrap();
        assert!(call(&mut db, &actor, query, 6).is_err());
    }
}

#[test]
fn replacement_requires_its_own_source_and_fresh_assignment() {
    for name in ["sale", "discount"] {
        let p = policy(name);
        let mut db = Connection::open_in_memory().unwrap();
        let (instruction, _, old) = advice_fixture(&mut db, &p);
        let (mut actor, old_request) =
            advice_request(&p, "analyst_a", &instruction, &old, "before", 1);
        let previous = hex::encode(Sha256::digest("Verified version"));
        let next = hex::encode(Sha256::digest("Updated terms"));
        let change = json!({"op":"supersede","previous":previous,"subject":"record","title":"Amendment","preview":"Updated terms","source":{"original":"a".repeat(64),"extraction":"b".repeat(64)}});
        let (admin, update) = directory_command("directory", &p, change.clone());
        let mut bad = change;
        bad["source"]["original"] = json!("invalid");
        let (other, bad) = directory_command("directory", &p, bad);
        assert_eq!(call(&mut db, &admin, bad.clone(), 2), Err(E::Denied));
        assert_eq!(call(&mut db, &other, bad, 2), Err(E::InvalidInput));
        let receipt = call(&mut db, &admin, update.clone(), 3).unwrap();
        assert_eq!(receipt["affected"], 1);
        assert_eq!(call(&mut db, &admin, update, 4).unwrap(), receipt);
        assert_eq!(call(&mut db, &actor, old_request, 5), Err(E::Conflict));
        let pin = digest(&json!(["acme", instruction])).unwrap();
        let key = digest(&("discover-v1", "acme", "analyst_a", &pin, 1)).unwrap();
        actor.scopes.push(format!("workforce:discover:{key}"));
        let discover =
            json!({"work":"next_advice","instruction":instruction,"policy":p,"generation":1});
        assert_eq!(
            call(&mut db, &actor, discover.clone(), 6).unwrap()["available"],
            false
        );
        let mut requester = ctx("alice", &p);
        requester.execution = "amended".into();
        let field = p.fields.keys().next().unwrap();
        let current=call(&mut db,&requester,json!({"work":"start","step":0,"policy":p,"proposal":{"subject":"record","document":next,"effect":"c".repeat(64),"facts":{(field):15}}}),7).unwrap();
        let found = call(&mut db, &actor, discover, 8).unwrap();
        assert_eq!(found["task"], current["task"]);
        let auth = digest(&json!([
            "prepare-v1",
            "acme",
            "analyst_a",
            pin,
            1,
            found["task"],
            found["revision"],
            "after"
        ]))
        .unwrap();
        actor.scopes.push(format!("workforce:prepare:{auth}"));
        let response=call(&mut db,&actor,json!({"work":"prepare_advice","instruction":instruction,"generation":1,"task":found["task"],"revision":found["revision"],"request":"after"}),9).unwrap();
        assert_eq!(response["ticket"]["original"], "a".repeat(64));
        assert_eq!(response["ticket"]["extraction"], "b".repeat(64));
    }
}

#[test]
fn observer_follows_only_its_own_live_activation() {
    let p = policy("sale");
    let mut db = Connection::open_in_memory().unwrap();
    let (instruction, operator, item) = advice_fixture(&mut db, &p);
    let (mut worker, _) = advice_request(&p, "analyst_a", &instruction, &item, "first", 1);
    let query = json!({"work":"observe_activation","instruction":instruction});
    assert_eq!(
        call(&mut db, &worker, query.clone(), 2).unwrap(),
        json!({"active":true,"generation":1,"release":instruction["release"],"policy":p.digest()})
    );
    call(
        &mut db,
        &operator,
        json!({"work":"activation","instruction":instruction,"expected":1,"active":false}),
        3,
    )
    .unwrap();
    assert_eq!(
        call(&mut db, &worker, query.clone(), 4).unwrap(),
        json!({"active":false})
    );
    call(
        &mut db,
        &operator,
        json!({"work":"activation","instruction":instruction,"expected":2,"active":true}),
        5,
    )
    .unwrap();
    assert_eq!(
        call(&mut db, &worker, query.clone(), 6).unwrap()["generation"],
        3
    );
    assert_eq!(
        call(&mut db, &worker, query.clone(), 9999999).unwrap(),
        json!({"active":false})
    );
    worker.actor = "operator".into();
    assert_eq!(call(&mut db, &worker, query, 7), Err(E::Denied));
}

#[test]
fn watching_status_does_not_allow_changing_the_instruction() {
    let p = policy("sale");
    let mut db = Connection::open_in_memory().unwrap();
    let (instruction, op, _) = advice_fixture(&mut db, &p);
    let pin = digest(&json!(["acme", instruction])).unwrap();
    let mut viewer = ctx("viewer", &p);
    viewer.scopes = vec!["fs:workforce".into(), format!("workforce:watch:{pin}")];
    let visible = activation::screen(&db, &viewer, None, 2).unwrap();
    assert_eq!(visible["actions"], json!([]));
    let full = activation::screen(&db, &op, None, 2).unwrap();
    let reference = full["actions"][0]["reference"].as_str().unwrap();
    assert_eq!(
        activation::screen(&db, &viewer, Some(reference.to_owned()), 2),
        Err(E::Denied)
    );
    viewer.tenant = "other".into();
    assert_eq!(activation::screen(&db, &viewer, None, 2), Err(E::Denied));
}

#[test]
fn private_finding_is_immutable_and_cannot_cross_actors_or_activation() {
    let p = policy("sale");
    let mut db = Connection::open_in_memory().unwrap();
    let (instruction, op, item) = advice_fixture(&mut db, &p);
    let (mut worker, _) = advice_request(&p, "analyst_a", &instruction, &item, "first", 1);
    let binding = digest(&json!(["acme", "analyst_a", "reviewer", "doc"])).unwrap();
    let mut viewer = ctx("reviewer", &p);
    viewer.scopes = vec!["fs:workforce".into(), format!("workforce:read:{binding}")];
    let read = json!({"work":"read_finding","worker":"analyst_a","key":"doc"});
    let mut write = json!({"work":"publish_finding","instruction":instruction,"generation":1,"key":"doc","reader":"reviewer","execution":"e1","text":"yes"});
    assert_eq!(call(&mut db, &viewer, read.clone(), 2).unwrap()["text"], "");
    assert_eq!(call(&mut db, &worker, write.clone(), 2), Err(E::Denied));
    worker.scopes.push(format!("workforce:publish:{binding}"));
    for _ in 0..2 {
        call(&mut db, &worker, write.clone(), 2).unwrap();
    }
    write["text"] = json!("no");
    assert_eq!(call(&mut db, &worker, write.clone(), 2), Err(E::Conflict));
    assert_eq!(
        call(&mut db, &viewer, read.clone(), 2).unwrap()["text"],
        "yes"
    );
    viewer.actor = "other".into();
    assert_eq!(call(&mut db, &viewer, read.clone(), 2), Err(E::Denied));
    viewer.actor = "reviewer".into();
    viewer.tenant = "foreign".into();
    assert_eq!(call(&mut db, &viewer, read, 2), Err(E::Denied));
    call(
        &mut db,
        &op,
        json!({"work":"activation","instruction":instruction,"expected":1,"active":false}),
        3,
    )
    .unwrap();
    assert_eq!(call(&mut db, &worker, write, 4), Err(E::Denied));
}

#[test]
fn revoked_worker_cannot_resume_while_eligible_peer_can_reserve_once() {
    for queue in ["sale", "discount"] {
        let policy = policy(queue);
        let path = std::env::temp_dir().join(format!(
            "worker-restart-{}-{}.sqlite",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut db = Connection::open(&path).unwrap();
        let (instruction, _, item) = advice_fixture(&mut db, &policy);
        let (a, first) = advice_request(&policy, "analyst_a", &instruction, &item, "first", 1);
        let (b, second) = advice_request(&policy, "analyst_b", &instruction, &item, "second", 1);
        let observe = json!({"work":"observe_activation","instruction":instruction});
        for worker in [&a, &b] {
            assert_eq!(
                call(&mut db, worker, observe.clone(), 2).unwrap()["generation"],
                1
            );
        }
        let (admin, revoke) = directory_command(
            "directory",
            &policy,
            json!({"op":"revoke","worker":"analyst_a","subject":"record"}),
        );
        call(&mut db, &admin, revoke, 3).unwrap();
        drop(db);
        let mut db = Connection::open(&path).unwrap();
        assert_eq!(call(&mut db, &a, observe.clone(), 4), Err(E::Denied));
        assert_eq!(call(&mut db, &a, first, 4), Err(E::Denied));
        assert_eq!(call(&mut db, &b, observe, 4).unwrap()["generation"], 1);
        let accepted = call(&mut db, &b, second.clone(), 5).unwrap();
        assert_eq!(accepted["status"], "reserved");
        assert_eq!(call(&mut db, &b, second, 6).unwrap()["status"], "pending");
        drop(db);
        std::fs::remove_file(path).unwrap();
    }
}
