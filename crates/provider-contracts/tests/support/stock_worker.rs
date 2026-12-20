//! Exercise PC-07's signed list capability inside an actual Rig worker.
//! Only the seeding principal may migrate or insert records.
use super::*;
use fastgentic_kernel::contracts::StepResult;

pub(super) struct Stock {
    plans: Vec<Value>,
    root: PathBuf,
    policy: Value,
    grants: BTreeSet<String>,
}

impl Stock {
    pub(super) fn prepare(
        root: PathBuf,
        planner: std::ffi::OsString,
        allowed: &mut BTreeSet<String>,
    ) -> Self {
        let create: Value =
            serde_json::from_str(include_str!("../../../compiler/tests/records/stock.json"))
                .unwrap();
        let mut insert = create.clone();
        insert["operation"]["changes"]
            .as_array_mut()
            .unwrap()
            .remove(0);
        let mut migrate = create.clone();
        migrate["operation"] = json!({"op":"migrate","dry_run":false});
        let mut list = create.clone();
        list["operation"] = json!({"op":"list","entity":"item","projection":{"id":"id","code":"sku"},"filters":{"supplier":"vendor"},"search":"sku","sort":"id","descending":false,"size":1});
        let plans: Vec<Value> = [migrate, create, insert, list]
            .into_iter()
            .map(|p| {
                let path = root.join("plan.json");
                std::fs::write(&path, p.to_string()).unwrap();
                let result = std::process::Command::new(&planner)
                    .arg(path)
                    .output()
                    .unwrap();
                assert!(
                    result.status.success(),
                    "{}",
                    String::from_utf8_lossy(&result.stderr)
                );
                serde_json::from_slice(&result.stdout).unwrap()
            })
            .collect();
        let policy: Value = serde_json::from_str(include_str!("stock_worker.json")).unwrap();
        let mut grants: BTreeSet<String> =
            serde_json::from_value(plans[3]["permissions"].clone()).unwrap();
        grants.extend([
            "invoke:inventory".into(),
            "tool:execute:stock".into(),
            "tool:approve:stock".into(),
            format!(
                "tool:plan:{}",
                fastgentic_provider_contracts::model::decision::digest(&policy)
            ),
        ]);
        allowed.extend(grants.clone());
        Self {
            root,
            plans,
            policy,
            grants,
        }
    }
    pub(super) async fn exercise(self, runtime: &Kernel, f: &Fixture) {
        let app = json!({"schema_version":"1.0","application_id":"inventory","version":"1.0.0",
            "capabilities":{"inventory":self.plans[3]},"exports":{"inventory":{"protocols":[]}}});
        let out = compile_component(&self.root, "inventory", &app);
        runtime
            .register_scoped(
                "inventory".into(),
                std::fs::read(out.join("application.wasm")).unwrap(),
                std::fs::read(out.join("application.release.json")).unwrap(),
                vec![],
            )
            .await
            .unwrap();
        let mut seed = BTreeSet::new();
        for p in &self.plans {
            seed.extend(serde_json::from_value::<Vec<String>>(p["permissions"].clone()).unwrap());
        }
        let db = self.root.join("data");
        std::fs::create_dir(&db).unwrap();
        register(
            runtime,
            &SigningKey::from_bytes(&[42; 32]),
            "sql",
            "local.sql@1",
            std::fs::read(f.guests.join("sqlite-provider.wasm")).unwrap(),
            vec![FileGrant {
                scope: "fs:sql".into(),
                path: db,
                guest_path: "/data".into(),
                read_only: false,
            }],
            seed.clone(),
        )
        .await;
        for (i,arguments) in [json!({}),json!({"request_id":"first","id":"a","supplier":"s","name":"factory","price":105,"units":1,"sku":"part1"}),
            json!({"request_id":"second","id":"b","supplier":"s","price":104,"units":1,"sku":"part2"})].into_iter().enumerate(){
            let result=runtime.invoke(Principal{tenant:"acme".into(),actor:"alice".into(),scopes:seed.clone()},
                "sql".into(),"local.sql@1".into(),format!("seed-{i}"),json!({"records":self.plans[i]["config"],"arguments":arguments}).to_string().into_bytes(),Default::default()).await;
            assert!(matches!(result,StepResult::Completed(_)),"seed {i} {result:?}");
        }
        cli(
            &f.project,
            &[
                "update",
                "tools.tool-agent",
                "--expected-version",
                "1",
                "--value-json",
                &self.policy.to_string(),
            ],
        );
        let mut scopes = self.grants;
        scopes.extend(
            f.allowed
                .iter()
                .filter(|s| s.starts_with("tcp:connect:"))
                .cloned(),
        );
        scopes.extend(
            [
                "invoke:tool-agent",
                "invoke:config",
                "invoke:model",
                "fs:model",
                "fs:config",
                "fs:config-values",
                "config:runtime:get",
                "config:key:tools.tool-agent",
                "model:profile:assistant",
                "model:tools",
                "model:continuations",
            ]
            .map(str::to_string),
        );
        let caller = Principal {
            actor: "alice".into(),
            tenant: "acme".into(),
            scopes,
        };
        let store = store();
        for (term, more) in [("part", true), ("part2", false)] {
            let id = format!("search-{term}");
            runtime
                .start_execution(
                    &store,
                    &caller,
                    id.clone(),
                    "tool-agent".into(),
                    "local.tool-agent@1".into(),
                    json!({"prompt":"Are there more matches?","arguments":{"query":term}})
                        .to_string(),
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
            println!("stock {term} {:?} {:?}", row.failure, row.output_json);
            let output: Value = serde_json::from_str(&row.output_json.unwrap()).unwrap();
            assert_eq!(output["value"], more);
            assert_eq!(output["tools_executed"], 1);
            assert_eq!(output["model"], "llama3.2:1b");
            assert!(output["usage"]["input_tokens"].as_u64().unwrap() > 0);
        }
    }
}
