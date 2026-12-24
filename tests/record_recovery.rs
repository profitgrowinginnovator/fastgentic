//! Read only the synthetic databases emitted by the signed WASI catalog tests.
//! Rehearse recovery in a private directory, never over the source databases.
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::{env, fs, path::Path};

fn readonly(path: &Path) -> Connection {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert_eq!(
        db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    assert!(
        !db.prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
    db
}

fn rows(db: &Connection, sql: &str) -> Vec<Value> {
    db.prepare(sql)
        .unwrap()
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|s| serde_json::from_str(&s.unwrap()).unwrap())
        .collect()
}

fn restore(db: &Connection, dir: &Path, name: &str) -> Connection {
    let backup = dir.join(format!("{name}.backup"));
    let restored = dir.join(name);
    db.execute("VACUUM INTO ?1", [backup.to_str().unwrap()])
        .unwrap();
    fs::copy(backup, &restored).unwrap();
    readonly(&restored)
}

#[test]
#[ignore = "requires synthetic import_previous_invoice and imported_device_projection outputs"]
fn recover_signed_imports() {
    let pid = env::var("CATALOG_TEST_PID")
        .unwrap()
        .parse::<u32>()
        .unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let original = env::var_os("LEGACY_INVOICE_TEST_DB").unwrap();
    let before = fs::read(&original).unwrap();
    let source = readonly(Path::new(&original));
    let rollback = restore(&source, tmp.path(), "old");
    let invoice = "SELECT json_array(id,supplier,total) FROM invoice ORDER BY id";
    let suppliers = "SELECT json_array(id) FROM supplier ORDER BY id";
    assert_eq!(rows(&source, invoice), [json!(["inv-1", "synthetic", 21])]);
    assert_eq!(rows(&source, suppliers), [json!(["synthetic"])]);
    for sql in [invoice, suppliers] {
        assert_eq!(rows(&source, sql), rows(&rollback, sql));
    }
    let seed = Connection::open_in_memory().unwrap();
    seed.execute_batch(include_str!(
        "../tests/../examples/embedded-react/release/seed.sql"
    ))
    .unwrap();
    let old_devices = restore(&seed, tmp.path(), "device-seed");
    let devices = "SELECT json_array(node,link,engineer) FROM device ORDER BY node";
    assert_eq!(rows(&seed, devices), rows(&old_devices, devices));
    assert_eq!(
        rows(&seed, devices),
        [json!(["edge-a", "down", "field-tech"])]
    );
    for (prefix, namespace, expected) in [
        (
            "import",
            "fg8invoices",
            vec![("invoice", "inv-1", true), ("supplier", "synthetic", false)],
        ),
        (
            "device-import",
            "fg7devices",
            vec![("device", "edge-a", false)],
        ),
    ] {
        let path = format!("target/{prefix}-{pid}/business.sqlite");
        let db = readonly(Path::new(&path));
        let restored = restore(&db, tmp.path(), prefix);
        let audit = format!(
            "SELECT json_array(tenant,principal,request_id,digest,json(payload)) FROM {namespace}_outbox ORDER BY request_id"
        );
        let events = rows(&db, &audit);
        assert_eq!(events, rows(&restored, &audit));
        assert_eq!(events.len(), expected.len());
        for (entity, id, finalized) in expected {
            let (fields, legacy) = match entity {
                "invoice" => ("c_id,c_supplier,c_total", rows(&rollback, invoice)),
                "supplier" => ("c_id", rows(&rollback, suppliers)),
                "device" => ("c_id,c_link,c_engineer", rows(&old_devices, devices)),
                _ => unreachable!(),
            };
            let sql = format!(
                "SELECT json_array(tenant,principal,c_revision,c_finalized,{fields}) FROM {namespace}_e_{entity} ORDER BY c_id"
            );
            let records = rows(&db, &sql);
            assert_eq!(records, rows(&restored, &sql));
            assert_eq!(records.len(), 1);
            let row = records[0].as_array().unwrap();
            assert_eq!(
                &row[..4],
                &[
                    json!("acme"),
                    json!("alice"),
                    json!(1),
                    json!(i32::from(finalized))
                ]
            );
            assert_eq!(json!(&row[4..]), legacy[0]);
            let change = json!({"schema":1,"changes":[{"entity":entity,"id":id,"delete":false,"previous":null,"finalize":finalized}]});
            assert!(
                events
                    .iter()
                    .any(|e| e[0] == "acme" && e[1] == "alice" && e[4] == change)
            );
        }
    }
    assert_eq!(fs::read(original).unwrap(), before);
}

#[test]
fn sdk_seed_matches_pinned_reader_and_rejects_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("business.sqlite");
    let source = "examples/embedded-react/release/seed.json";
    let run = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_fastgentic"))
            .args(["sdk", "seed", source])
            .arg(&path)
            .output()
            .unwrap()
    };
    let result = run();
    assert!(result.status.success(), "{:?}", result);
    let old = Connection::open_in_memory().unwrap();
    old.execute_batch(include_str!("../examples/embedded-react/release/seed.sql"))
        .unwrap();
    let read = |db: &Connection| {
        let version: i64 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        let row: (String, String, String) = db
            .query_row(
                include_str!("../examples/network/read_node.sql"),
                ["edge-a"],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        (version, row)
    };
    assert_eq!(read(&old), read(&readonly(&path)));
    let before = fs::read(&path).unwrap();
    assert!(!run().status.success());
    assert_eq!(before, fs::read(&path).unwrap());
    let mut seed: Value = serde_json::from_slice(&fs::read(source).unwrap()).unwrap();
    let rows = seed["rows"]["device"].as_array_mut().unwrap();
    rows.push(rows[0].clone());
    let bad = dir.path().join("bad.sqlite");
    let invalid = dir.path().join("duplicate.json");
    fs::write(&invalid, serde_json::to_vec(&seed).unwrap()).unwrap();
    assert!(
        !std::process::Command::new(env!("CARGO_BIN_EXE_fastgentic"))
            .args(["sdk", "seed"])
            .arg(invalid)
            .arg(&bad)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(!bad.exists());
}
