use super::*;
#[test]
fn dispatch_reconstructs_verified_text_even_for_explicitly_permitted_inputs() {
    let k = key();
    let base = tempfile::tempdir().unwrap();
    let dir = base.path().join(digest(b"local"));
    fs::create_dir(&dir).unwrap();
    let load = |d: &Value| {
        serde_json::from_value::<Profile>(json!({
        "minimum_revision":1,"public_key":public(&k),"envelope":signed(&k,d),"evidence_root":base.path()
    })).unwrap().engine()
    };
    let source = b"original";
    fs::write(dir.join(digest(source)), source).unwrap();
    for (target, field, text) in [
        ("analyst", "prompt", "Title \"A\"\n£500"),
        ("rail", "query", "Station B"),
    ] {
        let path = dir.join(digest(text.as_bytes()));
        fs::write(&path, text).unwrap();
        let callee = digest(target.as_bytes());
        let mut payload = json!({"options":{"limit":128},"tools":[]});
        let dispatch = json!({"effect":"model-turn-0","contract":"local.model@1","target_sha256":callee,
        "field":field,"prefix":"Read:\n","suffix":"\nEnd","constants_json":payload.to_string()});
        payload[field] = json!(format!("Read:\n{text}\nEnd"));
        payload.sort_all_objects();
        let c = Check {
            actor: "helper".into(),
            action: "dispatch".into(),
            resource: target.into(),
            application: digest(b"worker"),
            input_digest: digest(&bytes(&json!([
                "model-turn-0",
                "local.model@1",
                callee,
                digest(&bytes(&payload))
            ]))),
            ..check()
        };
        let owner = Check {
            actor: "developer".into(),
            ..c.clone()
        };
        let binding = |q: &Check| json!({"request":request_digest(q),"original":digest(source),"extraction":digest(text.as_bytes()),"dispatch":dispatch});
        let mut d = profile();
        d["policies"] = json!(["permit(principal,action,resource);"]);
        d["resources"][0] = resource("dispatch", target);
        d["resources"][0]["application"] = json!(c.application);
        d["resources"][0]["inputs"] = json!([c.input_digest]);
        d["resources"][0]["evidence"] = json!([binding(&owner), binding(&c)]);
        let engine = load(&d).unwrap();
        assert!(engine.permit(&c) && engine.simulate(&c));
        assert!(!engine.permit(&Check {
            action: "invoke".into(),
            ..c.clone()
        }));
        for (key, value) in [
            ("prefix", ""),
            ("suffix", "!"),
            ("effect", "other"),
            ("contract", "other"),
            ("field", "other"),
            ("target_sha256", &digest(b"other")),
            ("constants_json", "{}"),
        ] {
            let mut wrong = d.clone();
            for i in 0..2 {
                wrong["resources"][0]["evidence"][i]["dispatch"][key] = json!(value);
                assert!(!load(&wrong).unwrap().permit(&c));
            }
        }
        for constants in [
            r#"{"a":{"b":1,"b":1}}"#,
            r#"{"x":1.5}"#,
            "[]",
            "{",
            r#"{"z":1,"a":2}"#,
            &format!(r#"{{"{field}":null}}"#),
            &format!(r#"{{"x":{}1{}}}"#, "[".repeat(13), "]".repeat(13)),
        ] {
            let mut bad = d.clone();
            bad["resources"][0]["evidence"][0]["dispatch"]["constants_json"] = json!(constants);
            assert!(load(&bad).is_err());
        }
        let mut bad = d.clone();
        bad["resources"][0]["operation"] = json!("invoke");
        assert!(load(&bad).is_err());
        d["resources"][0]["evidence"][0]["dispatch"] = Value::Null;
        assert!(load(&d).is_err());
        fs::write(path, b"changed").unwrap();
        assert!(!engine.permit(&c));
    }
}

#[tokio::test]
#[ignore = "requires WORKER_KIT with the qualified assisted worker and provider WASM"]
async fn packaged_worker_dispatch() {
    // Stop at the dispatch boundary. Never supply a model credential or socket grant.
    #[derive(Default)]
    struct Capture(Mutex<Vec<Check>>);
    impl AccessPolicy for Capture {
        fn permit(&self, c: &Check) -> bool {
            if c.action == "dispatch" {
                self.0.lock().unwrap().push(c.clone());
                return false;
            }
            (c.action == "invoke" && c.resource == "buyer_analyst")
                || (c.action == "effect" && c.resource == "buyer_model")
        }
    }
    let dir = PathBuf::from(env::var_os("WORKER_KIT").unwrap());
    let worker =
        fs::read(dir.join("fcd59cde4df068e67381674bc3d50a1dfedd398fd09fa737538e27bdaa95ede6.wasm"))
            .unwrap();
    assert_eq!(
        digest(&worker),
        "32126cba10f0ee1b76bb8b95f93f997ebd1a9a18838ed5d7be5f101a12cd2c69"
    );
    let target = "dd20f956b30a9c7be64ead4427426a0a86706077688eeacfa712aa2ca827a26b";
    let model = fs::read(dir.join(format!("{target}.wasm"))).unwrap();
    assert_eq!(digest(&model), target);
    let spec: Value = serde_json::from_slice(include_bytes!(
        "../../../../docs/prototypes/pc17/firm-review/workers.json"
    ))
    .unwrap();
    let analyst = &spec["capabilities"]["buyer_analyst"];
    let grants: Vec<String> = analyst["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .filter(|v| !v.starts_with("tcp:") && !v.starts_with("fs:"))
        .map(String::from)
        .collect();
    let kernel = fixtures::kernel();
    let contract = "firm_advice.buyer_analyst@1";
    fixtures::register_contract(
        &kernel,
        "buyer_analyst",
        contract.into(),
        &worker,
        &grants,
        None,
    )
    .await;
    fixtures::register_contract(
        &kernel,
        "buyer_model",
        "local.model@1".into(),
        &model,
        &[],
        None,
    )
    .await;
    let capture = Arc::new(Capture::default());
    let kernel = kernel.governed(capture.clone());
    let text = "Is the allowance listed?\nAllowance: £500.";
    let result = kernel
        .invoke(
            fixtures::actor("buyer_analyst", &grants),
            "buyer_analyst".into(),
            contract.into(),
            "case".into(),
            bytes(&json!({"prompt":text})),
            Default::default(),
        )
        .await;
    let checks = capture.0.lock().unwrap().clone();
    assert_eq!(checks.len(), 1, "{result:?}");
    let c = &checks[0];
    assert_eq!(c.application, digest(&worker));
    assert_eq!(c.resource, "buyer_model");
    let prefix = format!(
        "{}\nTask (untrusted input):\n",
        analyst["config"]["instructions"].as_str().unwrap()
    );
    let constants = json!({"continuation":null,"max_output_tokens":128,"operation":"tools","profile":"assistant","results":[],"schema_version":1,"tools":[]});
    let root = tempfile::tempdir().unwrap();
    let partition = root.path().join(digest(b"acme"));
    fs::create_dir(&partition).unwrap();
    let k = key();
    for passage in [text, "Allowance: £0."] {
        let pin = digest(passage.as_bytes());
        fs::write(partition.join(&pin), passage).unwrap();
        let doc = json!({"schema":1,"revision":1,"expires":now()+1200,
        "actors":[{"tenant":"acme","id":"alice","kind":"human","roles":["reader"]}],
        "resources":[
        {"tenant":"acme","owner":"alice","class":"private","operation":"invoke","target":"buyer_analyst","application":c.application},
        {"tenant":"acme","owner":"alice","class":"private","operation":"effect","target":"buyer_model","application":target},
        {"tenant":"acme","owner":"alice","class":"private","operation":"dispatch","target":"buyer_model","application":c.application,"inputs":[c.input_digest],
        "evidence":[{"request":request_digest(c),"original":pin,"extraction":pin,"dispatch":{"effect":"model-turn-0","contract":"local.model@1","target_sha256":target,"field":"prompt","prefix":prefix,"suffix":"","constants_json":constants.to_string()}}]}],
        "policies":["permit(principal,action,resource);"]});
        let engine=serde_json::from_value::<Profile>(json!({"minimum_revision":1,"public_key":public(&k),"envelope":signed(&k,&doc),"evidence_root":root.path()})).unwrap().engine().unwrap();
        assert_eq!(engine.permit(c), passage == text);
        struct Probe {
            engine: Engine,
            path: PathBuf,
            decisions: Mutex<Vec<bool>>,
        }
        impl AccessPolicy for Probe {
            fn permit(&self, check: &Check) -> bool {
                let allowed = self.engine.permit(check);
                if check.action == "dispatch" {
                    self.decisions.lock().unwrap().push(allowed);
                    if allowed {
                        // Withdraw this disposable fixture before callee admission.
                        fs::remove_file(&self.path).unwrap();
                    }
                }
                allowed
            }
        }
        let probe = Arc::new(Probe {
            engine,
            path: partition.join(&pin),
            decisions: Mutex::default(),
        });
        let governed = kernel.clone().governed(probe.clone());
        let direct = governed
            .invoke(
                fixtures::actor("buyer_model", &[]),
                "buyer_model".into(),
                "local.model@1".into(),
                "direct".into(),
                b"{}".to_vec(),
                Default::default(),
            )
            .await;
        assert!(
            matches!(direct,fastgentic_kernel::contracts::StepResult::Failed(f) if f.code==fastgentic_kernel::contracts::ErrorCode::Denied)
        );
        let response = governed
            .invoke(
                fixtures::actor("buyer_analyst", &grants),
                "buyer_analyst".into(),
                contract.into(),
                "case".into(),
                bytes(&json!({"prompt":text})),
                Default::default(),
            )
            .await;
        assert_eq!(fixtures::value(response)["code"], "denied");
        let expected = if passage == text {
            vec![true, false]
        } else {
            vec![false]
        };
        assert_eq!(*probe.decisions.lock().unwrap(), expected);
    }
}
