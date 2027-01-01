// Offline qualification only. The importer accepts no external database,
// identity mapping or permission. Use the generated synthetic firm partition.
use super::*;
use std::process::Command;

fn planned_operation(name: &str) -> String {
    planned_record("portfolio", &format!("statements/{name}"))
}

fn planned_record(profile: &str, name: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let result = Command::new("node")
        .arg(root.join("sdk/tests/house-record-plan.cjs"))
        .arg(root.join("examples/house-buying").join(profile))
        .arg(name)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "record plan compilation failed for {name}"
    );
    String::from_utf8(result.stdout).unwrap()
}

fn export(path: &std::path::Path) -> Vec<Value> {
    let mut rows = Vec::new();
    let mut cursor = 0;
    loop {
        let result = Command::new("sqlite3")
            .args(["-readonly", "-json"])
            .arg(path)
            .args([
                ".parameter init",
                ".parameter set ?1 local",
                ".parameter set ?2 firm",
            ])
            .arg(format!(".parameter set ?3 {cursor}"))
            .arg(planned_operation("matter_page"))
            .output()
            .unwrap();
        assert!(result.status.success());
        let page: Vec<Value> = serde_json::from_slice(&result.stdout).unwrap();
        let more = page.len() > 25;
        for row in page.into_iter().take(25) {
            let id = row["id"].as_i64().unwrap();
            assert!(id > cursor);
            cursor = id;
            rows.push(row);
        }
        if !more {
            break;
        }
    }
    assert_eq!(rows.len(), 28);
    rows
}

fn fixture() -> (PathBuf, [(PathBuf, Vec<u8>); 3]) {
    let run = Command::new("node")
        .current_dir(root())
        .args(["scripts/check-portfolio-upgrade.mjs", "--retain-synthetic"])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8(run.stdout).unwrap();
    let dir = root().join(
        stdout
            .lines()
            .last()
            .unwrap()
            .strip_prefix("Verified synthetic copies ")
            .unwrap(),
    );
    let sources = ["matter_detail", "matter_detail_sale", "matter_detail_tasks"].map(|name| {
        let file = dir.join(format!("{name}.sqlite"));
        let prior = fs::read(&file).unwrap();
        (file, prior)
    });
    (dir, sources)
}

