use fastgentic_kernel::{Kernel, Limits, resources::ResourcePolicy};
use serde_json::{Value, json};
use std::path::Path;
#[test]
fn schema_and_runtime_validate_trusted_policy() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |name: &str| {
        serde_json::from_slice::<Value>(&std::fs::read(root.join(name)).unwrap()).unwrap()
    };
    let schema = read("architecture/resource-policy.schema.json");
    let validator = jsonschema::options()
        .with_draft(jsonschema::Draft::Draft202012)
        .build(&schema)
        .unwrap();
    let example = read("examples/infrastructure/resource-policy.json");
    assert!(validator.is_valid(&example));
    let policy: ResourcePolicy = serde_json::from_value(example.clone()).unwrap();
    Kernel::with_policy(Default::default(), Limits::default(), policy).unwrap();
    for path in [
        "/host/stores",
        "/application/budget/memory_bytes",
        "/infrastructure/budget/table_elements",
    ] {
        let mut invalid = example.clone();
        *invalid.pointer_mut(path).unwrap() = json!(1);
        assert!(
            Kernel::with_policy(
                Default::default(),
                Limits::default(),
                serde_json::from_value(invalid).unwrap()
            )
            .is_err()
        );
    }
    let mut legacy = example.clone();
    legacy["application"]["store"]
        .as_object_mut()
        .unwrap()
        .remove("component_instances");
    let legacy: ResourcePolicy = serde_json::from_value(legacy).unwrap();
    assert_eq!(legacy.application.store.component_instances, 512);
    let mut empty = example.clone();
    empty["application"]["store"]["component_instances"] = json!(0);
    assert!(!validator.is_valid(&empty));
    assert!(
        Kernel::with_policy(
            Default::default(),
            Limits::default(),
            serde_json::from_value(empty).unwrap()
        )
        .is_err()
    );
    let mut unknown = example;
    unknown["application"]["store"]["unlimited"] = json!(true);
    assert!(!validator.is_valid(&unknown));
    assert!(serde_json::from_value::<ResourcePolicy>(unknown).is_err());
}
