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
