//! Independent signed provider qualification only. A flag has no authority to approve work.
use super::*;
use std::{env, fs};

#[tokio::test]
#[ignore = "real Rig inference requires an explicit development or configured endpoint"]
async fn signed_advice() {
    exercise(false).await;
}

#[tokio::test]
#[ignore = "requires signed imported records, Rig, scoped configuration and a model"]
async fn signed_advised_intake() {
    exercise(true).await;
}

async fn exercise(invoice: bool) {
    if env::var_os("GITHUB_ACTIONS").is_some() {
        assert_eq!(env::var("GITHUB_REF").as_deref(), Ok("refs/heads/main"));
        assert_eq!(
            env::var("GITHUB_EVENT_NAME").as_deref(),
            Ok("workflow_dispatch")
        );
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    let local = env::var("FASTGENTIC_LOCAL_OLLAMA").as_deref() == Ok("1");
    let scope = json!({"project":"project","environment":"local","application":"tool-workflow","tenant":"acme"});
    let (provider, url, model, handles, secret_root) = if local {
        assert!(env::var_os("CI").is_none() && env::var_os("GITHUB_ACTIONS").is_none());
        for key in [
            "FASTGENTIC_RIG_URL",
            "FASTGENTIC_RIG_MODEL",
            "FASTGENTIC_RIG_SECRET_PROJECT",
        ] {
            assert!(env::var_os(key).is_none(), "ambiguous deployment");
        }
        (
            "ollama",
            "http://127.0.0.1:11434".to_owned(),
            "qwen2.5:7b".to_owned(),
            json!([]),
            Value::Null,
        )
    } else {
        let url = env::var("FASTGENTIC_RIG_URL").expect("configured HTTPS model endpoint required");
        assert!(
            url.starts_with("https://")
                && url
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".-:/_".contains(&c)),
            "invalid deployment URL"
        );
        let project = PathBuf::from(
            env::var_os("FASTGENTIC_RIG_SECRET_PROJECT").expect("scoped secret project required"),
        );
        assert!(project.is_absolute() && project.is_dir());
        (
            if invoice {
                assert_eq!(env::var("FASTGENTIC_RIG_PROVIDER").as_deref(), Ok("jev"));
                "jev"
            } else {
                "openai-compatible"
            },
            url,
            env::var("FASTGENTIC_RIG_MODEL").expect("configured model required"),
            json!(["api_key"]),
            json!(project),
        )
    };
    let mut profile = json!({"schema_version":1,"name":"review","scope":scope,"provider":provider,"model":model,"endpoint_binding":"approved","capabilities":["structured"],"max_output_tokens":128,"timeout_ms":45000});
    if !local {
        profile["secret_reference"] = json!({"scope":scope,"name":"api_key"});
    }
    cli(
        dir,
        &["add", "model.review", "--value-json", &profile.to_string()],
    );
    let mut eval: Value =
        serde_json::from_str(include_str!("../../../../examples/demo-models/advice.json")).unwrap();
    if provider == "jev" {
        eval["schema"]["properties"]["confidence_bps"] =
            json!({"type":"integer","minimum":0,"maximum":10000});
        eval["schema"]["required"]
            .as_array_mut()
            .unwrap()
            .push(json!("confidence_bps"));
    }
    let binding = dir.join("binding");
    fs::create_dir(&binding).unwrap();
    let token = binding.join("token");
    let mut bytes = [0u8; 32];
    fs::File::open("/dev/urandom")
        .unwrap()
        .read_exact(&mut bytes)
        .unwrap();
    fs::write(&token, hex::encode(bytes)).unwrap();
    fs::set_permissions(&token, fs::Permissions::from_mode(0o600)).unwrap();
    let authority = url.split('/').nth(2).unwrap();
    let host = if authority.contains(':') {
        authority.to_owned()
    } else {
        format!("{authority}:443")
    };
    let host = format!("{}://{host}", if local { "http" } else { "https" });
    // The native process and temporary config store are development-only.
    // Anonymous requests are confined to the explicitly selected local service.
    let deployment = json!({"schema_version":2,"local_development":true,"profile_config":{"project_root":dir,"scope":scope,"key":"model.review"},"actor":"alice","capabilities":["structured"],"secret_handles":handles,"local_secret_project":secret_root,"token_file":token,"listen":"127.0.0.1:0","structured_schemas":{"risk":eval["schema"]},"endpoint_bindings":[{"name":"approved","url":url,"allowed_authorities":[host],"provider":provider,"secret_handles":handles,"allow_anonymous":local}]});
    let path = dir.join("adapter.json");
    fs::write(&path, deployment.to_string()).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let (_adapter, endpoint) = start_adapter(
        &PathBuf::from(env::var_os("FASTGENTIC_RIG_ADAPTER").unwrap()),
        &path,
        &dir.join("log"),
    );
    fs::write(binding.join("config.json"),json!({"schema_version":1,"actor":"alice","scope":scope,"profiles":["review"],"schemas":["risk"],"endpoint":endpoint}).to_string()).unwrap();
    if invoice {
        intake(dir, binding, scope, endpoint, provider, &model, &eval).await;
        return;
    }
    let key = SigningKey::from_bytes(&[42; 32]);
    let k = Kernel::new(
        [(
            "fixture".into(),
            TrustRoot {
                key: key.verifying_key(),
                valid_until_unix_ms: EXP,
                revoked: false,
            },
        )]
        .into(),
        Limits {
            timeout: Duration::from_secs(60),
            memory: 32 << 20,
            fuel: 200_000_000,
            ..Limits::default()
        },
    )
    .unwrap();
    let grants: BTreeSet<String> = [
        "invoke:model".into(),
        "fs:model".into(),
        "model:structured".into(),
        "model:schema:risk".into(),
        "model:profile:review".into(),
        format!("tcp:connect:{endpoint}"),
    ]
    .into();
    let guest = fs::read(
        PathBuf::from(env::var_os("FASTGENTIC_MODEL_GUESTS").unwrap())
            .join("fastgentic-model-adapter-provider.wasm"),
    )
    .unwrap();
    println!(
        "signed provider {}",
        fastgentic_kernel::artifact::digest(&guest)
    );
    register(
        &k,
        &key,
        "model",
        "local.model@1",
        guest,
        vec![FileGrant {
            scope: "fs:model".into(),
            path: binding,
            guest_path: "/binding".into(),
            read_only: true,
        }],
        grants.clone(),
    )
    .await;
    let cases = eval["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        assert!(case["flag"].is_boolean());
        let prompt = json!({"model":model,"question":{"id":"risk","version":1,"kind":"statement","instructions":case["question"]},"state":{"evidence":case["evidence"]}});
        let input = json!({"schema_version":1,"operation":if local {"local-decision"} else {"structured"},"profile":"review","prompt":prompt.to_string(),"schema_binding":"risk","max_output_tokens":128});
        let reply = super::super::value(
            k.invoke(
                Principal {
                    actor: "alice".into(),
                    tenant: "acme".into(),
                    scopes: grants.clone(),
                },
                "model".into(),
                "local.model@1".into(),
                case["id"].as_str().unwrap().into(),
                serde_json::to_vec(&input).unwrap(),
                Default::default(),
            )
            .await,
        );
        assert_eq!(
            reply["result"]["schema_binding"], "risk",
            "response {:?} code {:?}",
            reply["kind"], reply["code"]
        );
        assert_eq!(reply["result"]["value"]["answer"], case["flag"]);
        if local {
            use fastgentic_provider_contracts::model::{StructuredResult, decision::DecisionPlan};
            let mut plan: DecisionPlan = serde_json::from_value(json!({
                "schema_version":1, "profile":"review", "route":"model",
                "schema_binding":"risk", "provider":provider,"model":model,
                "max_output_tokens":128,"fields":["evidence"],"question":prompt["question"]
            }))
            .unwrap();
            let result: StructuredResult = serde_json::from_value(reply["result"].clone()).unwrap();
            let receipt = plan.receipt(result.clone()).unwrap();
            assert_eq!(receipt["statement"], case["flag"]);
            assert!(receipt["confidence_bps"].is_null());
            // Local inference supplies no calibrated confidence. A policy
            // requiring it must abstain, never manufacture a Jev score.
            plan.minimum_confidence_bps = Some(9200);
            let gated = plan.receipt(result).unwrap();
            assert_eq!(gated["abstained"], true);
            assert!(gated["answer"].is_null());
        }
        println!("{} passed", case["id"]);
    }
}

