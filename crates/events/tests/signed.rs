use ed25519_dalek::SigningKey;
use fastgentic_compiler::{Tools, compile};
use fastgentic_host::{HostOperation, ResidentHost};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
const EXPIRY: u64 = 4_102_444_800_000;
fn write(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
}
fn verify(base: &Path, list: &str) {
    for line in list.lines() {
        let (pin, file) = line.split_once("  ").unwrap();
        assert_eq!(
            hex::encode(Sha256::digest(fs::read(base.join(file)).unwrap())),
            pin,
            "fixture changed: {file}"
        );
    }
}
async fn fixture(base: &Path) -> (ResidentHost, String, String) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let kit = PathBuf::from(env::var_os("REPLAY_KIT").unwrap())
        .canonicalize()
        .unwrap();
    let registry = PathBuf::from(env::var_os("REGISTRY").unwrap());
    verify(&kit, include_str!("kit.sha256"));
    verify(&registry, include_str!("registry.sha256"));
    let invoice = compile(
        &root.join("tests/invoice.json"),
        &registry,
        &base.join("invoice-out"),
        &Tools::qualified(),
    )
    .await
    .unwrap();
    let invoice_digest = hex::encode(Sha256::digest(&invoice.component));
    println!("invoice pin={invoice_digest}");
    let product = compile(
        &root.join("tests/travel/application.json"),
        &registry,
        &base.join("out"),
        &Tools::qualified(),
    )
    .await
    .unwrap();
    let pin = hex::encode(Sha256::digest(&product.component));
    let key = SigningKey::from_bytes(&[73; 32]);
    fs::write(base.join("application.wasm"), &product.component).unwrap();
    let mut d: Value =
        serde_json::from_slice(&fs::read(kit.join("deployment.template.json")).unwrap()).unwrap();
    d["trust_roots"]["fixture"] = json!({"public_key":hex::encode(key.verifying_key().as_bytes()),"valid_until_unix_ms":EXPIRY,"revoked":false});
    let routes = d["routes"].as_object_mut().unwrap();
    routes.retain(|id, _| id == "execution-store" || id == "sql");
    for route in routes.values_mut() {
        for field in ["component", "release"] {
            route[field] = json!(kit.join(route[field].as_str().unwrap()));
        }
    }
    fs::write(base.join("invoice.wasm"), &invoice.component).unwrap();
    fs::write(
        base.join("intake.release.json"),
        invoice
            .sign_entry(
                "intake",
                "fixture".into(),
                &key,
                "local".into(),
                "invoice.intake@1".into(),
                EXPIRY,
            )
            .unwrap(),
    )
    .unwrap();
    routes.insert(
        "intake".into(),
        json!({"release":"intake.release.json","component":"invoice.wasm"}),
    );
    for id in ["itinerary", "open_case"] {
        let file = format!("{id}.release.json");
        fs::write(
            base.join(&file),
            product
                .sign_entry(
                    id,
                    "fixture".into(),
                    &key,
                    "local".into(),
                    format!("travel.{id}@1"),
                    EXPIRY,
                )
                .unwrap(),
        )
        .unwrap();
        routes.insert(
            id.into(),
            json!({"release":file,"component":"application.wasm"}),
        );
    }
    d["identities"]["caller"]["scopes"]
        .as_array_mut()
        .unwrap()
        .extend(
            [
                "invoke:intake",
                "events:emit:invoices",
                "events:consume:invoices",
                "events:inspect:invoices",
                "invoke:itinerary",
                "events:consume:journeys",
                "events:emit:journeys",
                "events:inspect:journeys",
                "events:replay:journeys",
            ]
            .map(|s| json!(s)),
        );
    d["identities"]["traveller"] =
        json!({"tenant":"local","actor":"traveller","scopes":["deliver:traveller_decision"]});
    fs::create_dir_all(base.join("state/executions")).unwrap();
    fs::create_dir_all(base.join("state/business")).unwrap();
    fs::create_dir(base.join("statements")).unwrap();
    for file in ["open_case.sql", "confirm_open.sql"] {
        fs::copy(
            kit.join("seed/statements").join(file),
            base.join("statements").join(file),
        )
        .unwrap();
    }
    fs::copy(
        kit.join("seed/business.sqlite"),
        base.join("state/business/business.sqlite"),
    )
    .unwrap();
    let path = base.join("deployment.json");
    write(&path, &d);
    println!("compiled pin={pin}");
    let host = ResidentHost::load(&path).await.unwrap();
    println!("host ready");
    (host, pin, invoice_digest)
}
use ed25519_dalek::Signer;
use fastgentic_events::{Admission, Journal};
#[cfg(feature = "jetstream")]
mod support;
fn install(bus: &mut Journal, plan: &Value, key: &SigningKey) -> String {
    let raw = serde_json::to_vec(plan).unwrap();
    let signature = key.sign(&[b"fastgentic.subscription.v1\0".as_slice(), &raw].concat());
    bus.install(&raw, &signature.to_bytes()).unwrap()
}
#[tokio::test]
#[ignore = "requires qualified P3 registry and replay kit"]
async fn signed() {
    let work = tempfile::tempdir().unwrap();
    let (host, pin, invoice_digest) = fixture(work.path()).await;
    let key = SigningKey::from_bytes(&[31; 32]);
    let mut plan: Value = serde_json::from_str(include_str!("travel/subscription.json")).unwrap();
    plan["digest"] = json!(pin);
    for case in ["local", "broker"] {
        #[cfg(not(feature = "jetstream"))]
        if case == "broker" {
            continue;
        }
        let path = work.path().join(format!("{case}.db"));
        let open = || Journal::open(&path, "local", "journeys", key.verifying_key()).unwrap();
        let mut bus = open();
        let original = install(&mut bus, &plan, &key);
        let body=serde_json::to_vec(&json!({"specversion":"1.0","id":case,"source":"urn:operator:rail","subject":case,"tenant":"local","time":"2026-12-20T09:00:00Z","dataschema":"urn:travel:disruption:1","type":"travel.disruption","correlation":"journey-1","data":{"reference":case,"service":"FG101","request":"Evening","confirmed":true}})).unwrap();
        assert!(bus.emit(&host, "traveller", &body, None).await.is_err());
        let Admission::Queued(id) = bus.emit(&host, "caller", &body, None).await.unwrap() else {
            panic!()
        };
        assert_eq!(
            bus.emit(&host, "caller", &body, None).await.unwrap(),
            Admission::Duplicate(id.clone())
        );
        #[cfg(feature = "jetstream")]
        let server = if case == "broker" {
            Some(support::Server::start(&bus).await)
        } else {
            None
        };
        #[cfg(feature = "jetstream")]
        let transport = if let Some(server) = &server {
            Some(server.bind(&bus).await)
        } else {
            None
        };
        transfer(
            &mut bus,
            #[cfg(feature = "jetstream")]
            transport.as_ref(),
        )
        .await;
        drop(bus); // Let the execution store commit the first business step, then lose its reply.
        let input =
            json!({"case_id":case,"original_flight":"FG101","preference":"Evening"}).to_string();
        let lost = host
            .consume_event(
                "caller",
                fastgentic_host::EventInvocation {
                    tenant: "local",
                    subscription: "journeys",
                    route: "itinerary",
                    contract: "travel.itinerary@1",
                    capability: "itinerary",
                    digest: &pin,
                    policy: "local",
                    key: &id,
                    input: &input,
                },
            )
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&lost).unwrap()["status"],
            "runnable"
        );
        drop(lost);
        let mut bus = open();
        let task = bus.step(&host).await.unwrap().unwrap();
        assert_eq!(task.state, "waiting");
        let mut revised = plan.clone();
        revised["revision"] = json!(2);
        revised["emit"]["kind"] = json!("journey.changed");
        let new = install(&mut bus, &revised, &key);
        assert_ne!(original, new);
        println!("{case} upgrade {original} -> {new}");
        let execution = task.execution.unwrap();
        assert!(matches!(
            bus.emit(&host, "caller", &body, None).await.unwrap(),
            Admission::Duplicate(_)
        ));
        let status = host
            .dispatch(
                "caller",
                HostOperation::Status {
                    execution: execution.clone(),
                },
            )
            .await
            .unwrap();
        let state: Value = serde_json::from_slice(&status).unwrap();
        assert_eq!(state["subscription"], "traveller_decision");
        host.dispatch(
            "traveller",
            HostOperation::Deliver {
                execution: execution.clone(),
                revision: state["revision"].as_u64().unwrap(),
                subscription: "traveller_decision".into(),
                event_id: format!("choice-{case}"),
                payload: r#"{"choice":"train-1840"}"#.into(),
            },
        )
        .await
        .unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(1010)).await;
        for _ in 0..4 {
            let status = bus.step(&host).await.unwrap().unwrap();
            println!("{case} status {status:?}");
            assert_eq!(status.pin, original);
            if status.state == "done" {
                break;
            }
        }
        let emitted = bus.emission(&host, "caller", &id).await.unwrap();
        assert_eq!(emitted.kind, "journey.reviewed");
        assert_eq!(emitted.data["selected"], "train-1840");
        assert_eq!(emitted.causation.as_deref(), Some(case));
        let business =
            rusqlite::Connection::open(work.path().join("state/business/business.sqlite")).unwrap();
        assert_eq!(
            business
                .query_row(
                    "SELECT count(*) FROM disruption WHERE case_id=?",
                    [case],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            1
        );

        let store =
            rusqlite::Connection::open(work.path().join("state/executions/executions.sqlite"))
                .unwrap();
        let receipts: i64 = store
            .query_row(
                "SELECT count(*) FROM effects WHERE execution=? AND receipt IS NOT NULL",
                [&execution],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(receipts, 2);
        println!("{case} effect receipts {receipts}");
        let mut fresh: Value = serde_json::from_slice(&body).unwrap();
        fresh["id"] = json!(format!("{case}-new"));
        fresh["data"]["reference"] = fresh["id"].clone();
        bus.emit(&host, "caller", &serde_json::to_vec(&fresh).unwrap(), None)
            .await
            .unwrap();
        transfer(
            &mut bus,
            #[cfg(feature = "jetstream")]
            transport.as_ref(),
        )
        .await;
        let changed = bus.step(&host).await.unwrap().unwrap();
        assert_eq!(changed.pin, new);
        assert_eq!(changed.state, "ready");
    }
    let mut invoices = Journal::open(
        &work.path().join("billing.db"),
        "local",
        "invoices",
        key.verifying_key(),
    )
    .unwrap();
    let billing = json!({"version":1,"revision":1,"tenant":"local","subscription":"invoices","consumer":"caller","emitter":"developer","source":"urn:billing:book","schema":"urn:billing:invoice:1","kind":"invoice.created","fields":{"number":"text"},"mapping":{"invoice":"number"},"filter":{},"digest":invoice_digest,"route":"intake","capability":"intake","contract":"invoice.intake@1","policy":"local","attempts":2,"retry_ms":100,"dead_letter":"review","emit":{"kind":"invoice.check","schema":"urn:billing:check:1","mapping":{"required":"review"}}});
    install(&mut invoices, &billing, &key);
    let invoice = json!({"specversion":"1.0","id":"i-1","source":"urn:billing:book","tenant":"local","subject":"invoice","type":"invoice.created","dataschema":"urn:billing:invoice:1","time":"2026-12-20T10:00:00Z","correlation":"i-1","data":{"number":"001"}});
    let Admission::Queued(id) = invoices
        .emit(
            &host,
            "caller",
            &serde_json::to_vec(&invoice).unwrap(),
            None,
        )
        .await
        .unwrap()
    else {
        panic!()
    };
    assert!(invoices.transfer_local().unwrap());
    for _ in 0..3 {
        let state = invoices.step(&host).await.unwrap().unwrap();
        println!("invoice {}", state.state);
        if state.state == "done" {
            break;
        }
    }
    assert_eq!(
        invoices.emission(&host, "caller", &id).await.unwrap().data["required"],
        true
    );
}

async fn transfer(
    bus: &mut Journal,
    #[cfg(feature = "jetstream")] transport: Option<&fastgentic_events::jetstream::Broker>,
) {
    #[cfg(feature = "jetstream")]
    if let Some(broker) = transport {
        assert!(broker.publish(bus).await.unwrap());
        assert!(broker.receive(bus).await.unwrap());
        return;
    }
    assert!(bus.transfer_local().unwrap());
}
