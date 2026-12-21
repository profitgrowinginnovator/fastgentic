//! Offline discovery only. The compiler remains responsible for admission.
use super::*;
use fastgentic_kernel::contracts::MAX_PAYLOAD;
use std::{collections::BTreeMap, io::Read};

#[derive(Clone, Copy, Debug, clap::ValueEnum, serde::Serialize)]
pub(crate) enum Schema {
    Application,
    JsonRender,
    Schedule,
}

impl Schema {
    pub(super) fn document(self) -> Result<Value> {
        Ok(serde_json::from_str(match self {
            Self::Application => include_str!("../../schemas/application.schema.json"),
            Self::JsonRender => include_str!("../../schemas/json-render.schema.json"),
            Self::Schedule => include_str!("../../schemas/schedule.schema.json"),
        })?)
    }
}

pub(super) fn registry(lib: &Path, config: &Value) -> PathBuf {
    std::env::var_os("FASTGENTIC_REGISTRY")
        .map(PathBuf::from)
        .or_else(|| config["registry"].as_str().map(PathBuf::from))
        .unwrap_or_else(|| lib.join("registry"))
}

#[derive(serde::Deserialize)]
struct Declaration {
    id: String,
    effects: String,
    execution: String,
    requires: Vec<String>,
    permissions: Vec<String>,
}

pub(super) fn list(root: &Path) -> Result<Value> {
    use clap::ValueEnum;
    let mut schemas = BTreeMap::new();
    for schema in Schema::value_variants() {
        let name = schema.to_possible_value().ok_or("missing schema name")?;
        schemas.insert(
            name.get_name().to_owned(),
            schema.document()?["$id"].clone(),
        );
    }
    let mut kinds = BTreeMap::new();
    let mut remaining = 4 * 1024 * 1024;
    for entry in fs::read_dir(root)
        .map_err(|e| format!("cannot open capability registry {}: {e}", root.display()))?
    {
        let entry = entry?;
        if !entry
            .file_name()
            .to_string_lossy()
            .ends_with(".extension.json")
        {
            continue;
        }
        if !entry.file_type()?.is_file() {
            return Err("expected a regular extension manifest".into());
        }
        let limit = MAX_PAYLOAD.min(remaining);
        let mut bytes = Vec::new();
        fs::File::open(entry.path())?
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > limit {
            return Err("extension manifest or registry exceeds discovery limit".into());
        }
        remaining -= bytes.len();
        let declaration: Declaration = serde_json::from_slice(&bytes)
            .map_err(|_| format!("invalid extension manifest {}", entry.path().display()))?;
        let item = json!({
            "effects": declaration.effects, "execution": declaration.execution,
            "requires": declaration.requires, "permissions": declaration.permissions,
            "manifest_sha256": fastgentic_kernel::artifact::digest(&bytes)
        });
        if declaration.id.is_empty() || kinds.insert(declaration.id, item).is_some() {
            return Err("empty or duplicate capability kind".into());
        }
    }
    Ok(json!({"schemas":schemas,"declared_capabilities":kinds}))
}
