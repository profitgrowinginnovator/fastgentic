//! Replay synthetic waiting parents into a dedicated shared test store and check
//! their signed outcomes without driving any steps in the verification process.
#[allow(dead_code)]
mod signed;
#[allow(dead_code)]
#[path = "../crates/kernel/tests/profile_support/mod.rs"]
mod support;
use fastgentic_kernel::artifact::digest;
use serde_json::{Value, json};
use std::{env, fs, path::PathBuf};
use support::*;

const PARENTS: [(&str, &str, &str, &str); 2] = [
    (
        "invoice",
        "approve",
        "5f7ccaf11ffc6d7e586fa77eb5042eba7b6fcf83962d141b33edd5b1b82416b6",
        "65309e2f9c83ceaa0777b21cdae1d248aa695ca4e9d17edca03e00e288264180",
    ),
    (
        "onboarding",
        "reject",
        "ebd017c98147a6b0b56404fc802af05ae3045baf26d9110e6bf5285366902281",
        "f91523258274a359276f885b157e599bc8d8e9e883c0404f01701f93eaff69f6",
    ),
];

#[tokio::test]
#[ignore = "requires a fresh signed browser_queue_fixture"]
async fn prepare_shared_inbox() {
    exercise(false).await;
}

#[tokio::test]
#[ignore = "requires a stopped shared inbox after the browser test"]
async fn verify_shared_inbox() {
    exercise(true).await;
}

async fn exercise(verify: bool) {
    let root = PathBuf::from(env::var_os("BROWSER_QUEUE_FIXTURE").unwrap());
    let state = root.join("state");
    if verify {
        assert!(state.join("executions.sqlite").is_file());
    } else {
        fs::create_dir(&state).unwrap();
    }
    for (id, choice, pin, policy) in PARENTS {
        let base = root.join(id);
        let wasm = fs::read(base.join("app/application.wasm")).unwrap();
        assert_eq!(digest(&wasm), pin);
        let grants = [
            "fs:workforce".into(),
            format!("workforce:start:{policy}"),
            "invoke:workforce".into(),
        ];
        let k = kernel();
        let (binding, _) = signed::execution_store(&k, &state).await;
        register(&k, "review", &wasm, &grants, None).await;
        let parent = actor("review", &grants);
        if verify {
            let result = k
                .authorized_execution_state(&binding, &parent, id)
                .await
                .unwrap();
            assert_eq!(result.application_digest, pin);
            assert_eq!(json!(result.status), "completed");
            let value: Value = serde_json::from_str(&result.output_json.unwrap()).unwrap();
            assert_eq!(value["decision"], choice);
            assert_eq!(value["released"], choice == "approve");
            println!("{id} {pin} {choice}");
            continue;
        }
        // Recover only the fixture's signed, waiting input. The workforce provider
        // accepts a repeated start only for the same requester, policy and proposal.
        let old = base.join("state");
        assert!(old.join("executions.sqlite").is_file());
        let source = kernel();
        let (original, _) = signed::execution_store(&source, &old).await;
        register(&source, "review", &wasm, &grants, None).await;
        let previous = source
            .authorized_execution_state(&original, &parent, id)
            .await
            .unwrap();
        assert_eq!(previous.application_digest, pin);
        assert_eq!(json!(previous.status), "waiting");
        let initial = k
            .start_execution(
                &binding,
                &parent,
                id.into(),
                "review".into(),
                contract("review"),
                previous.input_json,
                previous.policy_ref,
            )
            .await
            .unwrap();
        assert_eq!(initial.application_digest, pin);
        assert_eq!(json!(initial.status), "runnable");
        // Deliberately abandon one claimed execution. The new host must
        // recover the expired lease and leave the other parent independent.
        if id == "invoice" {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64;
            let claim=serde_json::from_value(json!({"op":"claim","id":id,"revision":initial.revision,"owner":"interrupted","now":now,"lease_ms":30000})).unwrap();
            k.store_request(&binding, &claim).await.unwrap();
            let held = k.execution_status(&binding, &parent, id).await.unwrap();
            assert_eq!(json!(held.status), "running");
            assert!(matches!(
                k.drive_step_at_revision(
                    &binding,
                    parent.clone(),
                    id.into(),
                    "competing".into(),
                    Default::default(),
                    Some(held.revision)
                )
                .await,
                Err(fastgentic_kernel::contracts::ErrorCode::Conflict)
            ));
            assert_eq!(
                k.execution_status(&binding, &parent, id).await.unwrap(),
                held
            );
        }
        println!("{id} {pin} ready for recovery");
    }
}

