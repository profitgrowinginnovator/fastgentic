use super::*;
use std::collections::{BTreeMap, BTreeSet};
fn keys(value: &Value, allowed: &[&str]) -> Result<()> {
    if value
        .as_object()
        .ok_or("expected configuration object")?
        .keys()
        .any(|k| !allowed.contains(&k.as_str()))
    {
        return Err("unsupported production configuration field".into());
    }
    Ok(())
}
fn validate_identity(identity: &Value) -> Result<()> {
    keys(
        identity,
        &[
            "tenant",
            "actor",
            "scopes",
            "authorization",
            "bearer_sha256",
            "expires_unix_ms",
            "revoked",
        ],
    )?;
    if let Some(authorization) = identity
        .get("authorization")
        .filter(|value| !value.is_null())
    {
        keys(
            authorization,
            &["route", "contract", "accept_oidc_assertion"],
        )?;
        string(authorization, "route")?;
        string(authorization, "contract")?;
        if authorization
            .get("accept_oidc_assertion")
            .is_some_and(|value| !value.is_boolean())
        {
            return Err("invalid OIDC assertion binding".into());
        }
        if authorization["accept_oidc_assertion"] == true
            && (identity.get("bearer_sha256").is_some()
                || identity.get("expires_unix_ms").is_some())
        {
            return Err("OIDC assertion bindings cannot provision a static bearer".into());
        }
    }
    if let Some(digest) = identity.get("bearer_sha256") {
        if digest.as_str().is_none_or(|digest| {
            digest.len() != 64
                || !digest
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        }) {
            return Err("expected a lowercase SHA-256 bearer digest".into());
        }
        if identity["expires_unix_ms"]
            .as_u64()
            .is_none_or(|expiry| expiry == 0)
        {
            return Err("bearer binding requires an expiry".into());
        }
    }
    if identity
        .get("revoked")
        .is_some_and(|value| !value.is_boolean())
    {
        return Err("invalid bearer revocation flag".into());
    }
    Ok(())
}

fn mount(s: &str) -> bool {
    s.strip_prefix("/secrets/").is_some_and(|p| {
        !p.is_empty()
            && p.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_-".contains(&c))
    })
}
fn image_base(s: &str) -> bool {
    let Some((name, digest)) = s.split_once("@sha256:") else {
        return false;
    };
    name.contains('/')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"/._-".contains(&b))
        && digest.len() == 64
        && digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn linux_binary(g: &Value, name: &str, key: &str, lib: &Path, dest: &Path) -> Result<String> {
    let bundled = lib.join("cloud/linux-amd64");
    let (p, expected) = if let Some(path) = g[key].as_str() {
        (
            PathBuf::from(path),
            string(g, &format!("{key}_sha256"))?.to_owned(),
        )
    } else {
        let pins = read(bundled.join("pins.json")).map_err(|_| {
            format!("install a release with cloud tools or configure {key} and {key}_sha256")
        })?;
        let pin = string(&pins, name)?.to_owned();
        if g.get(format!("{key}_sha256")).is_some_and(|v| v != &pin) {
            return Err("operator and release tool pins differ".into());
        }
        (bundled.join(name), pin)
    };
    let b =
        fs::read(&p).map_err(|e| format!("provide a pinned Linux x86-64 {key} executable: {e}"))?;
    let hash = fastgentic_kernel::artifact::digest(&b);
    if b.get(..6) != Some(b"\x7fELF\x02\x01")
        || b.get(18..20) != Some(b"\x3e\x00")
        || expected != hash
    {
        return Err(format!("expected pinned Linux x86-64 {key}").into());
    }
    fs::write(dest.join(name), b)?;
    Ok(hash)
}
struct StoreBindings {
    legacy_route: Option<String>,
    service_identities: BTreeSet<String>,
    tenants: BTreeSet<String>,
}

