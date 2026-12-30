// Read the same pending proposal and instructions as the old coordinator.
// Use a transaction on the synthetic source to obtain a rollback-safe oracle.
use super::*;

fn legacy(path: &std::path::Path) -> (Value, Value) {
    let base = root().join("examples/house-buying/coordinator");
    let sql = |name: &str| fs::read_to_string(base.join(format!("statements/{name}.sql"))).unwrap();
    let mut cmd = Command::new("sqlite3");
    cmd.args(["-batch", "-bail", "-json"])
        .arg(path)
        .arg(fs::read_to_string(base.join("schema.sql")).unwrap());
    let mut apply = |name: &str, params: &[&str]| {
        cmd.arg(".parameter clear");
        for (i, param) in params.iter().enumerate() {
            cmd.arg(format!(".parameter set ?{} {}", i + 1, param));
        }
        cmd.arg(sql(name));
    };
    apply("create_case_set", &["sale", "title", "street", "62500000"]);
    for (side, actor) in [("buyer", "sarah"), ("seller", "james")] {
        apply(
            &format!("instruct_{side}_set"),
            &[
                "sale",
                actor,
                &digest(actor.as_bytes()),
                &digest(side.as_bytes()),
                "10",
                "20",
            ],
        );
    }
    apply("receive_proposal", &["sale", "2", "61500000"]);
    let query = "SELECT a.case_id AS matter,a.revision AS edition,a.price_pence AS price,b.instruction AS buyer,s.instruction AS seller FROM offer a JOIN participant b USING(case_id) JOIN participant s USING(case_id) WHERE a.status='accepted' AND b.role='buyer' AND s.role='seller'";
    cmd.arg("BEGIN")
        .arg(".parameter set ?1 sale")
        .arg(".parameter set ?2 2")
        .arg(".parameter set ?3 61500000")
        .arg(sql("supersede"))
        .arg(sql("accept"))
        .arg(query)
        .arg("ROLLBACK");
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let expected: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(expected.len(), 1);
    let source=Command::new("sqlite3").args(["-readonly","-json"]).arg(path)
        .arg(format!("SELECT a.*,p.price_pence AS pending FROM ({query}) a JOIN offer p ON p.case_id=a.matter AND p.revision=a.edition+1 AND p.status='proposed'")).output().unwrap();
    assert!(source.status.success());
    let rows: Vec<Value> = serde_json::from_slice(&source.stdout).unwrap();
    assert_eq!(rows.len(), 1);
    (rows[0].clone(), expected[0].clone())
}

#[tokio::test]
#[ignore = "requires Node 24, sqlite3 and packaged P3 SQLite"]
async fn migrate_pending_proposal() {
    let (dir, _) = fixture();
    let path = dir.join("proposal.sqlite");
    let (mut args, expected) = legacy(&path);
    let original = fs::read(&path).unwrap();
    let dest = dir.join("coordinator");
    let seed = json!({"namespace":"proposals","history":[{"version":1,"entities":{"deal":{"fields":{
        "matter":"text","edition":"integer","price":"integer","pending":"integer","buyer":"text","seller":"text"
    }}}}],"operation":{"op":"transaction","changes":[{"entity":"deal","id":"key","values":{
        "matter":"matter","edition":"edition","price":"price","pending":"pending","buyer":"buyer","seller":"seller"
    }}]}});
    let mut accept = seed.clone();
    let change = &mut accept["operation"]["changes"][0];
    change["revision"] = json!("expected");
    change["when"] = json!(
        "before_pending > 0 && after_pending == 0 && after_price == before_pending && after_edition == before_edition + 1 && after_matter == before_matter && after_buyer == before_buyer && after_seller == before_seller"
    );
    let schema = op(&seed, json!({"op":"migrate","dry_run":false}));
    let read = op(
        &seed,
        json!({"op":"get","entity":"deal","projection":{"matter":"matter","edition":"edition","price":"price","buyer":"buyer","seller":"seller","pending":"pending"}}),
    );
    let open = async || {
        let k = kernel7();
        let scopes = register_provider(
            &k,
            false,
            dest.clone(),
            &[&schema, &seed, &accept, &read],
            fs::read(root().join("target/webchat-providers/sqlite.wasm")).unwrap(),
        )
        .await;
        Db { k, scopes }
    };
    let db = open().await;
    db.ok(&schema, json!({})).await;
    args["key"] = json!("deal");
    args["request_id"] = json!("import");
    value(invoke(&db, "owner", &seed, args.clone()).await);
    drop(db);
    let db = open().await;
    value(invoke(&db, "owner", &seed, args.clone()).await);
    let before = sqlite_snapshot(&dest);
    args["price"] = args["pending"].take();
    args["pending"] = json!(0);
    args["edition"] = json!(2);
    args["expected"] = json!(1);
    args["request_id"] = json!("accept");
    for (field, wrong) in [
        ("buyer", args["seller"].clone()),
        ("seller", args["buyer"].clone()),
        ("matter", json!("other")),
        ("edition", json!(3)),
        ("price", json!(62500000)),
        ("expected", json!(2)),
    ] {
        let mut altered = args.clone();
        altered[field] = wrong;
        assert!(
            matches!(
                invoke(&db, "owner", &accept, altered).await,
                StepResult::Failed(_)
            ),
            "{field}"
        );
        assert_eq!(sqlite_snapshot(&dest), before);
    }
    value(invoke(&db, "owner", &accept, args.clone()).await);
    let after = sqlite_snapshot(&dest);
    drop(db);
    let db = open().await;
    value(invoke(&db, "owner", &accept, args).await);
    let mut actual = value(invoke(&db, "owner", &read, json!({"id":"deal"})).await);
    assert_eq!(
        actual.as_object_mut().unwrap().remove("pending"),
        Some(json!(0))
    );
    assert_eq!(actual, expected);
    assert!(matches!(
        invoke(&db, "other", &read, json!({"id":"deal"})).await,
        StepResult::Failed(_)
    ));
    assert_eq!(sqlite_snapshot(&dest), after);
    assert_eq!(fs::read(path).unwrap(), original);
}