#[tokio::test]
#[ignore = "requires Node 24, sqlite3 and the packaged P3 SQLite provider"]
async fn scoped_matter_pages_survive_import_and_replay() {
    let (dir, sources) = fixture();
    let rows = export(&sources[0].0);
    for (source, _) in &sources[1..] {
        assert_eq!(export(source), rows);
    }
    // Explicit fixture mapping local/firm -> acme/alice. No other grants follow.
    let schema = json!({"namespace":"portfolio","history":[{"version":1,"entities":{"matter":{
        "fields":{"ordinal":"integer","address":"text","stage":"text"},"unique":["ordinal"]}}}],
        "operation":{"op":"migrate","dry_run":false}});
    let changes:Vec<_>=(0..7).map(|i|json!({"entity":"matter","id":format!("key{i}"),
        "values":{"ordinal":format!("pos{i}"),"address":format!("address{i}"),"stage":format!("stage{i}")}})).collect();
    let import = op(&schema, json!({"op":"transaction","changes":changes}));
    let list = op(
        &schema,
        json!({"op":"list","entity":"matter","projection":{
        "case_id":"id","id":"ordinal","address":"address","stage":"stage"},
        "size":25,"sort":"ordinal","stable":true,"descending":false}),
    );
    let dest = dir.join("records");
    let open = async || {
        let k = kernel7();
        let scopes = register_provider(
            &k,
            false,
            dest.clone(),
            &[&schema, &import, &list],
            fs::read(root().join("target/webchat-providers/sqlite.wasm")).unwrap(),
        )
        .await;
        Db { k, scopes }
    };
    let batches: Vec<_> = rows
        .chunks_exact(7)
        .enumerate()
        .map(|(n, chunk)| {
            let mut args = json!({"request_id":format!("page-{n}")});
            for (i, row) in chunk.iter().enumerate() {
                for (param, key) in [
                    ("key", "case_id"),
                    ("pos", "id"),
                    ("address", "address"),
                    ("stage", "stage"),
                ] {
                    args[format!("{param}{i}")] = row[key].clone();
                }
            }
            args
        })
        .collect();
    let db = open().await;
    db.ok(&schema, json!({})).await;
    db.ok(&import, batches[0].clone()).await;
    let first = json!({"offset":0,"snapshot":""});
    let interrupted = db.ok(&list, first.clone()).await;
    assert_eq!(interrupted["total"], 7);
    drop(db);
    let db = open().await;
    for args in &batches {
        db.ok(&import, args.clone()).await;
    }
    let committed = sqlite_snapshot(&dest);
    assert_eq!(
        db.ok(
            &list,
            json!({"offset":25,"snapshot":interrupted["snapshot"]})
        )
        .await,
        json!({"restart":"conflict"})
    );
    let initial = db.ok(&list, first.clone()).await;
    assert_eq!(initial["rows"], json!(&rows[..25]));
    assert_eq!(initial["more"], true);
    let next = json!({"offset":25,"snapshot":initial["snapshot"]});
    drop(db);
    let db = open().await;
    let last = db.ok(&list, next.clone()).await;
    assert_eq!(last["rows"], json!(&rows[25..]));
    assert_eq!(last["more"], false);
    let mut stranger = actor("sql", &db.scopes);
    stranger.actor = "bob".into();
    stranger
        .scopes
        .retain(|scope| !scope.starts_with("sql:") || scope == &grant(&list));
    for (args, expected) in [(first, json!([])), (next, Value::Null)] {
        let result = value(
            db.k.invoke(
                stranger.clone(),
                "sql".into(),
                contract("sql"),
                "list".into(),
                serde_json::to_vec(&json!({"records":list,"arguments":args})).unwrap(),
                Default::default(),
            )
            .await,
        );
        if expected.is_null() {
            assert_eq!(result, json!({"restart":"conflict"}));
        } else {
            assert_eq!(result["rows"], expected);
        }
    }
    let mut altered = batches[0].clone();
    altered["address0"] = json!("Changed");
    db.fails(&import, altered).await;
    assert_eq!(committed, sqlite_snapshot(&dest));
    for (file, prior) in sources {
        assert_eq!(export(&file), rows);
        assert_eq!(fs::read(file).unwrap(), prior);
    }
}

// Archive only. No execution, principal, approval or action grants are copied.
fn projection(source: &std::path::Path, user: &str, query: &str) -> Value {
    let result = Command::new("sqlite3")
        .args(["-readonly", "-json"])
        .arg(source)
        .args([".parameter init", ".parameter set ?1 local"])
        .arg(format!(".parameter set ?2 {user}"))
        .arg(if user == "firm" {
            ".parameter set ?3 'sale-1'"
        } else {
            ".parameter set ?3 'sale-0'"
        })
        .arg(query)
        .output()
        .unwrap();
    assert!(result.status.success());
    let mut rows: Vec<Value> = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(rows.len(), 1);
    rows.pop().unwrap()
}

