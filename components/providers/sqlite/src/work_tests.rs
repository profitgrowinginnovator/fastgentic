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
    db.execute_batch(include_str!("../workforce/work.sql"))
        .unwrap();
    db.execute(
        "INSERT INTO work_evidence VALUES('acme','record',?,'Proposal','Verified version',1)",
        ["a".repeat(64)],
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
    call(db,&ctx("alice",p),json!({"work":"start","step":0,"policy":p,"proposal":{"subject":"record","document":"a".repeat(64),"effect":"b".repeat(64),"facts":{(field):15}}}),1).unwrap()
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
        proposal["document"] = json!("c".repeat(64));
        db.execute("UPDATE work_evidence SET current=0", [])
            .unwrap();
        assert!(call(&mut db, &chris, approve(&moved), 6).is_err());
        db.execute(
            "INSERT INTO work_evidence VALUES('acme','record',?,'Revision','Revised text',1)",
            ["c".repeat(64)],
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
    let cancel = act(&revised, json!({"op":"cancel"}));
    assert!(call(&mut db, &bob, cancel.clone(), 6).is_err());
    let cancelled = call(&mut db, &requester, cancel.clone(), 7).unwrap();
    assert_eq!(cancelled["outcome"], "cancelled");
    assert!(call(&mut db, &requester, cancel, 8).is_err());
    assert!(call(&mut db, &bob, claim(&cancelled), 9).is_err());
}
