//! Admission and restart through the real workforce guest.
#[allow(dead_code)]
#[path = "../crates/kernel/tests/profile_support/mod.rs"]
mod support;
use fastgentic_kernel::{Kernel, artifact::digest};
use serde_json::{Value, json};
use std::fs;
use support::*;
#[path = "support/advice.rs"]
mod advice;
use advice::worker;
#[tokio::test]
#[ignore = "requires WORK_BUILD with the WASI P3 workforce component"]
async fn signed_case_activation_restart() {
    let bytes = fs::read(
        std::path::PathBuf::from(std::env::var_os("WORK_BUILD").unwrap())
            .join("wasm32-wasip3/release/sqlite-provider.wasm"),
    )
    .unwrap();
    println!("workforce {}", digest(&bytes));
    for (name, definition) in [
        (
            "sale",
            include_str!("../crates/compiler/tests/work/sale.json"),
        ),
        (
            "discount",
            include_str!("../crates/compiler/tests/work/discount.json"),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        fs::create_dir(base.join("people")).unwrap();
        let definition: Value = serde_json::from_str(definition).unwrap();
        // Test-only observation policies. No human decision rights.
        let pin_for = |firm: &str| {
            digest(&serde_json::to_vec(&json!({"firm":firm,"observe":definition["capabilities"]["review"]["config"]["steps"][0]["policy"]})).unwrap())
        };
        let policy = pin_for("office");
        let peer = pin_for("other");
        let mut workers = vec![json!({"actor":"bob","firm":"office","policy":policy})];
        if name == "sale" {
            workers.push(json!({"actor":"carol","firm":"other","policy":peer}));
        }
        let mut instruction = json!({"controller":"operator","subject":"record","release":digest(&bytes),"expires_ms":EXP,"workers":workers});
        // Match the guest canonical JSON even when the CLI enables preserve_order.
        instruction.sort_all_objects();
        let pin = digest(&serde_json::to_vec(&json!(["acme", instruction])).unwrap());
        let control = vec![
            "fs:workforce".to_owned(),
            format!("workforce:activate:{pin}"),
        ];
        let observe = vec![
            "fs:workforce".to_owned(),
            format!("workforce:observe:{pin}"),
        ];
        let mut directory = json!({"activation":instruction,"workers":workers.iter().map(|w|json!({"actor":w["actor"],"firm":w["firm"],"roles":[],"qualifications":[],"capacity":1,"clearance":["record"]})).collect::<Vec<_>>(),"evidence":[]});
        directory.sort_all_objects();
        let init = vec![
            "fs:workforce".to_owned(),
            format!(
                "workforce:initialize:{}",
                digest(&serde_json::to_vec(&directory).unwrap())
            ),
        ];
        let setup = || async {
            let k = kernel();
            register(
                &k,
                "workforce",
                &bytes,
                &[control.clone(), observe.clone(), init.clone()].concat(),
                Some(&base.join("people")),
            )
            .await;
            k
        };
        let change = |expected, active| json!({"work":"activation","instruction":instruction,"expected":expected,"active":active});
        let check = |generation| json!({"work":"check_activation","instruction":instruction,"generation":generation});
        let k = setup().await;
        worker(
            &k,
            "directory",
            &init,
            json!({"work":"initialize","directory":directory}),
        )
        .await;
        let mut screen = json!({"work":"screen","queues":["@authorized"],"history":false,"page":0});
        let view = worker(&k, "operator", &control, screen.clone()).await;
        assert_eq!(view["actions"][0]["label"], "Start automation");
        screen["submit"] = json!({"reference":view["actions"][0]["reference"]});
        let start = |execution: &str| {
            let mut principal = actor("workforce", &control);
            principal.actor = "operator".into();
            k.invoke(
                principal,
                "workforce".into(),
                contract("workforce"),
                execution.to_owned(),
                serde_json::to_vec(&screen).unwrap(),
                Default::default(),
            )
        };
        use fastgentic_kernel::contracts::{ErrorCode, StepResult};
        let result = tokio::join!(start("launch-a"), start("launch-b"));
        match result {
            (ok @ StepResult::Completed(_), StepResult::Failed(error))
            | (StepResult::Failed(error), ok @ StepResult::Completed(_)) => {
                assert_eq!(error.code, ErrorCode::Conflict);
                assert_eq!(value(ok)["actions"][0]["label"], "Pause automation");
            }
            pair => panic!("expected one successful launch: {pair:?}"),
        }
        drop(k);
        let k = setup().await;
        assert_eq!(
            worker(&k, "bob", &observe, check(1)).await["policy"],
            policy
        );
        if name == "sale" {
            assert_eq!(
                worker(&k, "carol", &observe, check(1)).await["policy"],
                peer
            );
        }
        assert_eq!(
            worker(&k, "operator", &control, change(1, false)).await["generation"],
            2
        );
        drop(k);
        let k = setup().await;
        let mut service = actor("workforce", &observe);
        service.actor = "bob".into();
        let refused = k
            .invoke(
                service,
                "workforce".into(),
                contract("workforce"),
                "paused".into(),
                serde_json::to_vec(&check(1)).unwrap(),
                Default::default(),
            )
            .await;
        assert!(
            matches!(refused,fastgentic_kernel::contracts::StepResult::Failed(error) if error.code==fastgentic_kernel::contracts::ErrorCode::Denied)
        );
        assert_eq!(
            worker(&k, "operator", &control, change(2, true)).await["generation"],
            3
        );
        assert_eq!(
            worker(&k, "bob", &observe, check(3)).await["policy"],
            policy
        );
    }
}

// The worker signs no documents. These fixture grants represent a prior,
// independent verification of the exact ticket, never live document access.
#[tokio::test]
#[ignore = "requires WORK_BUILD with the WASI P3 workforce component"]
async fn signed_advice_reservation_restart() {
    use fastgentic_kernel::contracts::{ErrorCode, StepResult};
    let bytes = fs::read(
        std::path::PathBuf::from(std::env::var_os("WORK_BUILD").unwrap())
            .join("wasm32-wasip3/release/sqlite-provider.wasm"),
    )
    .unwrap();
    println!("workforce {}", digest(&bytes));
    for case in advice::CASES {
        let (dir, instruction, ticket, grants) = advice::admission(&bytes, case).await;
        let setup = || async {
            let k = kernel();
            register(&k, "workforce", &bytes, &grants, Some(dir.path())).await;
            k
        };
        let submit = |execution: &str, action: Value| {
            let mut p = actor("workforce", &grants);
            p.actor = "analyst".into();
            let body = serde_json::to_vec(
                &json!({"work":"advice","instruction":instruction,"ticket":ticket,"action":action}),
            )
            .unwrap();
            (p, execution.to_string(), body)
        };
        let send = async |k: &Kernel, execution: &str, action: Value| {
            let (p, id, body) = submit(execution, action);
            k.invoke(
                p,
                "workforce".into(),
                contract("workforce"),
                id,
                body,
                Default::default(),
            )
            .await
        };
        let k = setup().await;
        let reserve = json!({"op":"reserve"});
        let first = value(send(&k, "one", reserve.clone()).await);
        assert_eq!(first["status"], "reserved");
        drop(k);
        let k = setup().await;
        assert!(
            matches!(send(&k,"two",reserve.clone()).await,StepResult::Failed(e) if e.code==ErrorCode::Conflict)
        );
        let pending = value(send(&k, "one", reserve.clone()).await);
        assert_eq!(pending["reservation"], first["reservation"]);
        assert_eq!(pending["status"], "pending");
        assert_eq!(
            value(send(&k, "one", json!({"op":"refer"})).await)["status"],
            "closed"
        );
        assert_eq!(value(send(&k, "one", reserve).await)["status"], "closed");
    }
}

#[allow(dead_code)]
mod signed;
#[tokio::test]
#[ignore = "requires REGISTRY, WORK_BUILD and the local P3 compiler"]
async fn signed_ticket_projection() {
    use std::{env, path::PathBuf};
    let build = PathBuf::from(env::var_os("WORK_BUILD").unwrap()).join("wasm32-wasip3/release");
    let source = PathBuf::from(env::var_os("REGISTRY").unwrap());
    let guest = fs::read(build.join("sqlite-provider.wasm")).unwrap();
    assert_eq!(
        digest(&guest),
        "2d402f95681e78a4238a1a478217be734814a5becbe0a3a4fd51f9c4628e2f68"
    );
    let root = tempfile::tempdir().unwrap();
    let registry = root.path().join("registry");
    fs::create_dir(&registry).unwrap();
    for name in [
        "router.json",
        "capability-router.wasm",
        "flow.extension.json",
    ] {
        let data = fs::read(source.join(name)).unwrap();
        assert!(
            include_str!("../crates/events/tests/schedules/current.sha256")
                .lines()
                .any(|l| l == format!("{}  {name}", digest(&data)))
        );
        fs::write(registry.join(name), data).unwrap();
    }
    let path = registry.join("flow.extension.json");
    let mut ext: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for (kind, pin) in [
        (
            "runtime",
            "0398a8af89790dbba46186a707e8654f98ec8ba50b5f1feb3bcf8218ce4f6e99",
        ),
        (
            "lowering",
            "667531e22de0e2a79619f4e83a7fffeffa6b697eeb5fac560220610308bbafcc",
        ),
    ] {
        let name = ext[kind]["path"].as_str().unwrap();
        let data = fs::read(build.join(name)).unwrap();
        assert_eq!(digest(&data), pin);
        fs::write(registry.join(name), data).unwrap();
        ext[kind]["sha256"] = json!(pin);
    }
    let (dir, instruction, ticket, _) = advice::admission(&guest, advice::CASES[0]).await;
    let pin = digest(&serde_json::to_vec(&json!(["acme", instruction])).unwrap());
    let event = digest(
        &serde_json::to_vec(&json!([
            "prepare-v1",
            "acme",
            "analyst",
            pin,
            1,
            ticket["task"],
            ticket["revision"],
            "first"
        ]))
        .unwrap(),
    );
    let grants = vec![
        "fs:workforce".to_owned(),
        format!("workforce:observe:{pin}"),
        format!("workforce:prepare:{event}"),
    ];
    let mut flow_grants = grants.clone();
    flow_grants.push("invoke:workforce".into());
    flow_grants.sort();
    ext["permissions"] = json!(flow_grants);
    fs::write(path, serde_json::to_vec(&ext).unwrap()).unwrap();
    let app = json!({"schema_version":"1.0","application_id":"admission","version":"1.0.0","exports":{"prepare":{}},
      "capabilities":{"prepare":{"kind":"fastgentic.flow@1","permissions":flow_grants,"config":{
        "fields":{"task":"text","revision":"integer","binding":"text","original":"text","extraction":"text"},
        "inputs":["task","revision"],
        "steps":[{"op":"call","target":"workforce","contract":"local.workforce@1","input":{},
        "request":{"work":"prepare_advice","instruction":instruction,"generation":1,"request":"first",
        "task":{"$field":"task"},"revision":{"$field":"revision"}},
        "output":{"/ticket/binding":"binding","/ticket/original":"original","/ticket/extraction":"extraction"}}],
        "outputs":{"binding":"binding","original":"original","extraction":"extraction"}}}}});
    let file = root.path().join("application.json");
    fs::write(&file, serde_json::to_vec(&app).unwrap()).unwrap();
    let wasm = signed::compile(root.path(), file.to_str().unwrap(), &registry);
    println!("signed flow {}", digest(&wasm));
    let k = kernel();
    register(&k, "workforce", &guest, &grants, Some(dir.path())).await;
    register_contract(
        &k,
        "prepare",
        "admission.prepare@1".into(),
        &wasm,
        &flow_grants,
        None,
    )
    .await;
    let mut principal = actor("prepare", &flow_grants);
    principal.actor = "analyst".into();
    let state = root.path().join("state");
    fs::create_dir(&state).unwrap();
    let (binding, _) = signed::execution_store(&k, &state).await;
    let input = json!({"task":ticket["task"],"revision":ticket["revision"]});
    let id = "prepare-first";
    k.start_execution(
        &binding,
        &principal,
        id.into(),
        "prepare".into(),
        "admission.prepare@1".into(),
        input.to_string(),
        "fixture".into(),
    )
    .await
    .unwrap();
    let receipt = k
        .drive_step(
            &binding,
            principal,
            id.into(),
            "worker".into(),
            Default::default(),
        )
        .await
        .unwrap();
    assert_eq!(json!(receipt.status), "completed", "{receipt:?}");
    let result: Value = serde_json::from_str(receipt.output_json.as_deref().unwrap()).unwrap();
    assert_eq!(
        result,
        json!({"binding":ticket["binding"],"original":ticket["original"],"extraction":ticket["extraction"]})
    );
}