fn store_bindings(cfg: &Value, parent: &Path, store_digest: &Value) -> Result<StoreBindings> {
    let per_tenant = cfg
        .get("execution_stores")
        .map(|value| value.as_object().ok_or("invalid tenant store map"))
        .transpose()?
        .filter(|stores| !stores.is_empty());
    let legacy = cfg.get("execution_store").filter(|store| !store.is_null());
    let mut result = StoreBindings {
        legacy_route: None,
        service_identities: BTreeSet::new(),
        tenants: BTreeSet::new(),
    };
    let mut validate = |store: &Value, tenant: Option<&str>| -> Result<String> {
        keys(store, &["route", "contract", "identity", "policy_ref"])?;
        let name = string(store, "route")?;
        let route = &cfg["routes"][name];
        if route["infrastructure"] != true
            || !route["provider_transport"].is_object()
            || *store_digest != digest(parent.join(string(route, "component")?))?
        {
            return Err("production requires the qualified external durable store".into());
        }
        let service = string(store, "identity")?;
        let identity = cfg["identities"]
            .get(service)
            .ok_or("missing store service identity")?;
        if let Some(tenant) = tenant {
            let transport = &route["provider_transport"];
            if identity["tenant"] != tenant
                || transport["tenant"] != tenant
                || transport["route"] != name
                || string(transport, "contract")? != string(store, "contract")?
                || transport["sha256"] != *store_digest
            {
                return Err(
                    "store identity and qualified transport must bind the same tenant and route"
                        .into(),
                );
            }
        }
        result.service_identities.insert(service.to_owned());
        Ok(name.to_owned())
    };
    match (per_tenant, legacy) {
        (Some(stores), None) => {
            for (tenant, store) in stores {
                validate(store, Some(tenant))?;
                result.tenants.insert(tenant.to_owned());
            }
        }
        (None, Some(store)) => result.legacy_route = Some(validate(store, None)?),
        _ => return Err("configure either a legacy store or tenant-specific stores".into()),
    }
    Ok(result)
}

