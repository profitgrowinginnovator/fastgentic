use super::*;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::json;
use std::time::Instant;

fn key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}
fn open(path: &Path) -> Journal {
    Journal::open(path, "t", "stock", key().verifying_key()).unwrap()
}
fn plan() -> Value {
    json!({
    "version":1,"revision":1,"subscription":"stock","tenant":"t","consumer":"worker","emitter":"supplier","policy":"p1","route":"update","contract":"inventory.update@1","capability":"update","digest":"5".repeat(64),
    "source":"urn:warehouse:supply","kind":"stock.available","schema":"urn:warehouse:stock:1","fields":{"sku":"text","count":"integer","approved":"boolean"},"mapping":{"article":"sku","quantity":"count"},"filter":{"approved":true},"order_by":"sku","retry_ms":1,"attempts":2,"dead_letter":"investigate","webhook_public_key":hex::encode(key().verifying_key().as_bytes()),
    "emit":{"kind":"stock.received","schema":"urn:warehouse:receipt:1","mapping":{"sku":"article"}}
    })
}
fn install(j: &mut Journal, p: &Value) -> Result<String> {
    let raw = serde_json::to_vec(p)?;
    j.install(
        &raw,
        &key()
            .sign(&[b"fastgentic.subscription.v1\0".as_slice(), &raw].concat())
            .to_bytes(),
    )
}
fn event(i: usize, sku: &str) -> Value {
    json!({"specversion":"1.0","id":format!("id-{i}"),"source":"urn:warehouse:supply","subject":"warehouse","tenant":"t","time":"2026-12-20T10:00:00Z","correlation":"order-2","type":"stock.available","dataschema":"urn:warehouse:stock:1","data":{"sku":sku,"count":5,"approved":true}})
}
fn hook(j: &mut Journal, e: &Value) -> Result<Admission> {
    let raw = serde_json::to_vec(e)?;
    j.webhook(
        &raw,
        &key()
            .sign(&[b"fastgentic.webhook.v1\0".as_slice(), &raw].concat())
            .to_bytes(),
    )
}
fn queue(j: &mut Journal, i: usize, sku: &str) -> String {
    let Admission::Queued(id) = hook(j, &event(i, sku)).unwrap() else {
        panic!()
    };
    id
}
async fn host(path: &Path) -> ResidentHost {
    std::fs::write(path,json!({"trust_roots":{},"routes":{},"identities":{
"admin":{"tenant":"t","actor":"supplier","scopes":["events:schedule:stock","events:target:flow:update","events:target:agentic_worker:update","events:inspect:stock","events:replay:stock","events:forward:orders","events:emit:orders"]},
"no_target":{"actor":"supplier","tenant":"t","scopes":["events:schedule:stock"]},
"reader":{"tenant":"t","actor":"reader","scopes":["events:inspect:stock"]},
"other":{"tenant":"x","actor":"supplier","scopes":["events:inspect:stock","events:replay:stock"]},
"revoked":{"tenant":"t","actor":"supplier","revoked":true,"scopes":["events:inspect:stock"]}}}).to_string()).unwrap();
    ResidentHost::load(path).await.unwrap()
}
#[test]
fn signed_contract() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bus");
    let mut j = open(&path);
    assert!(Journal::open(&path, "x", "stock", key().verifying_key()).is_err());
    assert!(j.install(b"{}", &[0; 64]).is_err());
    for (k, v) in [
        ("tenant", json!("x")),
        ("version", json!(2)),
        ("attempts", json!(0)),
        ("order_by", json!("private")),
        ("subject", json!(">")),
        ("mapping", json!({"a":"missing"})),
    ] {
        let mut p = plan();
        p[k] = v;
        assert!(install(&mut j, &p).is_err());
    }
    install(&mut j, &plan()).unwrap();
    assert!(j.webhook(b"{}", &[0; 64]).is_err());
    for (k, v) in [
        ("tenant", "x"),
        ("source", "urn:fake:source"),
        ("time", "bad"),
        ("specversion", "1.1"),
        ("dataschema", "urn:warehouse:stock:2"),
        ("subject", "foo.>"),
        ("id", ""),
    ] {
        let mut e = event(1, "a");
        e[k] = json!(v);
        assert!(hook(&mut j, &e).is_err())
    }
    let mut e = event(1, "a");
    e["data"]["approved"] = json!(false);
    assert!(matches!(hook(&mut j, &e), Err(Error::Filtered)));
    e["data"]["count"] = json!(3.4);
    assert!(matches!(hook(&mut j, &e), Err(Error::Invalid)));
    let id = queue(&mut j, 1, "a");
    assert!(matches!(hook(&mut j, &event(1, "b")), Err(Error::Conflict)));
    let mut p = plan();
    p["revision"] = json!(2);
    p["filter"]["approved"] = json!(false);
    install(&mut j, &p).unwrap();
    assert_eq!(
        hook(&mut j, &event(1, "a")).unwrap(),
        Admission::Duplicate(id)
    );
    assert!(install(&mut j, &plan()).is_err());
}
#[tokio::test]
async fn recovery_fencing_order_and_follow_up() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bus");
    let h = host(&dir.path().join("host")).await;
    let mut j = open(&path);
    let pin = install(&mut j, &plan()).unwrap();
    let id = queue(&mut j, 1, "a");
    drop(j);
    let mut j = open(&path);
    assert_eq!(j.pending().unwrap(), Some(id.clone()));
    assert!(j.transfer_local().unwrap());
    drop(j);
    let mut j = open(&path);
    assert!(!j.receive(&id).unwrap());
    let second = queue(&mut j, 2, "a");
    let third = queue(&mut j, 3, "b");
    while j.transfer_local().unwrap() {}
    let at = now().unwrap();
    let stale = j.claim(at).unwrap().unwrap();
    assert_eq!(stale.id, id);
    assert_eq!(j.claim(at).unwrap().unwrap().id, third);
    assert!(j.claim(at).unwrap().is_none());
    drop(j);
    let mut j = open(&path);
    let start = Instant::now();
    let fresh = j.claim(at + 60001).unwrap().unwrap();
    assert_eq!(fresh.id, id);
    println!("expired lease recovery {:?}", start.elapsed());
    let plan = j.plan(&pin).unwrap();
    let e = serde_json::from_str(&fresh.body).unwrap();
    let receipt = json!({"status":"completed","output_json":"{\"article\":\"a\"}"});
    assert!(matches!(
        j.finish(stale, &plan, &e, Ok(receipt.clone())),
        Err(Error::Conflict)
    ));
    j.finish(fresh, &plan, &e, Ok(receipt)).unwrap();
    drop(j);
    let mut j = open(&path);
    assert_eq!(j.claim(at).unwrap().unwrap().id, second);
    let page = j.emissions_after(&h, "admin", 0).await.unwrap();
    assert_eq!(page.len(), 1);
    assert!(
        j.emissions_after(&h, "admin", page[0].0)
            .await
            .unwrap()
            .is_empty()
    );
    let mut dest = Journal::open(&path, "t", "orders", key().verifying_key()).unwrap();
    let mut next = serde_json::to_value(plan).unwrap();
    next["subscription"] = json!("orders");
    next["source"] = json!("urn:fastgentic:stock");
    next["schema"] = json!("urn:warehouse:receipt:1");
    next["kind"] = json!("stock.received");
    next["fields"] = json!({"sku":"text"});
    next["mapping"] = json!({"item":"sku"});
    next["filter"] = json!({});
    install(&mut dest, &next).unwrap();
    let body = serde_json::to_value(j.emission(&h, "admin", &id).await.unwrap()).unwrap();
    assert!(hook(&mut dest, &body).is_err());
    assert!(
        dest.emit(&h, "admin", &serde_json::to_vec(&body).unwrap(), None)
            .await
            .is_err()
    );
    assert!(matches!(
        dest.forward(&h, "admin", "stock", &id).await.unwrap(),
        Admission::Queued(_)
    ));
    assert!(matches!(
        dest.forward(&h, "admin", "stock", &id).await.unwrap(),
        Admission::Duplicate(_)
    ));
    for who in ["other", "reader", "revoked"] {
        assert!(dest.forward_next(&h, who, "stock").await.is_err());
    }
    assert!(dest.forward_next(&h, "admin", "orders").await.is_err());
    // Simulate a stop after the admission above but before recording the offset.
    assert!(dest.forward_next(&h, "admin", "stock").await.unwrap());
    drop(dest);
    let mut dest = Journal::open(&path, "t", "orders", key().verifying_key()).unwrap();
    assert!(!dest.forward_next(&h, "admin", "stock").await.unwrap());
    assert!(dest.transfer_local().unwrap());
    assert!(!dest.transfer_local().unwrap());
    let second = j.claim(now().unwrap() + 120_500).unwrap().unwrap();
    let event = serde_json::from_str(&second.body).unwrap();
    let receipt = json!({"status":"completed","output_json":"{\"article\":\"b\"}"});
    j.finish(second, &j.plan(&pin).unwrap(), &event, Ok(receipt))
        .unwrap();
    assert!(dest.forward_next(&h, "admin", "stock").await.unwrap());
    assert!(dest.transfer_local().unwrap());
    assert!(!dest.forward_next(&h, "admin", "stock").await.unwrap());
    next["revision"] = json!(2);
    next["filter"] = json!({"sku":"only"});
    install(&mut dest, &next).unwrap();
    let last = j.claim(now().unwrap() + 240_000).unwrap().unwrap();
    let event = serde_json::from_str(&last.body).unwrap();
    let receipt = json!({"status":"completed","output_json":"{\"article\":\"excluded\"}"});
    j.finish(last, &j.plan(&pin).unwrap(), &event, Ok(receipt))
        .unwrap();
    assert!(dest.forward_next(&h, "admin", "stock").await.unwrap());
    drop(dest);
    let mut dest = Journal::open(&path, "t", "orders", key().verifying_key()).unwrap();
    assert!(!dest.forward_next(&h, "admin", "stock").await.unwrap());
    assert!(!dest.transfer_local().unwrap());
    assert_eq!(
        dest.db
            .query_row(
                "SELECT count(*) FROM audit WHERE name='orders' AND operation='filtered'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        1
    );
}
#[tokio::test]
async fn scheduled_delivery_and_audited_replay() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bus");
    let h = host(&dir.path().join("host")).await;
    let mut j = open(&path);
    install(&mut j, &plan()).unwrap();
    let body = serde_json::to_vec(&event(1, "b")).unwrap();
    let due = now().unwrap() + 150;
    let Admission::Queued(id) = j.emit(&h, "admin", &body, Some(due)).await.unwrap() else {
        panic!()
    };
    assert!(!j.transfer_local().unwrap());
    assert!(matches!(
        j.emit(&h, "admin", &body, Some(due + 1)).await,
        Err(Error::Conflict)
    ));
    assert!(j.receive(&id).is_err());
    drop(j);
    tokio::time::sleep(std::time::Duration::from_millis(160)).await;
    let mut j = open(&path);
    assert!(j.transfer_local().unwrap());
    assert_eq!(j.step(&h).await.unwrap().unwrap().failures, 1);
    tokio::time::sleep(std::time::Duration::from_millis(3)).await;
    assert_eq!(j.step(&h).await.unwrap().unwrap().state, "dead");
    for name in ["other", "revoked"] {
        assert!(j.inspect_dead(&h, name, 0).await.is_err());
    }
    assert!(j.replay(&h, "reader", &id).await.is_err());
    let page = j.inspect_dead(&h, "reader", 0).await.unwrap();
    assert_eq!(page[0].1, id);
    assert_eq!(page[0].2, "investigate");
    j.replay(&h, "admin", &id).await.unwrap();
    assert!(j.replay(&h, "admin", &id).await.is_err());
    assert_eq!(
        j.db.query_row(
            "SELECT count(*) FROM audit WHERE operation IN ('inspect','replay')",
            [],
            |r| r.get::<_, usize>(0)
        )
        .unwrap(),
        2
    );
    assert!(j.db.execute("DELETE FROM audit", []).is_err());
}
#[test]
#[ignore = "disk-backed journal benchmark, synthetic committed receipts"]
fn concurrent_journal() {
    for n in [1, 4] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bus");
        let mut j = open(&path);
        let mut p = plan();
        p["order_by"] = Value::Null;
        install(&mut j, &p).unwrap();
        let start = Instant::now();
        for i in 0..128 {
            queue(&mut j, i, "a");
            assert!(j.transfer_local().unwrap());
        }
        let begin = Instant::now();
        let barrier = std::sync::Barrier::new(n);
        let mut lag = std::thread::scope(|s| {
            let run = || {
                let mut j = open(&path);
                let mut v = Vec::new();
                barrier.wait();
                while let Some(job) = j.claim(now().unwrap()).unwrap() {
                    let plan = j.plan(&job.pin).unwrap();
                    let event = serde_json::from_str(&job.body).unwrap();
                    let output = json!({"status":"completed","output_json":"{\"article\":\"a\"}"});
                    v.push(j.finish(job, &plan, &event, Ok(output)).unwrap().lag_ms);
                }
                v
            };
            let workers: Vec<_> = (0..n).map(|_| s.spawn(run)).collect();
            workers
                .into_iter()
                .flat_map(|w| w.join().unwrap())
                .collect::<Vec<_>>()
        });
        lag.sort();
        assert_eq!(lag.len(), 128);
        println!(
            "workers={n} count=128 journal/s={:.1} drain/s={:.1} age p50={}ms p95={}ms",
            128. / start.elapsed().as_secs_f64(),
            128. / begin.elapsed().as_secs_f64(),
            lag[63],
            lag[121]
        );
    }
}
#[test]
fn full_outbox_still_recognises_retries() {
    let dir = tempfile::tempdir().unwrap();
    let mut bus = open(&dir.path().join("bus"));
    let pin = install(&mut bus, &plan()).unwrap();
    let id = queue(&mut bus, 1, "s");
    bus.db
        .execute(
            "WITH RECURSIVE numbers(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM numbers WHERE n<4095)
 INSERT INTO deliveries(id,name,pin,event,created,state,due)
 SELECT printf('%064x',n),'stock',?,'{}',1,'outbox',1 FROM numbers",
            [pin],
        )
        .unwrap();
    assert!(matches!(hook(&mut bus, &event(2, "s")), Err(Error::Busy)));
    assert_eq!(
        hook(&mut bus, &event(1, "s")).unwrap(),
        Admission::Duplicate(id)
    );
}
#[test]
fn live_kernel_lease_holds_order_without_spending_attempts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bus");
    let mut j = open(&path);
    let pin = install(&mut j, &plan()).unwrap();
    let plan = j.plan(&pin).unwrap();
    let first = queue(&mut j, 1, "a");
    let second = queue(&mut j, 2, "a");
    assert!(j.transfer_local().unwrap());
    assert!(j.transfer_local().unwrap());
    let abandoned = j.claim(now().unwrap()).unwrap().unwrap();
    drop(j);
    let mut j = open(&path);
    for i in 1..=plan.attempts + 1 {
        let job = j
            .claim(now().unwrap() + 60000 + i64::from(i) * 1000)
            .unwrap()
            .unwrap();
        assert_eq!(job.id, first);
        assert!(job.fence > abandoned.fence);
        let e = serde_json::from_str(&job.body).unwrap();
        let state = j
            .finish(job, &plan, &e, Ok(json!({"status":"running"})))
            .unwrap();
        assert_eq!(state.failures, 0);
        assert_eq!(state.state, "waiting");
        assert!(j.claim(now().unwrap()).unwrap().is_none());
    }
    let job = j.claim(now().unwrap() + 300001).unwrap().unwrap();
    assert_eq!(job.id, first);
    let e = serde_json::from_str(&job.body).unwrap();
    j.finish(
        job,
        &plan,
        &e,
        Ok(json!({"status":"completed","output_json":"{\"article\":\"a\"}"})),
    )
    .unwrap();
    assert_eq!(j.claim(now().unwrap()).unwrap().unwrap().id, second);
}