#[tokio::test]
#[ignore = "requires Node 24, sqlite3 and the packaged P3 SQLite provider"]
async fn private_entry_and_price_snapshots() {
    let (dir, sources) = fixture();
    let detail = planned_operation("matter_detail_price");
    let entry = planned_operation("workspace_entry");
    let fields = [
        "case_id",
        "address",
        "stage",
        "accepted_price",
        "legal_checks",
        "exchange",
        "completion",
        "timeline",
        "next_step",
        "submission_request",
        "publication_task",
        "exchange_task",
        "complete_task",
        "release_keys_task",
        "register_task",
        "price_task",
        "price_summary",
        "layout",
        "workspace_title",
    ];
    let map = |ty: &str| {
        Value::Object(
            fields
                .iter()
                .map(|&field| (field.into(), json!(if ty.is_empty() { field } else { ty })))
                .collect(),
        )
    };
    let schema = json!({"namespace":"casefiles","history":[{"version":1,"entities":{"view":{"fields":map("text")}}}],"operation":{"op":"migrate","dry_run":false}});
    let load = op(
        &schema,
        json!({"op":"transaction","changes":[{"entity":"view","id":"case_id","values":map(""),"finalize":true}]}),
    );
    let read = op(
        &schema,
        json!({"op":"get","entity":"view","projection":map("")}),
    );
    let dest = dir.join("private");
    let open = async || {
        let k = kernel7();
        let scopes = register_provider(
            &k,
            false,
            dest.clone(),
            &[&schema, &load, &read],
            fs::read(root().join("target/webchat-providers/sqlite.wasm")).unwrap(),
        )
        .await;
        Db { k, scopes }
    };
    let db = open().await;
    db.ok(&schema, json!({})).await;
    let mut expected = Vec::new();
    for user in ["buyer", "seller"] {
        let snapshot = |source: &std::path::Path| {
            let mut view = projection(source, user, &detail);
            let home = projection(source, user, &entry);
            for field in ["case_id", "address", "stage"] {
                assert_eq!(view[field], home[field]);
            }
            for field in ["workspace_title", "layout"] {
                view[field] = home[field].clone();
            }
            assert_eq!(view.as_object().unwrap().len(), fields.len());
            assert_eq!(view["accepted_price"], "£625,000.00");
            assert_eq!(
                view["submission_request"],
                if user == "seller" { "contract" } else { "" }
            );
            assert_eq!(
                serde_json::from_str::<Value>(view["price_task"].as_str().unwrap()).unwrap(),
                json!({"case_id":"sale-0","revision":2,"price_pence":62000000})
            );
            view
        };
        let view = snapshot(&sources[0].0);
        for (file, _) in &sources[1..] {
            assert_eq!(snapshot(file), view);
        }
        let mut request = view.clone();
        request["request_id"] = json!("copy");
        value(invoke(&db, user, &load, request.clone()).await);
        expected.push((user, request, view));
    }
    // Positive control: sale-1 is present in this same store. Use the
    // firm's portfolio layout, which has no single-case home assignment.
    let firm_view = |source: &std::path::Path| {
        let mut view = projection(source, "firm", &detail);
        let home = projection(source, "firm", &entry);
        assert_eq!(home["layout"], "portfolio");
        assert_eq!(view["case_id"], "sale-1");
        for field in ["workspace_title", "layout"] {
            view[field] = home[field].clone();
        }
        view
    };
    let firm = firm_view(&sources[0].0);
    for (file, _) in &sources[1..] {
        assert_eq!(firm_view(file), firm);
    }
    let mut other = firm.clone();
    other["request_id"] = json!("copy");
    value(invoke(&db, "firm", &load, other).await);
    drop(db);
    let db = open().await;
    let before = sqlite_snapshot(&dest);
    assert_eq!(
        value(invoke(&db, "firm", &read, json!({"id":"sale-1"})).await),
        firm
    );
    for (user, request, view) in expected {
        value(invoke(&db, user, &load, request).await);
        assert_eq!(
            value(invoke(&db, user, &read, json!({"id":"sale-0"})).await),
            view
        );
        assert!(matches!(
            invoke(&db, user, &read, json!({"id":"sale-1"})).await,
            StepResult::Failed(_)
        ));
    }
    assert!(matches!(
        invoke(&db, "unassigned", &read, json!({"id":"sale-0"})).await,
        StepResult::Failed(_)
    ));
    assert_eq!(sqlite_snapshot(&dest), before);
    for (file, prior) in sources {
        assert_eq!(fs::read(file).unwrap(), prior);
    }
}

