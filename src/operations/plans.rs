//! Local record templates. Only release-supplied plans can initialize a fresh store.
//! Setup grants are distinct from application grants and never reach the service.
use super::*;
use fastgentic_host::{HostOperation, ResidentHost};

fn grant(plan: &Value, field: &str) -> Result<String> {
    let hash = string(plan, field)?;
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err("invalid record plan digest".into());
    }
    Ok(format!("sql:plan:{hash}"))
}

fn runtime_plans(plan: &Value, app: &Value) -> Result<Vec<(String, String)>> {
    let name = id(string(plan, "capability")?)?;
    let mut result = vec![(name.to_owned(), grant(plan, "digest")?)];
    let schema = &app["capabilities"][name]["config"];
    if let Some(extra) = plan.get("additional") {
        for (key, hash) in extra.as_object().ok_or("invalid additional plans")? {
            let cfg = &app["capabilities"][id(key)?]["config"];
            if key == name
                || cfg["history"] != schema["history"]
                || cfg["namespace"] != schema["namespace"]
            {
                return Err("incompatible additional plan".into());
            }
            result.push((key.clone(), grant(&json!({"digest":hash}), "digest")?));
        }
    }
    Ok(result)
}

fn contracts(plan: &Value, app: &Value) -> Result<Value> {
    let mut expected = seed::contract(app, string(plan, "capability")?)?;
    for (name, _) in runtime_plans(plan, app)?.into_iter().skip(1) {
        expected["additional"][&name] = seed::contract(app, &name)?;
    }
    Ok(expected)
}

pub(super) fn configure(
    lib: &Path,
    root: &Path,
    template: &str,
    app: &Value,
    plan: &Value,
    config: &mut Value,
    scopes: &mut Vec<String>,
) -> Result<()> {
    let mut grants = vec!["invoke:sql".to_owned(), "fs:sql".to_owned()];
    let mut invokes = Vec::new();
    for (name, runtime) in runtime_plans(plan, app)? {
        let name = name.as_str();
        let record = &app["capabilities"][name];

        let invoke = format!("invoke:{name}");
        if record["kind"] != "fastgentic.sor@1"
            || record["permissions"] != json!(["invoke:sql", "fs:sql", runtime])
            || !matches!(
                record["config"]["operation"]["op"].as_str(),
                Some("transition" | "transaction" | "get" | "list")
            )
            || grant(plan, "migration")? == runtime
            || (plan.get("seed").is_some() && grant(plan, "seed")? == runtime)
            || !config["public"]
                .as_object()
                .ok_or("missing routes")?
                .values()
                .any(|route| {
                    route == name
                        || route.as_str().is_some_and(|r| {
                            app["capabilities"][r]["permissions"]
                                .as_array()
                                .is_some_and(|p| p.contains(&json!(invoke)))
                        })
                })
        {
            return Err("invalid template record dependency".into());
        }
        grants.push(runtime);
        invokes.push(invoke);
    }
    let registry = root.join(".fastgentic/registry");
    if registry.exists() {
        return Err("ambiguous template registry".into());
    }
    copy_tree(&lib.join("registry"), &registry)?;
    for kind in ["flow", "sor"] {
        let file = registry.join(format!("{kind}.extension.json"));
        let mut ext = read(&file)?;
        if ext["id"] != format!("fastgentic.{kind}@1") {
            return Err("invalid installed extension".into());
        }
        ext["permissions"] = json!(grants);
        if kind == "flow" {
            ext["permissions"]
                .as_array_mut()
                .unwrap()
                .extend(invokes.iter().map(|v| json!(v)));
        }
        write(file, &ext)?;
    }
    for invoke in invokes {
        if !scopes.contains(&invoke) {
            scopes.push(invoke)
        }
    }
    scopes.extend(grants);
    config["registry"] = json!(".fastgentic/registry");
    config["record_template"] = json!(template);
    config["local_record_contract"] = contracts(plan, app)?;
    Ok(())
}

