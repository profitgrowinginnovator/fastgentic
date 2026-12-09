//! Package a locked component with operator-supplied signed route bindings.
use super::*;
use crate::ProfileOptions;
use std::io::Read;

pub(super) fn package(o: &ProfileOptions) -> Result<Value> {
    if o.output.try_exists()? {
        return Err("choose a new output directory".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(&o.component)?
        .take((32 << 20) + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 32 << 20 || !bytes.starts_with(b"\0asm\x0d\0\x01\0") {
        return Err("expected a bounded component binary".into());
    }
    let hash = fastgentic_kernel::artifact::digest(&bytes);
    let lock = read(&o.lock)?;
    if lock["composed"] != hash {
        return Err("profile digest differs from component lock".into());
    }
    let config = read(&o.bindings)?;
    let key = SigningKey::from_pkcs8_pem(&fs::read_to_string(&o.signing_key)?)?;
    let parent = o
        .output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp = tempfile::tempdir_in(parent)?;
    let folder = tmp.path().join("package");
    fs::create_dir(&folder)?;
    let component = folder.join("infrastructure.wasm");
    fs::write(&component, &bytes)?;
    write(folder.join("components.lock.json"), &lock)?;
    let mut routes = serde_json::Map::new();
    for (route, binding) in config["routes"]
        .as_object()
        .ok_or("missing profile routes")?
    {
        if !id(route)?.bytes().all(|b| !b.is_ascii_uppercase()) {
            return Err("invalid route".into());
        }
        let capability = string(binding, "capability")?;
        let contract = string(binding, "contract")?;
        let grants = binding["max_grants"]
            .as_array()
            .ok_or("missing grants")?
            .iter()
            .map(|v| v.as_str().ok_or("invalid grant"))
            .collect::<std::result::Result<std::collections::BTreeSet<_>, _>>()?;
        let manifest = serde_json::to_string(
            &json!({"schema":1,"abi":"fastgentic:runtime/application@0.1.0","sha256":hash,"tenant":o.tenant,"capability":capability,"contract":contract,"max_grants":grants,"valid_until_unix_ms":o.expiry_ms}),
        )?;
        let envelope = json!({"key_id":o.key_id,"signature":hex::encode(key.sign(manifest.as_bytes()).to_bytes()),"manifest":manifest});
        let release = format!("{route}.release.json");
        write(folder.join(&release), &envelope)?;
        let mut entry = json!({"infrastructure":true,"component":"infrastructure.wasm","release":release,"files":binding.get("files").cloned().unwrap_or_else(||json!([]))});
        if let Some(transport) = binding.get("provider_transport") {
            let p = transport.as_object().ok_or("invalid transport")?;
            if p.len() != 2 || !p.contains_key("endpoint") || !p.contains_key("required_scopes") {
                return Err("invalid provider transport binding".into());
            }
            entry["provider_transport"] = json!({"endpoint":p["endpoint"],"required_scopes":p["required_scopes"],"tenant":o.tenant,"route":route,"capability":capability,"contract":contract,"sha256":hash});
        }
        routes.insert(route.clone(), entry);
    }
    let mut deployment = json!({"routes":routes,"identities":config["identities"].as_object().ok_or("missing identities")?,
        "trust_roots":{&o.key_id:{"public_key":hex::encode(key.verifying_key().as_bytes()),"revoked":false,"valid_until_unix_ms":o.expiry_ms}}});
    for field in ["resource_policy", "execution_limits", "execution_store"] {
        if let Some(value) = config.get(field) {
            deployment[field] = value.clone();
        }
    }
    write(folder.join("deployment.json"), &deployment)?;
    publish_directory(&folder, &o.output)?;
    Ok(json!({"directory":o.output,"sha256":hash}))
}
