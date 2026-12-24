#[allow(dead_code)]
#[path = "../../kernel/tests/profile_support/mod.rs"]
mod support;
use fastgentic_compiler::{Product, Tools, compile};
use fastgentic_contracts::execution::{Execution, Request, Status};
use fastgentic_kernel::{ExecutionStoreBinding, Kernel, artifact::digest};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};
use support::*;

#[path = "work/signed.rs"]
mod work;
fn registry(base: &Path) -> PathBuf {
    registry_for(base, "target/build6", None)
}
fn registry_for(base: &Path, build: &str, permissions: Option<Value>) -> PathBuf {
    registry_from(
        base,
        build,
        permissions,
        include_str!("../../events/tests/registry.sha256"),
        "",
    )
}
fn registry_from(
    base: &Path,
    build: &str,
    permissions: Option<Value>,
    pins: &str,
    prefix: &str,
) -> PathBuf {
    let source = PathBuf::from(env::var_os("REGISTRY").unwrap());
    let reg = base.join("registry");
    fs::create_dir(&reg).unwrap();
    for name in [
        "router.json",
        "capability-router.wasm",
        "flow.extension.json",
    ] {
        if name == "flow.extension.json" && permissions.is_some() {
            fs::write(
                reg.join(name),
                include_bytes!("../../../docs/evidence/pc08/decision/flow.extension.json"),
            )
            .unwrap();
            continue;
        }
        let bytes = fs::read(source.join(name)).unwrap();
        assert!(
            pins.lines()
                .any(|line| line == format!("{}  {prefix}{name}", digest(&bytes)))
        );
        fs::write(reg.join(name), bytes).unwrap();
    }
    let path = reg.join("flow.extension.json");
    let mut ext: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    if let Some(grants) = permissions {
        ext["permissions"] = grants;
        ext["conformance"] = json!(["review"]);
    }
    for key in ["runtime", "lowering"] {
        let name = ext[key]["path"].as_str().unwrap();
        let file = reg.join(name);
        assert!(
            Command::new(Tools::qualified().wasm_tools)
                .arg("strip")
                .arg(root().join(build).join("wasm32-wasip3/release").join(name))
                .arg("-o")
                .arg(&file)
                .status()
                .unwrap()
                .success()
        );
        let hash = digest(&fs::read(file).unwrap());
        println!("{name} {hash}");
        ext[key]["sha256"] = json!(hash);
    }
    fs::write(path, serde_json::to_vec(&ext).unwrap()).unwrap();
    reg
}
async fn build(
    base: &Path,
    name: &str,
    def: &Value,
) -> Result<Product, fastgentic_compiler::Error> {
    let source = base.join(format!("{name}.json"));
    fs::write(&source, serde_json::to_vec(def).unwrap()).unwrap();
    let start = Instant::now();
    let product = compile(
        &source,
        &base.join("registry"),
        &base.join(name),
        &Tools::qualified(),
    )
    .await?;
    println!(
        "{name} {} {:?}",
        digest(&product.component),
        start.elapsed()
    );
    Ok(product)
}
async fn boot(base: &Path) -> (Kernel, ExecutionStoreBinding) {
    let bytes = fs::read(root().join("target/wasm32-wasip3/debug/sqlite-provider.wasm")).unwrap();
    assert_eq!(
        digest(&bytes),
        "beef7c5110c2a1c653b1f7558a047b7388a7981aba2dcb98141db81af001b80e"
    );
    boot_using(base, &bytes).await
}
async fn boot_using(base: &Path, bytes: &[u8]) -> (Kernel, ExecutionStoreBinding) {
    let k = kernel();
    let scopes = ["fs:execution-store".into(), "execution-store.manage".into()];
    let dir = base.join("state");
    fs::create_dir_all(&dir).unwrap();
    let interface = "fastgentic.execution-store@1".to_owned();
    register_contract(
        &k,
        "execution-store",
        interface.clone(),
        bytes,
        &scopes,
        Some(&dir),
    )
    .await;
    (
        k,
        ExecutionStoreBinding {
            route: "execution-store".into(),
            contract: interface,
            principal: actor("execution-store", &scopes),
        },
    )
}
async fn install(k: &Kernel, route: &str, p: &Product) {
    let release = p
        .sign_entry(
            route,
            "fixture".into(),
            &key(),
            "acme".into(),
            contract(route),
            EXP,
        )
        .unwrap();
    k.register_scoped(route.into(), p.component.clone(), release, vec![])
        .await
        .unwrap();
}
async fn drive(
    k: &Kernel,
    b: &ExecutionStoreBinding,
    id: &str,
    route: &str,
    input: Option<Value>,
) -> Execution {
    let principal = actor(route, &["invoke:save".into()]);
    if let Some(v) = input {
        k.start_execution(
            b,
            &principal,
            id.into(),
            route.into(),
            contract(route),
            v.to_string(),
            "policy@1".into(),
        )
        .await
        .unwrap();
    }
    for _ in 0..16 {
        let e = k
            .drive_step(
                b,
                principal.clone(),
                id.into(),
                "worker".into(),
                Default::default(),
            )
            .await
            .unwrap();
        if e.status != Status::Runnable {
            return e;
        }
    }
    panic!("unbounded execution")
}
async fn approve(k: &Kernel, b: &ExecutionStoreBinding, e: Execution) -> Execution {
    assert_eq!(e.status, Status::Waiting);
    let mut reviewer = actor("price", &["deliver:review".into()]);
    reviewer.actor = "reviewer".into();
    k.deliver_event(
        b,
        &reviewer,
        e.id.clone(),
        e.revision,
        "review".into(),
        format!("decision-{}", e.id),
        json!({"choice":"approve"}).to_string(),
    )
    .await
    .unwrap();
    drive(k, b, &e.id, "price", None).await
}
fn output(e: Execution) -> Value {
    assert_eq!(e.status, Status::Completed, "{e:?}");
    serde_json::from_str(&e.output_json.unwrap()).unwrap()
}

