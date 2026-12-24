use crate::{Error, json, sandbox};
use ed25519_dalek::{Signer, SigningKey};
use fastgentic_kernel::{
    artifact::{self, Manifest, SignedRelease},
    contracts::{ABI, MAX_DEFINITION_BYTES, MAX_PAYLOAD},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json as value};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

const MAX_MODULES: usize = 32;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub path: PathBuf,
    pub sha256: String,
    pub world: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub dependency: String,
    pub export: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extension {
    pub id: String,
    pub definition_schema: Value,
    pub input_schema: Value,
    pub output_schema: Value,
    pub runtime: Artifact,
    pub lowering: Option<Artifact>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub derived_contracts: bool,
    pub requires: BTreeSet<String>,
    pub bindings: BTreeMap<String, Binding>,
    pub effects: String,
    pub execution: String,
    pub permissions: BTreeSet<String>,
    pub conformance: Vec<String>,
}
#[derive(Serialize, Deserialize)]
pub struct Lock {
    pub schema: u32,
    pub definition_sha256: String,
    pub sources: BTreeMap<String, String>,
    pub components: BTreeMap<String, Artifact>,
    pub manifests: BTreeMap<String, String>,
    pub graph: BTreeMap<String, BTreeSet<String>>,
}
pub struct Tools {
    pub wac: PathBuf,
    pub wasm_tools: PathBuf,
}
impl Tools {
    pub fn qualified() -> Self {
        let root = PathBuf::from(
            std::env::var("P3_DEV_ROOT")
                .unwrap_or_else(|_| "/private/tmp/fastgentic-p3-qualification".into()),
        );
        Self {
            wac: root.join("wac/bin/wac"),
            wasm_tools: root.join("wasm-tools-1.264.0-aarch64-macos/wasm-tools"),
        }
    }
}
pub struct Product {
    pub component: Vec<u8>,
    pub definition: Vec<u8>,
    pub lock: Lock,
    pub capability: String,
    pub permissions: BTreeSet<String>,
}
impl Product {
    pub fn sign(
        &self,
        key_id: String,
        key: &SigningKey,
        tenant: String,
        contract: String,
        expiry: u64,
    ) -> Result<Vec<u8>, Error> {
        self.sign_entry(&self.capability, key_id, key, tenant, contract, expiry)
    }
    pub fn sign_entry(
        &self,
        entry: &str,
        key_id: String,
        key: &SigningKey,
        tenant: String,
        contract: String,
        expiry: u64,
    ) -> Result<Vec<u8>, Error> {
        let def = json::parse_bounded(&self.definition, MAX_DEFINITION_BYTES)?;
        let config = def["capabilities"]
            .get(entry)
            .ok_or(Error::Invalid("unknown capability"))?;
        let permissions = serde_json::from_value(config["permissions"].clone())?;
        let manifest = serde_json::to_string(&Manifest {
            schema: 1,
            abi: ABI.into(),
            sha256: artifact::digest(&self.component),
            tenant,
            capability: entry.to_owned(),
            contract,
            max_grants: permissions,
            valid_until_unix_ms: expiry,
        })?;
        let signature = hex::encode(key.sign(manifest.as_bytes()).to_bytes());
        Ok(serde_json::to_vec(&SignedRelease {
            key_id,
            manifest,
            signature,
        })?)
    }
}
fn read(path: &Path, limit: usize) -> Result<Vec<u8>, Error> {
    let mut bytes = vec![];
    std::fs::File::open(path)?
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(Error::Invalid("file size limit"));
    }
    Ok(bytes)
}
fn local(root: &Path, path: &Path) -> Result<PathBuf, Error> {
    if path.is_absolute() {
        return Err(Error::Invalid("absolute dependency path"));
    }
    let resolved = root.join(path).canonicalize()?;
    if !resolved.starts_with(root) {
        return Err(Error::Invalid("dependency escapes source root"));
    }
    Ok(resolved)
}
// A deployment can request a handle named "api_key". Only the names at
// this exact schema location are declarations. Scan their bodies as usual.
fn check_application_inputs(definition: &Value) -> Result<(), Error> {
    if let Some(deployment) = definition.get("deployment") {
        // Bundle the referenced schemas so compilation never follows a URL.
        let mut document: Value =
            serde_json::from_str(include_str!("../../../docs/demos/deployment.schema.json"))
                .map_err(|_| Error::Schema)?;
        for (name, bytes) in [
            (
                "launch",
                include_str!("../../../docs/demos/manifest.schema.json"),
            ),
            (
                "descriptor",
                include_str!("../../../docs/demos/descriptor.schema.json"),
            ),
        ] {
            document["$defs"][name] = serde_json::from_str(bytes).map_err(|_| Error::Schema)?;
        }
        let validator = jsonschema::options()
            .with_draft(jsonschema::Draft::Draft202012)
            .build(&document)
            .map_err(|_| Error::Schema)?;
        let needs_migration = deployment.pointer("/launch/requires/0").is_some();
        if !validator.is_valid(deployment)
            || needs_migration != deployment.get("record_migrations").is_some()
        {
            return Err(Error::Invalid("invalid deployment declaration"));
        }
    }
    let path = "/deployment/requirements/secrets";
    if definition.pointer(path).is_none() {
        return no_remote_or_secrets(definition);
    }
    let mut checked = definition.clone();
    let declarations = checked
        .pointer_mut(path)
        .and_then(Value::as_object_mut)
        .ok_or(Error::Invalid("expected secret declarations"))?;
    for declaration in declarations.values() {
        let fields = declaration
            .as_object()
            .ok_or(Error::Invalid("expected secret declaration"))?;
        if fields
            .keys()
            .any(|key| !matches!(key.as_str(), "description" | "required" | "required_when"))
        {
            return Err(Error::Invalid("unsupported secret declaration field"));
        }
        no_remote_or_secrets(declaration)?;
    }
    declarations.clear();
    no_remote_or_secrets(&checked)
}

