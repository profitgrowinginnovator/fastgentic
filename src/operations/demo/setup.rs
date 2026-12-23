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
            server: setup.server.clone(),
            url: self.url.clone(),
            model: self.model.clone(),
            project: self.authenticated.then(|| dir.join(binding)),
        })
    }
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
    let dir = parent.join(version);
    if !dir.try_exists()? {
        return Ok(None);
    }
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
    save: Option<(PathBuf, Endpoint)>,
}
impl Plan {
    pub(super) fn hosted(&self) -> bool {
        self.route.is_some()
    }
    pub(super) fn choose(
        manifest: &Manifest,
        demo: &Path,
        version: &str,
        interactive: bool,
    ) -> Result<Self> {
        let route = resolve(manifest, demo, version)?;
        let local = Self { route, save: None };
        if local.hosted()
            || manifest.setup.is_none()
            || !interactive
            || !std::io::stdin().is_terminal()
        {
            return Ok(local);
        }
        match ask("Use local Ollama [Enter] or a hosted OpenAI-compatible model [h]?")?.as_str() {
            "" | "local" => return Ok(local),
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
        let dest = demo.join("settings").join(version);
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
            save: Some((dest, endpoint)),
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
        publish_directory(temp.path(), dest)?;
        Ok(())
    }
}

pub(super) fn forward(command: &mut Command, demo: &str, route: &rig::Route) {
    if rig::selected(demo) {
        command.envs(rig::settings());
        return;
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
    #[test]
    fn no_prompt_or_store_on_noninteractive_prepare() {
        let root = tempfile::tempdir().unwrap();
        let m: Manifest = serde_json::from_str(include_str!(
            "../../../examples/house-buying-assisted/demo.json"
        ))
        .unwrap();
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
