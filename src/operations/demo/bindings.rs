//! Session pins refer to one private deployment generation. Only resolved
//! non-secret values enter the workspace factory, never credential bytes.
use super::*;
use fastgentic_local_values::{LocalSecrets, config::LocalConfiguration};
use fastgentic_provider_contracts::{
    Resolution, RuntimeConfigGrant, Scope, value_secrets::RuntimeGrant,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    project: PathBuf,
    handle: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bindings {
    scope: Scope,
    config: BTreeSet<String>,
    secrets: BTreeSet<String>,
    refs: BTreeMap<String, Reference>,
}

#[derive(Default)]
pub(super) struct Resolved {
    pub config: BTreeMap<String, Value>,
    pub route: Option<rig::Route>,
    pub generation: Option<String>,
}
pub(super) fn resolve(
    installation: &Installation,
    demo: &Path,
    version: &str,
    pinned: Option<&str>,
) -> Result<Resolved> {
    let manifest = &installation.manifest;
    if discovery::descriptor(installation.manifest_bytes.as_bytes())?.is_none() {
        return Ok(Resolved {
            route: setup::resolve(manifest, demo, version)?,
            ..Default::default()
        });
    }
    let parent = demo.join("inputs");
    validate_private_dir(&parent)?;
    let generation = match pinned {
        Some(id) => id.to_string(),
        None => String::from_utf8(discovery::local_bytes(
            &parent,
            &format!("{version}.active"),
            32,
        )?)?,
    };
    if generation.len() != 32 || !generation.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("invalid settings generation".into());
    }
    let root = parent.join(format!("{version}.{generation}"));
    validate_private_dir(&root)?;
    let binding: Bindings = serde_json::from_slice(&discovery::local_bytes(
        &root,
        "bindings.json",
        METADATA_LIMIT,
    )?)?;
    let scope = &binding.scope;
    scope.validate()?;
    if scope.application != manifest.id || scope.environment != "local" {
        return Err("incompatible deployment scope".into());
    }
    let mut config = BTreeMap::new();
    if !binding.config.is_empty() {
        let store = LocalConfiguration::open_development(&root, scope.clone())?;
        let grant = RuntimeConfigGrant {
            scope: scope.clone(),
            allowed_keys: binding.config.clone(),
        };
        for key in binding.config {
            let Resolution::Value { value, .. } = store.resolve(&grant, &key)? else {
                return Err("configuration unavailable".into());
            };
            config.insert(key, value);
        }
    }
    let mut projects = BTreeMap::new();
    for key in binding.secrets {
        let (project, name) = binding
            .refs
            .get(&key)
            .map_or((&root, &key), |r| (&r.project, &r.handle));
        let grant = RuntimeGrant {
            scope: scope.clone(),
            actor: "demo".into(),
            handles: [name.clone()].into(),
        };
        LocalSecrets::verify_reference(project, &grant, "demo", name)
            .map_err(|_| "deployment credential unavailable or revoked")?;
        projects.insert(key.clone(), (project.clone(), name.clone()));
    }
    let route = setup::declared_route(manifest, scope, &config, &projects)?;
    Ok(Resolved {
        config,
        route,
        generation: Some(generation),
    })
}
