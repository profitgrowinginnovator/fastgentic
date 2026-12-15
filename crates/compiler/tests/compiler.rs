use ed25519_dalek::SigningKey;
use fastgentic_compiler::{Artifact, Error, Extension, Tools, compile, json};
use fastgentic_kernel::{
    Kernel, Limits, Principal,
    artifact::{TrustRoot, TrustRoots, digest},
    contracts::{ABI, ErrorCode, MAX_DEFINITION_BYTES, MAX_PAYLOAD, StepResult},
};
use serde_json::{Value, json as value};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    process::Command,
};
const EXPIRY: u64 = 4_102_444_800_000;
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}
fn work(name: &str) -> PathBuf {
    let path = root().join("target/pr-03").join(name);
    if path.exists() {
        std::fs::remove_dir_all(&path).unwrap();
    }
    std::fs::create_dir_all(&path).unwrap();
    path
}
fn component(name: &str) -> Vec<u8> {
    std::fs::read(root().join("target/pr-03/components").join(name))
        .expect("build real compiler fixtures first")
}
fn extension(id: &str, filename: &str, bytes: &[u8]) -> Extension {
    Extension {
        id: id.into(),
        definition_schema: value!({"type":"object","required":["kind","config"],"additionalProperties":false,"properties":{"input_schema":{"type":"object"},"output_schema":{"type":"object"},"effects":{"type":"string"},"permissions":{"type":"array","items":{"type":"string"}},"kind":{"const":id},"config":{"type":"object","required":["prefix"],"properties":{"prefix":{"type":"string","maxLength":128},"ambient":{"type":"boolean"}},"additionalProperties":false}}}),
        input_schema: value!({"type":"object","required":["text"],"properties":{"text":{"type":"string","maxLength":4096}},"additionalProperties":false}),
        output_schema: value!({"type":"object","required":["text"],"properties":{"text":{"type":"string"}},"additionalProperties":false}),
        runtime: Artifact {
            path: filename.into(),
            sha256: digest(bytes),
            world: ABI.into(),
        },
        lowering: None,
        derived_contracts: false,
        requires: BTreeSet::new(),
        bindings: Default::default(),
        effects: "pure".into(),
        execution: "deterministic".into(),
        permissions: BTreeSet::new(),
        conformance: vec!["text-schema-and-roundtrip".into()],
    }
}
fn write_entry(registry: &Path, entry: &Extension) {
    std::fs::write(
        registry.join("entry.extension.json"),
        serde_json::to_vec_pretty(entry).unwrap(),
    )
    .unwrap();
}
fn setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = work(name);
    let registry = dir.join("registry");
    std::fs::create_dir(&registry).unwrap();
    let bytes = component("text.wasm");
    std::fs::write(registry.join("text.wasm"), &bytes).unwrap();
    write_entry(&registry, &extension("example.text@1", "text.wasm", &bytes));
    let sources = dir.join("sources");
    std::fs::create_dir(&sources).unwrap();
    for name in ["application.json", "base.json", "capabilities.json"] {
        std::fs::copy(root().join("examples/toy").join(name), sources.join(name)).unwrap();
    }
    (dir, sources.join("application.json"), registry)
}
async fn signed_kernel(
    product: &fastgentic_compiler::Product,
    limits: Limits,
) -> (Kernel, Principal) {
    let key = SigningKey::from_bytes(&[11; 32]);
    let roots: TrustRoots = [(
        "public-test-key".into(),
        TrustRoot {
            key: key.verifying_key(),
            valid_until_unix_ms: EXPIRY,
            revoked: false,
        },
    )]
    .into();
    let kernel = Kernel::new(roots, limits).unwrap();
    kernel
        .register(
            "app".into(),
            product.component.clone(),
            product
                .sign(
                    "public-test-key".into(),
                    &key,
                    "acme".into(),
                    "example.text@1".into(),
                    EXPIRY,
                )
                .unwrap(),
        )
        .await
        .unwrap();
    let principal = Principal {
        tenant: "acme".into(),
        actor: "alice".into(),
        scopes: ["invoke:app".into()].into(),
    };
    (kernel, principal)
}