fn no_remote_or_secrets(value: &Value) -> Result<(), Error> {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                if [
                    "api_key",
                    "password",
                    "access_token",
                    "private_key",
                    "client_secret",
                ]
                .contains(&key.as_str())
                {
                    return Err(Error::Invalid(
                        "credential values must be injected separately",
                    ));
                }
                if key == "$ref" && !value.as_str().is_some_and(|s| s.starts_with('#')) {
                    return Err(Error::Invalid("external schema references are forbidden"));
                }
                no_remote_or_secrets(value)?;
            }
        }
        Value::Array(values) => {
            for value in values {
                no_remote_or_secrets(value)?;
            }
        }
        _ => (),
    }
    Ok(())
}
fn schema(schema: &Value, value: Option<&Value>) -> Result<(), Error> {
    no_remote_or_secrets(schema)?;
    let validator = jsonschema::options()
        .with_draft(jsonschema::Draft::Draft202012)
        .build(schema)
        .map_err(|_| Error::Schema)?;
    if value.is_some_and(|value| !validator.is_valid(value)) {
        return Err(Error::Schema);
    }
    Ok(())
}
fn application_schema() -> Value {
    serde_json::from_str(include_str!("../../../schemas/application.schema.json"))
        .expect("checked-in application schema must be valid JSON")
}

fn validate_render_spec(
    spec: &Value,
    actions: &serde_json::Map<String, Value>,
) -> Result<(), Error> {
    if let Some(fields) = spec.get("fields").and_then(Value::as_array) {
        let mut names = BTreeSet::new();
        if fields
            .iter()
            .any(|field| !names.insert(field["field"].as_str()))
        {
            return Err(Error::Invalid("duplicate UI record field"));
        }
    }
    let Some(elements) = spec.get("elements").and_then(Value::as_object) else {
        // The other variants are the installed record descriptor and bounded
        // legacy resource/form descriptors.
        return Ok(());
    };
    if serde_json::to_vec(spec)?.len() > 65_536 {
        return Err(Error::Invalid("UI presentation byte budget"));
    }
    let root = spec["root"].as_str().ok_or(Error::Invalid("UI root"))?;
    fn visit<'a>(
        id: &'a str,
        depth: usize,
        elements: &'a serde_json::Map<String, Value>,
        visited: &mut BTreeSet<&'a str>,
    ) -> Result<(), Error> {
        if depth > 16 {
            return Err(Error::Invalid("UI depth"));
        }
        if !visited.insert(id) {
            return Err(Error::Invalid("UI cycle or repeated child"));
        }
        let element = elements
            .get(id)
            .ok_or(Error::Invalid("UI child reference"))?;
        if let Some(children) = element.get("children").and_then(Value::as_array) {
            for child in children {
                let id = child.as_str().ok_or(Error::Invalid("UI child reference"))?;
                visit(id, depth + 1, elements, visited)?;
            }
        }
        Ok(())
    }
    let mut visited = BTreeSet::new();
    visit(root, 1, elements, &mut visited)?;
    if visited.len() != elements.len() {
        return Err(Error::Invalid("unreachable UI element"));
    }
    let mut placed_actions = BTreeSet::new();
    for element in elements.values() {
        let kind = element["type"].as_str().ok_or(Error::Invalid("UI type"))?;
        if matches!(
            kind,
            "Heading"
                | "StatusBadge"
                | "RecordTable"
                | "ConversationTable"
                | "PagedTable"
                | "BarChart"
                | "KPI"
                | "PresentationState"
                | "ActionButton"
        ) && element["children"]
            .as_array()
            .is_some_and(|children| !children.is_empty())
        {
            return Err(Error::Invalid("UI leaf children"));
        }
        if kind == "ActionButton" {
            let id = element["props"]["actionId"]
                .as_str()
                .ok_or(Error::Invalid("UI action binding"))?;
            if element["on"]["press"]["action"] != id || !placed_actions.insert(id) {
                return Err(Error::Invalid("UI action binding"));
            }
        }
        if kind == "PagedTable" {
            let columns = element["props"]["columns"]
                .as_array()
                .ok_or(Error::Invalid("UI table columns"))?;
            let mut fields = BTreeSet::new();
            if columns.iter().any(|column| {
                column["field"]
                    .as_str()
                    .is_none_or(|field| !fields.insert(field))
            }) {
                return Err(Error::Invalid("UI duplicate table field"));
            }
        }
        if kind == "RecordTable" {
            let props = &element["props"];
            let headers = props["headers"]
                .as_array()
                .ok_or(Error::Invalid("UI table headers"))?;
            let rows = props["rows"]
                .as_array()
                .ok_or(Error::Invalid("UI table rows"))?;
            let mut ids = BTreeSet::new();
            if rows.iter().any(|row| {
                row["id"].as_str().is_none_or(|id| !ids.insert(id))
                    || row["cells"]
                        .as_array()
                        .is_none_or(|cells| cells.len() != headers.len())
            }) {
                return Err(Error::Invalid("UI table rows"));
            }
        }
        if let Some(events) = element.get("on").and_then(Value::as_object) {
            for event in events.values() {
                let handlers = event
                    .as_array()
                    .map_or(std::slice::from_ref(event), Vec::as_slice);
                for handler in handlers {
                    if handler["action"]
                        .as_str()
                        .is_none_or(|action| !actions.contains_key(action))
                    {
                        return Err(Error::Invalid("unresolved action"));
                    }
                }
            }
        }
    }
    Ok(())
}