// Synthetic scale fixture only. Copy the signed examples' task shapes and
// directory, never the live database, into a disposable provider mount.
#[tokio::test]
#[ignore = "requires completed signed browser_queue_fixture and audited P3 guest"]
async fn signed_queue_pages() {
    use rusqlite::{Connection, OpenFlags, params};
    let root = PathBuf::from(env::var_os("BROWSER_QUEUE_FIXTURE").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workforce.db");
    let source = Connection::open_with_flags(
        root.join("people/workforce.db"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    source
        .execute("VACUUM INTO ?1", [path.to_str().unwrap()])
        .unwrap();
    drop(source);
    {
        let mut db = Connection::open(&path).unwrap();
        let tx = db.transaction().unwrap();
        let due = 4102444800000_i64;
        for n in 0..1005 {
            let name = format!("case{n:04}");
            let queue = PARENTS[n % 2].0;
            let who = if n == 1003 { "dani" } else { "alice" };
            if n != 1004 {
                tx.execute("INSERT INTO clearance VALUES ('acme','dani',?1)", [&name])
                    .unwrap();
            }
            assert_eq!(tx.execute("INSERT INTO work_item SELECT tenant,?1,queue,?2,1,NULL,?3,?3+60000,0,
              json_set(state,'$.task',?1,'$.requester',?2,'$.revision',1,'$.owner',NULL,'$.votes',json('[]'),'$.due',?3,'$.expiry',?3+60000,'$.escalated',json('false'),'$.outcome',NULL,'$.proposal.subject',?1)
              FROM work_item WHERE tenant='acme' AND queue=?4 AND terminal=1",params![name,who,due,queue]).unwrap(),1);
        }
        tx.commit().unwrap();
    }
    let wasm = fs::read("target/pc15-guests/wasm32-wasip3/release/sqlite-provider.wasm").unwrap();
    assert_eq!(
        digest(&wasm),
        "36f39a2468fb0df78d5f1ee52169540003496984813c911f27c47461f95b41bb"
    );
    use fastgentic_kernel::{Kernel, Limits, artifact::TrustRoot, resources::ResourcePolicy};
    let limits = Limits {
        timeout: std::time::Duration::from_secs(60),
        memory: 8 << 20,
        fuel: 200_000_000,
        ..Limits::default()
    };
    let mut policy = ResourcePolicy::local(limits.memory, limits.calls);
    policy.infrastructure_routes.insert("workforce".into());
    let k = Kernel::with_infrastructure_fuel(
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
        serde_json::from_str(include_str!("../sdk/tests/team-limits.json")).unwrap(),
    )
    .unwrap();
    let grants = [
        "fs:workforce".into(),
        "workforce:review:invoice".into(),
        "workforce:review:onboarding".into(),
    ];
    register(&k, "workforce", &wasm, &grants, Some(dir.path())).await;
    let mut reviewer = actor("workforce", &grants);
    reviewer.actor = "dani".into();
    let mut submit = Value::Null;
    let forward = (0usize..=125).map(|page| {
        (
            page.saturating_sub(1),
            page,
            if page == 125 {
                "Previous page"
            } else {
                "Next page"
            },
        )
    });
    for (index, expected, button) in forward.chain([(125, 124, "")]) {
        let mut request =
            json!({"work":"screen","queues":["invoice","onboarding"],"history":false,"page":index});
        if !submit.is_null() {
            request["submit"] = submit;
        }
        let started = std::time::Instant::now();
        let result = value(
            k.invoke(
                reviewer.clone(),
                "workforce".into(),
                contract("workforce"),
                format!("read-{index}-{expected}"),
                serde_json::to_vec(&request).unwrap(),
                Default::default(),
            )
            .await,
        );
        println!("page {expected} {:?}", started.elapsed());
        assert_eq!(result["page"]["page"], expected);
        let elements = result["spec"]["elements"].as_object().unwrap();
        let mut names = elements
            .values()
            .filter(|v| v["type"] == "Card")
            .map(|v| v["props"]["title"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        names.sort();
        assert_eq!(
            names,
            (expected * 8..(expected * 8 + 8).min(1003))
                .map(|i| format!("case{i:04}"))
                .collect::<Vec<_>>()
        );
        assert!(
            elements
                .values()
                .any(|v| v["props"]["label"] == "Open" && v["props"]["value"] == "1003")
        );
        let actions = result["actions"].as_array().unwrap();
        let find = |label: &str| actions.iter().find(|a| a["label"] == label);
        assert_eq!(find("Next page").is_some(), expected < 125);
        assert_eq!(find("Previous page").is_some(), expected > 0);
        submit = if button.is_empty() {
            Value::Null
        } else {
            json!({"reference":find(button).unwrap()["reference"]})
        };
    }
}