async fn invoke(db: &Db, user: &str, plan: &Value, args: Value) -> StepResult {
    let mut principal = actor("sql", &db.scopes);
    principal.actor = user.into();
    let permission = grant(plan);
    principal
        .scopes
        .retain(|s| !s.starts_with("sql:") || s == &permission);
    db.k.invoke(
        principal,
        "sql".into(),
        contract("sql"),
        "probe".into(),
        serde_json::to_vec(&json!({"records":plan,"arguments":args})).unwrap(),
        Default::default(),
    )
    .await
}

// Import the historical reference, never the document or an executable grant.
// Older sources without a review row must stay distinguishable from pending.
fn reference(source: &std::path::Path, user: &str, edition: i64) -> Value {
    let query = |statement: &str| {
        let output = Command::new("sqlite3")
            .args(["-readonly", "-json"])
            .arg(source)
            .args([".parameter init", ".parameter set ?1 local"])
            .arg(format!(".parameter set ?2 {user}"))
            .args([".parameter set ?3 'sale-0'", ".parameter set ?4 contract"])
            .arg(format!(".parameter set ?5 {edition}"))
            .args([".parameter set ?6 pmd", ".parameter set ?7 0"])
            .arg(statement)
            .output()
            .unwrap();
        assert!(output.status.success());
        if output.stdout.is_empty() {
            return Value::Null;
        }
        let mut rows: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(rows.len(), 1);
        rows.pop().unwrap()
    };
    let mut asset = query(&planned_operation("matter_document_asset"));
    if asset.is_null() {
        return Value::Null;
    }
    let file = if edition == 1 {
        "original.pmd"
    } else {
        "reviewed.pmd"
    };
    let bytes = fs::read(
        root()
            .join("examples/house-buying/signing/documents")
            .join(file),
    )
    .unwrap();
    assert_eq!(asset["digest"], digest(&bytes));
    assert_eq!(asset["bytes"], bytes.len());
    let status = query(
        "SELECT CASE reviewed WHEN 1 THEN 'reviewed' ELSE 'pending' END AS status
        FROM matter_document_review WHERE tenant=?1 AND actor=?2 AND case_id=?3
        AND document_id=?4 AND revision=?5",
    );
    asset["review"] = if status.is_null() {
        json!("absent")
    } else {
        status["status"].clone()
    };
    asset["edition"] = json!(edition);
    asset["case_id"] = json!("sale-0");
    asset["document"] = json!("contract");
    asset
}

#[tokio::test]
#[ignore = "requires Node 24, sqlite3 and the packaged P3 SQLite provider"]
async fn scoped_document_history() {
    let (dir, sources) = fixture();
    let schema = json!({"namespace":"papers","history":[{"version":1,"entities":{"asset":{"fields":{
      "edition":"integer","digest":"text","bytes":"integer","media_type":"text","case_id":"text","document":"text","review":"text"
    }}}}],"operation":{"op":"migrate","dry_run":false}});
    let fields = json!({"edition":"edition","digest":"digest","bytes":"bytes","media_type":"media_type","case_id":"case_id","document":"document","review":"review"});
    let load = op(
        &schema,
        json!({"op":"transaction","changes":[{"entity":"asset","id":"key","values":fields,"finalize":true}]}),
    );
    let read = op(
        &schema,
        json!({"op":"get","entity":"asset","projection":fields}),
    );
    let dest = dir.join("references");
    let open = async || {
        let k = kernel7();
        let scopes = register_provider(
            &k,
            false,
            dest.clone(),
            &[&schema, &load, &read],
            fs::read(root().join("target/webchat-providers/sqlite.wasm")).unwrap(),
        )
        .await;
        Db { k, scopes }
    };
    let db = open().await;
    db.ok(&schema, json!({})).await;
    let mut records = Vec::new();
    for (index, (source, _)) in sources.iter().enumerate() {
        for (user, other, edition, state) in [
            ("buyer", "seller", 1, "reviewed"),
            ("seller", "buyer", 2, "pending"),
        ] {
            let asset = reference(source, user, edition);
            assert_eq!(asset["review"], if index == 0 { "absent" } else { state });
            assert!(reference(source, other, edition).is_null());
            let id = format!("source-{index}-contract-{edition}");
            let mut args = asset.clone();
            args["key"] = json!(id);
            args["request_id"] = json!(id);
            value(invoke(&db, user, &load, args.clone()).await);
            records.push((user, other, id, args, asset));
        }
    }
    drop(db);
    let db = open().await;
    let before = sqlite_snapshot(&dest);
    for (user, other, id, mut args, asset) in records {
        value(invoke(&db, user, &load, args.clone()).await);
        let lookup = json!({"id":id});
        assert_eq!(value(invoke(&db, user, &read, lookup.clone()).await), asset);
        assert!(matches!(
            invoke(&db, other, &read, lookup).await,
            StepResult::Failed(_)
        ));
        args["digest"] = json!("0".repeat(64));
        assert!(matches!(
            invoke(&db, user, &load, args).await,
            StepResult::Failed(_)
        ));
    }
    assert_eq!(sqlite_snapshot(&dest), before);
    for (file, prior) in sources {
        assert_eq!(fs::read(file).unwrap(), prior);
    }
}