#[tokio::test]
#[ignore = "requires pinned WASI P3 registry, compiler tools and locally built components"]
async fn signed_rules() {
    let base = root()
        .join("target")
        .join(format!("flow-proof-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    registry(&base);
    let mut def: Value = serde_json::from_str(include_str!("rules/pricing.json")).unwrap();
    let old = build(&base, "old", &def).await.unwrap();
    let (k, b) = boot(&base).await;
    install(&k, "price", &old).await;
    let input = json!({"subtotal":10000});
    let waiting = drive(&k, &b, "old", "price", Some(input.clone())).await;
    assert_eq!(waiting.status, Status::Waiting, "{waiting:?}");
    drop(k);
    def["version"] = json!("1.1.0");
    def["capabilities"]["price"]["config"]["steps"][4]["bindings"]["tax"]["rate"] = json!("0.10");
    let new = build(&base, "new", &def).await.unwrap();
    assert_ne!(digest(&old.component), digest(&new.component));
    let (k, b) = boot(&base).await;
    install(&k, "price", &old).await;
    install(&k, "price", &new).await;
    let resumed = approve(&k, &b, waiting).await;
    assert_eq!(resumed.application_digest, digest(&old.component));
    assert_eq!(output(resumed), json!({"net":9000,"tax":1800}));
    for id in ["new", "replay"] {
        let e = approve(
            &k,
            &b,
            drive(&k, &b, id, "price", Some(input.clone())).await,
        )
        .await;
        assert_eq!(e.application_digest, digest(&new.component));
        assert_eq!(output(e), json!({"net":9000,"tax":900}));
    }
    def["capabilities"]["price"]["config"]["steps"][0]["bindings"]["valid"]["source"] =
        json!("missing > 0");
    assert!(matches!(
        build(&base, "bad", &def).await,
        Err(fastgentic_compiler::Error::Lowering)
    ));
    fs::remove_dir_all(base).unwrap();
}

fn effects(base: &Path, id: &str) -> String {
    assert!(id.bytes().all(|b| b.is_ascii_alphanumeric()));
    let result=Command::new("sqlite3").arg("-readonly").arg(base.join("state/executions.sqlite")).arg(format!("SELECT effect_id,target,input_digest,state FROM effects WHERE execution='{id}' ORDER BY effect_id")).output().unwrap();
    assert!(result.status.success());
    String::from_utf8(result.stdout).unwrap()
}

#[tokio::test]
#[ignore = "requires sqlite3, pinned WASI P3 registry, compiler tools and locally built components"]
async fn signed_effects() {
    let base = root()
        .join("target")
        .join(format!("effect-proof-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    registry(&base);
    let (k, b) = boot(&base).await;
    for (name, src) in [
        ("save", include_str!("rules/save.json")),
        ("schedule", include_str!("rules/schedule.json")),
    ] {
        install(
            &k,
            name,
            &build(&base, name, &serde_json::from_str(src).unwrap())
                .await
                .unwrap(),
        )
        .await;
    }
    let schedule =
        json!({"start":"2024-02-28","end":"2024-03-01","reserved":true,"key":"request1","due":0});
    let mut future = schedule.clone();
    future["due"] = json!(EXP);
    let e = drive(&k, &b, "future", "schedule", Some(future)).await;
    assert_eq!(e.status, Status::Waiting, "{e:?}");
    assert!(effects(&base, "future").is_empty());
    for id in ["first", "second"] {
        let e = drive(&k, &b, id, "schedule", Some(schedule.clone())).await;
        assert_eq!(e.subscription.as_deref(), Some("retry"), "{e:?}");
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        k.store_request(&b, &Request::WakeTimers { now })
            .await
            .unwrap();
        assert_eq!(
            output(drive(&k, &b, id, "schedule", None).await),
            json!({"days":2,"saved":false,"reserved":false})
        );
        let plan = effects(&base, id);
        println!("plan {id} {plan}");
        let args = serde_json::to_vec(&json!({"idempotency_key":"request1"})).unwrap();
        let pin = digest(&serde_json::to_vec(&("save", "local.save@1", args)).unwrap());
        assert_eq!(
            plan,
            format!("1:2.attempt.1|save|{pin}|receipt\n1:2.attempt.2|save|{pin}|receipt\n")
        );
    }
    let mut args = schedule;
    args["key"] = json!("success");
    let e = drive(&k, &b, "ok", "schedule", Some(args.clone())).await;
    assert_eq!(output(e), json!({"days":2,"saved":true,"reserved":true}));
    assert_eq!(effects(&base, "ok").lines().count(), 1);
    args["key"] = json!("uncertain");
    let e = drive(&k, &b, "unknown", "schedule", Some(args)).await;
    assert_eq!(e.subscription.as_deref(), Some("effects"), "{e:?}");
    let plan = effects(&base, "unknown");
    assert_eq!(plan.lines().count(), 1);
    assert!(plan.ends_with("|unknown\n"));
    println!("unresolved {plan}");
    fs::remove_dir_all(base).unwrap();
}

#[tokio::test]
#[ignore = "requires local PC-15.5 P3 registry, flow, validator and SQLite components"]
async fn signed_line_amounts() {
    let base = root().join(format!("target/line-amount-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    registry_from(
        &base,
        "target/pc155-guests",
        None,
        include_str!("../../../docs/evidence/pc15-5/registry.sha256"),
        "",
    );
    let bytes =
        fs::read(root().join("target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm"))
            .unwrap();
    let (k, b) = boot_using(&base, &bytes).await;
    for (app, route, quantity, price, currency, rounding, count, value, expected) in [
        (
            "travel",
            "fare",
            "seats",
            "fare_per_seat",
            "GBP",
            "half_away",
            3,
            "0.335",
            101,
        ),
        (
            "funding",
            "grant",
            "hours",
            "hourly_rate",
            "EUR",
            "half_even",
            5,
            "10.125",
            5062,
        ),
    ] {
        let def = json!({
          "schema_version":"1.0","application_id":app,"version":"1.0.0",
          "capabilities":{(route):{"kind":"fastgentic.flow@1","permissions":[],"config":{
            "fields":{(quantity):"integer",(price):"text","currency":"text","total":"integer",
              "on":"text","start":"text","cutoff":"text","renewal":"text","end":"text",
              "elapsed":"integer","remaining":"integer","since":"integer","until":"integer",
              "early":"boolean","late":"boolean","unique":"boolean","chosen":"text",
              "tier":"text","later":"text"},
            "inputs":[quantity,price,"currency","on","start","cutoff","renewal","end","tier","later"],
            "steps":[
              {"op":"rules","version":1,"bindings":{
                "elapsed":{"kind":"days","start":"start","end":"on"},
                "remaining":{"kind":"days","start":"on","end":"cutoff"},
                "since":{"kind":"days","start":"renewal","end":"on"},
                "until":{"kind":"days","start":"on","end":"end"}
              }},
              {"op":"rules","version":1,"bindings":{
                "early":{"kind":"cel","source":"elapsed >= 0 && remaining > 0"},
                "late":{"kind":"cel","source":"since >= 0 && until > 0"}
              }},
              {"op":"rules","version":1,"bindings":{
                "unique":{"kind":"cel","source":format!("early != late && {quantity} > 0")},
                "chosen":{"kind":"cel","source":format!("late ? later : ({quantity} >= 10 ? tier : {price})")}
              }},
              {"op":"branch","field":"unique","equals":true,"yes":[{"op":"set","into":"total","value":0}],"no":[{"op":"reject"}]},
              {"op":"rules","version":1,"bindings":{"total":{
              "kind":"line_amount","quantity":quantity,"unit_price":"chosen","price_currency":"currency",
              "currency":currency,"scale":2,"rounding":rounding
            }}}],
            "outputs":{"total":"total"}
          }}},
          "exports":{(route):{"protocols":[]}}
        });
        let product = build(&base, app, &def).await.unwrap();
        install(&k, route, &product).await;
        let mut input = json!({(quantity):count,(price):value,"currency":currency,
          "start":"2026-01-01","cutoff":"2026-04-01","renewal":"2026-04-01","end":"2026-07-01",
          "on":"2026-01-01","tier":"0.20","later":"1.25"});
        assert_eq!(
            output(drive(&k, &b, app, route, Some(input.clone())).await),
            json!({"total":expected})
        );
        for (key, amount, day, expected) in [
            ("tier", 10, "2026-03-31", 200),
            ("renewal", 2, "2026-04-01", 250),
        ] {
            let mut args = input.clone();
            args[quantity] = json!(amount);
            args["on"] = json!(day);
            assert_eq!(
                output(drive(&k, &b, &format!("{app}-{key}"), route, Some(args)).await),
                json!({"total":expected})
            );
        }
        for (key, field, invalid) in [
            ("overlap", "renewal", "2025-12-31"),
            ("gap", "on", "2026-07-01"),
            ("invalid", "on", "2026-02-30"),
            ("invalid-rate", price, "99999999999999999999999999999"),
        ] {
            let mut args = input.clone();
            args[field] = json!(invalid);
            assert_eq!(
                drive(&k, &b, &format!("{app}-{key}"), route, Some(args))
                    .await
                    .status,
                Status::Failed
            );
        }
        // Valid operands. Only the final conversion to minor units overflows.
        let mut overflow = input.clone();
        overflow[quantity] = json!(1_000_000_000);
        overflow["tier"] = json!("999999999");
        assert_eq!(
            drive(&k, &b, &format!("{app}-overflow"), route, Some(overflow))
                .await
                .status,
            Status::Failed
        );
        input["currency"] = json!("USD");
        let denied = drive(&k, &b, &format!("{app}-denied"), route, Some(input)).await;
        assert_eq!(denied.status, Status::Failed);
    }
}
