//! Local deployment choices live outside the authenticated demo and its browser.
use super::super::values::{self, ConfigAction, ConfigLayer, ScopeOptions, SecretAction};
use super::*;
use fastgentic_local_values::{LocalSecrets, config::LocalConfiguration};
use fastgentic_provider_contracts::{
    Resolution, RuntimeConfigGrant, Scope, value_secrets::RuntimeGrant,
};
use std::io::{BufRead, IsTerminal, Read};

const KEY: &str = "model_endpoint";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ModelSetup {
    server: String,
    scope: Scope,
}
impl Manifest {
    pub(super) fn permits_scope(&self, scope: &Scope) -> bool {
        self.setup.as_ref().map_or_else(
            || scope.application == self.id,
            |setup| &setup.scope == scope,
        )
    }
}
impl ModelSetup {
    pub(super) fn validate(&self, manifest: &Manifest) -> Result<()> {
        id(&self.server)?;
        self.scope.validate()?;
        if self.scope.environment != "local"
            || manifest.models.is_empty()
            || !manifest
                .services
                .iter()
                .any(|s| s.id == self.server && !s.frontend)
        {
            return Err("invalid local model setup declaration".into());
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Endpoint {
    url: String,
    model: String,
    authenticated: bool,
}
impl Endpoint {
    fn route(&self, setup: &ModelSetup, dir: &Path) -> Result<rig::Route> {
        if self.url.len() > 4096
            || self
                .url
                .chars()
                .any(|c| c.is_control() || c.is_whitespace())
            || self.model.is_empty()
            || self.model.len() > 256
            || !self
                .model
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._:/-".contains(&b))
        {
            return Err("invalid endpoint or model identifier".into());
        }
        model::authority(&self.url)?;
        let binding = hash(&serde_json::to_vec(&(setup, self))?);
        Ok(rig::Route {
            scope: Some(json!(setup.scope)),
            server: setup.server.clone(),
            url: self.url.clone(),
            model: self.model.clone(),
            project: self.authenticated.then(|| dir.join(binding)),
        })
    }
}

// The Rig adapter consumes a provider contract. Deployment requirements
// and whether this provider is selected come from the signed component.
pub(super) fn declared_route(
    manifest: &Manifest,
    scope: &Scope,
    config: &BTreeMap<String, Value>,
    projects: &BTreeMap<String, (PathBuf, String)>,
) -> Result<Option<rig::Route>> {
    let Some(setup) = &manifest.setup else {
        return Ok(None);
    };
    if &setup.scope != scope {
        return Err("model scope mismatch".into());
    }
    if config.get("inference").and_then(Value::as_str) == Some("ollama") {
        if ["GITHUB_ACTIONS", "CI"]
            .iter()
            .any(|key| std::env::var_os(key).is_some())
            || projects.contains_key("api_key")
            || ["authenticated", "model_endpoint", "model_name"]
                .iter()
                .any(|key| config.contains_key(*key))
        {
            return Err("local inference cannot run in CI or accept hosted settings".into());
        }
        return Ok(None);
    }
    if config.get("inference").and_then(Value::as_str) != Some("hosted") {
        return Err("select a supported inference provider".into());
    }
    let endpoint = Endpoint {
        url: config
            .get("model_endpoint")
            .and_then(Value::as_str)
            .ok_or("missing model endpoint")?
            .into(),
        model: config
            .get("model_name")
            .and_then(Value::as_str)
            .ok_or("missing model name")?
            .into(),
        authenticated: config
            .get("authenticated")
            .and_then(Value::as_bool)
            .ok_or("missing authentication choice")?,
    };
    let mut route = endpoint.route(setup, Path::new("."))?;
    route.project = match (endpoint.authenticated, projects.get("api_key")) {
        (false, None) => None,
        (true, Some((project, handle))) if handle == "api_key" => Some(project.clone()),
        _ => return Err("Rig authentication requires a matching api_key binding".into()),
    };
    Ok(Some(route))
}

pub(super) fn resolve(
    manifest: &Manifest,
    demo: &Path,
    version: &str,
) -> Result<Option<rig::Route>> {
    if let Some(route) = rig::Route::for_demo(&manifest.id)? {
        model::authority(&route.url)?;
        return Ok(Some(route));
    }
    let Some(setup) = &manifest.setup else {
        return Ok(None);
    };
    if version.len() != 64 || !pin(version) {
        return Err("invalid demo settings identity".into());
    }
    let parent = demo.join("settings");
    if !parent.try_exists()? {
        return Ok(None);
    }
    validate_private_dir(&parent)?;
    let pointer = parent.join(format!("{version}.active"));
    let dir = if pointer.try_exists()? {
        let meta = pointer.symlink_metadata()?;
        if !meta.is_file() || meta.len() > 64 {
            return Err("invalid model settings pointer".into());
        }
        let generation = fs::read_to_string(pointer)?;
        if generation == "local" {
            return Ok(None);
        }
        if generation.len() != 32 || !generation.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("invalid model settings generation".into());
        }
        parent.join(format!("{version}.{generation}"))
    } else {
        let original = parent.join(version);
        if !original.try_exists()? {
            return Ok(None);
        }
        original
    };
    validate_private_dir(&dir)?;
    let scope = setup.scope.clone();
    let config = LocalConfiguration::open_development(&dir, scope.clone())?;
    let Resolution::Value { value, .. } = config.resolve(
        &RuntimeConfigGrant {
            scope: scope.clone(),
            allowed_keys: [KEY.into()].into(),
        },
        KEY,
    )?
    else {
        return Err("saved deployment is incomplete".into());
    };
    let route = serde_json::from_value::<Endpoint>(value)?.route(setup, &dir)?;
    if let Some(project) = &route.project {
        validate_private_dir(project)?;
        let secrets = LocalSecrets::open_development(project, scope.clone())?;
        let grant = RuntimeGrant {
            scope,
            actor: "demo".into(),
            handles: ["api_key".into()].into(),
        };
        drop(secrets.resolve(&grant, "demo", "api_key")?);
    }
    Ok(Some(route))
}

fn ask(prompt: &str) -> Result<String> {
    eprint!("{prompt} ");
    let mut value = String::new();
    std::io::stdin().lock().take(4098).read_line(&mut value)?;
    if !value.ends_with('\n') || value.len() > 4097 {
        return Err("setup cancelled or answer too long".into());
    }
    Ok(value.trim().to_owned())
}

pub(super) struct Plan {
    route: Option<rig::Route>,
    save: Option<(PathBuf, Option<Endpoint>)>,
}
impl Plan {
    pub(super) fn declared(route: Option<rig::Route>) -> Self {
        Self { route, save: None }
    }
    pub(super) fn hosted(&self) -> bool {
        self.route.is_some()
    }
    pub(super) fn choose(
        manifest: &Manifest,
        demo: &Path,
        version: &str,
        interactive: bool,
    ) -> Result<Self> {
        let current = resolve(manifest, demo, version);
        if rig::selected(&manifest.id)
            || manifest.setup.is_none()
            || !interactive
            || !std::io::stdin().is_terminal()
        {
            return Ok(Self {
                route: current?,
                save: None,
            });
        }
        if version.len() != 64 || !pin(version) {
            return Err("invalid demo settings identity".into());
        }
        let dest = demo.join("settings").join(version);
        let prompt = match &current {
            Ok(None) => "Use local Ollama [Enter] or a hosted OpenAI-compatible model [h]?",
            Ok(Some(_)) => {
                "Keep hosted settings [Enter], replace endpoint or key [h], or switch to local Ollama [l]?"
            }
            Err(_) => {
                "Saved model settings are unavailable. Replace them [h], use local Ollama [l], or cancel [Enter]?"
            }
        };
        match ask(prompt)?.as_str() {
            "" => {
                return Ok(Self {
                    route: current?,
                    save: None,
                });
            }
            "l" | "local" => {
                return Ok(Self {
                    route: None,
                    save: Some((dest, None)),
                });
            }
            "h" | "hosted" => {}
            _ => return Err("setup cancelled".into()),
        }
        eprintln!(
            "Hosted inference sends demo documents to your chosen provider and may incur charges. Settings and any key use private plaintext development storage."
        );
        let endpoint = Endpoint {
            url: ask("Endpoint URL without credentials?")?,
            model: ask("Model ID?")?,
            authenticated: match ask("Does this provider need an API key? [y/N]")?.as_str() {
                "y" | "yes" => true,
                "" | "n" | "no" => false,
                _ => return Err("setup cancelled".into()),
            },
        };
        let route = endpoint.route(
            manifest.setup.as_ref().ok_or("missing model declaration")?,
            &dest,
        )?;
        if !matches!(
            ask("Save these local settings for this signed version? [y/N]")?.as_str(),
            "y" | "yes"
        ) {
            return Err("setup cancelled".into());
        }
        Ok(Self {
            route: Some(route),
            save: Some((dest, Some(endpoint))),
        })
    }
    pub(super) async fn finish(&self, manifest: &Manifest, files: &Path) -> Result<()> {
        if let Some(route) = &self.route {
            route.validate_services(files, &json!(manifest.services))?;
        }
        let Some((dest, endpoint)) = &self.save else {
            return Ok(());
        };
        let setup = manifest.setup.as_ref().ok_or("missing setup")?;
        let parent = dest.parent().ok_or("invalid settings path")?;
        private_dir(parent)?;
        let pointer = dest.with_extension("active");
        let Some(endpoint) = endpoint else {
            return atomic(&pointer, b"local");
        };
        let temp = tempfile::tempdir_in(parent)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(temp.path(), fs::Permissions::from_mode(0o700))?;
        }
        validate_private_dir(temp.path())?;
        let route = endpoint.route(setup, temp.path())?;
        if let Some(project) = &route.project {
            private_dir(project)?;
            values::secret(
                &ScopeOptions::local_demo(project, &setup.scope)?,
                &SecretAction::Add {
                    name: "api_key".into(),
                    stdin: false,
                    from_github_actions: false,
                },
                Some("local"),
            )
            .await?;
        }
        values::configuration(
            &ScopeOptions::local_demo(temp.path(), &setup.scope)?,
            ConfigLayer::TenantApplication,
            &ConfigAction::Add {
                key: KEY.into(),
                value_json: serde_json::to_string(endpoint)?,
            },
            Some("local"),
        )?;
        // Commit the pointer only after the new configuration and optional key
        // are complete. Existing processes retain their original secret path.
        let generation = random_id()?;
        publish_directory(temp.path(), &dest.with_extension(&generation))?;
        atomic(&pointer, generation.as_bytes())
    }
}

pub(super) fn forward(command: &mut Command, demo: &str, route: &rig::Route) {
    if route.scope.is_none() && rig::selected(demo) {
        command.envs(rig::settings());
        return;
    }
    if let Some(scope) = &route.scope {
        command.env(rig::SCOPE, scope.to_string());
    }
    let fields = rig::FIELDS;
    command
        .env(fields[0], demo)
        .env(fields[1], &route.server)
        .env(fields[2], &route.url)
        .env(fields[3], &route.model);
    if let Some(project) = &route.project {
        command.env(fields[4], project);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn configured_manifest() -> Manifest {
        let mut manifest: Manifest = serde_json::from_str(include_str!(
            "../../../examples/house-buying-assisted/launch.json"
        ))
        .unwrap();
        manifest.setup = Some(serde_json::from_value(json!({
            "server":"models",
            "scope":{"project":"demo","environment":"local","application":"advice","tenant":"local"}
        })).unwrap());
        manifest
    }

    #[test]
    fn reject_ambiguous_provider_configuration() {
        let manifest = configured_manifest();
        let scope = &manifest.setup.as_ref().unwrap().scope;
        for inference in ["ollama", "unknown"] {
            let config=serde_json::from_value(json!({"inference":inference,"model_name":"other","model_endpoint":"https://example.com/v1","authenticated":false})).unwrap();
            assert!(declared_route(&manifest, scope, &config, &BTreeMap::new()).is_err());
        }
    }
    #[tokio::test]
    async fn replace_unavailable_settings_without_redirecting_the_previous_key() {
        let root = tempfile::tempdir().unwrap();
        let m = configured_manifest();
        let version = "b".repeat(64);
        let settings = root.path().join("settings");
        private_dir(&settings).unwrap();
        let dest = settings.join(&version);
        let pointer = dest.with_extension("active");
        atomic(&pointer, b"../other").unwrap();
        assert!(resolve(&m, root.path(), &version).is_err());
        atomic(&pointer, "1".repeat(32).as_bytes()).unwrap();
        assert!(resolve(&m, root.path(), &version).is_err());
        let files = root.path().join("files");
        fs::create_dir_all(files.join("services")).unwrap();
        fs::create_dir(files.join("templates")).unwrap();
        fs::write(
            files.join("templates/settings.json"),
            json!({"profile":{"scope":m.setup.as_ref().unwrap().scope}}).to_string(),
        )
        .unwrap();
        let server = &m.setup.as_ref().unwrap().server;
        let mut adapters = 0;
        for service in &m.services {
            let fixture = if &service.id == server {
                json!({"kind":"ollama"})
            } else if !service.frontend && service.depends_on.contains(server) {
                adapters += 1;
                json!({"kind":"model-adapter","server":server,"settings":"settings.json"})
            } else {
                json!({"kind":"fixture"})
            };
            fs::write(files.join(&service.config), fixture.to_string()).unwrap();
        }
        assert_eq!(adapters, 2);
        let mut previous: Option<PathBuf> = None;
        for model in ["model-a", "model-b"] {
            let endpoint = Endpoint {
                url: "https://example.com/v1".into(),
                model: model.into(),
                authenticated: false,
            };
            let route = endpoint.route(m.setup.as_ref().unwrap(), &dest).unwrap();
            let plan = Plan {
                route: Some(route),
                save: Some((dest.clone(), Some(endpoint))),
            };
            let old = fs::read(&pointer).unwrap();
            assert!(plan.finish(&m, root.path()).await.is_err());
            assert_eq!(fs::read(&pointer).unwrap(), old);
            plan.finish(&m, &files).await.unwrap();
            assert_eq!(
                resolve(&m, root.path(), &version).unwrap().unwrap().model,
                model
            );
            if let Some(path) = previous {
                validate_private_dir(&path).unwrap();
            }
            previous = Some(dest.with_extension(fs::read_to_string(&pointer).unwrap()));
        }
        Plan {
            route: None,
            save: Some((dest, None)),
        }
        .finish(&m, &files)
        .await
        .unwrap();
        assert!(resolve(&m, root.path(), &version).unwrap().is_none());
    }
    #[test]
    fn an_authenticated_replacement_cannot_reuse_an_earlier_key() {
        use fastgentic_provider_contracts::value_secrets::{AdminGrant, AdminOperation};

        let root = tempfile::tempdir().unwrap();
        let manifest = configured_manifest();
        let setup = manifest.setup.as_ref().unwrap();
        let settings = root.path().join("settings");
        private_dir(&settings).unwrap();
        let version = "c".repeat(64);
        let pointer = settings.join(format!("{version}.active"));
        let mut projects = Vec::new();
        for (generation, host, value) in [
            ("1", "first.example.com", "fixture-one"),
            ("2", "second.example.com", "fixture-two"),
        ] {
            let generation = generation.repeat(32);
            let dir = settings.join(format!("{version}.{generation}"));
            private_dir(&dir).unwrap();
            let endpoint = Endpoint {
                url: format!("https://{host}/v1"),
                model: "fixture".into(),
                authenticated: true,
            };
            values::configuration(
                &ScopeOptions::local_demo(&dir, &setup.scope).unwrap(),
                ConfigLayer::TenantApplication,
                &ConfigAction::Add {
                    key: KEY.into(),
                    value_json: serde_json::to_string(&endpoint).unwrap(),
                },
                Some("local"),
            )
            .unwrap();
            let project = endpoint.route(setup, &dir).unwrap().project.unwrap();
            private_dir(&project).unwrap();
            let store = LocalSecrets::open_development(&project, setup.scope.clone()).unwrap();
            atomic(&pointer, generation.as_bytes()).unwrap();
            assert!(resolve(&manifest, root.path(), &version).is_err());
            let grant = AdminGrant {
                actor: "local-operator".into(),
                scope: setup.scope.clone(),
                names: ["api_key".into()].into(),
                operations: [AdminOperation::Add].into(),
            };
            store
                .mutate(
                    &grant,
                    "local-operator",
                    "api_key",
                    AdminOperation::Add,
                    None,
                    Some(value.into()),
                )
                .unwrap();
            let current = resolve(&manifest, root.path(), &version).unwrap().unwrap();
            assert_eq!(current.project.as_deref(), Some(project.as_path()));
            projects.push((project, value));
        }
        let grant = RuntimeGrant {
            scope: setup.scope.clone(),
            actor: "demo".into(),
            handles: ["api_key".into()].into(),
        };
        for (project, value) in projects {
            let store = LocalSecrets::open_development(&project, setup.scope.clone()).unwrap();
            assert!(
                store
                    .resolve(&grant, "demo", "api_key")
                    .unwrap()
                    .into_inner()
                    == value
            );
        }
    }

    #[test]
    fn no_prompt_or_store_on_noninteractive_prepare() {
        let root = tempfile::tempdir().unwrap();
        let m = configured_manifest();
        m.validate().unwrap();
        let version = "a".repeat(64);
        assert!(
            !Plan::choose(&m, root.path(), &version, false)
                .unwrap()
                .hosted()
        );
        assert!(!root.path().join("settings").exists());
        let setup = m.setup.unwrap();
        let mut endpoint = Endpoint {
            url: "https://example.com/v1".into(),
            model: "model-1".into(),
            authenticated: true,
        };
        let path = endpoint.route(&setup, root.path()).unwrap().project;
        endpoint.url = "https://other.example/v1".into();
        assert_ne!(path, endpoint.route(&setup, root.path()).unwrap().project);
        endpoint.url = "https://user:password@example.com".into();
        assert!(endpoint.route(&setup, root.path()).is_err());
    }
}