async fn execute(product: &fastgentic_compiler::Product) -> (Vec<u8>, StepResult) {
    let (kernel, principal) = signed_kernel(product, Limits::default()).await;
    let exported = kernel
        .export_definition(principal.clone(), "app".into())
        .await
        .unwrap();
    let result = kernel
        .invoke(
            principal,
            "app".into(),
            "example.text@1".into(),
            "compiled-test".into(),
            br#"{"text":"Ada"}"#.to_vec(),
            tokio_util::sync::CancellationToken::new(),
        )
        .await;
    (exported, result)
}
fn output(result: StepResult) -> Value {
    match result {
        StepResult::Completed(value) => serde_json::from_slice(&value).unwrap(),
        other => panic!("{other:?}"),
    }
}
#[tokio::test]
async fn real_composition_roundtrip_and_reproducible_build() {
    let (dir, source, registry) = setup("roundtrip");
    let mut application = json::parse(&std::fs::read(&source).unwrap()).unwrap();
    application["records"] = value!({"example": {"schema": "record-v1"}});
    application["actions"] = value!({"preview": {"capability": "main"}});
    application["ui"] = value!({
        "main": {"spec": {"root":"actions","elements": {
            "actions": {
                "type":"RecordDetail",
                "props":{"title":"Example","rows":[{"label":"Text","value":"Hello Ada"}]},
                "on":{"select":{"action":"preview","params":{"action":"literal action value","actions":"literal"}}}
            }
        }}}
    });
    std::fs::write(&source, serde_json::to_vec(&application).unwrap()).unwrap();
    let first = compile(&source, &registry, &dir.join("first"), &Tools::qualified())
        .await
        .unwrap();
    let second = compile(&source, &registry, &dir.join("second"), &Tools::qualified())
        .await
        .unwrap();
    assert_eq!(
        first.component, second.component,
        "pinned WAC build must repeat byte-for-byte"
    );
    assert_eq!(first.definition, second.definition);
    assert!(
        String::from_utf8(first.definition.clone())
            .unwrap()
            .contains("184467440737095516161234567890")
    );
    assert!(
        String::from_utf8(first.definition.clone())
            .unwrap()
            .contains("1.2300e-40")
    );
    let (exported, result) = execute(&first).await;
    assert_eq!(
        exported, first.definition,
        "canonical JSON bytes must round-trip through actual WASM"
    );
    let canonical = json::parse(&exported).unwrap();
    assert_eq!(canonical["records"], application["records"]);
    assert_eq!(canonical["actions"], application["actions"]);
    assert_eq!(canonical["ui"], application["ui"]);
    assert_eq!(output(result), value!({"text":"Hello Ada"}));
    assert_eq!(first.lock.sources.len(), 3);
    let canonical_source = dir.join("canonical-source.json");
    std::fs::write(&canonical_source, &exported).unwrap();
    let rebuilt = compile(
        &canonical_source,
        &registry,
        &dir.join("rebuilt"),
        &Tools::qualified(),
    )
    .await
    .unwrap();
    assert_eq!(first.component, rebuilt.component);
    let bytes = component("upper.wasm");
    std::fs::write(registry.join("replacement.wasm"), &bytes).unwrap();
    write_entry(
        &registry,
        &extension("example.text@1", "replacement.wasm", &bytes),
    );
    assert!(matches!(
        compile(
            &canonical_source,
            &registry,
            &dir.join("drift"),
            &Tools::qualified()
        )
        .await,
        Err(Error::Digest)
    ));
}
#[tokio::test]
async fn unsupported_application_version_reports_a_migration() {
    let dir = work("application-version");
    let source = dir.join("application.json");
    let definition = value!({
        "schema_version":"0.1", "application_id":"test", "version":"1.0.0",
        "capabilities":{"main":{}}
    });
    std::fs::write(&source, serde_json::to_vec(&definition).unwrap()).unwrap();
    assert!(matches!(
        compile(
            &source,
            &dir.join("unused-registry"),
            &dir.join("output"),
            &Tools::qualified()
        )
        .await,
        Err(Error::Invalid(
            "unsupported application schema version; migrate to 1.0"
        ))
    ));
}

#[tokio::test]
async fn repeated_includes_are_idempotent_and_deterministic() {
    let (dir, source, registry) = setup("repeated-includes");
    std::fs::write(
        &source,
        br#"{"$include":["base.json","base.json","capabilities.json"]}"#,
    )
    .unwrap();
    let product = compile(&source, &registry, &dir.join("output"), &Tools::qualified())
        .await
        .unwrap();
    assert_eq!(product.lock.sources.len(), 3);
}