async fn intake(
    dir: &Path,
    model_binding: PathBuf,
    scope: Value,
    endpoint: std::net::SocketAddr,
    provider: &str,
    model: &str,
    eval: &Value,
) {
    use fastgentic_provider_contracts::model::decision::digest;
    let folder = |name: &str| {
        let p = dir.join(name);
        fs::create_dir(&p).unwrap();
        p
    };
    let mut plan: Value =
        serde_json::from_str(include_str!("../../../../examples/invoice/judgment.json")).unwrap();
    plan["provider"] = json!(provider);
    plan["model"] = json!(model);
    let pin = digest(&plan);
    cli(
        dir,
        &[
            "add",
            "decision.judgment",
            "--value-json",
            &plan.to_string(),
        ],
    );
    let config_binding = folder("config");
    fs::write(config_binding.join("config.json"),json!({"schema_version":1,"actor":"alice","scope":scope,"allowed_keys":["decision.judgment"],"backend":"local-env"}).to_string()).unwrap();
    let mut app: Value = serde_json::from_str(include_str!(
        "../../../../examples/invoice/intake-advised.json"
    ))
    .unwrap();
    let grants = app["capabilities"]["intake"]["permissions"]
        .as_array_mut()
        .unwrap();
    grants.push(json!(format!("decision:plan:{pin}")));
    grants.push(json!(format!("tcp:connect:{endpoint}")));
    let mut allowed: BTreeSet<String> = serde_json::from_value(json!(grants)).unwrap();
    allowed.insert("invoke:intake".into());
    let f = Fixture {
        guests: env::var_os("FASTGENTIC_MODEL_GUESTS").unwrap().into(),
        project: dir.to_owned(),
        model_binding,
        config_binding,
        journal: folder("state"),
        counter: folder("counter"),
        allowed,
    };
    let original: Value =
        serde_json::from_str(include_str!("../../../../examples/invoice/intake-v2.json")).unwrap();
    let save = json!({"application_id":"invoice","version":"2.0.0","schema_version":"1.0","capabilities":{"save":original["capabilities"]["save"]},"exports":{"save":{"protocols":[]}}});
    let releases = [
        ("intake", compile_component(&folder("flow"), "intake", &app)),
        ("save", compile_component(&folder("record"), "save", &save)),
    ];
    let sql = folder("data");
    let pid = env::var("CATALOG_TEST_PID")
        .unwrap()
        .parse::<u32>()
        .unwrap();
    let source = root().join(format!("target/import-{pid}/business.sqlite"));
    assert!(source.is_file() && !source.with_extension("sqlite-wal").exists());
    fs::copy(source, sql.join("business.sqlite")).unwrap();
    let model_grants: BTreeSet<String> = [
        "fs:model".into(),
        "model:profile:review".into(),
        "model:structured".into(),
        "model:schema:risk".into(),
        format!("tcp:connect:{endpoint}"),
    ]
    .into();
    let config_grants: BTreeSet<String> = [
        "fs:config".into(),
        "fs:config-values".into(),
        "config:runtime:get".into(),
        "config:key:decision.judgment".into(),
    ]
    .into();
    let mut judgment_grants: BTreeSet<String> =
        model_grants.union(&config_grants).cloned().collect();
    judgment_grants.extend([
        "invoke:config".into(),
        "invoke:model".into(),
        format!("decision:plan:{pin}"),
    ]);
    assert!(judgment_grants.is_subset(&f.allowed));
    let k = provider_kernel(&f, &model_grants, &config_grants, false).await;
    let key = SigningKey::from_bytes(&[42; 32]);
    register(
        &k,
        &key,
        "sql",
        "local.sql@1",
        fs::read(f.guests.join("sqlite-provider.wasm")).unwrap(),
        vec![FileGrant {
            scope: "fs:sql".into(),
            path: sql.clone(),
            guest_path: "/data".into(),
            read_only: false,
        }],
        serde_json::from_value(save["capabilities"]["save"]["permissions"].clone()).unwrap(),
    )
    .await;
    register(
        &k,
        &key,
        "judgment",
        "local.decision@1",
        fs::read(f.guests.join("decision-runtime.wasm")).unwrap(),
        vec![],
        judgment_grants,
    )
    .await;
    for (name, out) in releases {
        k.register_scoped(
            name.into(),
            fs::read(out.join("application.wasm")).unwrap(),
            fs::read(out.join("application.release.json")).unwrap(),
            vec![],
        )
        .await
        .unwrap();
    }
    let store = store();
    // Only the signed flow driver holds the internal grants. A submission
    // can start intake but cannot call the provider or record capability.
    let caller = Principal {
        actor: "alice".into(),
        tenant: "acme".into(),
        scopes: ["invoke:intake".into()].into(),
    };
    for (target, contract) in [
        ("save", "local.save@1"),
        ("sql", "local.sql@1"),
        ("judgment", "local.decision@1"),
        ("model", "local.model@1"),
        ("config", "local.config@1"),
    ] {
        let denied = k
            .invoke(
                caller.clone(),
                target.into(),
                contract.into(),
                format!("denied-{target}"),
                b"{}".to_vec(),
                Default::default(),
            )
            .await;
        assert!(
            matches!(denied,fastgentic_kernel::contracts::StepResult::Failed(f) if f.code==ErrorCode::Denied),
            "{target}"
        );
    }
    let driver = Principal {
        actor: "alice".into(),
        tenant: "acme".into(),
        scopes: f.allowed.clone(),
    };
    let reviewer = Principal {
        actor: "reviewer".into(),
        tenant: "acme".into(),
        scopes: ["deliver:review".into()].into(),
    };
    let snapshot = || fs::read(sql.join("business.sqlite")).unwrap();
    let initial = snapshot();
    for (case, choice) in [
        ("no-grant", "deny"),
        ("invoice-risk", "reject"),
        ("invoice-routine", "approve"),
    ] {
        let mut runner = driver.clone();
        if choice == "deny" {
            assert!(runner.scopes.remove(&format!("decision:plan:{pin}")));
            let denied = k
                .invoke(
                    runner.clone(),
                    "judgment".into(),
                    "local.decision@1".into(),
                    "missing-plan".into(),
                    br#"{"evidence":"synthetic"}"#.to_vec(),
                    Default::default(),
                )
                .await;
            assert!(
                matches!(denied, fastgentic_kernel::contracts::StepResult::Failed(f) if f.code == ErrorCode::Denied)
            );
        }
        let example = eval["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| {
                e["id"]
                    == if choice == "deny" {
                        "invoice-risk"
                    } else {
                        case
                    }
            })
            .unwrap();
        assert_eq!(plan["question"]["instructions"], example["question"]);
        let input = json!({"id":"inv-2","supplier":"synthetic","lines":[12000,300,45],"request_id":case,"evidence":example["evidence"]});
        let mut row = k
            .start_execution(
                &store,
                &caller,
                case.into(),
                "intake".into(),
                "local.intake@1".into(),
                input.to_string(),
                "fixture".into(),
            )
            .await
            .unwrap();
        let mut delivered = false;
        for _ in 0..20 {
            if row.status.terminal() {
                break;
            }
            if json!(row.status) == "waiting" {
                if choice == "deny" {
                    break;
                }
                assert!(!delivered);
                assert!(snapshot() == initial);
                assert_eq!(row.subscription.as_deref(), Some("review"));
                let bytes = hex::decode(row.checkpoint_hex.as_ref().unwrap()).unwrap();
                let checkpoint: Value = serde_json::from_slice(&bytes).unwrap();
                let vars = &checkpoint["vars"];
                assert_eq!(vars["flag"], example["flag"]);
                assert_eq!(vars["plan"], pin);
                assert_eq!(vars["abstained"], false);
                assert_eq!(vars["total"], 12345);
                assert!(vars.get("saved").is_none());
                assert!(
                    k.deliver_event(
                        &store,
                        &caller,
                        case.into(),
                        row.revision,
                        "review".into(),
                        "denied".into(),
                        json!({"choice":"approve"}).to_string()
                    )
                    .await
                    .is_err()
                );
                k.deliver_event(
                    &store,
                    &reviewer,
                    case.into(),
                    row.revision,
                    "review".into(),
                    case.into(),
                    json!({"choice":choice}).to_string(),
                )
                .await
                .unwrap();
                delivered = true;
            }
            row = k
                .drive_step(
                    &store,
                    runner.clone(),
                    case.into(),
                    "driver".into(),
                    Default::default(),
                )
                .await
                .unwrap();
            println!("{case} {:?} {:?}", row.status, row.failure);
        }
        if choice == "deny" {
            assert!(!delivered);
            // The journal conservatively quarantines failed nested calls.
            assert_eq!(json!(row.status), "waiting");
            assert_eq!(row.subscription.as_deref(), Some("effects"));
            assert_eq!(row.failure.as_deref(), Some("unknown-effect"));
            assert!(matches!(
                k.drive_step(
                    &store,
                    driver.clone(),
                    case.into(),
                    "duplicate".into(),
                    Default::default()
                )
                .await,
                Err(ErrorCode::Conflict)
            ));
            assert!(snapshot() == initial);
            continue;
        }
        assert!(delivered);
        if choice == "approve" {
            assert_eq!(json!(row.status), "completed");
            let receipt: Value = serde_json::from_str(&row.output_json.unwrap()).unwrap();
            assert_eq!(
                receipt,
                json!({"id":"inv-2","total":12345,"saved":true,"abstained":false,"flag":example["flag"],"plan":pin})
            );
        } else {
            assert_eq!(json!(row.status), "failed");
            assert!(snapshot() == initial);
        }
    }
}
