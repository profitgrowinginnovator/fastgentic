//! Test-only client of the signed warehouse application and durable kernel.
mod signed;
#[allow(dead_code)]
#[path = "../crates/kernel/tests/profile_support/mod.rs"]
mod support;
use fastgentic_kernel::artifact::digest;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::{env, fs, path::PathBuf};
use support::*;

#[tokio::test]
#[ignore = "requires compiler, installed registry and audited WASI P3 provider"]
async fn signed_parallel() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let source = PathBuf::from(env::var_os("REGISTRY").unwrap());
    let registry = root.join("registry");
    fs::create_dir(&registry).unwrap();
    let app: Value =
        serde_json::from_str(include_str!("../examples/parallel/application.json")).unwrap();
    let grants = |name: &str| {
        serde_json::from_value::<Vec<String>>(app["capabilities"][name]["permissions"].clone())
            .unwrap()
    };
    let approved = [
        "delegate:pack",
        "delegate:stock",
        "invoke:pack",
        "invoke:stock",
    ];
    assert_eq!(grants("inspection"), approved);
    for file in [
        "router.json",
        "capability-router.wasm",
        "parallel.extension.json",
        "parallel-runtime.wasm",
        "flow.extension.json",
        "flow-runtime.wasm",
        "validate-records.wasm",
    ] {
        let mut bytes = fs::read(source.join(file)).unwrap();
        let expected = format!("{}  ./registry/{file}", digest(&bytes));
        assert!(
            include_str!("../docs/evidence/pc14/portable-inputs.sha256")
                .lines()
                .any(|l| l == expected),
            "{file}"
        );
        if file.ends_with(".extension.json") {
            let mut ext: Value = serde_json::from_slice(&bytes).unwrap();
            ext["permissions"] = if file.starts_with("parallel") {
                json!(approved)
            } else {
                json!([])
            };
            bytes = serde_json::to_vec(&ext).unwrap();
        }
        fs::write(registry.join(file), bytes).unwrap();
    }
    let wasm = signed::compile(root, "examples/parallel/application.json", &registry);
    println!("warehouse {}", digest(&wasm));
    let k = kernel();
    for name in ["inspection", "pack", "stock"] {
        register_contract(
            &k,
            name,
            format!("warehouse.{name}@1"),
            &wasm,
            &grants(name),
            None,
        )
        .await;
    }
    let state = root.join("state");
    fs::create_dir(&state).unwrap();
    let (binding, _) = signed::execution_store(&k, &state).await;
    let mut user = actor("inspection", &grants("inspection"));
    user.scopes.insert("cancel:inspection".into());
    let children = |parent: &str| {
        let db = Connection::open_with_flags(
            state.join("executions.sqlite"),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        db.prepare("SELECT id,status,json_extract(record,'$.route') AS route FROM executions WHERE parent=? ORDER BY route").unwrap().query_map([parent],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).unwrap().collect::<Result<Vec<_>,_>>().unwrap()
    };
    let drive = |id: String| {
        k.drive_step(
            &binding,
            user.clone(),
            id,
            "worker".into(),
            Default::default(),
        )
    };
    for (id, input) in [
        ("missing", json!({})),
        ("join", json!({"quantity":3})),
        ("cancel", json!({"quantity":1})),
    ] {
        k.start_execution(
            &binding,
            &user,
            id.into(),
            "inspection".into(),
            "warehouse.inspection@1".into(),
            input.to_string(),
            "fixture".into(),
        )
        .await
        .unwrap();
        let first = drive(id.into()).await.unwrap();
        let pending = children(id);
        if id == "missing" {
            assert_eq!(json!(first.status), "failed");
            assert!(pending.is_empty());
            continue;
        }
        assert_eq!(json!(first.status), "waiting", "{first:?}");
        let routes: Vec<_> = pending.iter().map(|(_, _, route)| route.as_str()).collect();
        assert_eq!(routes, ["pack", "stock"]);
        let branches = app["capabilities"]["inspection"]["config"]["branches"]
            .as_array()
            .unwrap();
        assert!(
            routes
                .into_iter()
                .eq(branches.iter().rev().map(|b| b["target"].as_str().unwrap()))
        );
        if id == "cancel" {
            let cancelled = k
                .cancel_execution(&binding, &user, id.into(), first.revision)
                .await
                .unwrap();
            assert_eq!(json!(cancelled.status), "cancelled");
            assert_eq!(
                children(id)
                    .iter()
                    .filter(|(_, s, _)| s == "Cancelled")
                    .count(),
                2
            );
            continue;
        }
        for key in pending
            .into_iter()
            .map(|(key, _, _)| key)
            .chain([id.to_owned()])
        {
            let mut done = drive(key.clone()).await.unwrap();
            for _ in 0..8 {
                if done.status.terminal() {
                    break;
                }
                done = drive(key.clone()).await.unwrap();
            }
            assert_eq!(json!(done.status), "completed", "{done:?}");
            if key == id {
                assert_eq!(
                    serde_json::from_str::<Value>(&done.output_json.unwrap()).unwrap(),
                    json!({"results":{"pack":{"total":6},"stock":{"total":6}}})
                );
            }
        }
    }
}
