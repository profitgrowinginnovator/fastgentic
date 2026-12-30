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

#[tokio::test]
#[ignore = "requires Node 24, sqlite3 and the packaged P3 SQLite provider"]
async fn scoped_matter_pages_survive_import_and_replay() {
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