// Rehearse the transfer of a pending decision separately from immutable history.
// The test principal receives only the exact plan for each invocation.
#[tokio::test]
#[ignore = "requires Node 24, sqlite3 and the packaged P3 SQLite provider"]
async fn review_transfer() {
    let (dir, sources) = fixture();
    let file = &sources[1].0;
    let pending = reference(file, "seller", 2);
    assert_eq!(pending["review"], "pending");
    let review: Value = serde_json::from_str(include_str!("review-guard.json")).unwrap();
    let mut seed = review.clone();
    let change = seed["operation"]["changes"][0].as_object_mut().unwrap();
    for field in ["revision", "when", "finalize"] {
        change.remove(field);
    }
    let schema = op(&review, json!({"op":"migrate","dry_run":false}));
    let read = op(
        &review,
        json!({"op":"get","entity":"review","projection":{"edition":"edition","digest":"digest","state":"state","version":"revision","locked":"finalized"}}),
    );
    let dest = dir.join("pending");
    let open = async || {
        let k = kernel7();
        let scopes = register_provider(
            &k,
            false,
            dest.clone(),
            &[&schema, &seed, &read, &review],
            fs::read(root().join("target/webchat-providers/sqlite.wasm")).unwrap(),
        )
        .await;
        Db { k, scopes }
    };
    let db = open().await;
    db.ok(&schema, json!({})).await;
    let mut args = json!({"key":"instruction","request_id":"seed","matter":pending["case_id"],
        "document":pending["document"],"digest":pending["digest"],"edition":pending["edition"],"state":pending["review"]});
    value(invoke(&db, "seller", &seed, args.clone()).await);
    drop(db);
    let db = open().await;
    let before = sqlite_snapshot(&dest);
    args["expected"] = json!(1);
    args["state"] = json!("reviewed");
    args["request_id"] = json!("confirm");
    let failed = |r: StepResult| {
        assert!(
            matches!(r, StepResult::Failed(_)),
            "unexpected result {r:?}"
        )
    };
    failed(invoke(&db, "buyer", &review, args.clone()).await);
    for (field, wrong) in [
        ("matter", json!("sale-1")),
        ("document", json!("terms")),
        ("edition", json!(1)),
        ("digest", reference(file, "buyer", 1)["digest"].clone()),
        ("state", json!("pending")),
        ("expected", json!(2)),
    ] {
        let mut altered = args.clone();
        altered[field] = wrong;
        failed(invoke(&db, "seller", &review, altered).await);
    }
    assert_eq!(sqlite_snapshot(&dest), before);
    let mut second = args.clone();
    second["request_id"] = json!("other");
    let (a, b) = tokio::join!(
        invoke(&db, "seller", &review, args.clone()),
        invoke(&db, "seller", &review, second.clone())
    );
    let (winner, loser) = match (a, b) {
        (StepResult::Completed(_), StepResult::Failed(f)) if f.code == ErrorCode::Conflict => {
            (args, second)
        }
        (StepResult::Failed(f), StepResult::Completed(_)) if f.code == ErrorCode::Conflict => {
            (second, args)
        }
        pair => panic!("expected one winner: {pair:?}"),
    };
    let after = sqlite_snapshot(&dest);
    drop(db);
    let db = open().await;
    value(invoke(&db, "seller", &review, winner.clone()).await);
    failed(invoke(&db, "seller", &review, loser).await);
    let row = value(invoke(&db, "seller", &read, json!({"id":"instruction"})).await);
    assert_eq!(
        row,
        json!({"state":"reviewed","locked":true,"version":2,"edition":2,"digest":pending["digest"]})
    );
    failed(invoke(&db, "buyer", &read, json!({"id":"instruction"})).await);
    let check = Command::new("sqlite3")
        .args(["-readonly", "-json"])
        .arg(dest.join("business.sqlite"))
        .arg("SELECT request_id,payload FROM fg7reviews_outbox WHERE request_id != 'seed'")
        .output()
        .unwrap();
    assert!(check.status.success());
    let receipts: Vec<Value> = serde_json::from_slice(&check.stdout).unwrap();
    assert_eq!(receipts.len(), 1);
    assert_eq!(receipts[0]["request_id"], winner["request_id"]);
    let payload: Value = serde_json::from_str(receipts[0]["payload"].as_str().unwrap()).unwrap();
    assert_eq!(
        payload["changes"],
        json!([change_receipt("review", "instruction", Some(1), true)])
    );
    assert_eq!(sqlite_snapshot(&dest), after);
    assert_eq!(reference(file, "seller", 2), pending);
    for (file, prior) in sources {
        assert_eq!(fs::read(file).unwrap(), prior);
    }
}

