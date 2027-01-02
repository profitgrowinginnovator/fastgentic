// Synthetic issuer supplies verified evidence. The two writes must consume the
// current mandate and the corresponding approved figures together.
use super::*;

#[tokio::test]
#[ignore = "requires Node 24, sqlite3 and the packaged P3 SQLite provider"]
async fn settlement_once() {
    let (dir, _) = fixture();
    let dest = dir.join("settlement");
    let fields =
        json!({"matter":"text","edition":"integer","event":"text","proof":"text","state":"text"});
    let entity = json!({"fields":fields});
    let mut seed = json!({"namespace":"settlements","history":[{"version":1,"entities":{
        "mandate":entity,"figures":entity}}],"operation":{"op":"transaction","changes":[]}});
    for (name, proof) in [("mandate", "approval"), ("figures", "inputs")] {
        seed["operation"]["changes"].as_array_mut().unwrap().push(json!({
            "entity":name,"id":"key","values":{"matter":"matter","edition":"edition","event":"event","proof":proof,"state":"state"}
        }));
    }
    let mut apply = seed.clone();
    for change in apply["operation"]["changes"].as_array_mut().unwrap() {
        change["revision"] = json!("expected");
        change["finalize"] = json!(true);
        change["when"] = json!(
            "before_state == \"ready\" && after_state == \"recorded\" && before_matter == after_matter && before_edition == after_edition && before_event == after_event && before_proof == after_proof"
        );
    }
    let schema = op(&seed, json!({"op":"migrate","dry_run":false}));
    let open = async || {
        let k = kernel7();
        let scopes = register_provider(
            &k,
            false,
            dest.clone(),
            &[&schema, &seed, &apply],
            fs::read(root().join("target/webchat-providers/sqlite.wasm")).unwrap(),
        )
        .await;
        Db { k, scopes }
    };
    let db = open().await;
    db.ok(&schema, json!({})).await;
    let inputs = digest(b"price=62500000;fees=120000");
    let mut args = json!({"key":"exchange","request_id":"seed","matter":"sale","edition":2,"event":"exchanged",
        "approval":digest(format!("buyer+seller:sale:2:exchanged:{inputs}").as_bytes()),"inputs":inputs,"state":"ready"});
    value(invoke(&db, "owner", &seed, args.clone()).await);
    args["expected"] = json!(1);
    args["request_id"] = json!("record");
    args["state"] = json!("recorded");
    let before = sqlite_snapshot(&dest);
    for (field, wrong) in [
        ("matter", json!("other")),
        ("edition", json!(1)),
        ("event", json!("completed")),
        ("approval", json!(digest(b"other"))),
        ("inputs", json!(digest(b"price=62000000;fees=120000"))),
        ("expected", json!(2)),
    ] {
        let mut changed = args.clone();
        changed[field] = wrong;
        assert!(
            matches!(
                invoke(&db, "owner", &apply, changed).await,
                StepResult::Failed(_)
            ),
            "{field}"
        );
        assert_eq!(sqlite_snapshot(&dest), before, "{field}");
    }
    value(invoke(&db, "owner", &apply, args.clone()).await);
    let after = sqlite_snapshot(&dest);
    drop(db);
    let db = open().await;
    value(invoke(&db, "owner", &apply, args.clone()).await);
    args["request_id"] = json!("duplicate");
    args["expected"] = json!(2);
    assert!(matches!(
        invoke(&db, "owner", &apply, args).await,
        StepResult::Failed(_)
    ));
    assert_eq!(sqlite_snapshot(&dest), after);
    let out = Command::new("sqlite3")
        .args(["-readonly", "-json"])
        .arg(dest.join("business.sqlite"))
        .arg("SELECT request_id,payload FROM fg11settlements_outbox WHERE request_id != 'seed'")
        .output()
        .unwrap();
    assert!(out.status.success());
    let rows: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["request_id"], "record");
    let receipt: Value = serde_json::from_str(rows[0]["payload"].as_str().unwrap()).unwrap();
    assert_eq!(
        receipt["changes"],
        json!([
            change_receipt("mandate", "exchange", Some(1), true),
            change_receipt("figures", "exchange", Some(1), true)
        ])
    );
}
