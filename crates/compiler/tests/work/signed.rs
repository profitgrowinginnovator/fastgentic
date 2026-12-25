use super::*;
use fastgentic_kernel::Principal;
use fastgentic_records::work::Policy;
fn directory(base: &Path, policy: &Policy, subject: &str, filename: &str, preview: &str) {
    let dir = base.join("people");
    fs::create_dir_all(&dir).unwrap();
    let sql = format!(
        "{}\nINSERT OR IGNORE INTO worker VALUES('acme','bob','office',2,1),('acme','carol','office',2,1),('acme','dani','office',2,1),('acme','erin','office',2,1),('acme','fran','office',2,1);
 INSERT OR IGNORE INTO qualification SELECT tenant,actor,'GB','{}' FROM worker;
 INSERT OR IGNORE INTO worker_role SELECT tenant,actor,'{}' FROM worker;
 INSERT OR IGNORE INTO clearance SELECT tenant,actor,'{subject}' FROM worker;
 INSERT INTO work_evidence VALUES('acme','{subject}','{}','{filename}','{preview}',1);",
        include_str!("../../../../components/providers/sqlite/workforce/schema.sql"),
        policy.skill,
        policy.role,
        digest(preview.as_bytes())
    );
    assert!(
        Command::new("sqlite3")
            .arg(dir.join("workforce.db"))
            .arg(format!("PRAGMA foreign_keys=ON;{sql}"))
            .status()
            .unwrap()
            .success()
    );
}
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
    if request.get("submit").is_none() {
        return value(submit("read").await);
    }
    use fastgentic_kernel::contracts::StepResult;
    // Separate invocations through the same registered, file-owning route.
    let (left, right) = tokio::join!(submit("first"), submit("second"));
    match (left, right) {
        (ok @ StepResult::Completed(_), StepResult::Failed(_))
        | (StepResult::Failed(_), ok @ StepResult::Completed(_)) => value(ok),
        pair => panic!("expected exactly one accepted action: {pair:?}"),
    }
}
async fn drive_work(k: &Kernel, b: &ExecutionStoreBinding, p: &Principal, id: &str) -> Execution {
    for _ in 0..8 {
        let e = k
            .drive_step(b, p.clone(), id.into(), "driver".into(), Default::default())
            .await
            .unwrap();
        if e.status != Status::Runnable {
            return e;
        }
    }
    panic!("flow did not settle")
}
async fn wake(k: &Kernel, b: &ExecutionStoreBinding, e: &Execution, p: &Principal) -> Execution {
    let mut sender = actor("review", &["deliver:review".into()]);
    sender.actor = "not_a_reviewer".into();
    k.deliver_event(
        b,
        &sender,
        e.id.clone(),
        e.revision,
        "review".into(),
        format!("wake-{}", e.revision),
        json!({"choice":"approve"}).to_string(),
    )
    .await
    .unwrap();
    drive_work(k, b, p, &e.id).await
}
#[tokio::test]
#[ignore = "requires P3 work guests, compiler tools, SQLite CLI and pinned router"]
async fn signed_work() {
    exercise(
        &[
            ("sale", include_str!("sale.json")),
            ("discount", include_str!("discount.json")),
        ],
        false,
        None,
    )
    .await;
}
#[tokio::test]
#[ignore = "requires pinned installed router, P3 release guests, compiler tools and SQLite CLI"]
async fn signed_review_queues() {
    review_cases(None).await;
}