pub(super) async fn mount(
    lib: &Path,
    cfg: &Value,
    infra: &Path,
    state: &Path,
    folder: &Path,
) -> Result<Value> {
    let name = id(string(cfg, "record_template")?)?;
    let template = lib.join("examples").join(name);
    let desc = read(template.join("example.json"))?;
    let plan = &desc["local_plan"];
    let app = read(template.join("application.json"))?;
    let cap = id(string(plan, "capability")?)?;
    let expected = contracts(plan, &app)?;
    if cfg["local_record_contract"] != expected
        || cfg.get("local_sql_statements").is_some()
        || cfg.get("signing").is_some()
    {
        return Err("incompatible local record template".into());
    }
    // The host locks each writable mount, including its descendants.
    let mut leaf = state.file_name().ok_or("invalid state path")?.to_owned();
    leaf.push("-records");
    let data = state.with_file_name(leaf);
    let marker = state.join("records.initialized");
    let initialized = match marker.symlink_metadata() {
        Ok(meta) if meta.is_file() && read(&marker)? == expected => true,
        Ok(_) => return Err("record marker does not match template".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if state.join("executions.sqlite").try_exists()? {
                return Err("restore missing record marker before restarting".into());
            }
            false
        }
        Err(e) => return Err(e.into()),
    };
    if !data.try_exists()? {
        if initialized {
            return Err("restore missing record store before restarting".into());
        }
        let staging = tempfile::tempdir_in(state)?;
        let dir = staging.path().canonicalize()?;
        let mut setup = vec!["fs:sql".to_owned(), grant(plan, "migration")?];
        let mut steps = vec![(json!({"op":"migrate","dry_run":false}), json!({}))];
        if plan.get("seed").is_some() {
            setup.push(grant(plan, "seed")?);
            steps.push((
                json!({"op":"transaction","changes":plan["changes"]}),
                plan["arguments"].clone(),
            ));
        } else if plan.get("changes").is_some() || plan.get("arguments").is_some() {
            return Err("incomplete record seed".into());
        }
        let scratch = tempfile::tempdir()?;
        let release = scratch.path().join("setup.release.json");
        write(
            &release,
            &sign(infra, "sql", "local.sql@1", setup.clone(), cfg)?,
        )?;
        let mut scopes = setup;
        scopes.push("invoke:sql".into());
        let deployment = scratch.path().join("setup.json");
        write(
            &deployment,
            &json!({"routes":{"sql":route(infra,&release,&dir)},"identities":{"setup":{"actor":"developer","tenant":"local","scopes":scopes}},"trust_roots":read(".fastgentic/trust.json")?,"resource_policy":read(lib.join("resource-policy.json"))?,"execution_limits":{"deadline_ms":60000,"fuel":600000000,"dispatch_depth":8}}),
        )?;
        let host = ResidentHost::load(&deployment).await?;
        let mut records = app["capabilities"][cap]["config"].clone();
        for (operation, arguments) in steps {
            records["operation"] = operation;
            let input = json_file_bytes(&json!({"records":records,"arguments":arguments}))?;
            let response = host
                .dispatch_provider(
                    "setup",
                    HostOperation::Run {
                        route: "sql".into(),
                        contract: "local.sql@1".into(),
                        input,
                        idempotency_key: None,
                    },
                    "fs:sql",
                )
                .await?;
            let result: Value = serde_json::from_slice(&response)?;
            if records["operation"]["op"] == "transaction" && result["committed"] != true {
                return Err("record seed did not commit".into());
            }
        }
        drop(host);
        write(dir.join("contract.json"), &expected)?;
        publish_directory(&dir, &data)?;
    }
    if !data.symlink_metadata()?.is_dir()
        || !data.join("business.sqlite").symlink_metadata()?.is_file()
        || !data.join("contract.json").symlink_metadata()?.is_file()
        || read(data.join("contract.json"))? != expected
    {
        return Err("record store requires migration or recovery".into());
    }
    if !initialized {
        write(marker, &expected)?;
    }
    let release = folder.join("local-sql.release.json");
    write(
        &release,
        &sign(
            infra,
            "sql",
            "local.sql@1",
            std::iter::once("fs:sql".to_owned())
                .chain(
                    runtime_plans(plan, &app)?
                        .into_iter()
                        .map(|(_, scope)| scope),
                )
                .collect(),
            cfg,
        )?,
    )?;
    Ok(route(infra, &release, &data.canonicalize()?))
}

