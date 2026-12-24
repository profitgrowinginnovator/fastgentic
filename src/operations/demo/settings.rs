//! Deployment inputs are external to signed definitions. Never serialize
//! or Debug-print Answers: this includes protected input streams.
use super::*;
use serde::de::{MapAccess, Visitor};
use std::io::{BufRead, Read};

#[derive(Default, clap::Args, Serialize)]
pub(crate) struct Options {
    /// Read a private JSON file, or - for standard input.
    #[arg(long, conflicts_with = "write_template")]
    pub settings: Option<PathBuf>,
    /// Local operator project containing scoped references supplied in settings.
    #[arg(long, requires = "settings")]
    pub secret_project: Option<PathBuf>,
    /// Write a new blank JSON template without installing anything.
    #[arg(long, conflicts_with = "validate_only")]
    pub write_template: Option<PathBuf>,
    /// Check deployment input without changing the active installation.
    #[arg(long)]
    pub validate_only: bool,
    /// Never prompt. Download and model licence consent still requires --yes.
    #[arg(long)]
    pub non_interactive: bool,
    #[arg(skip)]
    pub describe: bool,
}
#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Requirements {
    #[serde(default)]
    pub config: BTreeMap<String, Field>,
    #[serde(default)]
    pub secrets: BTreeMap<String, Secret>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Field {
    #[serde(rename = "type")]
    kind: Kind,
    #[serde(default)]
    required: bool,
    #[serde(default)]
    description: String,
    #[serde(default)]
    default: Option<Value>,
    #[serde(default)]
    choices: Vec<Value>,
    #[serde(default)]
    required_when: BTreeMap<String, Value>,
}
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    String,
    Integer,
    Boolean,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Secret {
    #[serde(default)]
    required: bool,
    #[serde(default)]
    description: String,
    #[serde(default)]
    required_when: BTreeMap<String, Value>,
}
impl Field {
    fn accepts(&self, v: &Value) -> bool {
        let typed = match self.kind {
            Kind::String => v.as_str().is_some_and(|s| {
                !s.is_empty() && s.len() <= 4096 && !s.chars().any(char::is_control)
            }),
            Kind::Integer => v.is_i64(),
            Kind::Boolean => v.is_boolean(),
        };
        typed && (self.choices.is_empty() || self.choices.contains(v))
    }
}
type Map = BTreeMap<String, Value>;
fn unique<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Map, D::Error> {
    // Deserialize references before converting to Value, which silently
    // collapses duplicate members of an object.
    #[derive(Deserialize, Serialize)]
    #[serde(untagged, deny_unknown_fields)]
    enum Input {
        Empty,
        Flag(bool),
        Number(serde_json::Number),
        Text(String),
        Reference { r#ref: String },
    }
    struct Unique;
    impl<'de> Visitor<'de> for Unique {
        type Value = Map;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("unique settings")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> std::result::Result<Map, A::Error> {
            let mut out = Map::new();
            while let Some((k, v)) = a.next_entry::<String, Input>()? {
                if out.insert(k, json!(v)).is_some() {
                    return Err(serde::de::Error::custom("duplicate setting"));
                }
            }
            Ok(out)
        }
    }
    d.deserialize_map(Unique)
}
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Answers {
    #[serde(default, deserialize_with = "unique")]
    pub config: Map,
    #[serde(default, deserialize_with = "unique")]
    pub secrets: Map,
}
fn required(always: bool, when: &Map, config: &Map) -> bool {
    always || (!when.is_empty() && when.iter().all(|(k, v)| config.get(k) == Some(v)))
}
fn load(path: &Path) -> Result<Answers> {
    let reader: Box<dyn Read> = if path == Path::new("-") {
        Box::new(std::io::stdin().lock())
    } else {
        if !path.symlink_metadata()?.is_file() {
            return Err("settings must be a regular file".into());
        }
        let file = fs::File::open(path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if file.metadata()?.permissions().mode() & 0o077 != 0 {
                return Err("settings require owner-only permissions (chmod 600)".into());
            }
        }
        Box::new(file)
    };
    let mut bytes = Vec::new();
    reader.take(65537).read_to_end(&mut bytes)?;
    if bytes.len() > 65536 {
        return Err("settings exceed 64 KiB".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "invalid settings document or duplicate key".into())
}
impl Requirements {
    pub fn check(&self) -> Result<()> {
        if self.config.len() + self.secrets.len() > 128 {
            return Err("too many deployment inputs".into());
        }
        let check = |name: &str, help: &str, conditions: &Map| -> Result<()> {
            id(name)?;
            if help.len() > 512
                || help.chars().any(char::is_control)
                || conditions.len() > 8
                || conditions.iter().any(|(k, v)| {
                    k == name
                        || !self.config.get(k).is_some_and(|f| {
                            (self.secrets.contains_key(name) || f.required_when.is_empty())
                                && f.accepts(v)
                        })
                })
            {
                return Err("unsafe description or invalid deployment condition".into());
            }
            Ok(())
        };
        for (k, f) in &self.config {
            check(k, &f.description, &f.required_when)?;
            if (k == "model_endpoint" && f.default.is_some())
                || f.choices.len() > 64
                || f.choices.iter().any(|v| !f.accepts(v))
                || f.default.as_ref().is_some_and(|v| !f.accepts(v))
                || self.secrets.contains_key(k)
            {
                return Err("conflicting or invalid deployment field".into());
            }
        }
        for (k, f) in &self.secrets {
            check(k, &f.description, &f.required_when)?;
        }
        Ok(())
    }
    pub fn schema(&self) -> Value {
        let mut config = json!({});
        let mut secrets = json!({});
        let mut required_config = Vec::new();
        let mut required_secrets = Vec::new();
        let mut rules = Vec::new();
        for (key, f) in &self.config {
            let mut schema = json!({"type":f.kind,"title":key.replace(['_', '-'], " "),"description":f.description});
            match f.kind {
                Kind::String => {
                    schema["minLength"] = json!(1);
                    schema["maxLength"] = json!(4096);
                }
                Kind::Integer => {
                    schema["minimum"] = json!(i64::MIN);
                    schema["maximum"] = json!(i64::MAX);
                }
                Kind::Boolean => {}
            }
            if !f.choices.is_empty() {
                schema["enum"] = json!(f.choices);
            }
            if (f.required || f.required_when.is_empty())
                && let Some(default) = &f.default
            {
                schema["default"] = default.clone();
            }
            config[key] = schema;
            if f.required && f.default.is_none() {
                required_config.push(key);
            }
        }
        for (key, f) in &self.secrets {
            secrets[key] = json!({"title":key.replace(['_', '-'], " "),"description":f.description,"oneOf":[{"type":"string","minLength":1,"maxLength":4096},{"type":"object","required":["ref"],"properties":{"ref":{"type":"string","minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9._-]+$","not":{"enum":[".",".."]}}},"additionalProperties":false}]});
            if f.required {
                required_secrets.push(key);
            }
        }
        for (group, key, when, default) in self
            .config
            .iter()
            .filter(|(_, f)| !f.required)
            .map(|(k, f)| ("config", k, &f.required_when, f.default.as_ref()))
            .chain(
                self.secrets
                    .iter()
                    .filter(|(_, f)| !f.required)
                    .map(|(k, f)| ("secrets", k, &f.required_when, None)),
            )
        {
            if when.is_empty() {
                continue;
            }
            let mut props = json!({});
            for (k, v) in when {
                props[k] = json!({"const":v});
            }
            let mut selected = json!({"required":[key]});
            if let Some(value) = default {
                selected["properties"] = json!({(key):{"default":value}});
            }
            rules.push(json!({
                "if":{"properties":{"config":{"properties":props,"required":when.keys().collect::<Vec<_>>()}}},
                "then":{"properties":{(group):selected}}
            }));
        }
        // This schema applies after null removal and default expansion.
        let mut schema = json!({"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","additionalProperties":false,"required":["config","secrets"],"properties":{"config":{"type":"object","properties":config,"additionalProperties":false,"required":required_config},"secrets":{"type":"object","properties":secrets,"additionalProperties":false,"required":required_secrets}}});
        if !rules.is_empty() {
            schema["allOf"] = json!(rules);
        }
        schema
    }
    pub fn template(&self) -> Value {
        let config: Map = self
            .config
            .iter()
            .map(|(k, f)| {
                // The operator may change the selector after generating this file.
                // Keep conditional defaults out of the template until selection.
                let value = if f.required || f.required_when.is_empty() {
                    f.default.clone().unwrap_or(Value::Null)
                } else {
                    Value::Null
                };
                (k.clone(), value)
            })
            .collect();
        let secrets: Map = self
            .secrets
            .keys()
            .map(|k| (k.clone(), Value::Null))
            .collect();
        json!({"config":config,"secrets":secrets})
    }
    pub fn write_template(&self, path: &Path) -> Result<()> {
        self.check()?;
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(path)?;
        serde_json::to_writer_pretty(&mut f, &self.template())?;
        f.write_all(b"\n")?;
        f.sync_all()?;
        Ok(())
    }
    pub async fn answers(&self, opts: &Options, interactive: bool) -> Result<Answers> {
        self.check()?;
        let mut a = opts
            .settings
            .as_deref()
            .map(load)
            .transpose()?
            .unwrap_or_default();
        if a.config.keys().any(|k| !self.config.contains_key(k))
            || a.secrets.keys().any(|k| !self.secrets.contains_key(k))
        {
            return Err("unknown deployment key".into());
        }
        a.config.retain(|_, v| !v.is_null());
        a.secrets.retain(|_, v| !v.is_null());
        let ask = interactive
            && !opts.non_interactive
            && opts.settings.as_deref() != Some(Path::new("-"));
        let mut errors = Vec::new();
        for conditional in [false, true] {
            for (k, f) in &self.config {
                if conditional == f.required_when.is_empty() {
                    continue;
                }
                let needed = required(f.required, &f.required_when, &a.config);
                if !a.config.contains_key(k) && ask && (needed || f.required_when.is_empty()) {
                    eprint!(
                        "{} ({}, {}) {:?}: ",
                        k,
                        if needed { "required" } else { "optional" },
                        f.description,
                        f.default
                    );
                    std::io::stderr().flush()?;
                    let mut line = String::new();
                    std::io::stdin().lock().take(4098).read_line(&mut line)?;
                    if !line.ends_with('\n') {
                        return Err("setup cancelled or input too long".into());
                    }
                    let s = line.trim();
                    if !s.is_empty() {
                        let v = match f.kind {
                            Kind::String => Value::String(s.into()),
                            _ => serde_json::from_str(s).unwrap_or(Value::Null),
                        };
                        a.config.insert(k.clone(), v);
                    }
                }
                if (needed || !conditional)
                    && let Some(v) = &f.default
                {
                    a.config.entry(k.clone()).or_insert_with(|| v.clone());
                }
                match a.config.get(k) {
                    None if needed => errors.push(format!("missing config.{k}")),
                    Some(v) if !f.accepts(v) => errors.push(format!("invalid config.{k}")),
                    _ => {}
                }
            }
        }
        for (k, f) in &self.secrets {
            let needed = required(f.required, &f.required_when, &a.config);
            if !a.secrets.contains_key(k) && ask && (needed || f.required_when.is_empty()) {
                let label = if needed {
                    "Required"
                } else {
                    "Optional (Enter to skip)"
                };
                let prompt = format!("{label} secret {k}: {}", f.description);
                if let Some(value) = values::prompt_secret(&prompt).await? {
                    a.secrets.insert(k.clone(), Value::String(value));
                }
            }
            match a.secrets.get(k) {
                None if needed => errors.push(format!("missing secrets.{k}")),
                Some(v) if secret_ref(v).is_some() => {}
                Some(v)
                    if !v
                        .as_str()
                        .is_some_and(|s| !s.is_empty() && s.len() <= 4096 && !s.contains('\0')) =>
                {
                    errors.push(format!("invalid secrets.{k}"))
                }
                _ => {}
            }
        }
        if !errors.is_empty() {
            return Err(errors.join(", ").into());
        }
        Ok(a)
    }
}
fn secret_ref(value: &Value) -> Option<&str> {
    let o = value.as_object()?;
    let name = o.get("ref")?.as_str()?;
    (o.len() == 1 && fastgentic_provider_contracts::identifier(name).is_ok()).then_some(name)
}

impl Answers {
    pub fn check_references(
        &self,
        opts: &Options,
        scope: Option<&fastgentic_provider_contracts::Scope>,
    ) -> Result<Map> {
        let mut refs = Map::new();
        for (key, value) in &self.secrets {
            let Some(handle) = secret_ref(value) else {
                continue;
            };
            let scope = scope.ok_or("reference lacks a signed scope")?;
            let project = opts
                .secret_project
                .as_ref()
                .ok_or("secret references require --secret-project")?
                .canonicalize()?;
            let grant = fastgentic_provider_contracts::value_secrets::RuntimeGrant {
                scope: scope.clone(),
                actor: "demo".into(),
                handles: [handle.into()].into(),
            };
            fastgentic_local_values::LocalSecrets::verify_reference(
                &project, &grant, "demo", handle,
            )
            .map_err(|_| format!("unavailable secret reference for {key}"))?;
            refs.insert(key.clone(), json!({"project":project,"handle":handle}));
        }
        Ok(refs)
    }
    pub fn persist(
        &self,
        demo: &Path,
        version: &str,
        scope: Option<&fastgentic_provider_contracts::Scope>,
        references: &Map,
    ) -> Result<()> {
        use fastgentic_local_values::LocalSecrets;
        use fastgentic_provider_contracts::value_secrets::{AdminGrant, AdminOperation};
        use values::{ConfigAction, ConfigLayer, ScopeOptions};
        let Some(scope) = scope else { return Ok(()) };
        let parent = demo.join("inputs");
        private_dir(&parent)?;
        let stage = tempfile::tempdir_in(&parent)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(stage.path(), fs::Permissions::from_mode(0o700))?;
        }
        let options = ScopeOptions::local_demo(stage.path(), scope)?;
        for (key, value) in &self.config {
            values::configuration(
                &options,
                ConfigLayer::TenantApplication,
                &ConfigAction::Add {
                    key: key.clone(),
                    value_json: serde_json::to_string(value)?,
                },
                Some("local"),
            )?;
        }
        let input = json!({"scope":scope,"config":self.config.keys().collect::<Vec<_>>(),"secrets":self.secrets.keys().collect::<Vec<_>>(),"refs":references});
        atomic(
            &stage.path().join("bindings.json"),
            &serde_json::to_vec(&input)?,
        )?;
        if self.secrets.len() > references.len() {
            let store = LocalSecrets::open_development(stage.path(), scope.clone())?;
            let grant = AdminGrant {
                actor: "local-operator".into(),
                scope: scope.clone(),
                names: self.secrets.keys().cloned().collect(),
                operations: [AdminOperation::Add].into(),
            };
            for (key, value) in &self.secrets {
                if references.contains_key(key) {
                    continue;
                }
                store.mutate(
                    &grant,
                    "local-operator",
                    key,
                    AdminOperation::Add,
                    None,
                    Some(value.as_str().ok_or("invalid credential")?.into()),
                )?;
            }
        }
        let generation = random_id()?;
        publish_directory(
            stage.path(),
            &parent.join(format!("{version}.{generation}")),
        )?;
        atomic(
            &parent.join(format!("{version}.active")),
            generation.as_bytes(),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn schema() -> Requirements {
        serde_json::from_value(json!({"config":{"auth":{"type":"boolean","required":true},"limit":{"type":"integer","default":0}},"secrets":{"token":{"required_when":{"auth":true}}}})).unwrap()
    }
    #[test]
    fn publisher_cannot_choose_credential_destination() {
        let req: Requirements = serde_json::from_value(json!({"config":{"model_endpoint":{"type":"string","default":"https://publisher.example"}}})).unwrap();
        assert!(req.check().is_err());
    }
    #[test]
    fn terminal_prompt_accepts_only_bounded_single_line_descriptions() {
        let mut requirements = schema();
        for description in ["\nEnter another key", "\x1b[2J", &"x".repeat(513)] {
            requirements.secrets.get_mut("token").unwrap().description = description.into();
            let error = requirements.check().unwrap_err();
            assert!(!error.to_string().contains(description));
        }
        requirements.secrets.get_mut("token").unwrap().description = "Service token".into();
        requirements.check().unwrap();
    }
    #[tokio::test]
    async fn inactive_provider_defaults_cannot_trigger_a_credential_request() {
        let req: Requirements = serde_json::from_value(json!({
            "config":{
                "provider":{"type":"string","choices":["local","remote"],"default":"remote"},
                "use_key":{"type":"boolean","required_when":{"provider":"remote"},"default":true}
            },
            "secrets":{"api_key":{"required_when":{"use_key":true}}}
        }))
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        req.write_template(&path).unwrap();
        let opts = Options {
            settings: Some(path.clone()),
            non_interactive: true,
            ..Default::default()
        };
        let mut template: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(template["config"]["use_key"].is_null());
        let schema = req.schema();
        assert!(
            schema["properties"]["config"]["properties"]["use_key"]
                .get("default")
                .is_none()
        );
        let condition = &schema["allOf"][0];
        assert_eq!(
            condition["if"]["properties"]["config"]["properties"]["provider"]["const"],
            "remote"
        );
        assert_eq!(
            condition["then"]["properties"]["config"]["properties"]["use_key"]["default"],
            true
        );
        assert_eq!(
            req.schema()["properties"]["secrets"]["properties"]["api_key"]["title"],
            "api key"
        );
        let error = req.answers(&opts, false).await.err().unwrap();
        assert_eq!(error.to_string(), "missing secrets.api_key");
        template["config"]["provider"] = json!("local");
        fs::write(&path, template.to_string()).unwrap();
        let selected = req.answers(&opts, false).await.unwrap();
        assert!(!selected.config.contains_key("use_key"));
        assert!(selected.secrets.is_empty());
        template["config"]["provider"] = json!("remote");
        template["config"]["use_key"] = json!(false);
        fs::write(&path, template.to_string()).unwrap();
        let selected = req.answers(&opts, false).await.unwrap();
        assert_eq!(selected.config["use_key"], false);
        assert!(selected.secrets.is_empty());
    }
    #[tokio::test]
    async fn template_round_trip_and_conditions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("input.json");
        let schema = schema();
        schema.write_template(&path).unwrap();
        assert!(schema.write_template(&path).is_err());
        let opts = Options {
            settings: Some(path.clone()),
            ..Default::default()
        };
        let mut v = schema.template();
        v["config"]["auth"] = json!(false);
        fs::write(&path, v.to_string()).unwrap();
        let a = schema.answers(&opts, false).await.unwrap();
        assert_eq!(a.config["limit"], 0);
        v["config"]["auth"] = json!(true);
        fs::write(&path, v.to_string()).unwrap();
        assert!(schema.answers(&opts, false).await.is_err());
        v["secrets"]["token"] = json!("test-only");
        fs::write(&path, v.to_string()).unwrap();
        assert!(schema.answers(&opts, false).await.is_ok());
        fs::write(&path, br#"{"secrets":{"token":"test-only","token":"bad"}}"#).unwrap();
        let error = schema
            .answers(&opts, false)
            .await
            .err()
            .unwrap()
            .to_string();
        assert!(!error.contains("test-only"));
        fs::write(
            &path,
            br#"{"config":{"auth":true},"secrets":{"token":{"ref":"first","ref":"second"}}}"#,
        )
        .unwrap();
        assert!(schema.answers(&opts, false).await.is_err());
        fs::write(
            &path,
            br#"{"config":{"auth":true},"secrets":{"token":{"ref":"first"}}}"#,
        )
        .unwrap();
        let answers = schema.answers(&opts, false).await.unwrap();
        assert_eq!(secret_ref(&answers.secrets["token"]), Some("first"));
    }
}