pub(super) async fn package(lib: &Path, g: &Value, app: &Path, output: &Path) -> Result<Value> {
    let app = app.canonicalize()?;
    let dep = Path::new(string(g, "deployment")?).canonicalize()?;
    let parent = dep.parent().ok_or("invalid deployment path")?;
    let trust = Path::new(string(g, "trust")?);
    let roots = read(trust)?;
    let mut cfg = read(&dep)?;
    if roots
        .as_object()
        .is_none_or(|r| r.is_empty() || r.contains_key("development"))
        || cfg["trust_roots"] != roots
    {
        return Err("production requires explicit non-development trust roots".into());
    }
    let local = Path::new(".fastgentic/trust.json");
    if local.try_exists()? {
        let dev = read(local)?;
        if let Some(key) = dev["development"]["public_key"].as_str()
            && roots
                .as_object()
                .unwrap()
                .values()
                .any(|r| r["public_key"] == key)
        {
            return Err("development public key in production roots".into());
        }
    }
    keys(
        &cfg,
        &[
            "routes",
            "identities",
            "execution_store",
            "execution_stores",
            "trust_roots",
            "resource_policy",
            "execution_limits",
            "application_registry",
        ],
    )?;
    if let Some(registry) = cfg.get("application_registry") {
        let path = Path::new(
            registry
                .as_str()
                .ok_or("invalid application registry path")?,
        );
        if path.as_os_str().is_empty()
            || path
                .components()
                .any(|part| !matches!(part, std::path::Component::Normal(_)))
        {
            return Err("invalid application registry path".into());
        }
    }
    for k in ["resource_policy", "execution_limits"] {
        if cfg[k].as_object().is_none_or(|v| v.is_empty()) {
            return Err("production resource limits required".into());
        }
    }
    let profiles = read(lib.join("profiles.json"))?;
    let stores = store_bindings(&cfg, parent, &profiles["cloud"]["sha256"])?;
    for identity in cfg["identities"]
        .as_object()
        .ok_or("missing identities")?
        .values()
    {
        validate_identity(identity)?;
    }
    let actor = string(g, "identity")?;
    let actor_config = cfg["identities"]
        .get(actor)
        .ok_or("configure a separate application identity")?;
    if stores.service_identities.contains(actor) {
        return Err("configure a separate application identity".into());
    }
    if stores.legacy_route.is_none() && !stores.tenants.contains(string(actor_config, "tenant")?) {
        return Err("application identity requires a tenant store".into());
    }
    let base=g["runtime_base"].as_str().filter(|s|image_base(s)).ok_or("set runtime_base to a digest-pinned Python-free Linux base image and provide linux_ingress_sha256")?;
    let output = std::path::absolute(output)?;
    if output.try_exists()? {
        return Err("output already exists".into());
    }
    let stage = tempfile::tempdir_in(output.parent().ok_or("invalid output directory")?)?;
    let dir = stage.path().join("context");
    fs::create_dir(&dir)?;
    let mut inventory = BTreeMap::new();
    let mut routes = BTreeMap::new();
    let mut mounted = BTreeSet::new();
    let public = g["public"]
        .as_object()
        .filter(|p| !p.is_empty())
        .ok_or("missing public routes")?;
    let mut anchor_is_public = false;
    for (name, r) in cfg["routes"].as_object_mut().ok_or("missing routes")? {
        keys(
            r,
            &[
                "component",
                "release",
                "infrastructure",
                "provider_transport",
                "files",
            ],
        )?;
        if id(name)?.bytes().any(|c| c.is_ascii_uppercase()) {
            return Err("invalid route".into());
        }
        let component = parent.join(string(r, "component")?).canonicalize()?;
        let release = parent.join(string(r, "release")?);
        let (_, manifest, _) = crate::definition(&component, trust, Some(&release)).await?;
        if let Some(files) = r.get("files") {
            for f in files.as_array().ok_or("invalid mounts")? {
                let path = string(f, "path")?;
                if f["read_only"] != true || !mount(path) {
                    return Err("only read-only Secret Manager mounts allowed".into());
                }
                mounted.insert(path.to_owned());
            }
        }
        for (alias, target) in public {
            if target != name.as_str() {
                continue;
            }
            if r["infrastructure"] == true || !r["provider_transport"].is_null() {
                return Err("infrastructure routes cannot be public".into());
            }
            if stores.legacy_route.is_some() && component != app {
                return Err("legacy image public routes must use its input application".into());
            }
            if stores.legacy_route.is_none() && !stores.tenants.contains(&manifest.tenant) {
                return Err("public application requires a store for its signed tenant".into());
            }
            anchor_is_public |= component == app;
            routes.insert(alias.clone(), json!([name, manifest.contract]));
        }
        let filename = format!("{}.wasm", manifest.sha256);
        let envelope = format!("{name}.release.json");
        fs::copy(&component, dir.join(&filename))?;
        fs::copy(&release, dir.join(&envelope))?;
        inventory.insert(filename.clone(), manifest.sha256);
        inventory.insert(envelope.clone(), digest(&release)?);
        r["component"] = json!(filename);
        r["release"] = json!(envelope);
    }
    if !anchor_is_public || routes.len() != public.len() {
        return Err("application or public routes differ from deployment".into());
    }
    let secret_paths = g["secrets"]
        .as_object()
        .ok_or("missing secret bindings")?
        .keys()
        .collect::<Vec<_>>();
    let mut parents = BTreeSet::new();
    for path in &secret_paths {
        let (parent, name) = path.rsplit_once('/').ok_or("invalid secret file")?;
        if !mount(parent)
            || name.is_empty()
            || name.starts_with('.')
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err("invalid projected secret file".into());
        }
        parents.insert(parent.to_owned());
    }
    if mounted != parents {
        return Err("provider mounts and secret bindings differ".into());
    }
    for (name, key) in [
        ("fastgentic-host", "linux_host"),
        ("fastgentic-ingress", "linux_ingress"),
    ] {
        inventory.insert(name.into(), linux_binary(g, name, key, lib, &dir)?);
    }
    let mut cfg = cfg;
    if let Some(profile) = g["gateway"].get("authorization") {
        keys(profile, &["public_key", "minimum_revision", "envelope"])?;
        if !profile["envelope"].is_object()
            || profile["minimum_revision"].as_u64().unwrap_or(0) == 0
            || string(profile, "public_key")?.len() != 64
        {
            return Err("invalid authorization profile".into());
        }
        cfg["authorization_required"] = json!(true);
        let name = "authorization.json";
        if inventory.contains_key(name) {
            return Err("reserved authorization name".into());
        }
        write(dir.join(name), profile)?;
        inventory.insert(name.into(), digest(dir.join(name))?);
    }
    for (n, v) in [
        ("deployment.json", cfg),
        ("health-request.json", json!({"op":"health"})),
    ] {
        write(dir.join(n), &v)?;
        inventory.insert(n.into(), digest(dir.join(n))?);
    }
    let mut gateway = g.get("gateway").cloned().unwrap_or_else(|| json!({}));
    keys(
        &gateway,
        &[
            "max_concurrency",
            "max_requests_per_second",
            "oidc",
            "authorization",
        ],
    )?;
    if let Some(g) = gateway.as_object_mut() {
        g.remove("authorization");
    }
    if let Some(profile) = gateway.as_object_mut().and_then(|g| g.remove("oidc")) {
        keys(&profile, &["issuer", "audience", "format", "bindings"])?;
        if !string(&profile, "issuer")?.starts_with("https://")
            || profile["bindings"].as_array().is_none_or(Vec::is_empty)
        {
            return Err("production OIDC requires HTTPS and explicit bindings".into());
        }
        let name = "oidc.json";
        if inventory.contains_key(name) {
            return Err("reserved OIDC inventory name".into());
        }
        write(dir.join(name), &profile)?;
        inventory.insert(name.into(), digest(dir.join(name))?);
    }
    for (name, maximum) in [
        ("max_concurrency", 256),
        ("max_requests_per_second", 10_000),
    ] {
        if gateway.get(name).is_some_and(|value| {
            value
                .as_u64()
                .is_none_or(|value| !(1..=maximum).contains(&value))
        }) {
            return Err("invalid gateway admission limit".into());
        }
    }
    write(
        dir.join("ingress.json"),
        &json!({"routes":routes,"files":inventory,"identity":actor,"secret_paths":secret_paths,"gateway":gateway}),
    )?;
    fs::write(
        dir.join("Dockerfile"),
        format!(
            "FROM {base}\nWORKDIR /opt/fastgentic\nCOPY . ./\nCOPY --chmod=0555 fastgentic-ingress fastgentic-host ./\nUSER 65532:65532\nENTRYPOINT [\"/opt/fastgentic/fastgentic-ingress\"]\n"
        ),
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for e in fs::read_dir(&dir)? {
            let e = e?;
            let executable =
                e.file_name() == "fastgentic-host" || e.file_name() == "fastgentic-ingress";
            fs::set_permissions(
                e.path(),
                fs::Permissions::from_mode(if executable { 0o755 } else { 0o644 }),
            )?;
        }
    }
    let stamp = fastgentic_kernel::artifact::digest(&serde_json::to_vec(
        &json!({"Dockerfile":digest(dir.join("Dockerfile"))?,"ingress.json":digest(dir.join("ingress.json"))?}),
    )?);
    publish_directory(&dir, &output)?;
    Ok(json!({"context":output,"release":stamp}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_tenant_stores_require_separate_matching_signed_transport() {
        let work = tempfile::tempdir().unwrap();
        let component = work.path().join("provider.wasm");
        fs::write(&component, b"provider pin fixture").unwrap();
        let pin = json!(digest(&component).unwrap());
        let mut cfg = json!({
            "identities": {
                "acme-service": {"tenant": "acme"},
                "other-service": {"tenant": "other"}
            },
            "routes": {},
            "execution_stores": {}
        });
        for tenant in ["acme", "other"] {
            let route = format!("{tenant}-store");
            cfg["routes"][&route] = json!({
                "component":"provider.wasm",
                "infrastructure":true,
                "provider_transport": {
                    "route": route, "tenant": tenant, "contract":"local.execution-store@1",
                    "sha256": pin
                }
            });
            cfg["execution_stores"][tenant] = json!({
                "route": route,
                "contract":"local.execution-store@1",
                "identity":format!("{tenant}-service"),
                "policy_ref":"test"
            });
        }
        let stores = store_bindings(&cfg, work.path(), &pin).unwrap();
        assert!(stores.legacy_route.is_none());
        assert_eq!(stores.service_identities.len(), 2);
        let legacy = cfg["execution_stores"]["acme"].clone();
        cfg["execution_store"] = legacy.clone();
        assert!(store_bindings(&cfg, work.path(), &pin).is_err());
        cfg.as_object_mut().unwrap().remove("execution_store");
        cfg["execution_stores"]["other"] = legacy;
        assert!(store_bindings(&cfg, work.path(), &pin).is_err());
    }

    #[test]
    fn image_identity_accepts_only_digest_bound_bearer_configuration() {
        let mut identity = json!({
            "tenant": "tenant",
            "actor": "owner",
            "scopes": ["invoke:app"]
        });
        assert!(validate_identity(&identity).is_ok());
        identity["bearer_sha256"] = json!("a".repeat(64));
        assert!(validate_identity(&identity).is_err());
        identity["expires_unix_ms"] = json!(4_102_444_800_000_u64);
        identity["revoked"] = json!(false);
        assert!(validate_identity(&identity).is_ok());
        identity["bearer_token"] = json!("a raw bearer must never be packaged");
        assert!(validate_identity(&identity).is_err());
        identity.as_object_mut().unwrap().remove("bearer_token");
        identity["bearer_sha256"] = json!("z".repeat(64));
        assert!(validate_identity(&identity).is_err());
    }
}
