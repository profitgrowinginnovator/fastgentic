//! Independent client for the signed migration candidate. No live business data.
mod signed;
#[allow(dead_code)]
#[path = "../crates/kernel/tests/profile_support/mod.rs"]
mod support;
use fastgentic_kernel::{
    Kernel, Limits,
    artifact::{TrustRoot, digest},
    resources::ResourcePolicy,
};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};
use support::*;

fn snapshot(path: &Path) -> Vec<Vec<Vec<rusqlite::types::Value>>> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    [
        "SELECT * FROM fg8invoices_e_supplier ORDER BY tenant, principal, c_id",
        "SELECT * FROM fg8invoices_e_invoice ORDER BY tenant, principal, c_id",
        "SELECT * FROM fg8invoices_outbox ORDER BY tenant, principal, request_id",
    ]
    .iter()
    .map(|sql| {
        let mut statement = db.prepare(sql).unwrap();
        let columns = statement.column_count();
        statement
            .query_map([], |row| {
                (0..columns)
                    .map(|i| row.get(i))
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
    })
    .collect()
}

fn counts(path: &Path) -> (i64, i64) {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    db.query_row(
        "SELECT (SELECT count(*) FROM fg8invoices_e_invoice),count(*) FROM fg8invoices_outbox",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "requires a signed catalog import, compiler and audited WASI P3 registry"]
async fn signed_intake() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path();
    let pid = env::var("CATALOG_TEST_PID")
        .unwrap()
        .parse::<u32>()
        .unwrap();
    let sql = base.join("sql");
    let state = base.join("state");
    for path in [&sql, &state, &base.join("statements")] {
        fs::create_dir(path).unwrap();
    }
    let path = sql.join("business.sqlite");
    let old = Connection::open_with_flags(
        format!("target/import-{pid}/business.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    old.execute("VACUUM INTO ?1", [path.to_str().unwrap()])
        .unwrap();
    assert_eq!(counts(&path), (1, 2));
    let app: Value =
        serde_json::from_str(include_str!("../examples/invoice/intake-v2.json")).unwrap();
    assert_eq!(
        app["capabilities"]["save"]["config"],
        serde_json::from_str::<Value>(include_str!("../examples/invoice/records.json")).unwrap()
    );
    let registry = PathBuf::from(env::var_os("PC15_REGISTRY").unwrap());
    for row in include_str!("../docs/evidence/pc15/intake-registry.sha256").lines() {
        let (expected, name) = row.split_once("  ").unwrap();
        assert_eq!(
            digest(&fs::read(registry.join(name)).unwrap()),
            expected,
            "{name}"
        );
    }
    let component = signed::compile(base, "examples/invoice/intake-v2.json", &registry);
    let pin = digest(&component);
    println!("invoice intake {pin}");
    let grants = |name: &str| {
        serde_json::from_value::<Vec<String>>(app["capabilities"][name]["permissions"].clone())
            .unwrap()
    };
    let open = async || {
        let limits = Limits {
            memory: 32 << 20,
            fuel: 600_000_000,
            timeout: Duration::from_secs(40),
            ..Limits::default()
        };
        let mut policy = ResourcePolicy::local(limits.memory, limits.calls);
        policy.infrastructure_routes.insert("sql".into());
        let k = Kernel::with_policy(
            [(
                "fixture".into(),
                TrustRoot {
                    key: key().verifying_key(),
                    valid_until_unix_ms: EXP,
                    revoked: false,
                },
            )]
            .into(),
            limits,
            policy,
        )
        .unwrap();
        let (binding, store) = signed::execution_store(&k, &state).await;
        register(&k, "sql", &store, &grants("save"), Some(&sql)).await;
        for name in ["save", "intake"] {
            register_contract(
                &k,
                name,
                format!("invoice.{name}@1"),
                &component,
                &grants(name),
                None,
            )
            .await;
        }
        (k, binding)
    };
    let (mut k, mut binding) = open().await;
    let caller = actor("intake", &grants("intake"));
    let requester = actor("intake", &["deliver:review".into()]);
    let mut reviewer = requester.clone();
    reviewer.actor = "reviewer".into();
    'cases: for (id, choice) in [
        ("declined", "reject"),
        ("accepted", "approve"),
        ("duplicate", "approve"),
    ] {
        let before = snapshot(&path);
        let input =
            json!({"id":"inv-2","supplier":"synthetic","lines":[12000,300,45],"request_id":id});
        k.start_execution(
            &binding,
            &caller,
            id.into(),
            "intake".into(),
            "invoice.intake@1".into(),
            input.to_string(),
            "fixture".into(),
        )
        .await
        .unwrap();
        let drive = || {
            k.drive_step(
                &binding,
                caller.clone(),
                id.into(),
                "worker".into(),
                Default::default(),
            )
        };
        let mut wait = drive().await.unwrap();
        for _ in 0..8 {
            if json!(wait.status) != "runnable" {
                break;
            }
            wait = drive().await.unwrap();
        }
        assert_eq!(json!(wait.status), "waiting", "{wait:?}");
        assert_eq!(wait.application_digest, pin);
        if id == "accepted" {
            // No driver is running. Restore the matching pair before any
            // external decision or save, never replay a completed effect.
            drop(k);
            for file in [&path, &state.join("executions.sqlite")] {
                let backup = file.with_extension("backup");
                let db =
                    Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
                db.execute("VACUUM INTO ?1", [backup.to_str().unwrap()])
                    .unwrap();
                drop(db);
                for suffix in ["-journal", "-wal", "-shm"] {
                    assert!(!Path::new(&format!("{}{suffix}", file.display())).exists());
                }
                fs::rename(file, file.with_extension("offline")).unwrap();
                fs::copy(backup, file).unwrap();
            }
            (k, binding) = open().await;
            let recovered = k.execution_status(&binding, &caller, id).await.unwrap();
            assert_eq!(recovered, wait);
            assert_eq!(snapshot(&path), before);
            println!(
                "Restored both stores at review revision {} with pin {pin}",
                wait.revision
            );
        }
        let drive = || {
            k.drive_step(
                &binding,
                caller.clone(),
                id.into(),
                "worker".into(),
                Default::default(),
            )
        };
        let deliver = |principal, revision| {
            k.deliver_event(
                &binding,
                principal,
                id.into(),
                revision,
                "review".into(),
                id.into(),
                json!({"choice":choice}).to_string(),
            )
        };
        let mut foreign = reviewer.clone();
        foreign.tenant = "other".into();
        assert!(deliver(&foreign, wait.revision).await.is_err());
        assert!(deliver(&caller, wait.revision).await.is_err());
        assert!(deliver(&reviewer, wait.revision + 1).await.is_err());
        // Even a sender with transport permission cannot approve their own work.
        let original_revision = wait.revision;
        k.deliver_event(
            &binding,
            &requester,
            id.into(),
            original_revision,
            "review".into(),
            format!("self-{id}"),
            json!({"choice":"approve"}).to_string(),
        )
        .await
        .unwrap();
        wait = drive().await.unwrap();
        assert_eq!(json!(wait.status), "waiting");
        assert!(wait.revision > original_revision);
        assert!(deliver(&reviewer, original_revision).await.is_err());
        assert_eq!(
            counts(&path),
            if id == "duplicate" { (2, 3) } else { (1, 2) }
        );
        assert_eq!(snapshot(&path), before);
        deliver(&reviewer, wait.revision).await.unwrap();
        let mut done = drive().await.unwrap();
        for _ in 0..8 {
            if done.status.terminal() {
                break;
            }
            match drive().await {
                Err(fastgentic_kernel::contracts::ErrorCode::Conflict) if id == "duplicate" => {
                    assert_eq!(counts(&path), (2, 3));
                    assert_eq!(snapshot(&path), before);
                    println!("Duplicate refused without a new row or event");
                    continue 'cases;
                }
                result => done = result.unwrap(),
            }
        }
        assert_ne!(id, "duplicate", "Expected a conflict from the signed save");
        println!("{id} {:?}", done.status);
        assert_eq!(done.application_digest, pin);
        if id == "accepted" {
            assert_eq!(json!(done.status), "completed", "{done:?}");
            assert_eq!(
                serde_json::from_str::<Value>(&done.output_json.unwrap()).unwrap(),
                json!({"id":"inv-2","total":12345,"saved":true})
            );
        } else {
            assert_eq!(snapshot(&path), before);
            assert_eq!(json!(done.status), "failed", "{done:?}");
        }
        assert_eq!(
            counts(&path),
            if id == "declined" { (1, 2) } else { (2, 3) }
        );
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert!(db.prepare("SELECT 1 FROM fg8invoices_e_invoice WHERE tenant='acme' AND principal='alice' AND c_id='inv-2' AND c_supplier='synthetic' AND c_total=12345 AND c_finalized=1 AND c_revision=1").unwrap().exists([]).unwrap());
}