// The kernel principal supplies the effective grants for each call. Test
// revocation at this boundary, independently of gateway session refresh.
#[tokio::test]
#[ignore = "requires Node 24, sqlite3 and the packaged P3 SQLite provider"]
async fn revoke_review() {
    let (dir, sources) = fixture();
    let file = &sources[1].0;
    let original = reference(file, "buyer", 1);
    let current = reference(file, "seller", 2);
    // Two synthetic assignments. Historical approvals are not imported.
    let mut review: Value = serde_json::from_str(include_str!("review-guard.json")).unwrap();
    review["history"][0]["shared_cases"] = json!(true);
    let mut seed = review.clone();
    let change = seed["operation"]["changes"][0].as_object_mut().unwrap();
    for key in ["revision", "when", "finalize"] {
        change.remove(key);
    }
    let mut replace = review.clone();
    let change = &mut replace["operation"]["changes"][0];
    change["finalize"] = json!(false);
    change["when"] = json!(
        "before_state == \"pending\" && after_state == \"pending\" && after_matter == before_matter && after_document == before_document && after_edition == before_edition + 1 && after_digest != before_digest"
    );
    let schema = op(&review, json!({"op":"migrate","dry_run":false}));
    let read = op(
        &review,
        json!({"op":"get","entity":"review","projection":{"state":"state","digest":"digest","edition":"edition","locked":"finalized","version":"revision"}}),
    );
    let dest = dir.join("reassignment");
    let open = async || {
        let k = kernel7();
        let scopes = register_provider(
            &k,
            false,
            dest.clone(),
            &[&schema, &seed, &replace, &read, &review],
            fs::read(root().join("target/webchat-providers/sqlite.wasm")).unwrap(),
        )
        .await;
        Db { k, scopes }
    };
    let call_as = async |db: &Db, user: &str, plan: &Value, access: Option<&Value>, args: Value| {
        let mut principal = actor("sql", &db.scopes);
        principal.actor = user.into();
        let permission = grant(plan);
        let membership = access.map(|v| {
            serde_json::from_value::<Plan>(v.clone())
                .unwrap()
                .case_grant("shared")
                .unwrap()
        });
        principal.scopes.retain(|s| {
            !s.starts_with("sql:") || s == &permission || membership.as_ref() == Some(s)
        });
        db.k.invoke(
            principal,
            "sql".into(),
            contract("sql"),
            "probe".into(),
            serde_json::to_vec(&json!({"records":plan,"arguments":args})).unwrap(),
            Default::default(),
        )
        .await
    };
    let denied = |r: StepResult| {
        assert!(
            matches!(r,StepResult::Failed(ref f) if f.code==ErrorCode::Denied),
            "{r:?}"
        )
    };
    let db = open().await;
    db.ok(&schema, json!({})).await;
    let mut old = json!({"case_id":"shared","key":"task","request_id":"first","matter":original["case_id"],
        "document":original["document"],"digest":original["digest"],"edition":original["edition"],"state":"pending"});
    value(call_as(&db, "publisher", &seed, Some(&seed), old.clone()).await);
    let get = json!({"case_id":"shared","id":"task"});
    let first = value(call_as(&db, "buyer", &read, Some(&read), get.clone()).await);
    assert_eq!(first["digest"], original["digest"]);
    old["expected"] = json!(1);
    old["request_id"] = json!("old");
    old["state"] = json!("reviewed");
    let before = sqlite_snapshot(&dest);
    denied(call_as(&db, "buyer", &read, None, get.clone()).await);
    denied(call_as(&db, "buyer", &review, None, old.clone()).await);
    denied(call_as(&db, "buyer", &review, Some(&read), old.clone()).await);
    let mut next = old.clone();
    next["request_id"] = json!("publish");
    next["state"] = json!("pending");
    next["digest"] = current["digest"].clone();
    next["edition"] = current["edition"].clone();
    denied(call_as(&db, "seller", &replace, Some(&review), next.clone()).await);
    assert_eq!(sqlite_snapshot(&dest), before);
    value(call_as(&db, "publisher", &replace, Some(&replace), next.clone()).await);
    drop(db);
    let db = open().await;
    let published = sqlite_snapshot(&dest);
    for rev in [1, 2] {
        old["expected"] = json!(rev);
        let result = call_as(&db, "seller", &review, Some(&review), old.clone()).await;
        assert!(matches!(result, StepResult::Failed(_)), "{result:?}");
    }
    assert_eq!(sqlite_snapshot(&dest), published);
    next["expected"] = json!(2);
    next["request_id"] = json!("approve");
    next["state"] = json!("reviewed");
    value(call_as(&db, "seller", &review, Some(&review), next.clone()).await);
    let committed = sqlite_snapshot(&dest);
    denied(call_as(&db, "seller", &review, None, next.clone()).await);
    // Even a principal now granted this plan cannot replay another
    // signer's request ID. Its actor-bound receipt digest conflicts.
    let cross = call_as(&db, "buyer", &review, Some(&review), next.clone()).await;
    assert!(
        matches!(cross,StepResult::Failed(ref f) if f.code==ErrorCode::Conflict),
        "{cross:?}"
    );
    value(call_as(&db, "seller", &review, Some(&review), next).await);
    assert_eq!(
        value(call_as(&db, "seller", &read, Some(&read), get).await),
        json!({"version":3,"edition":2,"locked":true,"state":"reviewed","digest":current["digest"]})
    );
    assert_eq!(sqlite_snapshot(&dest), committed);
    for (file, prior) in sources {
        assert_eq!(fs::read(file).unwrap(), prior);
    }
}

#[path = "settlement.rs"]
mod settlement;

#[path = "proposal.rs"]
mod proposal;
