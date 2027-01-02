//! Descriptor references never authorize their own components. The signed
//! publication binds the descriptor and all component bytes before inspection.
use super::*;
use fastgentic_provider_contracts::Scope;
use settings::Requirements;
use std::io::Read;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Descriptor {
    schema_version: u32,
    pub id: String,
    version: String,
    application: Reference,
    launch_sha256: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    source: String,
    sha256: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Deployment {
    schema_version: u32,
    pub launch: Option<Manifest>,
    pub scope: Option<Scope>,
    #[serde(default)]
    pub requirements: Requirements,
    #[serde(default)]
    dependencies: Vec<Reference>,
    #[serde(default)]
    record_migrations: Vec<Value>,
}
pub(super) fn descriptor(raw: &[u8]) -> Result<Option<Descriptor>> {
    if serde_json::from_slice::<Value>(raw)?["schema_version"] != 2 {
        return Ok(None);
    }
    let d: Descriptor = serde_json::from_slice(raw)?;
    id(&d.id)?;
    if d.schema_version != 2 || !pin(&d.launch_sha256) || d.launch_sha256.len() != 64 {
        return Err("invalid launch digest".into());
    }
    if d.version.is_empty()
        || d.version.len() > 64
        || !d
            .version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
        || (d.application.sha256 != "publication"
            && (d.application.sha256.len() != 64 || !pin(&d.application.sha256)))
        || !d.application.source.ends_with(".wasm")
    {
        return Err("invalid application descriptor".into());
    }
    if d.application.source.starts_with("github:") {
        Source::parse(&d.application.source)?;
    } else {
        safe_path(
            d.application
                .source
                .strip_prefix("./")
                .unwrap_or(&d.application.source),
        )?;
    }
    Ok(Some(d))
}
impl Descriptor {
    pub fn matches(&self, manifest: &Manifest) -> Result<bool> {
        Ok(manifest.portable()
            && self.id == manifest.id
            && self.version == manifest.version
            && self.launch_sha256 == hash(&serde_json::to_vec(manifest)?))
    }
}
pub(super) fn local_bytes(base: &Path, path: &str, limit: u64) -> Result<Vec<u8>> {
    let mut current = base.to_path_buf();
    for part in safe_path(path)?.split('/') {
        current.push(part);
        if current.symlink_metadata()?.is_symlink() {
            return Err("symlink in local publication".into());
        }
    }
    if !current.symlink_metadata()?.is_file() {
        return Err("expected regular publication file".into());
    }
    let mut buf = Vec::new();
    fs::File::open(current)?
        .take(limit + 1)
        .read_to_end(&mut buf)?;
    if buf.len() as u64 > limit {
        return Err("publication file exceeds limit".into());
    }
    Ok(buf)
}
fn metadata(description: &[u8], definition: &[u8]) -> Result<Deployment> {
    let desc: Value = serde_json::from_slice(description)?;
    let def: Value = serde_json::from_slice(definition)?;
    if !desc.is_object() || !def.is_object() {
        return Err("invalid discovery exports".into());
    }
    let payload = match (desc.get("deployment"), def.get("deployment")) {
        (Some(a), Some(b)) if a != b => return Err("inconsistent component descriptions".into()),
        (Some(v), _) | (_, Some(v)) => v,
        _ => return Err("component does not declare deployment requirements".into()),
    };
    let d: Deployment = serde_json::from_value(payload.clone())?;
    if d.schema_version != 2 || d.dependencies.len() > 16 {
        return Err("unsupported deployment description".into());
    }
    // Validate cross-component conditions once the authenticated graph is complete.
    Ok(d)
}
impl Reference {
    fn path<'a>(&'a self, p: &Publication) -> Result<&'a str> {
        let path = if self.source.starts_with("github:") {
            let src = Source::parse(&self.source)?;
            if src.repository != p.repository || src.reference != p.commit {
                return Err("component must use the authenticated snapshot".into());
            }
            self.source
                .rsplit_once(':')
                .ok_or("invalid component path")?
                .1
        } else {
            self.source.strip_prefix("./").unwrap_or(&self.source)
        };
        safe_path(path)?;
        if !path.ends_with(".wasm")
            || !p.artifacts.iter().any(|a| {
                a.path == path
                    && !a.executable
                    && (self.sha256 == "publication" || a.sha256 == self.sha256)
                    && a.bytes <= 64 << 20
            })
        {
            return Err("component absent from authenticated inventory".into());
        }
        Ok(path)
    }
}
// Check every path even when a shared component was first inspected on a
// shorter path. Each round visits at most 32 nodes, including cyclic inputs.
fn check_depth(edges: &BTreeMap<String, Vec<String>>) -> Result<()> {
    let mut frontier: BTreeSet<_> = edges.keys().collect();
    for _ in 0..8 {
        frontier = frontier.into_iter().flat_map(|node| &edges[node]).collect();
    }
    if !frontier.is_empty() {
        return Err("cyclic or too deep deployment graph".into());
    }
    Ok(())
}

#[derive(Default, Serialize)]
pub(super) struct Components {
    root: String,
    dependencies: BTreeMap<String, Vec<String>>,
    input_owners: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    record_migrations: Vec<Value>,
}

impl Components {
    fn merge_inputs(
        &mut self,
        digest: &str,
        inputs: &mut Requirements,
        declared: Requirements,
    ) -> Result<()> {
        for key in declared.config.keys() {
            if inputs.config.contains_key(key) || inputs.secrets.contains_key(key) {
                return Err("conflicting config declarations".into());
            }
        }
        for key in declared.secrets.keys() {
            if declared.config.contains_key(key)
                || inputs.config.contains_key(key)
                || inputs.secrets.contains_key(key)
            {
                return Err("conflicting secret declarations".into());
            }
        }
        for (key, field) in declared.config {
            self.input_owners
                .insert(format!("config.{key}"), digest.into());
            inputs.config.insert(key, field);
        }
        for (key, field) in declared.secrets {
            self.input_owners
                .insert(format!("secrets.{key}"), digest.into());
            inputs.secrets.insert(key, field);
        }
        Ok(())
    }

    fn migrations(&mut self, required: bool, plans: Vec<Value>) -> Result<()> {
        if required == plans.is_empty() {
            return Err("record migration requirement and declared plans disagree".into());
        }
        if required {
            let profile = json!({"record_migrations":plans});
            super::super::sdk_server::demo_migrations(&profile)?;
            if serde_json::to_string(&plans)?.contains("{{") {
                return Err("record migrations cannot contain session substitutions".into());
            }
        }
        self.record_migrations = plans;
        Ok(())
    }

    pub(super) async fn check_profile(&self, files: &Path, install: &Installation) -> Result<()> {
        self.match_migrations(&Self::profile_template(files, install).await?)
    }

    pub(super) async fn profile_template(files: &Path, install: &Installation) -> Result<Value> {
        Self::read_profile(&install.manifest, &install.publication, async |artifact| {
            local_bytes(files, &artifact.path, artifact.bytes)
        })
        .await
    }

    async fn read_profile(
        manifest: &Manifest,
        publication: &Publication,
        mut load: impl AsyncFnMut(&Artifact) -> Result<Vec<u8>>,
    ) -> Result<Value> {
        let mut read = async |path: &str, limit: u64| -> Result<Vec<u8>> {
            let artifact = publication
                .artifacts
                .iter()
                .find(|a| a.path == path && !a.executable && a.bytes <= limit)
                .ok_or("missing or oversized authenticated workspace input")?;
            let data = load(artifact).await?;
            if data.len() as u64 != artifact.bytes || hash(&data) != artifact.sha256 {
                return Err("invalid authenticated workspace input".into());
            }
            Ok(data)
        };
        let mut profile = None;
        let mut recipe = None;
        let mut supervised_mcp = false;
        for service in &manifest.services {
            let config: Value =
                serde_json::from_slice(&read(&service.config, METADATA_LIMIT).await?)?;
            match config["kind"].as_str() {
                Some("protocol-receiver") if config["contract"] == "adapter.mcp@1" => {
                    supervised_mcp = true;
                }
                Some("workspace-http") => {
                    if profile.is_some() {
                        return Err("ambiguous workspace migration destination".into());
                    }
                    let root = safe_path(
                        config["profile"]
                            .as_str()
                            .ok_or("missing workspace profile")?,
                    )?;
                    profile = Some(format!("{root}/profile.json"));
                }
                Some("workspace-factory") => {
                    if recipe.is_some() {
                        return Err("ambiguous workspace recipe".into());
                    }
                    let path = config["recipe"]
                        .as_str()
                        .ok_or("missing workspace recipe")?;
                    recipe = Some(super::super::demo_factory::Recipe::parse(
                        &read(path, 4 * METADATA_LIMIT).await?,
                    )?);
                }
                _ => {}
            }
        }
        if recipe
            .as_ref()
            .is_some_and(|recipe| recipe.requires_supervised_mcp)
            != supervised_mcp
        {
            return Err("MCP supervision requirement differs from authenticated services".into());
        }
        let Some(path) = profile else {
            if manifest.requires.is_empty() {
                return Ok(json!({}));
            }
            return Err("missing authenticated migration profile".into());
        };
        let recipe = recipe.ok_or("missing workspace recipe")?;
        let profile: Value =
            serde_json::from_slice(&read(recipe.profile_source(&path)?, METADATA_LIMIT).await?)?;
        if profile
            .as_object()
            .ok_or("invalid workspace profile")?
            .keys()
            .any(|name| name.contains("{{"))
        {
            return Err("workspace profile fields must be literal".into());
        }
        if recipe.requires_rehearsal != profile.get("rehearsal").is_some() {
            return Err("rehearsal requirement differs from authenticated profile".into());
        }
        if recipe.requires_activated_continuations
            != profile.pointer("/continuations/activated").is_some()
        {
            return Err("activation requirement differs from authenticated profile".into());
        }
        let passages = profile
            .pointer("/continuations/activated")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|group| group["starts"].as_array())
            .flatten()
            .any(|job| job.pointer("/evidence/passage").is_some());
        if recipe.requires_evidence_passages != passages {
            return Err("passage requirement differs from authenticated profile".into());
        }
        Ok(profile)
    }

    fn match_migrations(&self, profile: &Value) -> Result<()> {
        let actual = super::super::sdk_server::demo_migrations(profile)?;
        if !actual
            .iter()
            .map(|(plan, _)| *plan)
            .eq(self.record_migrations.iter())
        {
            return Err("startup profile differs from declared WASM migrations".into());
        }
        Ok(())
    }
}

