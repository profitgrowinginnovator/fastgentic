//! Declarative private session materialization from an authenticated artifact tree.
//! Public templates contain no private keys or credentials. Durable state is never reset.
use super::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    schema_version: u32,
    validity_seconds: u64,
    keys: Vec<Key>,
    secrets: Vec<String>,
    files: Vec<File>,
    #[serde(default)]
    directories: Vec<String>,
    signatures: Vec<Envelope>,
    #[serde(default)]
    compositions: Vec<Composition>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Composition {
    id: String,
    outputs: Vec<String>,
    definition: String,
    local: String,
    sqlite: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    id: String,
    outputs: Vec<KeyOutput>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyOutput {
    path: String,
    format: KeyFormat,
}
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum KeyFormat {
    Pkcs8Der,
    Pkcs8Pem,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    path: String,
    source: String,
    format: Format,
}
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Format {
    Bytes,
    Json,
    Text,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    path: String,
    key: String,
}
fn relative(s: &str) -> Result<&Path> {
    let p = Path::new(s);
    if s.is_empty()
        || s.len() > 512
        || s.contains(['\\', ':', '\0'])
        || s.split('/').any(|s| s.is_empty() || s == "." || s == "..")
        || p.components()
            .any(|p| !matches!(p, std::path::Component::Normal(_)))
    {
        return Err("session recipe path must stay relative to its private root".into());
    }
    Ok(p)
}
fn parent(path: &Path) -> Result<()> {
    demo::private_dir(path.parent().ok_or("invalid recipe output")?)
}
fn render(value: &mut Value, replacements: &BTreeMap<String, Value>) -> Result<()> {
    match value {
        Value::String(s) => {
            // Exact placeholders preserve JSON integer types; embedded placeholders are text.
            if let Some(replacement) = replacements.get(s) {
                *value = replacement.clone();
                return Ok(());
            }
            for (marker, replacement) in replacements {
                if s.contains(marker) {
                    let replacement = match replacement {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        _ => return Err("unsupported session template value".into()),
                    };
                    *s = s.replace(marker, &replacement);
                }
            }
            if s.contains("{{") {
                return Err("unresolved session template placeholder".into());
            }
        }
        Value::Array(values) => {
            for v in values {
                render(v, replacements)?;
            }
        }
        Value::Object(values) => {
            for v in values.values_mut() {
                render(v, replacements)?;
            }
        }
        _ => {}
    }
    Ok(())
}
pub(super) async fn materialize(
    assets: &Path,
    source: &Path,
    session: &Path,
    ports: &BTreeMap<String, u16>,
) -> Result<PathBuf> {
    let bytes = fs::read(source)?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("session recipe exceeds size budget".into());
    }
    let recipe: Recipe = serde_json::from_slice(&bytes)?;
    if recipe.schema_version != 1
        || !(600..=14400).contains(&recipe.validity_seconds)
        || recipe.keys.len() > 128
        || recipe.secrets.len() > 256
        || recipe.files.len() > 4096
        || recipe.directories.len() > 4096
        || recipe.signatures.len() > 2048
        || recipe.compositions.len() > 64
    {
        return Err("unsupported or oversized private session recipe".into());
    }
    let output = session.join("workspace");
    let marker = output.join("factory.json");
    let recipe_digest = fastgentic_kernel::artifact::digest(&bytes);
    let _lock = lock_file(
        &session.join("factory.lock"),
        "session provisioning is active; retry",
    )?;
    if marker.try_exists()? {
        let previous = read(&marker)?;
        if previous["recipe_sha256"] != recipe_digest {
            return Err(
                "resume refuses a different session recipe; retain original artifact pins".into(),
            );
        }
        return Ok(output);
    }
    if output.try_exists()? {
        return Err("incomplete private provisioning retained; choose a fresh session rather than resetting case state".into());
    }
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let staging = builder.tempdir_in(session)?;
    let work = staging.path();
    for path in &recipe.directories {
        demo::private_dir(&work.join(relative(path)?))?;
    }
    let mut replacements = BTreeMap::new();
    replacements.insert("{{session}}".into(), json!(output));
    replacements.insert("{{assets}}".into(), json!(assets));
    let expires = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis()
        .checked_add(u128::from(recipe.validity_seconds) * 1000)
        .ok_or("session expiry overflow")?;
    replacements.insert("{{expires_unix_ms}}".into(), json!(u64::try_from(expires)?));
    for (id, port) in ports {
        replacements.insert(format!("{{{{port:{id}}}}}"), json!(port));
    }
    let mut keys = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut outputs = BTreeSet::new();
    for key in recipe.keys {
        id(&key.id)?;
        if !names.insert(key.id.clone()) {
            return Err("duplicate private key identity".into());
        }
        let mut seed = [0; 32];
        getrandom::fill(&mut seed)?;
        let signing = SigningKey::from_bytes(&seed);
        replacements.insert(
            format!("{{{{key:{}:public-hex}}}}", key.id),
            json!(hex::encode(signing.verifying_key().as_bytes())),
        );
        replacements.insert(
            format!("{{{{key:{}:public-pem}}}}", key.id),
            json!(
                signing
                    .verifying_key()
                    .to_public_key_pem(Default::default())?
            ),
        );
        for output in key.outputs {
            if !outputs.insert(output.path.clone()) {
                return Err("duplicate key output".into());
            }
            let path = work.join(relative(&output.path)?);
            parent(&path)?;
            match output.format {
                KeyFormat::Pkcs8Der => fs::write(&path, signing.to_pkcs8_der()?.as_bytes())?,
                KeyFormat::Pkcs8Pem => {
                    fs::write(&path, signing.to_pkcs8_pem(Default::default())?.as_bytes())?
                }
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
            }
        }
        keys.insert(key.id, signing);
    }
    for name in recipe.secrets {
        id(&name)?;
        if !names.insert(name.clone()) {
            return Err("duplicate private secret identity".into());
        }
        let mut seed = [0; 32];
        getrandom::fill(&mut seed)?;
        let token = hex::encode(seed);
        replacements.insert(format!("{{{{secret:{name}}}}}"), json!(token));
        replacements.insert(
            format!("{{{{sha256:{name}}}}}"),
            json!(fastgentic_kernel::artifact::digest(token.as_bytes())),
        );
        replacements.insert(
            format!("{{{{bearer-sha256:{name}}}}}"),
            json!(fastgentic_kernel::artifact::digest(
                format!("Bearer {token}").as_bytes()
            )),
        );
    }
    let mut compositions = vec![];
    for (index, composition) in recipe.compositions.into_iter().enumerate() {
        if composition.id.len() != 64
            || !composition.id.bytes().all(|b| b.is_ascii_hexdigit())
            || composition.outputs.is_empty()
            || composition.outputs.len() > 128
        {
            return Err("invalid bounded composition recipe".into());
        }
        let scratch = work.join(format!(".compose-{index}"));
        demo::private_dir(&scratch)?;
        let mut definition = read(assets.join(relative(&composition.definition)?))?;
        render(&mut definition, &replacements)?;
        let source = scratch.join("definition.json");
        write(&source, &definition)?;
        let lib = assets.join("libexec/fastgentic");
        let wat = scratch.join("data.wat");
        let data = scratch.join("data.wasm");
        let component = scratch.join("component.wasm");
        let mut compiler = Command::new(tool(&lib, "fastgentic-compiler"));
        compiler.arg("embed-definition").arg(&source).arg(&wat);
        command(&lib, compiler).await?;
        let wasm = tool(&lib, "tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools");
        let mut parse = Command::new(&wasm);
        parse.arg("parse").arg(&wat).arg("-o").arg(&data);
        command(&lib, parse).await?;
        let local = assets.join(relative(&composition.local)?);
        let sqlite = assets.join(relative(&composition.sqlite)?);
        let mut compose = Command::new(tool(&lib, "tools/wac/bin/wac"));
        compose
            .arg("compose")
            .arg(lib.join("local.wac"))
            .arg("--dep")
            .arg(format!("fastgentic:data={}", data.display()))
            .arg("--dep")
            .arg(format!("fastgentic:local={}", local.display()))
            .arg("--dep")
            .arg(format!("fastgentic:sqlite={}", sqlite.display()))
            .arg("-o")
            .arg(&component);
        command(&lib, compose).await?;
        let mut validate = Command::new(&wasm);
        validate
            .args(["validate", "--features", "all"])
            .arg(&component);
        command(&lib, validate).await?;
        if fs::metadata(&component)?.len() > 32 * 1024 * 1024 {
            return Err("composed component exceeds size limit".into());
        }
        let sha = digest(&component)?;
        replacements.insert(format!("{{{{component:{}}}}}", composition.id), json!(sha));
        for output in &composition.outputs {
            if !outputs.insert(output.clone()) {
                return Err("duplicate composition output".into());
            }
            let path = work.join(relative(output)?);
            parent(&path)?;
            fs::copy(&component, path)?;
        }
        compositions.push(json!({"source_component_sha256":composition.id,"definition_sha256":digest(&source)?,"local_sha256":digest(&local)?,"sqlite_sha256":digest(&sqlite)?,"composed_sha256":sha,"outputs":composition.outputs}));
    }
    for file in recipe.files {
        if !outputs.insert(file.path.clone()) {
            return Err("duplicate session output".into());
        }
        let path = work.join(relative(&file.path)?);
        parent(&path)?;
        let source = assets.join(relative(&file.source)?).canonicalize()?;
        if !source.starts_with(assets.canonicalize()?) || !source.is_file() {
            return Err("session template escapes authenticated assets".into());
        }
        match file.format {
            Format::Bytes => {
                fs::copy(source, &path)?;
            }
            Format::Json => {
                let mut value = read(source)?;
                render(&mut value, &replacements)?;
                write(&path, &value)?;
            }
            Format::Text => {
                let mut value = json!(fs::read_to_string(source)?);
                render(&mut value, &replacements)?;
                fs::write(
                    &path,
                    value.as_str().ok_or("text template must remain text")?,
                )?;
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        }
    }
    for envelope in recipe.signatures {
        let path = work.join(relative(&envelope.path)?);
        let mut value = read(&path)?;
        let key = keys
            .get(&envelope.key)
            .ok_or("envelope has no private signing identity")?;
        let mut manifest = if value["manifest"].is_object() {
            value["manifest"].clone()
        } else {
            serde_json::from_str(string(&value, "manifest")?)?
        };
        render(&mut manifest, &replacements)?;
        let message = serde_json::to_string(&manifest)?;
        value["manifest"] = json!(message);
        value["signature"] = json!(hex::encode(key.sign(message.as_bytes()).to_bytes()));
        write(path, &value)?;
    }
    write(
        work.join("factory.json"),
        &json!({"schema_version":1,"recipe_sha256":recipe_digest,"created_from_authenticated_templates":true,"compositions":compositions}),
    )?;
    publish_directory(work, &output)?;
    Ok(output)
}
use std::time::SystemTime;

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn fresh_sessions_generate_distinct_secrets_and_resume_never_resets_state() {
        let root = tempfile::tempdir().unwrap();
        let assets = root.path().join("assets");
        demo::private_dir(&assets).unwrap();
        write(assets.join("config.json"),&json!({"root":"{{session}}","port":"{{port:backend}}","secret":"{{secret:participant}}","digest":"{{bearer-sha256:participant}}","public":"{{key:signer:public-hex}}","expiry":"{{expires_unix_ms}}"})).unwrap();
        let recipe = json!({"schema_version":1,"validity_seconds":3600,"keys":[{"id":"signer","outputs":[{"path":"credentials/signer.pk8","format":"pkcs8-der"}]}],"secrets":["participant"],"files":[{"path":"config.json","source":"config.json","format":"json"}],"signatures":[]});
        write(assets.join("recipe.json"), &recipe).unwrap();
        let ports = [("backend".into(), 12345)].into_iter().collect();
        let first = root.path().join("first");
        let second = root.path().join("second");
        demo::private_dir(&first).unwrap();
        demo::private_dir(&second).unwrap();
        let a = materialize(&assets, &assets.join("recipe.json"), &first, &ports)
            .await
            .unwrap();
        let b = materialize(&assets, &assets.join("recipe.json"), &second, &ports)
            .await
            .unwrap();
        let a_config = read(a.join("config.json")).unwrap();
        let b_config = read(b.join("config.json")).unwrap();
        assert_eq!(a_config["port"], 12345);
        assert!(a_config["expiry"].as_u64().is_some());
        assert_ne!(a_config["secret"], b_config["secret"]);
        assert_ne!(a_config["public"], b_config["public"]);
        assert_eq!(
            a_config["digest"],
            fastgentic_kernel::artifact::digest(
                format!("Bearer {}", a_config["secret"].as_str().unwrap()).as_bytes()
            )
        );
        fs::write(a.join("durable-case"), b"approved-by-owner").unwrap();
        materialize(&assets, &assets.join("recipe.json"), &first, &ports)
            .await
            .unwrap();
        assert_eq!(
            fs::read(a.join("durable-case")).unwrap(),
            b"approved-by-owner"
        );
        assert_eq!(read(a.join("config.json")).unwrap(), a_config);
        let mut changed = recipe;
        changed["validity_seconds"] = json!(7200);
        write(assets.join("recipe.json"), &changed).unwrap();
        assert!(
            materialize(&assets, &assets.join("recipe.json"), &first, &ports)
                .await
                .is_err()
        );
        assert_eq!(
            fs::read(a.join("durable-case")).unwrap(),
            b"approved-by-owner"
        );
    }
    #[test]
    fn factory_rejects_path_aliases_and_escape() {
        for bad in [
            "../case",
            "a/../case",
            "/case",
            "a//case",
            "a/./case",
            "a\\case",
            "a:case",
        ] {
            assert!(relative(bad).is_err(), "{bad}");
        }
        assert!(relative(".fastgentic/trust.json").is_ok());
    }
}
