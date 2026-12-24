//! Prove pricing reads the signed, scoped rate projection at one revision.
use super::*;
use fastgentic_compiler::{Tools, compile};
use fastgentic_contracts::execution::Status;
use fastgentic_kernel::ExecutionStoreBinding;

#[tokio::test]
#[ignore = "requires the PC-15.5 P3 registry and SQLite, flow and records components"]
async fn signed_rate_lookup() {
    for (app, units, currency, rate, quantity, rounding, expected) in [
        ("travel", "seats", "GBP", "0.335", 3, "half_away", 101),
        ("funding", "hours", "EUR", "10.125", 5, "half_even", 5062),
    ] {
        let base = root().join(format!("target/quote-{app}-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let migrate = json!({"namespace":app,"history":[{"version":1,"entities":{
            "price":{"fields":{"code":"text","start":"text","end":"text","rate":"text","unit":"text"}}
        }}],"operation":{"op":"migrate","dry_run":false}});
        let write = op(
            &migrate,
            json!({"op":"transaction","changes":[{"entity":"price","id":"id",
            "values":{"code":"code","start":"start","end":"end","rate":"rate","unit":"unit"}}]}),
        );
        let mut update = write.clone();
        update["operation"]["changes"][0]["revision"] = json!("expected");
        let lookup = op(
            &migrate,
            json!({"op":"list","entity":"price",
            "projection":{"rate":"rate","unit":"unit","start":"start","end":"end","rev":"revision"},
            "filters":{"code":"code"},"sort":"id","descending":false,"size":1}),
        );
        let access = grant(&lookup);
        let registry = records_registry(
            &base,
            "target/pc155-guests",
            include_str!("../../../../docs/evidence/pc15-5/registry.sha256"),
            "",
            &access,
            "lookup",
        );
        let mut permissions = vec!["invoke:sql".to_string(), "fs:sql".into(), access.clone()];
        let mut definition = json!({"schema_version":"1.0","application_id":app,"version":"1.0.0",
            "capabilities":{"lookup":{"kind":"fastgentic.sor@1","config":lookup,"permissions":permissions}},
            "exports":{"quote":{"protocols":[]}}});
        permissions.push("invoke:lookup".into());
        definition["capabilities"]["quote"] = json!({"kind":"fastgentic.flow@1","permissions":permissions,
            "config":{"fields":{(units):"integer","code":"text","on":"text","offset":"integer",
                "rate":"text","unit":"text","start":"text","end":"text","rev":"integer","more":"boolean",
                "since":"integer","until":"integer","valid":"boolean","total":"integer"},
            "inputs":[units,"code","on"],"steps":[
                {"op":"set","into":"offset","value":0},
                {"op":"call","target":"lookup","contract":"local.lookup@1","input":{"code":"code","offset":"offset"},
                    "output":{"/rows/0/rate":"rate","/rows/0/unit":"unit","/rows/0/start":"start",
                        "/rows/0/end":"end","/rows/0/rev":"rev","more":"more"}},
                {"op":"rules","version":1,"bindings":{"since":{"kind":"days","start":"start","end":"on"},
                    "until":{"kind":"days","start":"on","end":"end"}}},
                {"op":"rules","version":1,"bindings":{"valid":{"kind":"cel","source":format!("!more && since >= 0 && until > 0 && {units} > 0")}}},
                {"op":"branch","field":"valid","equals":true,"yes":[{"op":"set","into":"total","value":0}],"no":[{"op":"reject"}]},
                {"op":"rules","version":1,
                    "bindings":{"total":{"kind":"line_amount","quantity":units,"unit_price":"rate",
                    "price_currency":"unit","currency":currency,"scale":2,"rounding":rounding}}}
            ],"outputs":{"total":"total","rev":"rev"}}});
        let source = base.join("application.json");
        fs::write(&source, serde_json::to_vec(&definition).unwrap()).unwrap();
        let product = compile(&source, &registry, &base.join("out"), &Tools::qualified())
            .await
            .unwrap();
        println!("{app} quote {}", digest(&product.component));
        let k = kernel7();
        let bytes =
            fs::read(root().join("target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm"))
                .unwrap();
        let scopes = register_provider(
            &k,
            false,
            base.join("sql"),
            &[&migrate, &write, &lookup, &update],
            bytes.clone(),
        )
        .await;
        let db = Db { k, scopes };
        db.ok(&migrate, json!({})).await;
        let mut seed = json!({"request_id":"seed","id":"first","code":"standard","rate":rate,
            "unit":currency,"start":"2026-01-01","end":"2026-07-01"});
        db.ok(&write, seed.clone()).await;
        let state = base.join("state");
        fs::create_dir(&state).unwrap();
        let grants = ["fs:execution-store".into(), "execution-store.manage".into()];
        let binding = ExecutionStoreBinding {
            route: "execution-store".into(),
            contract: "fastgentic.execution-store@1".into(),
            principal: actor("execution-store", &grants),
        };
        register_contract(
            &db.k,
            "execution-store",
            binding.contract.clone(),
            &bytes,
            &grants,
            Some(&state),
        )
        .await;
        for route in ["lookup", "quote"] {
            let release = product
                .sign_entry(
                    route,
                    "fixture".into(),
                    &key(),
                    "acme".into(),
                    contract(route),
                    EXP,
                )
                .unwrap();
            db.k.register(route.into(), product.component.clone(), release)
                .await
                .unwrap();
        }
        for (id, code, date) in [
            ("original", "standard", "2026-01-01"),
            ("current", "standard", "2026-06-30"),
            ("expired", "standard", "2026-07-01"),
            ("missing", "absent", "2026-03-01"),
            ("ambiguous", "standard", "2026-01-01"),
        ] {
            if id == "ambiguous" {
                seed["id"] = json!("second");
                seed["request_id"] = json!("duplicate");
                db.ok(&write, seed.clone()).await;
            }
            let caller = actor("quote", &permissions);
            let input = json!({(units):quantity,"code":code,"on":date});
            db.k.start_execution(
                &binding,
                &caller,
                id.into(),
                "quote".into(),
                contract("quote"),
                input.to_string(),
                "test".into(),
            )
            .await
            .unwrap();
            for step in 1..=6 {
                let result =
                    db.k.drive_step(
                        &binding,
                        caller.clone(),
                        id.into(),
                        "worker".into(),
                        Default::default(),
                    )
                    .await
                    .unwrap();
                if id == "original" && step == 2 {
                    assert_eq!(result.status, Status::Runnable, "{result:?}");
                    let mut revised = seed.clone();
                    revised["expected"] = json!(1);
                    revised["rate"] = json!("1.00");
                    revised["request_id"] = json!("revise");
                    db.ok(&update, revised).await;
                }
                if result.status == Status::Runnable {
                    assert!(step < 6);
                    continue;
                }
                if id == "original" || id == "current" {
                    assert_eq!(result.status, Status::Completed, "{result:?}");
                    let actual: Value = serde_json::from_str(&result.output_json.unwrap()).unwrap();
                    assert_eq!(
                        actual,
                        if id == "original" {
                            json!({"rev":1,"total":expected})
                        } else {
                            json!({"rev":2,"total":quantity*100})
                        }
                    );
                } else {
                    assert_eq!(result.status, Status::Failed, "{result:?}");
                    assert_eq!(step, if id == "missing" { 2 } else { 5 });
                }
                break;
            }
        }
        permissions.retain(|scope| scope != &access);
        let denied = call(
            &db.k,
            "lookup",
            &permissions,
            json!({"code":"standard","offset":0}),
        )
        .await;
        assert!(
            matches!(&denied,StepResult::Failed(e) if e.code==ErrorCode::Denied),
            "{denied:?}"
        );
    }
}