#[tokio::test]
async fn modular_definitions_scale_beyond_the_runtime_payload_limit() {
    let (dir, source, registry) = setup("large-definition");
    std::fs::write(
        &source,
        br#"{"$include":["base.json","capabilities.json","large-a.json","large-b.json"]}"#,
    )
    .unwrap();
    for (name, key) in [("large-a.json", "a"), ("large-b.json", "b")] {
        std::fs::write(
            source.parent().unwrap().join(name),
            serde_json::to_vec(&value!({"tests": {key: "x".repeat(40_000)}})).unwrap(),
        )
        .unwrap();
    }
    let product = compile(&source, &registry, &dir.join("output"), &Tools::qualified())
        .await
        .unwrap();
    assert!(product.definition.len() > MAX_PAYLOAD);
    assert!(product.definition.len() <= MAX_DEFINITION_BYTES);
    assert_eq!(product.lock.sources.len(), 5);
    let (exported, result) = execute(&product).await;
    assert_eq!(exported, product.definition);
    assert_eq!(output(result), value!({"text": "Hello Ada"}));
    let oversized = source.parent().unwrap().join("large-a.json");
    std::fs::write(
        oversized,
        serde_json::to_vec(&value!({"tests": {"a": "x".repeat(MAX_PAYLOAD)}})).unwrap(),
    )
    .unwrap();
    let rejected = dir.join("oversized");
    assert!(matches!(
        compile(&source, &registry, &rejected, &Tools::qualified()).await,
        Err(Error::Invalid("file size limit"))
    ));
    assert!(!rejected.exists());
}

#[tokio::test]
async fn signed_definition_export_enforces_its_size_and_scope() {
    let (dir, source, registry) = setup("definition-export-budget");
    let work = dir.join("output");
    let tools = Tools::qualified();
    let mut product = compile(&source, &registry, &work, &tools).await.unwrap();
    for (length, expected) in [
        (MAX_DEFINITION_BYTES, Ok(MAX_DEFINITION_BYTES)),
        (MAX_DEFINITION_BYTES + 1, Err(ErrorCode::InvalidInput)),
    ] {
        // The test component returns a sized list backed by zeroed guest
        // memory. No oversized application source or host buffer is needed.
        let descriptor = [8u32.to_le_bytes(), (length as u32).to_le_bytes()]
            .concat()
            .iter()
            .map(|byte| format!("\\{byte:02x}"))
            .collect::<String>();
        let pages = (length + 8).div_ceil(65_536);
        std::fs::write(
            work.join("test-data.wat"),
            format!(
                r#"(component
                  (core module $m
                    (memory (export "mem") {pages})
                    (data (i32.const 0) "{descriptor}")
                    (func (export "read") (result i32) (i32.const 0)))
                  (core instance $i (instantiate $m))
                  (func $read (result (list u8))
                    (canon lift (core func $i "read") (memory (core memory $i "mem"))))
                  (instance $data (export "get" (func $read)) (export "get-lowered" (func $read)))
                  (export "fastgentic:definition/data@0.1.0" (instance $data)))"#
            ),
        )
        .unwrap();
        for (tool, args) in [
            (
                &tools.wasm_tools,
                &["parse", "test-data.wat", "-o", "test-data.wasm"][..],
            ),
            (
                &tools.wac,
                &[
                    "compose",
                    "compose.wac",
                    "--dep",
                    "fastgentic:data=test-data.wasm",
                    "--dep",
                    "fastgentic:runtime0=runtime0.wasm",
                    "-o",
                    "test-app.wasm",
                ][..],
            ),
        ] {
            let output = Command::new(tool)
                .current_dir(&work)
                .args(args)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        product.component = std::fs::read(work.join("test-app.wasm")).unwrap();
        // The toy guest copies the complete list across another component
        // before returning it. Give this fixture enough fuel to reach the
        // host size check while keeping the other defaults.
        let limits = Limits {
            fuel: 40_000_000,
            ..Limits::default()
        };
        let (kernel, mut principal) = signed_kernel(&product, limits).await;
        assert_eq!(
            kernel
                .export_definition(principal.clone(), "app".into())
                .await
                .map(|bytes| bytes.len()),
            expected
        );
        principal.scopes.clear();
        assert_eq!(
            kernel.export_definition(principal, "app".into()).await,
            Err(ErrorCode::Denied)
        );
    }
}