// Test-only provisioning. The signed flows create the actual pending tasks.
#[tokio::test]
#[ignore = "requires an unused private test directory and the signed queue prerequisites"]
async fn browser_queue_fixture() {
    let root = std::path::PathBuf::from(env::var_os("BROWSER_QUEUE_FIXTURE").unwrap());
    fs::create_dir(&root).unwrap();
    review_cases(Some(&root)).await;
}
// A separate kernel process must consume the browser's actual decisions after restart.
#[tokio::test]
#[ignore = "requires the completed browser queue fixture"]
async fn resume_browser_queue() {
    let root = PathBuf::from(env::var_os("BROWSER_QUEUE_FIXTURE").unwrap());
    let provider = fs::read(root_dir_provider()).unwrap();
    assert_eq!(
        digest(&provider),
        "36f39a2468fb0df78d5f1ee52169540003496984813c911f27c47461f95b41bb"
    );
    for (id, decision) in [("invoice", "approve"), ("onboarding", "reject")] {
        let base = root.join(id);
        let definition = fs::read(base.join("app.json")).unwrap();
        let source: Value = serde_json::from_slice(&definition).unwrap();
        let grants: Vec<String> =
            serde_json::from_value(source["capabilities"]["review"]["permissions"].clone())
                .unwrap();
        let product = Product {
            component: fs::read(base.join("app/application.wasm")).unwrap(),
            definition,
            lock: serde_json::from_slice(
                &fs::read(base.join("app/application.lock.json")).unwrap(),
            )
            .unwrap(),
            capability: "review".into(),
            permissions: grants.iter().cloned().collect(),
        };
        let (k, b) = boot_using(&base, &provider).await;
        register(
            &k,
            "workforce",
            &provider,
            &grants,
            Some(&root.join("people")),
        )
        .await;
        install(&k, "review", &product).await;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        k.store_request(&b, &Request::WakeTimers { now })
            .await
            .unwrap();
        let result = drive_work(&k, &b, &actor("review", &grants), id).await;
        assert_eq!(result.application_digest, digest(&product.component));
        let response = output(result);
        assert_eq!(response["decision"], decision);
        assert_eq!(response["released"], decision == "approve");
        println!("{id} {response}");
    }
}
fn root_dir_provider() -> PathBuf {
    root()
        .join(env::var("WORK_BUILD").unwrap())
        .join("wasm32-wasip3/release/sqlite-provider.wasm")
}
async fn review_cases(shared: Option<&std::path::Path>) {
    exercise(
        &[
            (
                "invoice",
                include_str!("../../../../examples/invoice/review.json"),
            ),
            (
                "onboarding",
                include_str!("../../../../examples/onboarding/review.json"),
            ),
        ],
        true,
        shared,
    )
    .await;
}
async fn exercise(cases: &[(&str, &str)], installed: bool, shared: Option<&std::path::Path>) {
    let build_dir = env::var("WORK_BUILD").unwrap();
    let provider = fs::read(
        root()
            .join(&build_dir)
            .join("wasm32-wasip3/release/sqlite-provider.wasm"),
    )
    .unwrap();
    println!("workforce {}", digest(&provider));
    if installed {
        assert_eq!(
            digest(&provider),
            "36f39a2468fb0df78d5f1ee52169540003496984813c911f27c47461f95b41bb"
        );
    }
    for &(id, fixture) in cases {
        let approve = matches!(id, "sale" | "invoice");
        let mut def: Value = serde_json::from_str(fixture).unwrap();
        let cap = &mut def["capabilities"]["review"];
        let policy: Policy =
            serde_json::from_value(cap["config"]["steps"][0]["policy"].clone()).unwrap();
        let grants = vec![
            "fs:workforce".to_owned(),
            format!("workforce:start:{}", policy.digest()),
            "invoke:workforce".into(),
        ];
        let reviewer = vec!["fs:workforce".to_owned(), format!("workforce:review:{id}")];
        cap["permissions"] = json!(grants);
        let base = shared.map(|d| d.join(id)).unwrap_or_else(|| {
            root().join(format!("target/work-proof-{id}-{}", std::process::id()))
        });
        fs::create_dir(&base).unwrap();
        let (subject, filename, preview, amount) = if id == "sale" {
            (
                "18 Willow Avenue",
                "Sale contract · v4",
                "Clause 7 · Completion is due by 14:00 on 12 February. The buyer must transfer the balance to the seller’s conveyancer on completion.",
                625000,
            )
        } else if id == "invoice" {
            (
                "Northbank Print",
                "Order 7184",
                "Delivery confirmed. Order 7184 matches the invoice for GBP 820.00.",
                82000,
            )
        } else if id == "onboarding" {
            (
                "Noor Hamid",
                "Address check",
                "The address on the statement differs from the application.",
                2,
            )
        } else {
            (
                "Northstar Studio",
                "Renewal quote · v2",
                "Annual billing for 24 months. The discount applies to the first year only. The standard annual fee is £24,000.",
                15,
            )
        };
        let storage = shared.unwrap_or(&base);
        directory(storage, &policy, subject, filename, preview);
        if installed {
            registry_from(
                &base,
                &build_dir,
                Some(json!(grants)),
                include_str!("../../../../docs/evidence/pc14/portable-inputs.sha256"),
                "./registry/",
            );
        } else {
            registry_for(&base, &build_dir, Some(json!(grants)));
        }
        let product = build(&base, "app", &def).await.unwrap();
        let setup = || async {
            let (k, b) = if installed {
                boot_using(&base, &provider).await
            } else {
                boot(&base).await
            };
            register(
                &k,
                "workforce",
                &provider,
                &[grants.clone(), reviewer.clone()].concat(),
                Some(&storage.join("people")),
            )
            .await;
            install(&k, "review", &product).await;
            (k, b)
        };
        let (k, b) = setup().await;
        let parent = actor("review", &grants);
        let field = policy.fields.keys().next().unwrap();
        k.start_execution(&b,&parent,id.into(),"review".into(),contract("review"),json!({"subject":subject,"document":digest(preview.as_bytes()),"effect":digest(id.as_bytes()),(field):amount}).to_string(),"policy@1".into()).await.unwrap();
        let pending = drive_work(&k, &b, &parent, id).await;
        assert_eq!(pending.status, Status::Waiting, "{pending:?}");
        if shared.is_some() {
            continue;
        }
        let mut pending = wake(&k, &b, &pending, &parent).await;
        assert_eq!(pending.status, Status::Waiting, "{pending:?}");
        drop(k);
        let (k, b) = setup().await;
        for who in ["bob", "carol"].into_iter().take(policy.quorum as usize) {
            let mut request = json!({"work":"screen","queues":[id],"history":false,"page":0});
            for (stage, label) in [
                ("inbox", "Open & claim"),
                ("detail", if approve { "Approve" } else { "Reject" }),
                ("receipt", ""),
            ] {
                let response = worker(&k, who, &reviewer, request.clone()).await;
                fs::write(
                    base.join(format!("{who}-{stage}.json")),
                    serde_json::to_vec(&json!({"request":request,"response":response})).unwrap(),
                )
                .unwrap();
                if label.is_empty() {
                    break;
                }
                let button = response["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["label"] == label)
                    .expect("offered");
                request = response["page"].clone();
                request["work"] = json!("screen");
                request["submit"] = json!({"reference":button["reference"]});
                if label == "Reject" {
                    request["submit"]["text"] = json!("Revise terms")
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(7100)).await;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64;
            k.store_request(&b, &Request::WakeTimers { now })
                .await
                .unwrap();
            pending = drive_work(&k, &b, &parent, id).await;
            if id == "sale" && who == "bob" {
                assert_eq!(pending.status, Status::Waiting)
            }
        }
        assert_eq!(pending.application_digest, digest(&product.component));
        let out = output(pending);
        println!("{id} {out}");
        assert_eq!(out["released"], approve);
        assert_eq!(out["decision"], if approve { "approve" } else { "reject" });
    }
}

#[tokio::test]
#[ignore = "requires WORK_BUILD with the WASI P3 workforce component"]
async fn signed_case_activation_restart() {
    let bytes = fs::read(root_dir_provider()).unwrap();
    println!("workforce {}", digest(&bytes));
    for (name, definition) in [
        ("sale", include_str!("sale.json")),
        ("discount", include_str!("discount.json")),
    ] {
        let base = root().join(format!("target/activation-{name}-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let definition: Value = serde_json::from_str(definition).unwrap();
        let policy: Policy = serde_json::from_value(
            definition["capabilities"]["review"]["config"]["steps"][0]["policy"].clone(),
        )
        .unwrap();
        fs::create_dir(base.join("people")).unwrap();
        let mut peer = policy.clone();
        peer.firm = "other".into();
        assert!(peer.valid());
        let mut workers = vec![json!({"actor":"bob","firm":"office","policy":policy.digest()})];
        if name == "sale" {
            workers.push(json!({"actor":"carol","firm":"other","policy":peer.digest()}));
        }
        let instruction = json!({"controller":"operator","subject":"record","release":digest(&bytes),"expires_ms":EXP,"workers":workers});
        let pin = digest(&serde_json::to_vec(&json!(["acme", instruction])).unwrap());
        let control = vec![
            "fs:workforce".to_owned(),
            format!("workforce:activate:{pin}"),
        ];
        let observe = vec![
            "fs:workforce".to_owned(),
            format!("workforce:observe:{pin}"),
        ];
        let directory = json!({"activation":instruction,"workers":workers.iter().map(|w|json!({"actor":w["actor"],"firm":w["firm"],"roles":[],"qualifications":[],"capacity":1,"clearance":["record"]})).collect::<Vec<_>>(),"evidence":[]});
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
            policy.digest()
        );
        if name == "sale" {
            assert_eq!(
                worker(&k, "carol", &observe, check(1)).await["policy"],
                peer.digest()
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
            policy.digest()
        );
    }
}
