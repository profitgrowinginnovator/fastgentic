//! A synthetic primary rejects without dispatch. The secondary is real local Ollama.
use super::*;
use fastgentic_provider_contracts::model::{ModelError, StructuredReply, decision::digest};

pub(super) struct Fallback {
    policy: Value,
    binding: PathBuf,
    listener: std::net::TcpListener,
}

impl Fallback {
    pub(super) fn new(
        binding: PathBuf,
        plan: &Value,
        scope: &Value,
        allowed: &mut BTreeSet<String>,
    ) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let mut policy = plan.clone();
        policy["local_fallback"] = json!({"route":plan["route"],"profile":plan["profile"],"model":plan["model"],"schema_binding":plan["schema_binding"]});
        policy["profile"] = json!("primary");
        policy["model"] = json!("fixture-unavailable");
        policy["route"] = json!("primary");
        std::fs::write(binding.join("token"), [b'f'; 64]).unwrap();
        std::fs::write(binding.join("config.json"),json!({"schema_version":1,"actor":"alice","scope":scope,"profiles":["primary"],"capability":"primary","endpoint":address,"schemas":["route-v1"],"tools":[]}).to_string()).unwrap();
        allowed.extend([
            format!("decision:plan:{}", digest(&policy)),
            format!("tcp:connect:{address}"),
            "invoke:primary".into(),
            "model:profile:primary".into(),
        ]);
        Self {
            policy,
            binding,
            listener,
        }
    }

    pub(super) async fn exercise(self, runtime: &Kernel, f: &Fixture) {
        let mut scopes = f.allowed.clone();
        scopes.retain(|s| {
            !s.starts_with("decision:plan:")
                && !s.starts_with("tool:")
                && !s.starts_with("model:tool:")
        });
        scopes.insert(format!("decision:plan:{}", digest(&self.policy)));
        let caller = Principal {
            actor: "alice".into(),
            tenant: "acme".into(),
            scopes,
        };
        register(
            runtime,
            &SigningKey::from_bytes(&[42; 32]),
            "primary",
            "local.model@1",
            std::fs::read(f.guests.join("fastgentic-model-adapter-provider.wasm")).unwrap(),
            vec![FileGrant {
                scope: "fs:model".into(),
                path: self.binding,
                guest_path: "/binding".into(),
                read_only: true,
            }],
            [
                "fs:model".into(),
                "model:structured".into(),
                "model:schema:route-v1".into(),
                "model:profile:primary".into(),
                format!("tcp:connect:{}", self.listener.local_addr().unwrap()),
            ]
            .into(),
        )
        .await;
        cli(
            &f.project,
            &[
                "update",
                "decision.judgment",
                "--expected-version",
                "2",
                "--value-json",
                &self.policy.to_string(),
            ],
        );
        let server = std::thread::spawn(move || {
            for reply in [
                Some(ModelError::Unavailable),
                Some(ModelError::Denied),
                None,
            ] {
                let (mut socket, _) = self.listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut header = [0; 68];
                socket.read_exact(&mut header).unwrap();
                assert_eq!(&header[..64], &[b'f'; 64]);
                let size = u32::from_be_bytes(header[64..].try_into().unwrap()) as usize;
                assert!(size <= 16384);
                let mut body = vec![0; size];
                socket.read_exact(&mut body).unwrap();
                let request: Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(request["request"]["profile"], "primary");
                if let Some(code) = reply {
                    let bytes = serde_json::to_vec(&StructuredReply::Rejected { code }).unwrap();
                    socket
                        .write_all(&(bytes.len() as u32).to_be_bytes())
                        .unwrap();
                    socket.write_all(&bytes).unwrap();
                }
            }
        });
        let store = store();
        for case in ["unavailable", "denied", "lost"] {
            let id = format!("fallback-{case}");
            runtime
                .start_execution(
                    &store,
                    &caller,
                    id.clone(),
                    "judgment".into(),
                    "local.decision@1".into(),
                    json!({"message":"My card was charged twice, please refund."}).to_string(),
                    "fixture-policy@1".into(),
                )
                .await
                .unwrap();
            let row = runtime
                .drive_step(
                    &store,
                    caller.clone(),
                    id,
                    "driver".into(),
                    Default::default(),
                )
                .await
                .unwrap();
            println!("fallback {case} {:?} {:?}", row.status, row.failure);
            if case == "unavailable" {
                let receipt: Value = serde_json::from_str(&row.output_json.unwrap()).unwrap();
                assert_eq!(receipt["answer"], "billing");
                assert_eq!(receipt["model"], "gemma3:latest");
                assert_eq!(receipt["profile"], "triage");
                assert_eq!(receipt["plan_digest"], digest(&self.policy));
                assert_eq!(receipt["fallback_from"]["profile"], "primary");
            } else {
                assert!(row.output_json.is_none());
                assert_eq!(
                    row.failure.as_deref(),
                    Some(if case == "denied" {
                        "denied"
                    } else {
                        "unknown-effect"
                    })
                );
            }
        }
        server.join().unwrap();
    }
}