#[tokio::test]
async fn catalogue_and_action_references_fail_closed() {
    let (dir, source, registry) = setup("catalogue-validation");
    let mut definition = json::parse(&std::fs::read(&source).unwrap()).unwrap();
    definition["actions"] = value!({"preview": {"capability": "missing"}});
    std::fs::write(&source, serde_json::to_vec(&definition).unwrap()).unwrap();
    assert!(matches!(
        compile(&source, &registry, &dir.join("action"), &Tools::qualified()).await,
        Err(Error::Invalid("unresolved action capability"))
    ));

    definition["actions"] = value!({"preview": {"capability": "main"}});
    definition["ui"] = value!({
        "main": {"spec": {"component":"NotInstalled@1"}}
    });
    std::fs::write(&source, serde_json::to_vec(&definition).unwrap()).unwrap();
    assert!(matches!(
        compile(
            &source,
            &registry,
            &dir.join("component"),
            &Tools::qualified()
        )
        .await,
        Err(Error::Schema)
    ));

    definition["ui"] = value!({
        "main": {"spec": {"component":"RecordDetail@1","path":"../outside"}}
    });
    std::fs::write(&source, serde_json::to_vec(&definition).unwrap()).unwrap();
    assert!(matches!(
        compile(&source, &registry, &dir.join("path"), &Tools::qualified()).await,
        Err(Error::Invalid("forbidden UI resource"))
    ));
}

#[tokio::test]
async fn render_tree_rejects_unresolved_events_repeated_children_and_orphans() {
    let (dir, source, registry) = setup("render-tree");
    let mut application = json::parse(&std::fs::read(&source).unwrap()).unwrap();
    for (spec, message) in [
        (
            value!({"root":"view","elements":{"view":{
                "type":"Answer","props":{"text":"ok"},"on":{"select":{"action":"unknown"}}
            }}}),
            "unresolved action",
        ),
        (
            value!({"root":"view","elements":{
                "view":{"type":"Answer","props":{"text":"ok"},"children":["leaf","leaf"]},
                "leaf":{"type":"Answer","props":{"text":"leaf"}}
            }}),
            "UI cycle or repeated child",
        ),
        (
            value!({"root":"view","elements":{
                "view":{"type":"Answer","props":{"text":"ok"}},
                "leaf":{"type":"Answer","props":{"text":"leaf"}}
            }}),
            "unreachable UI element",
        ),
    ] {
        application["ui"] = value!({"main":{"spec":spec}});
        std::fs::write(&source, serde_json::to_vec(&application).unwrap()).unwrap();
        assert!(matches!(
            compile(&source, &registry, &dir.join("output"), &Tools::qualified()).await,
            Err(Error::Invalid(actual)) if actual == message
        ));
    }
}

#[tokio::test]
async fn existing_signed_resource_and_mcp_form_descriptors_still_compile() {
    let (dir, source, registry) = setup("compatible-presentation");
    let mut application = json::parse(&std::fs::read(&source).unwrap()).unwrap();
    let house = json::parse(include_bytes!(
        "../../../examples/house-buying/application.json"
    ))
    .unwrap();
    let invoice = json::parse(include_bytes!(
        "../../../examples/invoice/application-mcp.json"
    ))
    .unwrap();
    application["ui"] =
        value!({"review":house["ui"]["review"],"validate":invoice["ui"]["validate"]});
    application["actions"] = value!({"preview": {"capability": "main"}});
    std::fs::write(&source, serde_json::to_vec(&application).unwrap()).unwrap();
    let compiled = compile(&source, &registry, &dir.join("output"), &Tools::qualified())
        .await
        .unwrap();
    assert_eq!(
        json::parse(&compiled.definition).unwrap()["ui"],
        application["ui"]
    );
}

#[tokio::test]
async fn dependency_cycles_are_rejected_before_composition() {
    let (dir, source, registry) = setup("dependency-cycle");
    let bytes = component("text.wasm");
    let mut first = extension("example.first@1", "text.wasm", &bytes);
    let mut second = extension("example.second@1", "text.wasm", &bytes);
    first.requires.insert(second.id.clone());
    second.requires.insert(first.id.clone());
    write_entry(&registry, &first);
    std::fs::write(
        registry.join("second.extension.json"),
        serde_json::to_vec(&second).unwrap(),
    )
    .unwrap();
    std::fs::write(
        source.parent().unwrap().join("capabilities.json"),
        br#"{"capabilities":{"main":{"kind":"example.first@1","config":{"prefix":"Hello "}}}}"#,
    )
    .unwrap();
    assert!(matches!(
        compile(&source, &registry, &dir.join("output"), &Tools::qualified()).await,
        Err(Error::Invalid("component cycle"))
    ));
}

