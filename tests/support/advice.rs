//! Test-only authorization and application fixtures shared by the guest and policy tests.
use super::support::*;
use fastgentic_kernel::{Kernel, artifact::digest};
use serde_json::{Value, json};
pub async fn worker(k: &Kernel, person: &str, scopes: &[String], request: Value) -> Value {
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
    value(
        submit(&format!(
            "{person}-{}",
            &digest(&serde_json::to_vec(&request).unwrap())[..16]
        ))
        .await,
    )
}
pub const CASES: [(&str, &str, &str); 2] = [
    (
        include_str!("../../crates/compiler/tests/work/sale.json"),
        "e64abdcef5bd93c66f2538c452ff5285e801b05c6ddf4601bbe20a948bcc5510",
        "price",
    ),
    (
        include_str!("../../crates/compiler/tests/work/discount.json"),
        "dddfb7b469c62a9e50ef3d1c49e3140c8d472bef2d79a5982ec70dac67e872db",
        "percentage",
    ),
];
pub async fn admission(
    bytes: &[u8],
    (source, policy_hash, field): (&str, &str, &str),
) -> (tempfile::TempDir, Value, Value, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let policy = &serde_json::from_str::<Value>(source).unwrap()["capabilities"]["review"]["config"]
        ["steps"][0]["policy"];
    let mut instruction = json!({"controller":"operator","subject":"record","release":digest(bytes),"expires_ms":EXP,
            "workers":[{"actor":"analyst","firm":"office","policy":policy_hash}]});
    instruction.sort_all_objects();
    let pin = digest(&serde_json::to_vec(&json!(["acme", instruction])).unwrap());
    let mut directory = json!({"activation":instruction,"workers":[{"actor":"analyst","firm":"office","capacity":1,"roles":[],"qualifications":[],"clearance":["record"]}],
            "evidence":[{"subject":"record","title":"Summary","preview":"Verified version","source":{"original":digest(b"fixture original"),"extraction":digest(b"fixture extraction")}}]});
    directory.sort_all_objects();
    let scopes = |s: String| vec!["fs:workforce".to_string(), s];
    let init = scopes(format!(
        "workforce:initialize:{}",
        digest(&serde_json::to_vec(&directory).unwrap())
    ));
    let control = scopes(format!("workforce:activate:{pin}"));
    let start = scopes(format!("workforce:start:{policy_hash}"));
    let k = kernel();
    register(
        &k,
        "workforce",
        bytes,
        &[init.clone(), control.clone(), start.clone()].concat(),
        Some(dir.path()),
    )
    .await;
    worker(
        &k,
        "directory",
        &init,
        json!({"work":"initialize","directory":directory}),
    )
    .await;
    worker(
        &k,
        "operator",
        &control,
        json!({"work":"activation","instruction":instruction,"expected":0,"active":true}),
    )
    .await;
    let item=worker(&k,"requester",&start,json!({"work":"start","step":0,"policy":policy,"proposal":{"subject":"record","document":digest(b"Verified version"),"effect":"a".repeat(64),"facts":{(field):15}}})).await;
    drop(k);
    let expected = json!({"task":item["task"],"revision":item["revision"],"binding":item["binding"],"request":"first","generation":1,"original":digest(b"fixture original"),"extraction":digest(b"fixture extraction")});
    let key = digest(&serde_json::to_vec(&("discover-v1", "acme", "analyst", &pin, 1)).unwrap());
    let mut discovery = scopes(format!("workforce:observe:{pin}"));
    discovery.push(format!("workforce:discover:{key}"));
    let finder = kernel();
    register(&finder, "workforce", bytes, &discovery, Some(dir.path())).await;
    let candidate = worker(
        &finder,
        "analyst",
        &discovery,
        json!({"work":"next_advice","instruction":instruction,"generation":1,"policy":policy}),
    )
    .await;
    drop(finder);
    assert_eq!(
        candidate,
        json!({"available":true,"task":item["task"],"revision":item["revision"]})
    );
    let event = digest(
        &serde_json::to_vec(&json!([
            "prepare-v1",
            "acme",
            "analyst",
            pin,
            1,
            candidate["task"],
            candidate["revision"],
            "first"
        ]))
        .unwrap(),
    );
    let mut read = scopes(format!("workforce:observe:{pin}"));
    read.push(format!("workforce:prepare:{event}"));
    let reader = kernel();
    register(&reader, "workforce", bytes, &read, Some(dir.path())).await;
    let prepared = worker(
        &reader,
        "analyst",
        &read,
        json!({
            "work":"prepare_advice","instruction":instruction,"generation":1,
            "task":candidate["task"],"revision":candidate["revision"],"request":"first"
        }),
    )
    .await;
    drop(reader);
    assert_eq!(prepared, json!({"ticket":expected}));
    let ticket = prepared["ticket"].clone();
    let auth = digest(
        &serde_json::to_vec(&json!([
            "advice-v1",
            "acme",
            "analyst",
            pin,
            1,
            item["task"],
            item["revision"],
            item["binding"],
            ticket["original"],
            ticket["extraction"],
            "first"
        ]))
        .unwrap(),
    );
    let mut grants = scopes(format!("workforce:observe:{pin}"));
    grants.push(format!("workforce:reserve:{auth}"));
    (dir, instruction, ticket, grants)
}
