//! Independent signed provider qualification only. A flag has no authority to approve work.
use super::*;
use std::{env, fs};

#[tokio::test]
#[ignore = "real Rig inference requires an explicit development or configured endpoint"]
async fn signed_advice() {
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
            "gemma3:latest".to_owned(),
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
            "openai-compatible",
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
    let eval: Value =
        serde_json::from_str(include_str!("../../../../examples/demo-models/advice.json")).unwrap();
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
        println!("{} passed", case["id"]);
    }
}