pub(super) async fn inspect(
    d: Descriptor,
    p: &Publication,
    local: Option<&Path>,
    t: &SnapshotTransport<'_>,
    budget: u64,
    validate_only: bool,
    staging: &Path,
) -> Result<(Manifest, Requirements, Option<Scope>, Components)> {
    let mut tasks = vec![(
        Reference {
            source: d.application.source.clone(),
            sha256: d.application.sha256.clone(),
        },
        BTreeSet::new(),
    )];
    let mut graph = Components::default();
    let mut resolved: Option<Manifest> = None;
    let mut scope = None;
    let mut inputs = Requirements::default();
    let mut remaining = 128_u64 << 20;
    let mut transport_remaining = budget;
    while let Some((reference, mut chain)) = tasks.pop() {
        let path = reference.path(p)?;
        let artifact = p
            .artifacts
            .iter()
            .find(|a| a.path == path)
            .ok_or("missing component")?;
        if !chain.insert(artifact.sha256.clone()) || chain.len() > 8 {
            return Err("cyclic or too deep deployment graph".into());
        }
        if graph.dependencies.contains_key(&artifact.sha256) {
            continue;
        }
        if graph.dependencies.len() >= 32 {
            return Err("too many deployment components".into());
        }
        remaining = remaining
            .checked_sub(artifact.bytes)
            .ok_or("discovery budget exceeded")?;
        let wasm = if let Some(base) = local {
            local_bytes(base, path, artifact.bytes)?
        } else {
            transport_remaining = transport_remaining
                .checked_sub(
                    artifact
                        .transport
                        .as_ref()
                        .map_or(artifact.bytes, |t| t.bytes),
                )
                .ok_or("component transport exceeds download budget")?;
            let file = staging.join(&artifact.sha256);
            fetch_artifact(&t.client, t.raw, &p.repository, staging, &file, artifact).await?;
            fs::read(file)?
        };
        if wasm.len() as u64 != artifact.bytes {
            return Err("unexpected WASM length".into());
        }
        let (description, definition) = fastgentic_kernel::inspect_application(
            wasm,
            &artifact.sha256,
        )
        .await
        .map_err(|error| {
            // Never expose guest-controlled trap messages or paths.
            if error.is::<tokio::time::error::Elapsed>() {
                "authenticated WASM inspection timed out; retry with fewer concurrent builds"
            } else {
                "authenticated WASM inspection failed"
            }
        })?;
        let deployment = metadata(&description, &definition)?;
        if resolved.is_none() {
            graph.root = artifact.sha256.clone();
            let launch = deployment
                .launch
                .ok_or("application has no launch declaration")?;
            launch.validate_for_host()?;
            graph.migrations(!launch.requires.is_empty(), deployment.record_migrations)?;
            if !d.matches(&launch)? {
                return Err("deployment identity or launch digest mismatch".into());
            }
            scope = deployment.scope;
            resolved = Some(launch);
        } else if deployment.launch.is_some()
            || !deployment.record_migrations.is_empty()
            || (deployment.scope.is_some() && deployment.scope != scope)
        {
            return Err("dependency cannot replace launch or change settings scope".into());
        }
        graph.merge_inputs(&artifact.sha256, &mut inputs, deployment.requirements)?;
        let children = deployment
            .dependencies
            .iter()
            .map(|child| {
                let name = child.path(p)?;
                Ok(p.artifacts
                    .iter()
                    .find(|a| a.path == name)
                    .ok_or("missing component")?
                    .sha256
                    .clone())
            })
            .collect::<Result<Vec<_>>>()?;
        graph.dependencies.insert(artifact.sha256.clone(), children);
        tasks.extend(
            deployment
                .dependencies
                .into_iter()
                .map(|v| (v, chain.clone())),
        );
    }
    check_depth(&graph.dependencies)?;
    inputs.check()?;
    let launch = resolved.ok_or("no launch plan")?;
    if let Some(s) = &scope {
        s.validate()?;
        if s.environment != "local" || !launch.permits_scope(s) {
            return Err("invalid development scope".into());
        }
    } else {
        return Err("application requires a deployment scope".into());
    }
    if validate_only {
        launch.validate_for_host()?;
        let profile = Components::read_profile(&launch, p, async |a| {
            if let Some(base) = local {
                return local_bytes(base, &a.path, a.bytes);
            }
            let file = staging.join(&a.sha256);
            if !file.try_exists()? {
                transport_remaining = transport_remaining
                    .checked_sub(a.transport.as_ref().map_or(a.bytes, |t| t.bytes))
                    .ok_or("workspace metadata exceeds download budget")?;
                fetch_artifact(&t.client, t.raw, &p.repository, staging, &file, a).await?;
            }
            local_bytes(staging, &a.sha256, a.bytes)
        })
        .await?;
        graph.match_migrations(&profile)?;
    }
    Ok((launch, inputs, scope, graph))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn describe_identifies_input_owners_and_rejects_shadowing() {
        let mut graph = Components::default();
        let mut fields = Requirements::default();
        let root = hash(b"root");
        let child = hash(b"provider");
        let auth: Requirements =
            serde_json::from_value(json!({"config":{"auth":{"type":"boolean"}}})).unwrap();
        let token: Requirements =
            serde_json::from_value(json!({"secrets":{"token":{"required_when":{"auth":true}}}}))
                .unwrap();
        graph
            .merge_inputs(&root, &mut fields, token.clone())
            .unwrap();
        graph
            .merge_inputs(&child, &mut fields, auth.clone())
            .unwrap();
        fields.check().unwrap();
        assert!(graph.merge_inputs(&root, &mut fields, auth).is_err());
        assert!(graph.merge_inputs(&child, &mut fields, token).is_err());
        let alias = serde_json::from_value(json!({"secrets":{"auth":{}}})).unwrap();
        assert!(graph.merge_inputs(&root, &mut fields, alias).is_err());
        assert_eq!(
            json!(graph)["input_owners"],
            json!({"config.auth":child,"secrets.token":root})
        );
    }

    #[test]
    fn preflight_rejects_incomplete_or_expired_recipe_bounds() {
        use super::super::super::demo_factory::Recipe;
        let mut recipe = json!({"files":[{"path":"workspace/profile.json","format":"json","source":"template.json"}]});
        assert!(Recipe::parse(&serde_json::to_vec(&recipe).unwrap()).is_err());
        recipe["schema_version"] = json!(1);
        recipe["validity_seconds"] = json!(599);
        for field in ["keys", "secrets", "signatures"] {
            recipe[field] = json!([]);
        }
        assert!(Recipe::parse(&serde_json::to_vec(&recipe).unwrap()).is_err());
    }

    #[test]
    fn catalogue_launch_digests_match_runtime_serialization() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let catalog: Value =
            serde_json::from_slice(include_bytes!("../../../scripts/demos/catalog.json")).unwrap();
        for demo in catalog["demos"].as_array().unwrap() {
            let path = root.join(demo["manifest"].as_str().unwrap());
            let Some(desc) = descriptor(&fs::read(&path).unwrap()).unwrap() else {
                continue;
            };
            let launch: Manifest =
                serde_json::from_slice(&fs::read(path.with_file_name("launch.json")).unwrap())
                    .unwrap();
            launch.validate().unwrap();
            assert!(desc.matches(&launch).unwrap(), "{}", path.display());
        }
    }

    #[tokio::test]
    async fn mirror_profile_requires_exact_authenticated_recipe_and_migrations() {
        tls();
        let source = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let launch: Manifest = serde_json::from_value(json!({
            "schema_version":1,"id":"example","version":"1.0.0","description":"test",
            "platforms":["portable"],"publication":"demo-publications","models":[],
            "services":[
                {"id":"factory","kind":"installed","artifact":"fastgentic","config":"factory.json","depends_on":[],"readiness_seconds":60,"frontend":false},
                {"id":"website","kind":"installed","artifact":"fastgentic","config":"service.json","depends_on":["factory"],"readiness_seconds":60,"frontend":true}
            ]
        })).unwrap();
        let plan = json!({"namespace":"items","history":[{"version":1,"entities":{"item":{"fields":{"name":"text"}}}}],"operation":{"op":"migrate","dry_run":false}});
        let mut graph = Components::default();
        graph.migrations(true, vec![plan.clone()]).unwrap();
        let artifacts = [
            ("factory.json",json!({"kind":"workspace-factory","recipe":"recipe.json"})),
            ("service.json",json!({"kind":"workspace-http","profile":"workspace"})),
            ("recipe.json",json!({"schema_version":1,"validity_seconds":3600,"keys":[],"secrets":[],"signatures":[],"files":[{"path":"workspace/profile.json","format":"json","source":"template.json"}]})),
            ("template.json",json!({"record_migrations":[plan]})),
        ].into_iter().map(|(path, value)| {
            let data = serde_json::to_vec(&value).unwrap();
            fs::write(source.path().join(path),&data).unwrap();
            Artifact {path:path.into(),bytes:data.len() as u64,sha256:hash(&data),executable:false,transport:None}
        }).collect();
        fs::write(source.path().join("demo.json"), b"{}").unwrap();
        let publication = Publication {
            schema_version: 1,
            repository: "test/example".into(),
            commit: "b".repeat(40),
            manifest_path: "demo.json".into(),
            manifest_sha256: hash(b"{}"),
            platform: "portable".into(),
            sequence: 1,
            expires_unix: now().unwrap() + 3600,
            artifacts,
            provenance: None,
            source_inputs_sha256: "c".repeat(64),
        };
        let (_, envelope) = test_signature(&publication);
        let (url, requests, server) =
            snapshot_protocol_tests::serve_mirror(source.path(), &publication, &envelope).await;
        let transport = reqwest::Client::builder().no_proxy().build().unwrap();
        let profile = Components::read_profile(&launch, &publication, async |a| {
            let path = staging.path().join(&a.sha256);
            fetch_artifact(
                &transport,
                &url,
                &publication.repository,
                staging.path(),
                &path,
                a,
            )
            .await?;
            Ok(fs::read(path)?)
        })
        .await
        .unwrap();
        server.abort();
        assert_eq!(requests.lock().unwrap().len(), 4);
        graph.match_migrations(&profile).unwrap();
        assert!(Components::default().match_migrations(&profile).is_err());
        let path = source.path().join("recipe.json");
        let original = fs::read(&path).unwrap();
        let mut recipe: Value = serde_json::from_slice(&original).unwrap();
        recipe["requires_activated_continuations"] = json!(true);
        let changed = serde_json::to_vec(&recipe).unwrap();
        fs::write(&path, &changed).unwrap();
        let mut mismatch = publication.clone();
        let item = mismatch
            .artifacts
            .iter_mut()
            .find(|a| a.path == "recipe.json")
            .unwrap();
        item.bytes = changed.len() as u64;
        item.sha256 = hash(&changed);
        let error = Components::read_profile(&launch, &mismatch, async |a| {
            local_bytes(source.path(), &a.path, a.bytes)
        })
        .await
        .unwrap_err();
        assert!(error.to_string().contains("activation requirement"));
        let mut marked = publication.clone();
        let mut spec: Value = serde_json::from_slice(&original).unwrap();
        spec["requires_supervised_mcp"] = json!(true);
        let marker = serde_json::to_vec(&spec).unwrap();
        let item = marked
            .artifacts
            .iter_mut()
            .find(|a| a.path == "recipe.json")
            .unwrap();
        item.bytes = marker.len() as u64;
        item.sha256 = hash(&marker);
        let mut with_peer = launch.clone();
        let mut peer = launch.services[0].clone();
        peer.id = "peer".into();
        peer.config = "peer.json".into();
        with_peer.services.insert(1, peer);
        let data = br#"{"kind":"protocol-receiver","contract":"adapter.mcp@1","route":"mcp","identity":"transport","profile":"peer"}"#;
        fs::write(source.path().join("peer.json"), data).unwrap();
        let mut unmarked = publication.clone();
        for p in [&mut unmarked, &mut marked] {
            p.artifacts.push(Artifact {
                path: "peer.json".into(),
                bytes: data.len() as u64,
                sha256: hash(data),
                executable: false,
                transport: None,
            });
        }
        let mut receiver_only = with_peer.clone();
        receiver_only.services.pop();
        receiver_only.requires.clear();
        for (service, package, expected, content) in [
            (&launch, &marked, false, &marker),
            (&receiver_only, &unmarked, false, &original),
            (&receiver_only, &marked, true, &marker),
            (&with_peer, &marked, true, &marker),
            (&with_peer, &unmarked, false, &original),
        ] {
            fs::write(&path, content).unwrap();
            let result = Components::read_profile(service, package, async |a| {
                local_bytes(source.path(), &a.path, a.bytes)
            })
            .await;
            if expected {
                result.unwrap();
            } else {
                assert!(result.unwrap_err().to_string().contains("MCP supervision"));
            }
        }
        fs::write(path, original).unwrap();
        fs::write(source.path().join("template.json"), b"{}").unwrap();
        assert!(
            Components::read_profile(&launch, &publication, async |a| {
                local_bytes(source.path(), &a.path, a.bytes)
            })
            .await
            .is_err()
        );
    }

    #[test]
    fn startup_requires_the_ordered_authenticated_plans() {
        let plan = |namespace: &str| json!({"namespace":namespace,"history":[{"version":1,"entities":{"item":{"fields":{"name":"text"}}}}],"operation":{"op":"migrate","dry_run":false}});
        let plans = vec![plan("items"), plan("suppliers")];
        let mut graph = Components::default();
        assert!(graph.migrations(false, plans.clone()).is_err());
        assert!(graph.migrations(true, vec![]).is_err());
        assert!(
            graph
                .migrations(true, vec![plan("items"), plan("items")])
                .is_err()
        );
        graph.migrations(true, plans.clone()).unwrap();
        graph
            .match_migrations(&json!({"record_migrations":plans}))
            .unwrap();
        assert!(
            graph
                .match_migrations(&json!({"record_migrations":[plans[1],plans[0]]}))
                .is_err()
        );
        assert!(graph.match_migrations(&json!({})).is_err());
        assert!(graph.migrations(true, vec![plan("{{value}}")]).is_err());
    }
    #[test]
    fn shared_dependencies_cannot_hide_excess_depth_or_cycles() {
        let mut graph = BTreeMap::new();
        for index in 0..7 {
            graph.insert(index.to_string(), vec![(index + 1).to_string()]);
        }
        graph.insert("7".into(), vec![]);
        graph.get_mut("0").unwrap().push("6".into());
        check_depth(&graph).unwrap();
        graph.insert("8".into(), vec!["0".into()]);
        assert!(check_depth(&graph).is_err());
        graph.remove("8");
        graph.insert("7".into(), vec!["6".into()]);
        assert!(check_depth(&graph).is_err());
    }

    #[test]
    fn published_descriptors_match_compiler_inputs() {
        for name in [
            "house-buying",
            "house-buying-assisted",
            "review-desk",
            "shared-inbox",
        ] {
            let root = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("examples")
                .join(name);
            let d = descriptor(&fs::read(root.join("demo.json")).unwrap())
                .unwrap()
                .unwrap();
            let config: Value =
                serde_json::from_slice(&fs::read(root.join("webchat.json")).unwrap()).unwrap();
            let mut value = config["deployment"].clone();
            value["launch"] =
                serde_json::from_slice(&fs::read(root.join("launch.json")).unwrap()).unwrap();
            let deployment = metadata(
                b"{}",
                &serde_json::to_vec(&json!({"deployment":value})).unwrap(),
            )
            .unwrap();
            let m = deployment.launch.unwrap();
            m.validate_for_host().unwrap();
            assert!(m.permits_scope(&deployment.scope.unwrap()));
            assert!(d.matches(&m).unwrap(), "{name} launch digest mismatch");
        }
    }
    #[test]
    fn declarations_must_agree_and_cannot_set_secret_defaults() {
        let simple = br#"{"deployment":{"schema_version":2}}"#;
        assert!(metadata(simple, b"{}").is_ok());
        assert!(metadata(simple, br#"{"deployment":{"schema_version":3}}"#).is_err());
        assert!(metadata(b"{}",br#"{"deployment":{"schema_version":2,"requirements":{"secrets":{"key":{"default":"leak"}}}}}"#).is_err());
    }
    #[test]
    fn reject_escape_and_linked_ancestors() {
        let dir = tempfile::tempdir().unwrap();
        assert!(local_bytes(dir.path(), "../app.wasm", 32).is_err());
        #[cfg(unix)]
        {
            fs::write(dir.path().join("app.wasm"), b"test").unwrap();
            std::os::unix::fs::symlink(dir.path(), dir.path().join("other")).unwrap();
            assert!(local_bytes(dir.path(), "other/app.wasm", 32).is_err());
        }
    }
    fn test_signature(publication: &Publication) -> (String, Envelope) {
        let metadata = serde_json::to_string(&publication).unwrap();
        let signer = SigningKey::from_bytes(&[88; 32]);
        let mut packet = b"Ed12345678".to_vec();
        packet.extend(signer.verifying_key().as_bytes());
        let key = format!("test\n{}", STANDARD.encode(packet));
        let mut sig = b"Ed12345678".to_vec();
        sig.extend(signer.sign(metadata.as_bytes()).to_bytes());
        let envelope = Envelope {
            metadata,
            signature: format!("test\n{}", STANDARD.encode(sig)),
        };
        (key, envelope)
    }

    #[tokio::test]
    #[ignore = "requires FASTGENTIC_PACKAGE pointing to a fresh local webchat package and FASTGENTIC_DESCRIPTOR"]
    async fn prepare_built_portable_package() {
        exercise_package(false, "fresh").await
    }

    // Separate manual invitation coverage. The normal fresh-package
    // test must still redeem all one-use launch tickets concurrently.
    #[tokio::test]
    #[ignore = "requires installed assisted sale package, runtime, Chrome and local model"]
    async fn installed_assisted_sale_by_invitation() {
        assert_eq!(
            std::env::var("FASTGENTIC_COMPLETE_SALE").as_deref(),
            Ok("1")
        );
        assert!(std::env::var_os("FASTGENTIC_LOCAL_BROWSER").is_some());
        exercise_package(false, "invited").await
    }

    #[tokio::test]
    #[ignore = "requires FASTGENTIC_PACKAGE, FASTGENTIC_NEXT_PACKAGE and FASTGENTIC_DESCRIPTOR for a signed upgrade race"]
    async fn concurrent_portable_upgrade_and_pinned_rollback() {
        exercise_package(true, "fresh").await
    }

    #[tokio::test]
    #[ignore = "requires installed assisted sale package, runtime and local model"]
    async fn installed_service_pickup_without_browser() {
        exercise_package(false, "pickup").await;
    }

    // Optional installed-runtime browser proof. The test publisher key
    // lives only inside this fixture. Resolve the session before each boot.
    async fn start_retained_service(
        runtime: &Path,
        dir: &Path,
        launch: &Path,
        ready: &Path,
        owned: &mut Owned,
    ) {
        let mut command = tokio::process::Command::new(runtime);
        command
            .args(["demo-service"])
            .arg(launch)
            .current_dir(dir)
            .env_clear()
            .stdin(Stdio::null())
            .kill_on_drop(true);
        #[cfg(unix)]
        command.process_group(0);
        let child = command.spawn().unwrap();
        owned.0.push((child.id().unwrap(), child));
        tokio::time::timeout(Duration::from_secs(600), async {
            while !ready.exists() {
                assert!(owned.0.last_mut().unwrap().1.try_wait().unwrap().is_none());
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        })
        .await
        .unwrap();
    }

    async fn retained_case(demo: &Path, id: &str, key: &str, stage: &str) {
        let Some(runtime) = std::env::var_os("FASTGENTIC_RETAINED_RUNTIME") else {
            eprintln!("skipped pending-case browser {stage}: set FASTGENTIC_RETAINED_RUNTIME");
            return;
        };
        let runtime = PathBuf::from(runtime).canonicalize().unwrap();
        let (mut session, dir, tree, install) = select_session(demo, None, Some(id), key).unwrap();
        let scenarios: Value =
            serde_json::from_str(include_str!("../../../scripts/demos/webchat-browser.json"))
                .unwrap();
        let pickup = stage == "pickup";
        let upgrading = matches!(stage, "start" | "resume" | "proofs");
        let sale_upgrade = upgrading && install.manifest.id == "house-buying";
        let service_upgrade = upgrading && install.manifest.id == "house-buying-assisted";
        let invited = stage == "invited";
        if invited {
            assert_eq!(install.manifest.id, "house-buying-assisted");
        }
        let workspace = invited
            || pickup
            || stage == "fresh"
            || sale_upgrade
            || service_upgrade
            || scenarios.get(&install.manifest.id).is_some();
        let models = &install.manifest.models;
        let model_cache = model_collection(demo.parent().unwrap(), models).unwrap();
        let ollama = (!models.is_empty()).then(|| external_ollama().unwrap());
        let inputs = bindings::resolve(
            &install,
            demo,
            &session.installation,
            session.input_generation.as_deref(),
        )
        .unwrap();
        assert_eq!(session.input_generation, inputs.generation);
        let profile = Components::profile_template(&tree.join("files"), &install)
            .await
            .unwrap();
        let migration_pin = crate::operations::sdk_server::migration_pin(&profile).unwrap();
        let leases = demo.parent().unwrap().join(".port-leases");
        private_dir(&leases).unwrap();
        let mut reserved = Vec::new();
        // The installed factory binds listener grants to the original
        // addresses. As in demo run, resume must reclaim those exact ports.
        for service in &install.manifest.services {
            let requested = if matches!(stage, "resume" | "proofs") {
                session.ports[&service.id]
            } else {
                0
            };
            let (listener, lease) = reserve_loopback(&leases, requested).unwrap();
            session
                .ports
                .insert(service.id.clone(), listener.local_addr().unwrap().port());
            reserved.push((listener, lease));
        }
        if !matches!(stage, "resume" | "proofs") {
            atomic(
                &dir.join("session.json"),
                &serde_json::to_vec(&session).unwrap(),
            )
            .unwrap();
        }
        let ports = &session.ports;
        let mut owned = Owned(Vec::new());
        let mut locks = vec![];
        for (service, (listener, lease)) in install.manifest.services.iter().zip(reserved) {
            locks.push(lease);
            let ready = dir.join(format!("{}-{stage}.ready.json", service.id));
            let launch = dir.join(format!("{}-{stage}.json", service.id));
            let (ready, launch) = if workspace && service.frontend {
                let ready = dir.join("website.ready.json");
                if ready.try_exists().unwrap() {
                    fs::remove_file(&ready).unwrap();
                }
                if !invited {
                    private_dir(&ready.with_extension("tabs")).unwrap();
                }
                (ready, dir.join("website-launch.json"))
            } else {
                (ready, launch)
            };
            let config = json!({"schema_version":1,"session":dir,"assets":tree.join("files"),"config":tree.join("files").join(&service.config),"runtime":runtime,"ports":ports,"service":service.id,"ready_file":ready,"models":models,"model_cache":model_cache,"ollama":ollama,"configuration":inputs.config,"migration_pin":migration_pin});
            atomic(&launch, &serde_json::to_vec(&config).unwrap()).unwrap();
            drop(listener);
            start_retained_service(&runtime, &dir, &launch, &ready, &mut owned).await;
        }
        let restart = (pickup || invited || stage == "fresh")
            && profile.pointer("/continuations/activated").is_some();
        assert!(!pickup || restart);
        let client = if sale_upgrade {
            "sdk/tests/house-retained-review.mjs"
        } else if pickup || service_upgrade {
            "sdk/tests/service-pickup.mjs"
        } else {
            "scripts/demos/webchat-browser.mjs"
        };
        let check_handoff = stage == "fresh"
            && ports.contains_key("receiver")
            && std::env::var("FASTGENTIC_TEST_HANDOFF").as_deref() == Ok("1");
        let check_identity = async |phase: &str| {
            let status = tokio::time::timeout(
                Duration::from_secs(320),
                tokio::process::Command::new("node")
                    .arg("sdk/tests/sale-restart.mjs")
                    .arg(&dir)
                    .arg(phase)
                    .kill_on_drop(true)
                    .status(),
            )
            .await
            .unwrap()
            .unwrap();
            assert!(status.success());
        };
        // Restart only the gateway. Keep model processes, ports, private
        // credentials and the signed factory workspace unchanged.
        if restart {
            assert!(install.manifest.services.last().unwrap().frontend);
            let status = tokio::time::timeout(
                Duration::from_secs(600),
                tokio::process::Command::new("node")
                    .arg(client)
                    .arg(&dir)
                    .env("FASTGENTIC_BROWSER_DEMO", &install.manifest.id)
                    .env("FASTGENTIC_ACTIVATION_STAGE", "pause")
                    .kill_on_drop(true)
                    .status(),
            )
            .await
            .unwrap()
            .unwrap();
            assert!(status.success());
        }
        if restart || check_handoff {
            assert!(install.manifest.services.last().unwrap().frontend);
            if check_handoff {
                check_identity("before").await;
            }
            let mut gateway = Owned(vec![owned.0.pop().unwrap()]);
            gateway.stop().await;
            gateway.0.clear();
            let ready = dir.join("website.ready.json");
            if ready.exists() {
                fs::remove_file(&ready).unwrap();
            }
            start_retained_service(
                &runtime,
                &dir,
                &dir.join("website-launch.json"),
                &ready,
                &mut owned,
            )
            .await;
        }
        if check_handoff {
            check_identity("after").await;
        }
        let mut browser = tokio::process::Command::new("node");
        if service_upgrade {
            browser.env(
                "FASTGENTIC_ACTIVATION_STAGE",
                if stage == "start" { "pause" } else { "resume" },
            );
        } else if restart {
            browser.env("FASTGENTIC_ACTIVATION_STAGE", "resume");
        }
        if stage == "proofs" {
            assert!(sale_upgrade);
            browser.env("FASTGENTIC_VERIFY_RETAINED_PROOFS", "1");
        }
        if workspace {
            browser
                .arg(client)
                .arg(&dir)
                .env("FASTGENTIC_BROWSER_DEMO", &install.manifest.id)
                .env(
                    "FASTGENTIC_BEFORE_RESTART",
                    if stage == "start" { "1" } else { "0" },
                );
        } else {
            browser
                .arg("sdk/tests/retained-session.mjs")
                .arg(&dir)
                .arg(ports["website"].to_string())
                .arg(stage);
        }
        let status = tokio::time::timeout(
            Duration::from_secs(600),
            browser.kill_on_drop(true).status(),
        )
        .await
        .unwrap()
        .unwrap();
        owned.stop().await;
        owned.0.clear();
        assert!(status.success());
        #[cfg(unix)]
        if (sale_upgrade || service_upgrade)
            && (stage == "start"
                || (sale_upgrade
                    && stage == "resume"
                    && std::env::var("FASTGENTIC_TEST_SIGNED_UPGRADE").as_deref() == Ok("1")))
            && std::env::var_os("FASTGENTIC_TEST_SALE_REIMPORT").is_some()
        {
            reimport_test_sale(&dir.join("workspace/project/sql"));
        }
        if workspace && matches!(stage, "start" | "resume") {
            // The browser checks continuity against its checkpoint. Also
            // verify that those executions ran the selected signed root.
            let source = digest(tree.join("files/application.wasm")).unwrap();
            let expected = if service_upgrade {
                // Worker applications bind private endpoints during enrollment.
                // Verify the recipe, source, composition and actual session bytes.
                let work = dir.join("workspace");
                let factory: Value =
                    serde_json::from_slice(&fs::read(work.join("factory.json")).unwrap()).unwrap();
                assert_eq!(
                    factory["recipe_sha256"],
                    digest(tree.join("files/factory.json")).unwrap()
                );
                let matches: Vec<_> = factory["compositions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|entry| entry["source_component_sha256"] == source)
                    .collect();
                assert_eq!(matches.len(), 1);
                let output = format!("project/wasm/{source}.wasm");
                assert_eq!(matches[0]["outputs"], json!([output]));
                let installed = digest(work.join(output)).unwrap();
                assert_eq!(matches[0]["application_sha256"], installed);
                eprintln!("Verified worker binding {source} -> {installed}");
                installed
            } else {
                source
            };
            let pins: Vec<(String, String, String)> =
                serde_json::from_slice(&fs::read(dir.join("browser-checkpoint.json")).unwrap())
                    .unwrap();
            assert!(!pins.is_empty());
            for (_, _, actual) in &pins {
                assert_eq!(actual, &expected, "wrong application on {stage}");
            }
            eprintln!(
                "Verified {} execution pins against {expected} on {stage}",
                pins.len()
            );
        }
    }

    // Only called on stopped, disposable signed-package test installations.
    // A logical copy preserves implicit row IDs and creates triggers after
    // the inserts, so old effects are not reissued on import.
    #[cfg(unix)]
    fn reimport_test_sale(work: &Path) {
        use rusqlite::Connection;
        use std::os::unix::fs::MetadataExt;
        let original = work.join("business.sqlite");
        let staging = tempfile::tempdir_in(work).unwrap();
        let replacement = staging.path().join("import.sqlite");
        let backup = staging.path().join("previous.sqlite");
        let dump = |path: &Path| {
            let out = std::process::Command::new("sqlite3")
                .args(["-init", "/dev/null", "-batch", "-bail", "-readonly"])
                .arg(path)
                .arg(".dump --preserve-rowids --nosys")
                .output()
                .unwrap();
            assert!(out.status.success());
            let sql = String::from_utf8(out.stdout).unwrap();
            assert!(sql.trim_end().ends_with("COMMIT;"));
            sql
        };
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
        let source = Connection::open_with_flags(&original, flags).unwrap();
        let version: i64 = source
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        let app: i64 = source
            .pragma_query_value(None, "application_id", |row| row.get(0))
            .unwrap();
        // AUTOINCREMENT populates sqlite_sequence on insert. Restore
        // the historical high-water marks only after the rows are loaded.
        let sequences = |conn: &Connection| {
            conn.prepare("SELECT rowid,name,seq FROM sqlite_sequence ORDER BY rowid")
                .unwrap()
                .query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap()
        };
        let counters = sequences(&source);
        drop(source);
        let prior = digest(&original).unwrap();
        let sql = dump(&original);
        let db = Connection::open(&replacement).unwrap();
        db.execute_batch(&sql).unwrap();
        db.execute("DELETE FROM sqlite_sequence", []).unwrap();
        for (id, name, seq) in &counters {
            db.execute(
                "INSERT INTO sqlite_sequence(rowid,name,seq) VALUES(?1,?2,?3)",
                (id, name, seq),
            )
            .unwrap();
        }
        assert_eq!(sequences(&db), counters);
        db.pragma_update(None, "user_version", version).unwrap();
        db.pragma_update(None, "application_id", app).unwrap();
        let integrity: String = db
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
        assert!(
            !db.prepare("PRAGMA foreign_key_check")
                .unwrap()
                .exists([])
                .unwrap()
        );
        drop(db);
        assert!(dump(&replacement) == sql, "logical import mismatch");
        for suffix in ["-wal", "-shm", "-journal"] {
            assert!(!work.join(format!("business.sqlite{suffix}")).exists());
        }
        assert_eq!(prior, digest(&original).unwrap());
        let metadata = original.metadata().unwrap();
        fs::set_permissions(&replacement, metadata.permissions()).unwrap();
        fs::hard_link(&original, &backup).unwrap();
        fs::rename(&replacement, &original).unwrap();
        assert_ne!(metadata.ino(), original.metadata().unwrap().ino());
        assert_eq!(digest(&backup).unwrap(), prior);
        assert!(dump(&original) == sql, "cutover mismatch");
        // Roll back once before allowing the next process to write.
        fs::hard_link(&original, &replacement).unwrap();
        fs::rename(&backup, &original).unwrap();
        assert_eq!(digest(&original).unwrap(), prior);
        fs::hard_link(&original, &backup).unwrap();
        fs::rename(&replacement, &original).unwrap();
        assert!(dump(&original) == sql, "second cutover mismatch");
        // The surrounding test workspace owns cleanup after both resumes.
        let _retained = staging.keep();
        eprintln!("Reimported stopped synthetic sale with row IDs and verified rollback source");
    }

    // Exercise discovery before activation, using the same authenticated
    // publication over the filesystem and the GitHub protocol fixture.
    async fn preflight_package(
        source: &str,
        transport: &SnapshotTransport<'_>,
        settings: Option<PathBuf>,
    ) -> Value {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("uninstalled");
        let mut options = settings::Options {
            describe: true,
            non_interactive: true,
            ..Default::default()
        };
        let description = prepare_using(&root, source, false, LIMIT, transport, &options)
            .await
            .unwrap();
        let template = scratch.path().join("template.json");
        options.describe = false;
        options.write_template = Some(template.clone());
        prepare_using(&root, source, false, LIMIT, transport, &options)
            .await
            .unwrap();
        let blank: Value = serde_json::from_slice(&fs::read(&template).unwrap()).unwrap();
        let requirements: Requirements =
            serde_json::from_value(description["requirements"].clone()).unwrap();
        assert_eq!(blank, requirements.template());
        assert!(
            blank["secrets"]
                .as_object()
                .unwrap()
                .values()
                .all(Value::is_null)
        );
        assert!(!root.exists());
        options.write_template = None;
        options.validate_only = true;
        options.settings = Some(settings.unwrap_or(template));
        let valid = prepare_using(&root, source, false, LIMIT, transport, &options)
            .await
            .unwrap();
        assert_eq!(valid["valid"], true);
        assert_eq!(valid["demo"], description["application"]);
        assert!(!root.exists());
        let mut invalid = tempfile::NamedTempFile::new_in(scratch.path()).unwrap();
        serde_json::to_writer(&mut invalid, &json!({"config":{"!undeclared":true}})).unwrap();
        options.settings = Some(invalid.path().into());
        let error = prepare_using(&root, source, false, LIMIT, transport, &options)
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains("unknown deployment key"),
            "{error}"
        );
        assert!(!root.exists());
        description
    }

    async fn exercise_package(upgrade: bool, journey: &str) {
        fn collect(root: &Path, dir: &Path, out: &mut Vec<Artifact>) {
            for item in fs::read_dir(dir).unwrap() {
                let file = item.unwrap().path();
                let meta = file.symlink_metadata().unwrap();
                if meta.is_dir() {
                    collect(root, &file, out);
                    continue;
                }
                assert!(meta.is_file());
                out.push(Artifact {
                    path: file
                        .strip_prefix(root)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .replace('\\', "/"),
                    sha256: digest(&file).unwrap(),
                    bytes: meta.len(),
                    executable: false,
                    transport: None,
                });
            }
        }
        fn stage(package: &Path, mirror: &Path) -> Vec<Artifact> {
            let mut artifacts = Vec::new();
            collect(package, package, &mut artifacts);
            artifacts.sort_by(|a, b| a.path.cmp(&b.path));
            for a in &artifacts {
                let dest = mirror.join(&a.path);
                fs::create_dir_all(dest.parent().unwrap()).unwrap();
                fs::copy(package.join(&a.path), dest).unwrap();
            }
            artifacts
        }
        let package = PathBuf::from(std::env::var_os("FASTGENTIC_PACKAGE").unwrap());
        let raw = fs::read(std::env::var_os("FASTGENTIC_DESCRIPTOR").unwrap()).unwrap();
        let d = descriptor(&raw).unwrap().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let mirror = temp.path().join("mirror");
        let artifacts = stage(&package, &mirror);
        let publication = Publication {
            schema_version: 1,
            repository: "other/publisher".into(),
            commit: "d".repeat(40),
            manifest_path: "demo.json".into(),
            manifest_sha256: hash(&raw),
            platform: "portable".into(),
            sequence: 1,
            expires_unix: now().unwrap() + 3600,
            artifacts,
            provenance: None,
            source_inputs_sha256: "e".repeat(64),
        };
        let (key, envelope) = test_signature(&publication);
        let file = mirror.join("demo.json");
        fs::write(&file, raw).unwrap();
        fs::write(
            mirror.join("demo.json.publication.json"),
            serde_json::to_vec(&envelope).unwrap(),
        )
        .unwrap();
        let transport = SnapshotTransport {
            interactive: false,
            client: client().unwrap(),
            api: "",
            raw: "",
            key: &key,
        };
        // Copy only selected local model objects. The normal installer rechecks
        // their sizes and digests before making them available to a service.
        fn seed_objects(root: &Path) {
            if let Some(source) = std::env::var_os("FASTGENTIC_TEST_OBJECTS") {
                let objects = root.join("objects");
                private_dir(&objects).unwrap();
                for entry in fs::read_dir(source).unwrap() {
                    let entry = entry.unwrap();
                    let name = entry.file_name();
                    assert!(name.to_str().is_some_and(|n| n.len() == 64 && pin(n)));
                    assert!(entry.file_type().unwrap().is_file());
                    fs::copy(entry.path(), objects.join(name)).unwrap();
                }
            }
        }
        let root = temp.path().canonicalize().unwrap().join("demos");
        private_dir(&root).unwrap();
        seed_objects(&root);
        let mut opts = settings::Options::default();
        if let Some(settings) = std::env::var_os("FASTGENTIC_TEST_SETTINGS") {
            opts.settings = Some(settings.into());
        }
        let result = prepare_using(
            &root,
            file.to_str().unwrap(),
            true,
            LIMIT,
            &transport,
            &opts,
        )
        .await
        .unwrap();
        let version = result["version"].as_str().unwrap();
        let demo = root.join(d.id);
        let tree = demo.join("versions").join(version);
        let install: Installation =
            serde_json::from_slice(&fs::read(tree.join("installation.json")).unwrap()).unwrap();
        validate_tree_with(&tree, &install, &key).unwrap();
        let inputs = bindings::resolve(&install, &demo, version, None).unwrap();
        assert_eq!(
            inputs.route.is_some(),
            install.manifest.setup.is_some()
                && inputs.config.get("inference").and_then(Value::as_str) != Some("ollama")
        );
        if inputs.route.is_some() {
            let mut local = tempfile::NamedTempFile::new().unwrap();
            serde_json::to_writer(&mut local, &json!({"config":{"inference":"ollama"}})).unwrap();
            let settings = settings::Options {
                settings: Some(local.path().into()),
                non_interactive: true,
                ..Default::default()
            };
            let failure = prepare_using(
                &root,
                file.to_str().unwrap(),
                false,
                LIMIT,
                &transport,
                &settings,
            )
            .await
            .unwrap_err();
            assert!(
                failure.to_string().contains("consent requires --yes")
                    || ["CI", "GITHUB_ACTIONS"]
                        .iter()
                        .any(|key| std::env::var_os(key).is_some())
                        && failure
                            .to_string()
                            .contains("local inference cannot run in CI")
            );
            assert_eq!(
                inputs.generation,
                bindings::resolve(&install, &demo, version, None)
                    .unwrap()
                    .generation
            );
        }
        eprintln!(
            "{} verified {} files",
            install.manifest.id,
            publication.artifacts.len()
        );
        if !upgrade {
            if journey == "pickup" || std::env::var_os("FASTGENTIC_LOCAL_BROWSER").is_some() {
                assert!(std::env::var_os("FASTGENTIC_RETAINED_RUNTIME").is_some());
                assert!(inputs.route.is_none());
                let (mut session, dir, _, _) = select_session(&demo, None, None, &key).unwrap();
                session.input_generation = inputs.generation.clone();
                atomic(
                    &dir.join("session.json"),
                    &serde_json::to_vec(&session).unwrap(),
                )
                .unwrap();
                retained_case(&demo, &session.id, &key, journey).await;
            }
            // Exercise the actual portable package with an independent test publisher.
            // A loopback GitHub protocol fixture cannot attest to hosted publication.
            let (url, requests, server) =
                snapshot_protocol_tests::serve_mirror(&mirror, &publication, &envelope).await;
            let remote = SnapshotTransport {
                interactive: false,
                client: reqwest::Client::builder().no_proxy().build().unwrap(),
                api: &url,
                raw: &url,
                key: &key,
            };
            let source = "github:other/publisher@published:demo.json";
            let local_description =
                preflight_package(file.to_str().unwrap(), &transport, opts.settings.clone()).await;
            let remote_description =
                preflight_package(source, &remote, opts.settings.clone()).await;
            assert_eq!(local_description, remote_description);
            let clean = temp.path().join("remote");
            private_dir(&clean).unwrap();
            seed_objects(&clean);
            let published = prepare_using(
                &clean,
                "github:other/publisher@published:demo.json",
                true,
                LIMIT,
                &remote,
                &opts,
            )
            .await
            .unwrap();
            assert_eq!(published["version"], version);
            assert_eq!(published["commit"], result["commit"]);
            let compare_installation = || {
                let remote_demo = clean.join(&install.manifest.id);
                let remote_tree = remote_demo.join("versions").join(version);
                let copy: Installation = serde_json::from_slice(
                    &fs::read(remote_tree.join("installation.json")).unwrap(),
                )
                .unwrap();
                validate_tree_with(&remote_tree, &copy, &key).unwrap();
                assert_eq!(copy.manifest_sha256, install.manifest_sha256);
                assert_eq!(copy.cli_sha256, install.cli_sha256);
                assert_eq!(copy.envelope.metadata, install.envelope.metadata);
                assert_eq!(copy.envelope.signature, install.envelope.signature);
                assert_eq!(
                    digest(remote_tree.join("files/application.wasm")).unwrap(),
                    digest(tree.join("files/application.wasm")).unwrap()
                );
                let cached = bindings::resolve(&copy, &remote_demo, version, None).unwrap();
                assert!(inputs.config == cached.config, "resolved settings changed");
                assert_eq!(inputs.route.is_some(), cached.route.is_some());
            };
            compare_installation();
            server.abort();
            let _ = server.await;
            let before = requests.lock().unwrap().len();
            assert!(before > 0);
            let id = &install.manifest.id;
            let cache = format!("cache:{id}@{version}");
            let offline = prepare_using(&clean, &cache, true, LIMIT, &remote, &opts)
                .await
                .unwrap();
            assert_eq!(offline["cache"], "verified");
            assert_eq!(offline["version"], version);
            assert_eq!(offline["commit"], result["commit"]);
            assert_eq!(requests.lock().unwrap().len(), before);
            compare_installation();
            eprintln!("{id} local, loopback publication and offline cache matched");
            return;
        }

        // Use the same session selector as demo run with an isolated fixture root.
        let retain = |expected: &str| {
            let (mut session, dir, _, selected) = select_session(&demo, None, None, &key).unwrap();
            assert_eq!(session.installation, expected);
            session.input_generation = bindings::resolve(&selected, &demo, expected, None)
                .unwrap()
                .generation;
            atomic(
                &dir.join("session.json"),
                &serde_json::to_vec(&session).unwrap(),
            )
            .unwrap();
            session
        };
        let resume = |session: &Session, expected: &str| {
            let (record, _, selected_tree, selected) =
                select_session(&demo, None, Some(&session.id), &key).unwrap();
            assert_eq!(record.installation, session.installation);
            assert_eq!(record.commit, session.commit);
            let bindings = bindings::resolve(
                &selected,
                &demo,
                &record.installation,
                record.input_generation.as_deref(),
            )
            .unwrap();
            assert_eq!(bindings.generation, session.input_generation);
            assert_eq!(
                digest(selected_tree.join("files").join(&d.application.source)).unwrap(),
                expected
            );
        };
        let first_session = retain(version);
        retained_case(&demo, &first_session.id, &key, "start").await;
        let original = digest(mirror.join(&d.application.source)).unwrap();
        let next_mirror = temp.path().join("next");
        let next_file = next_mirror.join("demo.json");
        let mut next = publication;
        next.sequence = 2;
        next.commit = "e".repeat(40);
        let replacement = PathBuf::from(std::env::var_os("FASTGENTIC_NEXT_PACKAGE").unwrap());
        next.artifacts = stage(&replacement, &next_mirror);
        // A historical launch contract can change between signed packages.
        // Bind each descriptor independently while retaining the same demo
        // and application path for the session pin checks above.
        let next_raw = fs::read(
            std::env::var_os("FASTGENTIC_NEXT_DESCRIPTOR")
                .map(PathBuf::from)
                .unwrap_or_else(|| file.clone()),
        )
        .unwrap();
        let revised_descriptor = descriptor(&next_raw).unwrap().unwrap();
        assert_eq!(revised_descriptor.id, install.manifest.id);
        assert_eq!(revised_descriptor.application.source, d.application.source);
        next.manifest_sha256 = hash(&next_raw);
        fs::write(&next_file, next_raw).unwrap();
        let revised = digest(next_mirror.join(&d.application.source)).unwrap();
        assert_ne!(
            original, revised,
            "the two signed packages must contain distinct application WASMs"
        );
        eprintln!("application upgrade {original} -> {revised}");
        let (_, updated) = test_signature(&next);
        let next_version = hash(updated.metadata.as_bytes());
        let packet = next_mirror.join("demo.json.publication.json");
        fs::write(&packet, serde_json::to_vec(&updated).unwrap()).unwrap();
        let barrier = std::sync::Barrier::new(2);
        let prepare = || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            barrier.wait();
            runtime
                .block_on(prepare_using(
                    &root,
                    next_file.to_str().unwrap(),
                    true,
                    LIMIT,
                    &transport,
                    &opts,
                ))
                .map_err(|error| error.to_string())
        };
        let results = std::thread::scope(|scope| {
            let left = scope.spawn(prepare);
            let right = scope.spawn(prepare);
            [left.join().unwrap(), right.join().unwrap()]
        });
        assert!(results.iter().any(|result| result.is_ok()), "{results:?}");
        for result in results {
            match result {
                Ok(receipt) => assert_eq!(receipt["version"], next_version),
                Err(error) => assert!(error.contains("another prepare is active"), "{error}"),
            }
        }
        let pointer = demo.join("active");
        assert_eq!(fs::read_to_string(&pointer).unwrap(), next_version);
        let new_tree = demo.join("versions").join(&next_version);
        let upgraded: Installation =
            serde_json::from_slice(&fs::read(new_tree.join("installation.json")).unwrap()).unwrap();
        validate_tree_with(&new_tree, &upgraded, &key).unwrap();
        assert_eq!(install.cli_sha256, upgraded.cli_sha256);
        // Leave real work pending on both sides of the activation boundary.
        // Reopening metadata alone would miss a gateway loading the active
        // release instead of the one pinned by the newer session.
        let second_session = retain(&next_version);
        assert_ne!(first_session.id, second_session.id);
        retained_case(&demo, &second_session.id, &key, "start").await;
        retained_case(&demo, &first_session.id, &key, "resume").await;
        resume(&first_session, &original);
        assert!(select_session(&demo, Some(&next_version), Some(&first_session.id), &key).is_err());
        let denied = prepare_using(
            &root,
            file.to_str().unwrap(),
            true,
            LIMIT,
            &transport,
            &opts,
        )
        .await
        .unwrap_err();
        assert!(
            denied.to_string().contains("signed publication rollback"),
            "{denied}"
        );
        assert_eq!(fs::read_to_string(&pointer).unwrap(), next_version);
        let pinned = format!("cache:{}@{version}", install.manifest.id);
        let restored = prepare_using(&root, &pinned, true, LIMIT, &transport, &opts)
            .await
            .unwrap();
        assert_eq!(restored["cache"], "verified");
        assert_eq!(fs::read_to_string(&pointer).unwrap(), version);
        assert_eq!(fs::read_to_string(demo.join("sequence")).unwrap(), "2");
        retained_case(&demo, &second_session.id, &key, "resume").await;
        if std::env::var("FASTGENTIC_TEST_SIGNED_UPGRADE").as_deref() == Ok("1") {
            assert_eq!(install.manifest.id, "house-buying");
            for sale in [&first_session, &second_session] {
                retained_case(&demo, &sale.id, &key, "proofs").await;
            }
        }
        assert_eq!(fs::read_to_string(&pointer).unwrap(), version);
        resume(&second_session, &revised);
        resume(&first_session, &original);
    }

    #[tokio::test]
    #[ignore = "requires a built fastgentic-compiler, P3_DEV_ROOT and FASTGENTIC_TEST_REGISTRY"]
    async fn signed_wasm_prepares_from_mirror() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path();
        let root = base.join("installs");
        let spec = json!({"schema_version":1,"id":"onboarding","version":"1.0.0","description":"test","platforms":["portable"],"publication":"demo-publications","models":[],"requires":["record-migrations"],"services":[{"id":"factory","kind":"installed","artifact":"fastgentic","config":"factory.json","depends_on":[],"readiness_seconds":60,"frontend":false},{"id":"website","kind":"installed","artifact":"fastgentic","config":"service.json","depends_on":["factory"],"readiness_seconds":60,"frontend":true}]});
        let launch: Manifest = serde_json::from_value(spec.clone()).unwrap();
        let mut input: Value = serde_json::from_slice(include_bytes!(
            "../../../examples/onboarding/application.json"
        ))
        .unwrap();
        async fn compile_fixture(base: &Path, name: &str, input: &Value) -> Vec<u8> {
            let source = base.join(format!("{name}.json"));
            fs::write(&source, input.to_string()).unwrap();
            let build = base.join(name);
            assert!(
                Command::new("target/debug/fastgentic-compiler")
                    .arg("build")
                    .arg(source)
                    .arg(std::env::var_os("FASTGENTIC_TEST_REGISTRY").unwrap())
                    .arg(&build)
                    .status()
                    .await
                    .unwrap()
                    .success()
            );
            fs::read(build.join("application.wasm")).unwrap()
        }
        input["deployment"] = json!({"schema_version":2,"requirements":{"config":{"hosted":{"type":"boolean","required":true}}}});
        let child = compile_fixture(base, "provider", &input).await;
        input["deployment"] = json!({"schema_version":2,"launch":spec,"scope":{"tenant":"example","application":"onboarding","project":"test","environment":"local"},"dependencies":[{"source":"./child.wasm","sha256":hash(&child)}],"requirements":{"secrets":{"key":{"required_when":{"hosted":true}}}}});
        let migrations = json!([{"namespace":"items","history":[{"version":1,"entities":{"item":{"fields":{"name":"text"}}}}],"operation":{"op":"migrate","dry_run":false}}]);
        input["deployment"]["record_migrations"] = migrations.clone();
        let template = serde_json::to_vec(&json!({"record_migrations":migrations})).unwrap();
        let wasm = compile_fixture(base, "build", &input).await;
        let descriptor=json!({"schema_version":2,"id":"onboarding","version":"1.0.0","launch_sha256":hash(&serde_json::to_vec(&launch).unwrap()),"application":{"source":"./application.wasm","sha256":hash(&wasm)}}).to_string();
        let path = base.join("demo.json");
        fs::write(&path, &descriptor).unwrap();
        let artifacts = [
            ("application.wasm", wasm.as_slice()),
            ("child.wasm", child.as_slice()),
            ("service.json", br#"{"kind":"workspace-http","profile":"workspace"}"#.as_slice()),
            ("factory.json", br#"{"kind":"workspace-factory","recipe":"recipe.json"}"#.as_slice()),
            ("recipe.json", br#"{"schema_version":1,"validity_seconds":3600,"keys":[],"secrets":[],"signatures":[],"files":[{"path":"workspace/profile.json","format":"json","source":"template.json"}]}"#.as_slice()),
            ("template.json", template.as_slice()),
        ]
        .into_iter()
        .map(|(path, data)| {
            fs::write(base.join(path), data).unwrap();
            Artifact {
                path: path.into(),
                bytes: data.len() as u64,
                sha256: hash(data),
                executable: false,
                transport: None,
            }
        })
        .collect();
        let publication = Publication {
            schema_version: 1,
            repository: "test/example".into(),
            commit: "b".repeat(40),
            manifest_path: "demo.json".into(),
            manifest_sha256: hash(descriptor.as_bytes()),
            platform: "portable".into(),
            sequence: 1,
            expires_unix: now().unwrap() + 3600,
            artifacts,
            provenance: None,
            source_inputs_sha256: "c".repeat(64),
        };
        let (key, envelope) = test_signature(&publication);
        fs::write(
            base.join("demo.json.publication.json"),
            serde_json::to_vec(&envelope).unwrap(),
        )
        .unwrap();
        let transport = SnapshotTransport {
            interactive: false,
            client: client().unwrap(),
            api: "",
            raw: "",
            key: &key,
        };
        let file = path.to_str().unwrap();
        let report = prepare_using(
            &root,
            file,
            true,
            LIMIT,
            &transport,
            &settings::Options {
                describe: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(report["components"]["root"], hash(&wasm));
        assert_eq!(
            report["components"]["input_owners"],
            json!({"config.hosted":hash(&child),"secrets.key":hash(&wasm)})
        );
        assert_eq!(report["components"]["record_migrations"], migrations);
        assert_eq!(
            report["components"]["dependencies"][hash(&wasm)],
            json!([hash(&child)])
        );
        assert_eq!(report["requirements"]["config"]["hosted"]["required"], true);
        assert!(!root.exists());
        let settings = base.join("input.json");
        let mut opts = settings::Options {
            write_template: Some(settings.clone()),
            ..Default::default()
        };
        prepare_using(&root, file, true, LIMIT, &transport, &opts)
            .await
            .unwrap();
        assert!(!root.exists());
        let mut v: Value = serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
        assert!(v["secrets"]["key"].is_null());
        opts.settings = opts.write_template.take();
        opts.validate_only = true;
        v["config"]["hosted"] = json!(true);
        fs::write(&settings, v.to_string()).unwrap();
        assert!(
            prepare_using(&root, file, true, LIMIT, &transport, &opts)
                .await
                .unwrap_err()
                .to_string()
                .contains("missing secrets.key")
        );
        v["secrets"]["key"] = json!("private-test-value");
        fs::write(&settings, v.to_string()).unwrap();
        prepare_using(&root, file, true, LIMIT, &transport, &opts)
            .await
            .unwrap();
        assert!(!root.exists());
        fs::write(base.join("template.json"), b"[]").unwrap();
        let error = prepare_using(&root, file, true, LIMIT, &transport, &opts)
            .await
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("invalid authenticated workspace input")
        );
        assert!(!root.exists());
        fs::write(base.join("template.json"), &template).unwrap();
        opts.validate_only = false;
        private_dir(&root).unwrap();
        let installed = prepare_using(&root, file, true, LIMIT, &transport, &opts)
            .await
            .unwrap();
        assert!(!installed.to_string().contains("private-test-value"));
        let (url, requests, server) =
            snapshot_protocol_tests::serve_mirror(base, &publication, &envelope).await;
        let remote = SnapshotTransport {
            interactive: false,
            client: reqwest::Client::builder().no_proxy().build().unwrap(),
            api: &url,
            raw: &url,
            key: &key,
        };
        let clean = base.join("remote");
        opts.validate_only = true;
        let verified = prepare_using(
            &clean,
            "github:test/example@published:demo.json",
            true,
            LIMIT,
            &remote,
            &opts,
        )
        .await
        .unwrap();
        assert_eq!(verified["valid"], true);
        assert!(!clean.exists());
        assert!(
            requests
                .lock()
                .unwrap()
                .iter()
                .any(|url| url.ends_with(&hash(&template)))
        );
        requests.lock().unwrap().clear();
        opts.validate_only = false;
        private_dir(&clean).unwrap();
        let remote_install = prepare_using(
            &clean,
            "github:test/example@published:demo.json",
            true,
            LIMIT,
            &remote,
            &opts,
        )
        .await
        .unwrap();
        assert_eq!(installed["version"], remote_install["version"]);
        assert_eq!(installed["commit"], remote_install["commit"]);
        for a in &publication.artifacts {
            assert_eq!(
                requests
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|url| url.ends_with(&a.sha256))
                    .count(),
                1
            );
        }
        server.abort();
        let active = root.join("onboarding/active");
        let version = fs::read_to_string(&active).unwrap();
        let offline = prepare_using(
            &root,
            &format!("cache:onboarding@{version}"),
            true,
            LIMIT,
            &remote,
            &opts,
        )
        .await
        .unwrap();
        assert_eq!(offline["cache"], "verified");
        assert_eq!(offline["version"], version);
        let record = fs::read_to_string(
            root.join("onboarding/versions")
                .join(&version)
                .join("installation.json"),
        )
        .unwrap();
        assert!(!record.contains("private-test-value"));
        let install: Installation = serde_json::from_str(&record).unwrap();
        let demo = root.join("onboarding");
        let inputs = bindings::resolve(&install, &demo, &version, None).unwrap();
        assert_eq!(inputs.config.get("hosted"), Some(&Value::Bool(true)));
        let generation = inputs.generation.unwrap();
        let project = demo.join("inputs").join(format!("{version}.{generation}"));
        let scope = Scope {
            application: "onboarding".into(),
            tenant: "example".into(),
            project: "test".into(),
            environment: "local".into(),
        };
        let reference_opts = settings::Options {
            secret_project: Some(project.clone()),
            ..Default::default()
        };
        let a: settings::Answers =
            serde_json::from_value(json!({"secrets":{"key":{"ref":"key"}}})).unwrap();
        let refs = a.check_references(&reference_opts, Some(&scope)).unwrap();
        a.persist(&demo, &version, Some(&scope), &refs).unwrap();
        let newer = bindings::resolve(&install, &demo, &version, None).unwrap();
        assert_ne!(newer.generation.as_deref(), Some(generation.as_str()));
        assert_eq!(
            bindings::resolve(&install, &demo, &version, Some(&generation))
                .unwrap()
                .config,
            inputs.config
        );
        let grant = fastgentic_provider_contracts::value_secrets::AdminGrant {
            actor: "local-operator".into(),
            scope: scope.clone(),
            names: ["key".into()].into(),
            operations: [fastgentic_provider_contracts::value_secrets::AdminOperation::Remove]
                .into(),
        };
        fastgentic_local_values::LocalSecrets::open_development(&project, scope)
            .unwrap()
            .mutate(
                &grant,
                "local-operator",
                "key",
                fastgentic_provider_contracts::value_secrets::AdminOperation::Remove,
                Some(1),
                None,
            )
            .unwrap();
        assert!(bindings::resolve(&install, &demo, &version, None).is_err());
        assert!(bindings::resolve(&install, &demo, &version, Some(&generation)).is_err());
        fs::write(base.join("application.wasm"), b"tampered").unwrap();
        assert!(
            prepare_using(&root, file, true, LIMIT, &transport, &opts)
                .await
                .is_err()
        );
        assert_eq!(fs::read_to_string(active).unwrap(), version);
    }
}