#[tokio::test]
async fn active_policy_controls_emission_and_replay() {
    use fastgentic_policy::{Engine, signing_message};
    let dir = tempfile::tempdir().unwrap();
    let mut journal = open(&dir.path().join("events"));
    install(&mut journal, &plan()).unwrap();
    let path = dir.path().join("deployment.json");
    std::fs::write(&path,json!({"trust_roots":{},"routes":{},"authorization_required":true,
      "identities":{"actor":{"tenant":"t","actor":"supplier","scopes":["events:emit:stock","events:replay:stock","events:inspect:stock"]}}
    }).to_string()).unwrap();
    let mut secret = [0; 32];
    getrandom::fill(&mut secret).unwrap();
    let signing = SigningKey::from_bytes(&secret);
    let profile = |revision: u64, allowed: bool| {
        let document=json!({"schema":1,"revision":revision,"expires":4102444800u64,
          "actors":[{"id":"supplier","tenant":"t","kind":"service","roles":["publish"]}],
          "resources":(["events:emit:stock","events:replay:stock","events:inspect:stock"]).map(|target|json!({"operation":"event","tenant":"t","target":target,"class":"stock","owner":"supplier"})),
          "policies":[if allowed{"permit(principal, action, resource);"}else{"forbid(principal, action, resource);"}]
        }).to_string();
        let signature = hex::encode(signing.sign(&signing_message(&document)).to_bytes());
        json!({"document":document,"signature":signature})
            .to_string()
            .into_bytes()
    };
    let engine = std::sync::Arc::new(
        Engine::new(
            &hex::encode(signing.verifying_key().to_bytes()),
            1,
            &profile(1, false),
            |_| true,
        )
        .unwrap(),
    );
    let host = ResidentHost::load_governed(&path, None, engine.clone())
        .await
        .unwrap();
    let data = event(34, "one").to_string();
    assert!(matches!(
        journal.emit(&host, "actor", data.as_bytes(), None).await,
        Err(Error::Denied)
    ));
    assert!(!journal.transfer_local().unwrap());
    engine.activate(&profile(2, true)).unwrap();
    journal
        .emit(&host, "actor", data.as_bytes(), None)
        .await
        .unwrap();
    assert!(journal.transfer_local().unwrap());
    let id: String = journal
        .db
        .query_row("SELECT id FROM deliveries", [], |r| r.get(0))
        .unwrap();
    journal
        .db
        .execute(
            "UPDATE deliveries SET state='dead',reason='unavailable'",
            [],
        )
        .unwrap();
    let until = now().unwrap() + 1;
    let from = until - 60_000;
    let page = journal
        .deliveries(&host, "actor", from, until, None)
        .await
        .unwrap();
    assert_eq!(page[0].receipt, id);
    assert_eq!(page[0].state, "dead");
    let cursor = Some(page[0].receipt.as_str());
    engine.activate(&profile(3, false)).unwrap();
    assert!(matches!(
        journal.replay(&host, "actor", &id).await,
        Err(Error::Denied)
    ));
    assert!(matches!(
        journal
            .deliveries(&host, "actor", from, until, cursor)
            .await,
        Err(Error::Denied)
    ));
    engine.activate(&profile(4, true)).unwrap();
    journal.replay(&host, "actor", &id).await.unwrap();
    let resumed = journal
        .deliveries(&host, "actor", from, until, None)
        .await
        .unwrap();
    assert_eq!(resumed[0].receipt, id);
    assert_eq!(resumed[0].subscription_pin, page[0].subscription_pin);
    assert_eq!(resumed[0].state, "ready");
}