fn route(component: &Path, release: &Path, data: &Path) -> Value {
    json!({"component":component,"release":release,"infrastructure":true,"files":[{"scope":"fs:sql","path":data,"guest_path":"/data","read_only":false}]})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn installed_record_grants_are_project_scoped_and_setup_is_private() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
        let all = read(root.join("record-templates.json"))?;
        for (name, template) in all.as_object().unwrap() {
            let tmp = tempfile::tempdir()?;
            let lib = tmp.path();
            write(lib.join("local.json"), &json!({}))?;
            let reg = lib.join("registry");
            fs::create_dir(&reg)?;
            for kind in ["flow", "sor"] {
                write(
                    reg.join(format!("{kind}.extension.json")),
                    &json!({"id":format!("fastgentic.{kind}@1"),"permissions":["sql:legacy"]}),
                )?;
            }
            let source = lib.join("examples").join(name);
            fs::create_dir_all(&source)?;
            write(source.join("example.json"), &template["example"])?;
            fs::copy(
                root.join(string(template, "application")?),
                source.join("application.json"),
            )?;
            let project = lib.join("fresh");
            init(lib, &project, Some(name))?;
            let config = read(project.join("fastgentic.json"))?;
            let plan = &template["example"]["local_plan"];
            let runtime = grant(plan, "digest")?;
            for kind in ["flow", "sor"] {
                let file = format!("{kind}.extension.json");
                assert_eq!(read(reg.join(&file))?["permissions"], json!(["sql:legacy"]));
                let local = read(project.join(".fastgentic/registry").join(file))?;
                for scopes in [&local["permissions"], &config["scopes"]] {
                    let values = scopes.as_array().unwrap();
                    assert!(values.contains(&json!(runtime)));
                    assert!(!values.contains(&json!("sql:legacy")));
                    for key in ["migration", "seed"] {
                        if plan.get(key).is_some() {
                            assert!(!values.contains(&json!(grant(plan, key)?)));
                        }
                    }
                }
            }
            let state = project.join("state");
            fs::create_dir(&state)?;
            write(
                state.join("records.initialized"),
                &config["local_record_contract"],
            )?;
            let err = mount(lib, &config, &lib.join("unused.wasm"), &state, lib)
                .await
                .unwrap_err();
            assert!(err.to_string().contains("restore missing record store"));
            assert!(!project.join("state-records").exists());
            let marker = state.join("records.initialized");
            fs::write(state.join("executions.sqlite"), [])?;
            fs::remove_file(&marker)?;
            let err = mount(lib, &config, &lib.join("unused.wasm"), &state, lib)
                .await
                .unwrap_err();
            assert!(err.to_string().contains("restore missing record marker"));
            write(&marker, &json!({"application":"unrelated"}))?;
            let err = mount(lib, &config, &lib.join("unused.wasm"), &state, lib)
                .await
                .unwrap_err();
            assert!(err.to_string().contains("marker does not match"));
            let mut app = read(project.join("application.json"))?;
            let record = &mut app["capabilities"][string(plan, "capability")?];
            record["permissions"].as_array_mut().unwrap().reverse();
            seed::compatible(&config, &app)?;
            app["capabilities"][string(plan, "capability")?]["config"]["namespace"] =
                json!("other");
            assert!(seed::compatible(&config, &app).is_err());
            let mut bad = template["example"].clone();
            bad["local_plan"]["digest"] = bad["local_plan"]["migration"].clone();
            write(source.join("example.json"), &bad)?;
            let rejected = lib.join("rejected");
            assert!(init(lib, &rejected, Some(name)).is_err());
            assert!(!rejected.exists());
        }
        Ok(())
    }
}
