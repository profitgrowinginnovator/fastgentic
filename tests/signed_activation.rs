//! Admission and restart through the real workforce guest.
#[allow(dead_code)]
#[path = "../crates/kernel/tests/profile_support/mod.rs"]
mod support;
use fastgentic_kernel::{Kernel, artifact::digest};
use serde_json::{Value, json};
use std::fs;
use support::*;
async fn worker(k: &Kernel, person: &str, scopes: &[String], request: Value) -> Value {
    let mut p = actor("workforce", scopes);
    p.actor = person.into();
    let submit = |id: &str| {
        k.invoke(
            p.clone(),
            "workforce".into(),
            contract("workforce"),
            id.to_owned(),
            serde_json::to_vec(&request).unwrap(),
            Default::default(),
        )
    };
    value(
        submit(&format!(
            "{person}-{}",
            &digest(&serde_json::to_vec(&request).unwrap())[..16]
        ))
        .await,
    )
}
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
    for (source, policy_hash, field) in [
        (
            include_str!("../crates/compiler/tests/work/sale.json"),
            "e64abdcef5bd93c66f2538c452ff5285e801b05c6ddf4601bbe20a948bcc5510",
            "price",
        ),
        (
            include_str!("../crates/compiler/tests/work/discount.json"),
            "dddfb7b469c62a9e50ef3d1c49e3140c8d472bef2d79a5982ec70dac67e872db",
            "percentage",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let policy = &serde_json::from_str::<Value>(source).unwrap()["capabilities"]["review"]["config"]
            ["steps"][0]["policy"];
        let mut instruction = json!({"controller":"operator","subject":"record","release":digest(&bytes),"expires_ms":EXP,
            "workers":[{"actor":"analyst","firm":"office","policy":policy_hash}]});
        instruction.sort_all_objects();
        let pin = digest(&serde_json::to_vec(&json!(["acme", instruction])).unwrap());
        let mut directory = json!({"activation":instruction,"workers":[{"actor":"analyst","firm":"office","capacity":1,"roles":[],"qualifications":[],"clearance":["record"]}],
            "evidence":[{"subject":"record","title":"Summary","preview":"Verified version","source":{"original":digest(b"fixture original"),"extraction":digest(b"fixture extraction")}}]});
        directory.sort_all_objects();
        let scopes = |s: String| vec!["fs:workforce".to_string(), s];
        let init = scopes(format!(
            "workforce:initialize:{}",
            digest(&serde_json::to_vec(&directory).unwrap())
        ));
        let control = scopes(format!("workforce:activate:{pin}"));
        let start = scopes(format!("workforce:start:{policy_hash}"));
        let k = kernel();
        register(
            &k,
            "workforce",
            &bytes,
            &[init.clone(), control.clone(), start.clone()].concat(),
            Some(dir.path()),
        )
        .await;
        worker(
            &k,
            "directory",
            &init,
            json!({"work":"initialize","directory":directory}),
        )
        .await;
        worker(
            &k,
            "operator",
            &control,
            json!({"work":"activation","instruction":instruction,"expected":0,"active":true}),
        )
        .await;
        let item=worker(&k,"requester",&start,json!({"work":"start","step":0,"policy":policy,"proposal":{"subject":"record","document":digest(b"Verified version"),"effect":"a".repeat(64),"facts":{(field):15}}})).await;
        drop(k);
        let ticket = json!({"task":item["task"],"revision":item["revision"],"binding":item["binding"],"request":"first","generation":1,"original":digest(b"fixture original"),"extraction":digest(b"fixture extraction")});
        let auth = digest(
            &serde_json::to_vec(&json!([
                "advice-v1",
                "acme",
                "analyst",
                pin,
                1,
                item["task"],
                item["revision"],
                item["binding"],
                ticket["original"],
                ticket["extraction"],
                "first"
            ]))
            .unwrap(),
        );
        let mut grants = scopes(format!("workforce:observe:{pin}"));
        grants.push(format!("workforce:reserve:{auth}"));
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