fn scheduled() -> Value {
    let mut p = plan();
    p.as_object_mut().unwrap().remove("webhook_public_key");
    p["schedule"] = json!({"version":1,"id":"stock","enabled":true,"target":"flow","reference":"update","input":event(0,"x")["data"],"trigger":{"type":"every","interval":1,"unit":"minute","anchor":"2026-01-01T00:00:00Z","zone":"UTC"},"missed":"coalesce","overlap":"forbid"});
    p
}
#[tokio::test]
async fn calendar_dispatch_recovery_and_control() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bus");
    let host = host(&dir.path().join("host")).await;
    let mut j = open(&path);
    let mut p = scheduled();
    for (key, bad) in [
        ("target", json!("approve")),
        ("reference", json!("other")),
        ("id", json!("unknown")),
        ("missed", json!("all")),
        ("input", json!({"approved":true})),
        ("overlap", json!("allow")),
    ] {
        let mut invalid = p.clone();
        invalid["schedule"][key] = bad;
        assert!(install(&mut j, &invalid).is_err());
    }
    for (key, bad) in [
        ("interval", json!(0)),
        ("zone", json!("Mars/Olympus")),
        ("at", json!("2026-01-01T00:00:00Z")),
        ("anchor", json!("2026-01-01T12:00:00+04:00")),
    ] {
        let mut invalid = p.clone();
        invalid["schedule"]["trigger"][key] = bad;
        assert!(install(&mut j, &invalid).is_err());
    }
    let original = install(&mut j, &p).unwrap();
    let s = j.schedule_status(&host, "reader").await.unwrap();
    let due = s.next_ms.unwrap();
    assert_eq!(due, 1767225600000);
    assert!(j.tick_at(&host, "no_target", due).await.is_err());
    for who in ["reader", "other", "revoked"] {
        assert!(j.tick_at(&host, who, due).await.is_err());
        assert!(
            j.control_schedule(&host, who, 1, s.generation, Control::Pause)
                .await
                .is_err()
        );
    }
    j.control_schedule(&host, "admin", 1, 1, Control::Pause)
        .await
        .unwrap();
    assert!(j.tick_at(&host, "admin", due).await.unwrap().is_none());
    assert!(
        j.control_schedule(&host, "admin", 1, 1, Control::Resume)
            .await
            .is_err()
    );
    j.control_schedule(&host, "admin", 1, 2, Control::Resume)
        .await
        .unwrap();
    assert!(j.tick_at(&host, "admin", due - 1).await.unwrap().is_none());
    let mut other = open(&path);
    let at = due + 600000;
    let (a, b) = tokio::join!(
        j.tick_at(&host, "admin", at),
        other.tick_at(&host, "admin", at)
    );
    let ids: Vec<_> = [a.unwrap(), b.unwrap()].into_iter().flatten().collect();
    assert_eq!(ids.len(), 1);
    drop(j);
    drop(other);
    let mut j = open(&path);
    let s = j.schedule_status(&host, "reader").await.unwrap();
    assert_eq!(s.next_ms, Some(at + 60000));
    assert_eq!(s.receipt.as_ref(), ids.first());
    assert!(
        j.tick_at(&host, "admin", at + 60000)
            .await
            .unwrap()
            .is_none()
    );
    p["revision"] = json!(2);
    p["digest"] = json!("b".repeat(64));
    install(&mut j, &p).unwrap();
    assert!(
        j.control_schedule(&host, "admin", 1, s.generation, Control::Cancel)
            .await
            .is_err()
    );
    assert!(j.transfer_local().unwrap());
    let job = j.claim(now().unwrap()).unwrap().unwrap();
    assert_eq!(job.pin, original);
    let s = j.schedule_status(&host, "reader").await.unwrap();
    j.control_schedule(&host, "admin", 2, s.generation, Control::Cancel)
        .await
        .unwrap();
    assert!(
        j.tick_at(&host, "admin", at + 60000)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        j.control_schedule(&host, "admin", 2, s.generation + 1, Control::Resume)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn one_time_and_missed_runs() {
    let dir = tempfile::tempdir().unwrap();
    let host = host(&dir.path().join("host")).await;
    for (name, ms, expected) in [
        ("on-time", 0, true),
        ("skip", 60000, false),
        ("late", 59999, true),
    ] {
        let mut j = open(&dir.path().join(name));
        let mut p = scheduled();
        p["schedule"]["trigger"] = json!({"type":"once","at":"2026-01-01T01:00:00+01:00"});
        p["schedule"]["missed"] = json!("skip");
        install(&mut j, &p).unwrap();
        assert_eq!(
            j.tick_at(&host, "admin", 1767225600000 + ms)
                .await
                .unwrap()
                .is_some(),
            expected
        );
        assert!(
            j.tick_at(&host, "admin", 1767225700000)
                .await
                .unwrap()
                .is_none()
        );
        let s = j.schedule_status(&host, "reader").await.unwrap();
        assert_eq!(s.state, "finished");
        assert_eq!(s.next_ms, None);
    }
}

#[tokio::test]
async fn only_completed_worker_may_emit() {
    let dir = tempfile::tempdir().unwrap();
    let host = host(&dir.path().join("host")).await;
    for (i, outcome) in [
        "approval-required",
        "invalid-model-output",
        "rejected",
        "unknown",
        "completed",
    ]
    .iter()
    .enumerate()
    {
        let mut j = open(&dir.path().join(format!("bus{i}")));
        let mut p = scheduled();
        p["schedule"]["target"] = json!("agentic_worker");
        let pin = install(&mut j, &p).unwrap();
        let plan = j.plan(&pin).unwrap();
        j.tick_at(&host, "admin", 1767225600000)
            .await
            .unwrap()
            .unwrap();
        assert!(j.transfer_local().unwrap());
        let job = j.claim(now().unwrap()).unwrap().unwrap();
        let e = serde_json::from_str(&job.body).unwrap();
        let receipt = json!({"status":"completed","output_json":json!({"status":outcome,"article":"item"}).to_string()});
        let disposition = j.finish(job, &plan, &e, Ok(receipt)).unwrap();
        let count =
            j.db.query_row("SELECT count(*) FROM emissions", [], |r| r.get::<_, i64>(0))
                .unwrap();
        assert_eq!(count, i64::from(*outcome == "completed"));
        assert_eq!(disposition.state == "done", *outcome == "completed");
    }
}
