// Offline qualification only. The importer accepts no external database,
// identity mapping or permission. Use the generated synthetic firm partition.
use super::*;
use std::process::Command;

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
            .arg(include_str!(
                "../../../../examples/house-buying/portfolio/statements/matter_page.sql"
            ))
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
    let detail = include_str!(
        "../../../../examples/house-buying/portfolio/statements/matter_detail_price.sql"
    );
    let entry =
        include_str!("../../../../examples/house-buying/portfolio/statements/workspace_entry.sql");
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
    let invoke = async |db: &Db, user: &str, plan: &Value, args: Value| {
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
    };
    let mut expected = Vec::new();
    for user in ["buyer", "seller"] {
        let snapshot = |source: &std::path::Path| {
            let mut view = projection(source, user, detail);
            let home = projection(source, user, entry);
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
        let mut view = projection(source, "firm", detail);
        let home = projection(source, "firm", entry);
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