fn validate_ui(value: &Value, actions: &serde_json::Map<String, Value>) -> Result<(), Error> {
    fn reject_unsafe_keys(value: &Value) -> Result<(), Error> {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    if matches!(
                        key.as_str(),
                        "__proto__"
                            | "prototype"
                            | "constructor"
                            | "path"
                            | "file"
                            | "file_path"
                            | "filesystem_path"
                            | "html"
                            | "script"
                            | "javascript"
                            | "css"
                    ) {
                        return Err(Error::Invalid("forbidden UI resource"));
                    }
                    reject_unsafe_keys(value)?;
                }
            }
            Value::Array(values) => {
                for value in values {
                    reject_unsafe_keys(value)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    reject_unsafe_keys(value)?;
    let views = value.as_object().ok_or(Error::Invalid("UI"))?;
    let catalogue: Value =
        serde_json::from_str(include_str!("../../../schemas/json-render.schema.json"))
            .expect("checked-in JSON-render schema must be valid JSON");
    let validator = jsonschema::options()
        .with_draft(jsonschema::Draft::Draft202012)
        .build(&catalogue)
        .map_err(|_| Error::Schema)?;
    for view in views.values() {
        let spec = if let Some(spec) = view.get("spec") {
            let fields = view.as_object().ok_or(Error::Invalid("UI spec wrapper"))?;
            if fields.keys().any(|key| {
                !matches!(
                    key.as_str(),
                    "spec" | "text_bindings" | "observation_bindings"
                )
            }) {
                return Err(Error::Invalid("UI spec wrapper"));
            }
            if let Some(bindings) = fields.get("text_bindings") {
                let bindings: Vec<fastgentic_contracts::presentation::TextBinding> =
                    serde_json::from_value(bindings.clone())?;
                let mut paths = BTreeSet::new();
                if bindings.len() > 32
                    || bindings
                        .iter()
                        .any(|binding| !binding.valid_for(spec) || !paths.insert(&binding.target))
                {
                    return Err(Error::Invalid("UI text binding"));
                }
            }
            if let Some(bindings) = fields.get("observation_bindings") {
                let bindings: fastgentic_contracts::presentation::ObservationBindings =
                    serde_json::from_value(bindings.clone())?;
                if !bindings.valid() {
                    return Err(Error::Invalid("UI observation binding"));
                }
            }
            spec
        } else {
            view
        };
        if !validator.is_valid(spec) {
            return Err(Error::Schema);
        }
        validate_render_spec(spec, actions)?;
    }
    Ok(())
}

fn validate_action_references(
    value: &Value,
    capabilities: &serde_json::Map<String, Value>,
) -> Result<(), Error> {
    let empty_actions = serde_json::Map::new();
    let actions = value
        .get("actions")
        .map(|actions| actions.as_object().ok_or(Error::Invalid("actions")))
        .transpose()?
        .unwrap_or(&empty_actions);
    for action in actions.values() {
        let capability = action
            .get("capability")
            .and_then(Value::as_str)
            .ok_or(Error::Invalid("action capability"))?;
        if !capabilities.contains_key(capability) {
            return Err(Error::Invalid("unresolved action capability"));
        }
        if let Some(event) = action.get("execution_event") {
            let event: fastgentic_contracts::presentation::EventAction =
                serde_json::from_value(event.clone())?;
            if !event.valid() {
                return Err(Error::Invalid("invalid execution event action"));
            }
        }
    }
    if let Some(conversations) = value.get("conversations").and_then(Value::as_object)
        && conversations
            .keys()
            .any(|capability| !capabilities.contains_key(capability))
    {
        return Err(Error::Invalid("unresolved conversation capability"));
    }
    fn walk(value: &Value, actions: &serde_json::Map<String, Value>) -> Result<(), Error> {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    if matches!(key.as_str(), "action" | "action_id") {
                        let action = value.as_str().ok_or(Error::Invalid("action reference"))?;
                        if !actions.contains_key(action) {
                            return Err(Error::Invalid("unresolved action"));
                        }
                    } else if key == "actions" {
                        let actions_list = value.as_array().ok_or(Error::Invalid("action list"))?;
                        if actions_list.iter().any(|action| {
                            action
                                .as_str()
                                .is_none_or(|action| !actions.contains_key(action))
                        }) {
                            return Err(Error::Invalid("unresolved action"));
                        }
                    }
                    walk(value, actions)?;
                }
            }
            Value::Array(values) => {
                for value in values {
                    walk(value, actions)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    if let Some(ui) = value.get("ui") {
        validate_ui(ui, actions)?;
    }
    for key in ["flows", "agents", "human", "rag", "queries", "commands"] {
        if let Some(section) = value.get(key) {
            walk(section, actions)?;
        }
    }
    Ok(())
}

fn validate_application(definition: &Value) -> Result<(), Error> {
    if definition
        .get("schema_version")
        .is_some_and(|version| version != &value!("1.0"))
    {
        return Err(Error::Invalid(
            "unsupported application schema version; migrate to 1.0",
        ));
    }
    schema(&application_schema(), Some(definition))?;
    let capabilities = definition["capabilities"]
        .as_object()
        .ok_or(Error::Invalid("capabilities"))?;
    validate_action_references(definition, capabilities)
}

fn merge(left: &mut Value, right: Value) -> Result<(), Error> {
    let (Value::Object(left), Value::Object(right)) = (left, right) else {
        return Err(Error::Invalid("modules must be objects"));
    };
    for (key, value) in right {
        if let Some(prior) = left.get_mut(&key) {
            if prior.is_object() && value.is_object() {
                merge(prior, value)?;
            } else if prior != &value {
                return Err(Error::Invalid("conflicting module values"));
            }
        } else {
            left.insert(key, value);
        }
    }
    Ok(())
}
#[derive(Clone)]
struct Module {
    definition: Value,
    depth: usize,
}

fn source(
    root: &Path,
    path: &Path,
    stack: &mut BTreeSet<PathBuf>,
    sources: &mut BTreeMap<String, String>,
    cache: &mut BTreeMap<PathBuf, Module>,
) -> Result<Module, Error> {
    const MAX_DEPTH: usize = 16;

    let full = local(root, path)?;
    if let Some(module) = cache.get(&full) {
        if stack.len() + module.depth > MAX_DEPTH {
            return Err(Error::Invalid("module depth"));
        }
        return Ok(module.clone());
    }
    if stack.len() >= MAX_DEPTH {
        return Err(Error::Invalid("module depth"));
    }
    if !stack.insert(full.clone()) {
        return Err(Error::Invalid("module cycle"));
    }
    if sources.len() >= MAX_MODULES {
        return Err(Error::Invalid("module count"));
    }
    let bytes = read(&full, MAX_PAYLOAD)?;
    sources.insert(
        full.strip_prefix(root)
            .map_err(|_| Error::Invalid("source root"))?
            .to_string_lossy()
            .into_owned(),
        artifact::digest(&bytes),
    );
    let mut value = json::parse(&bytes)?;
    let includes = value
        .as_object_mut()
        .ok_or(Error::Invalid("application must be object"))?
        .remove("$include");
    let mut definition = value!({});
    let mut depth = 1;
    if let Some(includes) = includes {
        let includes = includes.as_array().ok_or(Error::Invalid("include list"))?;
        if includes.len() > MAX_MODULES {
            return Err(Error::Invalid("include count"));
        }
        for include in includes {
            let include = include.as_str().ok_or(Error::Invalid("include path"))?;
            let relative = full
                .parent()
                .ok_or(Error::Invalid("module directory"))?
                .strip_prefix(root)
                .map_err(|_| Error::Invalid("module root"))?
                .join(include);
            let module = source(root, &relative, stack, sources, cache)?;
            depth = depth.max(1 + module.depth);
            merge(&mut definition, module.definition)?;
        }
    }
    merge(&mut definition, value)?;
    stack.remove(&full);
    let module = Module { definition, depth };
    cache.insert(full, module.clone());
    Ok(module)
}
fn registry(root: &Path) -> Result<BTreeMap<String, (Extension, String)>, Error> {
    let mut registry = BTreeMap::new();
    let mut remaining_bytes = match std::env::var("FASTGENTIC_REGISTRY_BYTE_BUDGET") {
        Ok(value) => value
            .parse::<usize>()
            .map_err(|_| Error::Invalid("registry byte budget"))?,
        Err(std::env::VarError::NotPresent) => 4 * 1024 * 1024,
        Err(_) => return Err(Error::Invalid("registry byte budget")),
    };
    let mut files = std::fs::read_dir(root)?
        .map(|v| v.map(|v| v.path()))
        .collect::<Result<Vec<_>, _>>()?;
    files.sort();
    for path in files {
        if !path
            .file_name()
            .is_some_and(|v| v.to_string_lossy().ends_with(".extension.json"))
        {
            continue;
        }
        let bytes = read(&path, MAX_PAYLOAD.min(remaining_bytes))?;
        remaining_bytes -= bytes.len();
        let value = json::parse(&bytes)?;
        no_remote_or_secrets(&value)?;
        let extension: Extension = serde_json::from_value(value)?;
        if extension.id.is_empty()
            || extension.id.len() > 128
            || !extension
                .id
                .split('@')
                .next()
                .is_some_and(|name| name.contains(':') || name.contains('.'))
            || !extension.id.contains('@')
            || extension.runtime.world.is_empty()
            || extension.conformance.is_empty()
            || extension.permissions.len() > 64
        {
            return Err(Error::Invalid("extension manifest"));
        }
        schema(&extension.definition_schema, None)?;
        schema(&extension.input_schema, None)?;
        schema(&extension.output_schema, None)?;
        if extension.effects.is_empty() || extension.execution.is_empty() {
            return Err(Error::Invalid("execution metadata"));
        }
        let digest = artifact::digest(&bytes);
        if registry
            .insert(extension.id.clone(), (extension, digest))
            .is_some()
        {
            return Err(Error::Invalid("duplicate kind"));
        }
    }
    Ok(registry)
}
fn resolve(
    id: &str,
    registry: &BTreeMap<String, (Extension, String)>,
    active: &mut BTreeSet<String>,
    order: &mut Vec<String>,
) -> Result<(), Error> {
    if order.iter().any(|item| item == id) {
        return Ok(());
    }
    if !active.insert(id.into()) {
        return Err(Error::Invalid("component cycle"));
    }
    let (entry, _) = registry.get(id).ok_or(Error::UnknownKind)?;
    for dependency in &entry.requires {
        resolve(dependency, registry, active, order)?;
    }
    for binding in entry.bindings.values() {
        if !entry.requires.contains(&binding.dependency) {
            return Err(Error::Invalid("undeclared binding dependency"));
        }
    }
    active.remove(id);
    order.push(id.into());
    Ok(())
}
// A WAC-bound dependency executes inside its caller's store. The host can
// attenuate grants at a dispatch boundary, but cannot do so at an internal call.
fn check_binding_permissions(
    root: &Extension,
    grants: &BTreeSet<String>,
    registry: &BTreeMap<String, (Extension, String)>,
) -> Result<(), Error> {
    let mut stack = vec![root];
    let mut visited = BTreeSet::new();
    while let Some(entry) = stack.pop() {
        if !visited.insert(&entry.id) {
            continue;
        }
        if !grants.is_subset(&entry.permissions) {
            return Err(Error::Invalid("static dependency permission ceiling"));
        }
        for binding in entry.bindings.values() {
            stack.push(
                &registry
                    .get(&binding.dependency)
                    .ok_or(Error::UnknownKind)?
                    .0,
            );
        }
    }
    Ok(())
}
fn artifact(root: &Path, reference: &Artifact) -> Result<Vec<u8>, Error> {
    let bytes = read(&local(root, &reference.path)?, 32 * 1024 * 1024)?;
    if artifact::digest(&bytes) != reference.sha256 {
        return Err(Error::Digest);
    }
    if bytes.get(..8) != Some(b"\0asm\x0d\0\x01\0") {
        return Err(Error::Incompatible);
    }
    Ok(bytes)
}
fn tool(path: &Path, args: &[String], directory: &Path) -> Result<(), Error> {
    let log =
        std::fs::File::create(directory.join(
            format!("{}.log",path.file_name().ok_or(Error::Composition)?.to_string_lossy()),
        ))?;
    let mut command = Command::new(path);
    command
        .args(args)
        .current_dir(directory)
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    // Poll the process rather than letting a tool hang the compiler indefinitely.
    let mut child = command.spawn()?;
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(Error::Composition)
            };
        }
        if start.elapsed() > std::time::Duration::from_secs(30) {
            child.kill()?;
            child.wait()?;
            return Err(Error::Composition);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
/// Embed a canonical definition behind the existing WIT data interface.
pub fn embed_definition(input: &Path, out: &Path) -> Result<(), Error> {
    let bytes = read(input, MAX_DEFINITION_BYTES)?;
    let value = json::parse_bounded(&bytes, MAX_DEFINITION_BYTES)?;
    no_remote_or_secrets(&value)?;
    let canonical = json::canonical(&value)?;
    if canonical.len() > MAX_DEFINITION_BYTES {
        return Err(Error::Invalid("definition size"));
    }
    std::fs::write(out, data_component(&canonical, &canonical))?;
    Ok(())
}
fn data_component(definition: &[u8], lowered: &[u8]) -> String {
    let escape = |bytes: &[u8]| {
        bytes
            .iter()
            .map(|b| format!("\\{b:02x}"))
            .collect::<String>()
    };
    let mut descriptor = 16u32.to_le_bytes().to_vec();
    descriptor.extend((definition.len() as u32).to_le_bytes());
    descriptor.extend((16 + definition.len() as u32).to_le_bytes());
    descriptor.extend((lowered.len() as u32).to_le_bytes());
    let mut payload = definition.to_vec();
    payload.extend(lowered);
    let pages = (payload.len() + 16).div_ceil(65_536).max(1);
    format!(
        r#"(component
        (core module $m
          (memory (export "memory") {pages})
          (data (i32.const 0) "{}")
          (data (i32.const 16) "{}")
          (func (export "get") (result i32) (i32.const 0))
          (func (export "get-lowered") (result i32) (i32.const 8)))
        (core instance $i (instantiate $m))
        (func $get (result (list u8)) (canon lift (core func $i "get") (memory (core memory $i "memory"))))
        (func $lowered (result (list u8)) (canon lift (core func $i "get-lowered") (memory (core memory $i "memory"))))
        (instance $data (export "get" (func $get)) (export "get-lowered" (func $lowered)))
        (export "fastgentic:definition/data@0.1.0" (instance $data)))"#,
        escape(&descriptor),
        escape(&payload)
    )
}
/// Compose registered implementations and bind their signed capability names.
pub async fn compile(
    source_path: &Path,
    registry_path: &Path,
    work: &Path,
    tools: &Tools,
) -> Result<Product, Error> {
    let source_path = source_path.canonicalize()?;
    let root = source_path
        .parent()
        .ok_or(Error::Invalid("source directory"))?;
    let mut sources = BTreeMap::new();
    let mut definition = source(
        root,
        Path::new(
            source_path
                .file_name()
                .ok_or(Error::Invalid("source file"))?,
        ),
        &mut BTreeSet::new(),
        &mut sources,
        &mut BTreeMap::new(),
    )?
    .definition;
    check_application_inputs(&definition)?;
    validate_application(&definition)?;
    let caps = definition["capabilities"]
        .as_object()
        .ok_or(Error::Invalid("capabilities"))?;
    let registry_path = registry_path.canonicalize()?;
    let registry = registry(&registry_path)?;
    let mut order = vec![];
    let mut roots: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut authored_caps = serde_json::Map::new();
    let mut lowered_caps = serde_json::Map::new();
    // Reuse one compiled validator within this build. Each invocation still
    // instantiates a fresh, metered store. Do not retain an unbounded registry.
    let mut last_validator: Option<(&str, sandbox::Lowerer)> = None;
    for (capability, raw) in caps {
        if capability.is_empty() || capability.len() > 128 {
            return Err(Error::Invalid("capability ID"));
        }
        let mut cap = raw.clone();
        let kind = cap["kind"]
            .as_str()
            .ok_or(Error::Invalid("kind"))?
            .to_owned();
        resolve(&kind, &registry, &mut BTreeSet::new(), &mut order)?;
        let (extension, _) = registry.get(&kind).ok_or(Error::UnknownKind)?;
        if extension.runtime.world != ABI {
            return Err(Error::Incompatible);
        }
        schema(&extension.definition_schema, Some(&cap))?;
        let grants = if let Some(permissions) = cap.get("permissions") {
            let declared: Vec<String> = serde_json::from_value(permissions.clone())?;
            let count = declared.len();
            let grants: BTreeSet<_> = declared.into_iter().collect();
            if grants.len() != count {
                return Err(Error::Invalid("duplicate capability permission"));
            }
            cap["permissions"] = serde_json::to_value(&grants)?;
            grants
        } else {
            extension.permissions.clone()
        };
        if !grants.is_subset(&extension.permissions) {
            return Err(Error::Invalid("permission exceeds registered ceiling"));
        }
        check_binding_permissions(extension, &grants, &registry)?;
        let mut authored_cap = cap.clone();
        if let Some(lowering) = &extension.lowering {
            if lowering.world != ABI {
                return Err(Error::Incompatible);
            }
            let bytes = artifact(&registry_path, lowering)?;
            let input = json::canonical(&cap)?;
            if last_validator
                .as_ref()
                .is_none_or(|(sha, _)| *sha != lowering.sha256)
            {
                last_validator = Some((&lowering.sha256, sandbox::Lowerer::new(&bytes)?));
            }
            let (_, lowerer) = last_validator.as_ref().ok_or(Error::Lowering)?;
            let first = lowerer.lower(input.clone()).await?;
            let second = lowerer.lower(input).await?;
            if first != second {
                return Err(Error::Lowering);
            }
            cap = json::parse(&first)?;
            if cap["kind"] != kind {
                return Err(Error::Lowering);
            }
            schema(&extension.definition_schema, Some(&cap))?;
        }
        let contract = |key: &str, fallback: &Value| -> Result<Value, Error> {
            if !extension.derived_contracts {
                return Ok(fallback.clone());
            }
            if extension.lowering.is_none() {
                return Err(Error::Invalid("derived contracts require a validator"));
            }
            let derived = cap.get(key).ok_or(Error::Lowering)?;
            schema(derived, None)?;
            Ok(derived.clone())
        };
        for (key, expected) in [
            (
                "input_schema",
                contract("input_schema", &extension.input_schema)?,
            ),
            (
                "output_schema",
                contract("output_schema", &extension.output_schema)?,
            ),
            ("effects", Value::String(extension.effects.clone())),
            ("permissions", serde_json::to_value(grants)?),
        ] {
            for config in [&mut authored_cap, &mut cap] {
                if config.get(key).is_some_and(|actual| actual != &expected) {
                    return Err(Error::Invalid("incompatible registered contract"));
                }
                config
                    .as_object_mut()
                    .ok_or(Error::Invalid("capability"))?
                    .insert(key.into(), expected.clone());
            }
        }
        schema(&extension.definition_schema, Some(&cap))?;
        schema(&extension.definition_schema, Some(&authored_cap))?;
        roots.entry(kind).or_default().push(capability.clone());
        authored_caps.insert(capability.clone(), authored_cap);
        lowered_caps.insert(capability.clone(), cap);
    }
    let exports = definition["exports"].as_object();
    if exports.is_some_and(|m| m.keys().any(|id| !caps.contains_key(id))) {
        return Err(Error::Invalid("unknown exported capability"));
    }
    let capability = exports
        .and_then(|m| m.keys().next())
        .or_else(|| caps.keys().next())
        .ok_or(Error::Invalid("empty application"))?
        .clone();
    let permissions = serde_json::from_value(authored_caps[&capability]["permissions"].clone())?;
    let router = if roots.len() > 1 {
        let a: Artifact = serde_json::from_slice(&read(&registry_path.join("router.json"), 8192)?)?;
        if a.world != ABI {
            return Err(Error::Incompatible);
        }
        Some(a)
    } else {
        None
    };
    let mut pins = serde_json::Map::new();
    for id in &order {
        let (entry, manifest) = registry.get(id).ok_or(Error::UnknownKind)?;
        pins.insert(id.clone(),value!({"component_sha256":entry.runtime.sha256,"manifest_sha256":manifest,"lowering_sha256":entry.lowering.as_ref().map(|value|&value.sha256)}));
    }
    if let Some(a) = &router {
        pins.insert("$router".into(), value!({"component_sha256":a.sha256}));
    }
    if let Some(existing) = definition.get("dependencies") {
        for (id, pin) in existing
            .as_object()
            .ok_or(Error::Invalid("dependency lock"))?
        {
            if pins.get(id) != Some(pin) {
                return Err(Error::Digest);
            }
        }
    }
    definition["dependencies"] = Value::Object(pins);
    definition["capabilities"] = Value::Object(authored_caps);
    let canonical = json::canonical(&definition)?;
    let mut lowered_definition = definition;
    lowered_definition["capabilities"] = Value::Object(lowered_caps);
    let lowered = json::canonical(&lowered_definition)?;
    if canonical.len() > MAX_DEFINITION_BYTES || lowered.len() > MAX_DEFINITION_BYTES {
        return Err(Error::Invalid("definition size"));
    }
    std::fs::create_dir_all(work)?;
    let work = work.canonicalize()?;
    std::fs::write(work.join("definition.json"), &canonical)?;
    std::fs::write(
        work.join("definition.wat"),
        data_component(&canonical, &lowered),
    )?;
    tool(
        &tools.wasm_tools,
        &[
            "parse".into(),
            "definition.wat".into(),
            "-o".into(),
            "definition.wasm".into(),
        ],
        &work,
    )?;
    let mut recipe =
        "package fastgentic:application;\nlet definition = new fastgentic:data {};\n".to_owned();
    let mut arguments = vec![
        "compose".into(),
        "compose.wac".into(),
        "--dep".into(),
        format!("fastgentic:data={}", work.join("definition.wasm").display()),
    ];
    let mut locked = BTreeMap::new();
    let mut manifests = BTreeMap::new();
    let mut graph = BTreeMap::new();
    let mut aliases = BTreeMap::new();
    for (index, id) in order.iter().enumerate() {
        let (entry, manifest_digest) = registry.get(id).ok_or(Error::UnknownKind)?;
        let bytes = artifact(&registry_path, &entry.runtime)?;
        let filename = format!("runtime{index}.wasm");
        std::fs::write(work.join(&filename), &bytes)?;
        aliases.insert(id.clone(), index);
        recipe.push_str(&format!(
            "let node{index} = new fastgentic:runtime{index} {{\n"
        ));
        if roots.contains_key(id) {
            recipe.push_str("  \"fastgentic:definition/data@0.1.0\": definition[\"fastgentic:definition/data@0.1.0\"],\n");
        }
        for (import, binding) in &entry.bindings {
            let dependency = aliases
                .get(&binding.dependency)
                .ok_or(Error::Invalid("dependency order"))?;
            recipe.push_str(&format!(
                "  {}: node{dependency}[{}],\n",
                serde_json::to_string(import)?,
                serde_json::to_string(&binding.export)?
            ));
        }
        recipe.push_str("  ...\n};\n");
        arguments.extend([
            "--dep".into(),
            format!(
                "fastgentic:runtime{index}={}",
                work.join(filename).display()
            ),
        ]);
        locked.insert(id.clone(), entry.runtime.clone());
        manifests.insert(id.clone(), manifest_digest.clone());
        graph.insert(id.clone(), entry.requires.clone());
        if let Some(lowering) = &entry.lowering {
            locked.insert(format!("{id}#lowering"), lowering.clone());
        }
    }
    let mut branches: Vec<_> = roots
        .into_iter()
        .map(|(kind, caps)| (format!("node{}", aliases[&kind]), caps))
        .collect();
    if let Some(a) = router {
        let path = work.join("router.wasm");
        std::fs::write(&path, artifact(&registry_path, &a)?)?;
        arguments.extend([
            "--dep".into(),
            format!("fastgentic:router={}", path.display()),
        ]);
        locked.insert("$router".into(), a);
    }
    let mut index = 0;
    while branches.len() > 1 {
        let mut next = Vec::new();
        let mut iter = branches.into_iter();
        while let Some((left, mut caps)) = iter.next() {
            let Some((right, others)) = iter.next() else {
                next.push((left, caps));
                break;
            };
            let choices: BTreeMap<_, _> = caps
                .iter()
                .map(|id| (id, true))
                .chain(others.iter().map(|id| (id, false)))
                .collect();
            let data = data_component(&canonical, &serde_json::to_vec(&choices)?);
            let wat = format!("split{index}.wat");
            let wasm = format!("split{index}.wasm");
            std::fs::write(work.join(&wat), data)?;
            tool(
                &tools.wasm_tools,
                &["parse".into(), wat, "-o".into(), wasm.clone()],
                &work,
            )?;
            arguments.extend([
                "--dep".into(),
                format!("fastgentic:split{index}={}", work.join(wasm).display()),
            ]);
            recipe.push_str(&format!(r#"let split{index} = new fastgentic:split{index} {{}};
let branch{index} = new fastgentic:router {{left: {left}["{ABI}"], right: {right}["{ABI}"], "fastgentic:definition/data@0.1.0": split{index}["fastgentic:definition/data@0.1.0"], ...}};
"#));
            caps.extend(others);
            next.push((format!("branch{index}"), caps));
            index += 1;
        }
        branches = next;
    }
    let (main, _) = branches.pop().ok_or(Error::Invalid("empty graph"))?;
    recipe.push_str(&format!("export {main}[\"{ABI}\"];\n"));
    std::fs::write(work.join("compose.wac"), recipe)?;
    arguments.extend(["-o".into(), "application.wasm".into()]);
    tool(&tools.wac, &arguments, &work)?;
    tool(
        &tools.wasm_tools,
        &[
            "validate".into(),
            "--features".into(),
            "all".into(),
            "application.wasm".into(),
        ],
        &work,
    )?;
    let component = read(&work.join("application.wasm"), 32 * 1024 * 1024)?;
    // Prove the generic ABI through actual nominal/typed host bindings.
    let requirements = sandbox::check_abi(&component).await?;
    std::fs::write(
        work.join("application.resources.json"),
        serde_json::to_vec_pretty(
            &value!({"schema":1,"sha256":artifact::digest(&component),"requirements":requirements,"core_declarations":crate::declarations::read(&component)?}),
        )?,
    )?;
    let lock = Lock {
        schema: 1,
        definition_sha256: artifact::digest(&canonical),
        sources,
        components: locked,
        manifests,
        graph,
    };
    std::fs::write(
        work.join("application.lock.json"),
        serde_json::to_vec_pretty(&lock)?,
    )?;
    Ok(Product {
        component,
        definition: canonical,
        lock,
        capability,
        permissions,
    })
}

#[cfg(test)]
mod deployment_tests {
    use super::*;

    #[test]
    fn deployment_schema_accepts_the_catalogue_and_rejects_unsafe_inputs() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        for name in [
            "shared-inbox",
            "review-desk",
            "house-buying",
            "house-buying-assisted",
        ] {
            let read = |file: &str| {
                serde_json::from_slice::<Value>(&std::fs::read(root.join(name).join(file)).unwrap())
                    .unwrap()
            };
            let mut declaration = read("webchat.json")["deployment"].clone();
            declaration["launch"] = read("launch.json");
            let app = value!({"deployment":declaration});
            check_application_inputs(&app).unwrap();
        }
        for invalid in [
            value!({"schema_version":3}),
            value!({"schema_version":2,"dependencies":[{"source":"../guest.wasm","sha256":"publication"}]}),
            value!({"schema_version":2,"requirements":{"config":{"model_endpoint":{"type":"string","default":"https://example.com"}}}}),
        ] {
            assert!(check_application_inputs(&value!({"deployment":invalid})).is_err());
        }
    }

    #[test]
    fn migration_declaration_survives_both_application_validators() {
        let mut app: Value = serde_json::from_str(include_str!(
            "../../../examples/onboarding/application.json"
        ))
        .unwrap();
        let mut declaration: Value = serde_json::from_str::<Value>(include_str!(
            "../../../examples/review-desk/webchat.json"
        ))
        .unwrap()["deployment"]
            .clone();
        declaration["launch"] =
            serde_json::from_str(include_str!("../../../examples/review-desk/launch.json"))
                .unwrap();
        app["deployment"] = declaration;
        app["deployment"]["record_migrations"] = value!([{"namespace":"items","history":[{"version":1,"entities":{"item":{"fields":{"name":"text"}}}}],"operation":{"op":"migrate","dry_run":false}}]);
        assert!(check_application_inputs(&app).is_err());
        app["deployment"]["launch"]["requires"] = value!(["record-migrations"]);
        check_application_inputs(&app).unwrap();
        validate_application(&app).unwrap();
        app["deployment"]
            .as_object_mut()
            .unwrap()
            .remove("record_migrations");
        assert!(check_application_inputs(&app).is_err());
    }

    #[test]
    fn credential_handle_is_only_allowed_in_declarations() {
        let mut app = value!({"deployment":{"schema_version":2,"requirements":{"secrets":{"api_key":{"required":true}}}}});
        assert!(check_application_inputs(&app).is_ok());
        for invalid in [
            value!("raw"),
            value!({"default":"raw"}),
            value!({"required_when":{"password":"raw"}}),
        ] {
            app["deployment"]["requirements"]["secrets"]["api_key"] = invalid;
            assert!(check_application_inputs(&app).is_err());
        }
        assert!(check_application_inputs(&value!({"capabilities":{"api_key":"raw"}})).is_err());
    }
}
