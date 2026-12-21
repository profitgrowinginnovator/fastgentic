//! An isolated evaluation must not pull new libraries into the product lock.
//! Admission requires an explicit reviewed name and version change here.
use std::collections::BTreeSet;
use toml_edit::DocumentMut;

fn packages(lock: &str, candidates: &BTreeSet<&str>) -> Vec<(String, String)> {
    let doc = lock.parse::<DocumentMut>().expect("Cargo-generated lock");
    doc["package"]
        .as_array_of_tables()
        .unwrap()
        .iter()
        .filter_map(|package| {
            let name = package["name"].as_str().unwrap();
            candidates.contains(name).then(|| {
                (
                    name.to_owned(),
                    package["version"].as_str().unwrap().to_owned(),
                )
            })
        })
        .collect()
}

#[test]
fn dependency_spikes_are_isolated() {
    let spike = include_str!("../../../spikes/pc01/Cargo.toml")
        .parse::<DocumentMut>()
        .unwrap();
    let mut candidates = spike["dependencies"]
        .as_table()
        .unwrap()
        .iter()
        .map(|(name, spec)| {
            assert_eq!(spec["optional"].as_bool(), Some(true));
            spec.get("package").and_then(|v| v.as_str()).unwrap_or(name)
        })
        .collect::<BTreeSet<_>>();
    assert!(!candidates.is_empty());
    // Block candidates rejected before runtime probing as well.
    candidates.extend(["openidconnect", "docling_rs", "a2a-sdk"]);
    // ADR 0053 admits optional JetStream, ADR 0055 admits Cedar and
    // ADR 0056 admits CEL and decimal arithmetic. Keep the pre-existing
    // transitive tracing pin and reject any other versions or candidates.
    // PC-12 admits the versioned MCP and A2A wire models in the P3 adapter.
    assert_eq!(
        packages(include_str!("../../../Cargo.lock"), &candidates),
        [
            ("a2a-lf", "0.4.4"),
            ("async-nats", "0.53.0"),
            ("cedar-policy", "4.16.0"),
            ("cel", "0.16.1"),
            ("rmcp", "3.16.0"),
            ("rust_decimal", "1.43.0"),
            ("tracing", "0.1.44"),
        ]
        .map(|(name, version)| (name.to_owned(), version.to_owned()))
    );
}

#[test]
fn transitive_or_duplicate_versions_remain_visible() {
    let lock = r#"
[[package]]
name = "one"
version = "1"
[[package]]
name = "one"
version = "2"
"#;
    assert_eq!(packages(lock, &BTreeSet::from(["one"])).len(), 2);
}