#[tokio::test]
async fn new_extension_without_host_or_compiler_rebuild() {
    let (dir, source, registry) = setup("extension");
    let compiler = PathBuf::from(env!("CARGO_BIN_EXE_fastgentic-compiler"));
    let host = root().join("target/debug/fastgentic-host");
    let compiler_before = digest(&std::fs::read(&compiler).unwrap());
    let host_before = digest(&std::fs::read(&host).unwrap());
    let command = |out: &Path| {
        let result = Command::new(&compiler)
            .args(["build"])
            .arg(&source)
            .arg(&registry)
            .arg(out)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    };
    command(&dir.join("original"));
    let bytes = component("upper.wasm");
    std::fs::write(registry.join("upper.wasm"), &bytes).unwrap();
    let manifest = extension("independent.uppercase@1", "upper.wasm", &bytes);
    std::fs::write(
        registry.join("upper.extension.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    std::fs::write(source.parent().unwrap().join("capabilities.json"),br#"{"capabilities":{"main":{"kind":"independent.uppercase@1","config":{"prefix":"Hello "}}}}"#).unwrap();
    command(&dir.join("extended"));
    assert_eq!(digest(&std::fs::read(&compiler).unwrap()), compiler_before);
    assert_eq!(digest(&std::fs::read(&host).unwrap()), host_before);
    let product = compile(
        &source,
        &registry,
        &dir.join("execute"),
        &Tools::qualified(),
    )
    .await
    .unwrap();
    let (exported, result) = execute(&product).await;
    assert_eq!(exported, product.definition);
    assert_eq!(output(result), value!({"text":"HELLO ADA"}));
    std::fs::write(dir.join("frozen-digests.json"),serde_json::to_vec_pretty(&value!({"host_before":host_before,"host_after":digest(&std::fs::read(host).unwrap()),"compiler_before":compiler_before,"compiler_after":digest(&std::fs::read(compiler).unwrap())})).unwrap()).unwrap();
}
#[tokio::test]
async fn reject_unknown_schema_missing_dependency_digest_and_wit() {
    let (dir, source, registry) = setup("negatives");
    let bytes = component("text.wasm");
    let base = extension("example.text@1", "text.wasm", &bytes);
    let mut invalid = base.clone();
    invalid.id = "other.kind@1".into();
    write_entry(&registry, &invalid);
    assert!(matches!(
        compile(
            &source,
            &registry,
            &dir.join("unknown"),
            &Tools::qualified()
        )
        .await,
        Err(Error::UnknownKind)
    ));
    invalid = base.clone();
    invalid.definition_schema = value!({"type":"not-a-type"});
    write_entry(&registry, &invalid);
    assert!(matches!(
        compile(&source, &registry, &dir.join("schema"), &Tools::qualified()).await,
        Err(Error::Schema)
    ));
    invalid = base.clone();
    invalid.requires.insert("absent.provider@1".into());
    write_entry(&registry, &invalid);
    assert!(matches!(
        compile(
            &source,
            &registry,
            &dir.join("missing"),
            &Tools::qualified()
        )
        .await,
        Err(Error::UnknownKind)
    ));
    invalid = base.clone();
    invalid.runtime.sha256 = "0".repeat(64);
    write_entry(&registry, &invalid);
    assert!(matches!(
        compile(&source, &registry, &dir.join("digest"), &Tools::qualified()).await,
        Err(Error::Digest)
    ));
    invalid = base.clone();
    let incompatible = component("incompatible.wasm");
    std::fs::write(registry.join("bad.wasm"), &incompatible).unwrap();
    invalid.runtime.path = "bad.wasm".into();
    invalid.runtime.sha256 = digest(&incompatible);
    write_entry(&registry, &invalid);
    assert!(
        compile(&source, &registry, &dir.join("wit"), &Tools::qualified())
            .await
            .is_err()
    );
    write_entry(&registry, &base);
    std::fs::write(&source, br#"{"$include":["../outside.json"]}"#).unwrap();
    std::fs::write(dir.join("outside.json"), b"{}").unwrap();
    assert!(
        compile(&source, &registry, &dir.join("escape"), &Tools::qualified())
            .await
            .is_err()
    );
    std::fs::write(&source, br#"{"$include":["application.json"]}"#).unwrap();
    assert!(
        compile(&source, &registry, &dir.join("cycle"), &Tools::qualified())
            .await
            .is_err()
    );
}
#[tokio::test]
async fn actual_lowering_and_ambient_authority_denial() {
    let (dir, source, registry) = setup("lowering");
    let bytes = component("text.wasm");
    let lower = component("lowering.wasm");
    std::fs::write(registry.join("lowering.wasm"), &lower).unwrap();
    let mut entry = extension("example.text@1", "text.wasm", &bytes);
    entry.lowering = Some(Artifact {
        path: "lowering.wasm".into(),
        sha256: digest(&lower),
        world: ABI.into(),
    });
    write_entry(&registry, &entry);
    let product = compile(
        &source,
        &registry,
        &dir.join("lowered"),
        &Tools::qualified(),
    )
    .await
    .unwrap();
    let (_, result) = execute(&product).await;
    assert_eq!(output(result), value!({"text":"HELLO Ada"}));
    assert!(
        product
            .lock
            .components
            .contains_key("example.text@1#lowering")
    );
    std::fs::write(source.parent().unwrap().join("capabilities.json"),br#"{"capabilities":{"main":{"kind":"example.text@1","config":{"prefix":"Hello ","ambient":true}}}}"#).unwrap();
    assert!(matches!(
        compile(&source, &registry, &dir.join("denied"), &Tools::qualified()).await,
        Err(Error::Lowering)
    ));
}
#[test]
fn duplicate_keys_are_never_silently_overwritten() {
    assert!(json::parse(br#"{"capabilities":{"main":1,"main":2}}"#).is_err());
}

#[tokio::test]
async fn declared_permission_order_does_not_change_signed_definition() {
    let (dir, source, registry) = setup("permission-order");
    let bytes = component("text.wasm");
    let mut entry = extension("example.text@1", "text.wasm", &bytes);
    entry.permissions = ["record:read".into(), "record:inspect".into()].into();
    write_entry(&registry, &entry);
    let module = source.parent().unwrap().join("capabilities.json");
    let mut value = json::parse(&std::fs::read(&module).unwrap()).unwrap();
    let tools = Tools::qualified();
    let mut products = Vec::new();
    for permissions in [
        ["record:read", "record:inspect"],
        ["record:inspect", "record:read"],
    ] {
        value["capabilities"]["main"]["permissions"] = value!(permissions);
        std::fs::write(&module, serde_json::to_vec(&value).unwrap()).unwrap();
        products.push(
            compile(&source, &registry, &dir.join("out"), &tools)
                .await
                .unwrap(),
        );
    }
    assert_eq!(products[0].definition, products[1].definition);
    assert_eq!(products[0].component, products[1].component);
    value["capabilities"]["main"]["permissions"] = value!(["record:read", "record:read"]);
    std::fs::write(&module, serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(matches!(
        compile(&source, &registry, &dir.join("duplicate"), &tools).await,
        Err(Error::Invalid("duplicate capability permission"))
    ));
}

#[tokio::test]
async fn static_dependencies_must_accept_the_entrys_effective_grants() {
    let (dir, source, registry) = setup("binding-permissions");
    let bytes = component("text.wasm");
    let mut caller = extension("example.text@1", "text.wasm", &bytes);
    caller.permissions.insert("invoice:read".into());
    let mut intermediate = extension("example.format@1", "text.wasm", &bytes);
    intermediate.permissions = caller.permissions.clone();
    let leaf = extension("example.dictionary@1", "text.wasm", &bytes);
    for (parent, dependency) in [
        (&mut caller, intermediate.id.clone()),
        (&mut intermediate, leaf.id.clone()),
    ] {
        parent.requires.insert(dependency.clone());
        parent.bindings.insert(
            "helper".into(),
            fastgentic_compiler::Binding {
                dependency,
                export: ABI.into(),
            },
        );
    }
    write_entry(&registry, &caller);
    for (name, entry) in [("format", intermediate), ("dictionary", leaf)] {
        std::fs::write(
            registry.join(format!("{name}.extension.json")),
            serde_json::to_vec(&entry).unwrap(),
        )
        .unwrap();
    }
    assert!(matches!(
        compile(&source, &registry, &dir.join("out"), &Tools::qualified()).await,
        Err(Error::Invalid("static dependency permission ceiling"))
    ));
}
