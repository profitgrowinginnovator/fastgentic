//! Operator-only override. The package cannot choose an endpoint or secret store.
use serde_json::{Value, json};
use std::{
    env,
    path::{Path, PathBuf},
};

pub(crate) const FIELDS: [&str; 5] = [
    "FASTGENTIC_RIG_DEMO",
    "FASTGENTIC_RIG_SERVER",
    "FASTGENTIC_RIG_URL",
    "FASTGENTIC_RIG_MODEL",
    "FASTGENTIC_RIG_SECRET_PROJECT",
];

pub(crate) const SCOPE: &str = "FASTGENTIC_RIG_DEPLOYMENT_SCOPE";
pub(crate) struct Route {
    pub scope: Option<Value>,
    pub server: String,
    pub url: String,
    pub model: String,
    pub project: Option<PathBuf>,
}

pub(crate) fn selected(demo: &str) -> bool {
    !demo.is_empty() && env::var(FIELDS[0]).as_deref() == Ok(demo)
}

impl Route {
    pub fn for_demo(demo: &str) -> Result<Option<Self>, &'static str> {
        if !selected(demo) {
            return Ok(None);
        }
        Self::load().map(Some)
    }

    pub fn load() -> Result<Self, &'static str> {
        let setting = |index: usize| {
            env::var(FIELDS[index])
                .ok()
                .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
                .ok_or("missing Rig deployment setting")
        };
        let server = setting(1)?;
        let url = setting(2)?;
        let model = setting(3)?;
        let project = env::var_os(FIELDS[4])
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        if url.len() > 4096
            || model.len() > 256
            || project
                .as_ref()
                .is_some_and(|p| !p.is_absolute() || !p.is_dir())
        {
            return Err("invalid Rig deployment settings");
        }
        Ok(Self {
            scope: env::var_os(SCOPE)
                .map(|raw| {
                    serde_json::from_str(raw.to_str().ok_or("invalid deployment scope")?)
                        .map_err(|_| "invalid deployment scope")
                })
                .transpose()?,
            server,
            url,
            model,
            project,
        })
    }

    pub fn identity(&self) -> Value {
        json!([
            "openai-compatible",
            &self.server,
            &self.url,
            &self.model,
            self.project.is_some()
        ])
    }

    pub fn validate_services(&self, assets: &Path, services: &Value) -> Result<(), &'static str> {
        let mut servers = 0;
        let mut adapters = 0;
        for service in services.as_array().ok_or("invalid services")? {
            let file = service["config"]
                .as_str()
                .ok_or("missing service configuration")?;
            let cfg: Value = serde_json::from_slice(
                &std::fs::read(assets.join(file)).map_err(|_| "missing model deployment")?,
            )
            .map_err(|_| "invalid service configuration")?;
            if service["id"] == self.server {
                if cfg["kind"] != "ollama" || service["frontend"] != false {
                    return Err("Rig requires a dedicated local model server");
                }
                servers += 1;
            } else if cfg["kind"] == "model-adapter" && cfg["server"] == self.server {
                if let Some(expected) = &self.scope {
                    let path = cfg["settings"].as_str().ok_or("missing adapter settings")?;
                    if path.is_empty()
                        || path.contains(['\\', ':'])
                        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
                    {
                        return Err("invalid adapter path");
                    }
                    let bytes = std::fs::read(assets.join("templates").join(path))
                        .map_err(|_| "missing adapter template")?;
                    let adapter: Value =
                        serde_json::from_slice(&bytes).map_err(|_| "invalid adapter template")?;
                    if &adapter["profile"]["scope"] != expected {
                        return Err("adapter deployment scope mismatch");
                    }
                }
                adapters += 1;
            } else if cfg["kind"] == "model-adapter" || cfg["kind"] == "ollama" {
                return Err("ambiguous model deployment");
            }
        }
        if servers != 1 || adapters == 0 {
            return Err("no matching Rig adapter");
        }
        Ok(())
    }
}

pub(crate) fn settings() -> impl Iterator<Item = (&'static str, std::ffi::OsString)> {
    FIELDS
        .into_iter()
        .filter_map(|name| env::var_os(name).map(|value| (name, value)))
}

#[test]
fn only_replace_a_dedicated_server_with_real_adapters() {
    let root = tempfile::tempdir().unwrap();
    let mut route = Route {
        scope: None,
        server: "inference".into(),
        model: "example".into(),
        url: "https://example.org/v1".into(),
        project: None,
    };
    let services = json!([{"id":"inference","config":"one","frontend":false},{"id":"advisor","config":"two","frontend":false}]);
    std::fs::write(root.path().join("one"), r#"{"kind":"ollama"}"#).unwrap();
    std::fs::write(
        root.path().join("two"),
        r#"{"kind":"model-adapter","server":"inference"}"#,
    )
    .unwrap();
    route.validate_services(root.path(), &services).unwrap();
    route.scope = Some(json!({"tenant":"a"}));
    std::fs::create_dir(root.path().join("templates")).unwrap();
    std::fs::write(
        root.path().join("two"),
        r#"{"kind":"model-adapter","server":"inference","settings":"adapter.json"}"#,
    )
    .unwrap();
    for tenant in ["a", "b"] {
        std::fs::write(
            root.path().join("templates/adapter.json"),
            json!({"profile":{"scope":{"tenant":tenant}}}).to_string(),
        )
        .unwrap();
        assert_eq!(
            route.validate_services(root.path(), &services).is_ok(),
            tenant == "a"
        );
    }
    std::fs::write(root.path().join("one"), r#"{"kind":"workspace-factory"}"#).unwrap();
    assert!(route.validate_services(root.path(), &services).is_err());
}
