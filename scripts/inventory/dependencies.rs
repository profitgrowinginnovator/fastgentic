use std::path::Path;

use serde_json::{Value, json};
use toml_edit::{DocumentMut, TableLike};

#[derive(Default)]
pub(super) struct Inventory {
    pub(super) declared: Vec<Value>,
    pub(super) resolved: Vec<Value>,
}

impl Inventory {
    pub(super) fn observe(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let result = match Path::new(path).file_name().and_then(|name| name.to_str()) {
            Some("Cargo.toml") => self.cargo_manifest(path, bytes),
            Some("Cargo.lock") => self.cargo_lock(path, bytes),
            Some("package.json") => self.npm_manifest(path, bytes),
            Some("package-lock.json") => self.npm_lock(path, bytes),
            _ => return Ok(()),
        };
        result.map_err(|error| format!("cannot inventory dependencies in {path}: {error}"))
    }

    fn cargo_manifest(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let document = parse_toml(bytes)?;
        self.cargo_declarations(path, None, document.as_table())?;
        if let Some(workspace) = document
            .get("workspace")
            .and_then(|value| value.as_table_like())
        {
            self.cargo_declarations(path, Some("workspace"), workspace)?;
        }
        if let Some(targets) = document
            .get("target")
            .and_then(|value| value.as_table_like())
        {
            for (target, table) in targets.iter() {
                if let Some(table) = table.as_table_like() {
                    self.cargo_declarations(path, Some(&format!("target.{target}")), table)?;
                }
            }
        }
        Ok(())
    }

    fn cargo_declarations(
        &mut self,
        path: &str,
        scope: Option<&str>,
        table: &dyn TableLike,
    ) -> Result<(), String> {
        for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
            let Some(dependencies) = table.get(section) else {
                continue;
            };
            let dependencies = dependencies
                .as_table_like()
                .ok_or_else(|| format!("{section} must be a table"))?;
            for (alias, declaration) in dependencies.iter() {
                let (name, requirement, origin) = if let Some(version) = declaration.as_str() {
                    (alias, Some(version), "registry")
                } else if let Some(properties) = declaration.as_table_like() {
                    let name = properties
                        .get("package")
                        .and_then(|value| value.as_str())
                        .unwrap_or(alias);
                    let version = properties.get("version").and_then(|value| value.as_str());
                    let origin = if properties
                        .get("workspace")
                        .and_then(|value| value.as_bool())
                        == Some(true)
                    {
                        "workspace"
                    } else if properties.contains_key("path") {
                        "path"
                    } else if properties.contains_key("git") {
                        "git"
                    } else {
                        "registry"
                    };
                    (name, version, origin)
                } else {
                    return Err(format!(
                        "{section}.{alias} must have a version or properties"
                    ));
                };
                self.declared.push(json!({
                    "manifest": path, "manager": "cargo", "scope": scope, "section": section,
                    "name": name, "alias": alias, "requirement": requirement, "origin": origin,
                }));
            }
        }
        Ok(())
    }

    fn cargo_lock(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let document = parse_toml(bytes)?;
        let packages = document
            .get("package")
            .and_then(|value| value.as_array_of_tables())
            .ok_or("Cargo lockfile is missing [[package]] entries")?;
        for (index, package) in packages.iter().enumerate() {
            let name = package
                .get("name")
                .and_then(|value| value.as_str())
                .ok_or_else(|| format!("package {index} is missing a name"))?;
            let version = package
                .get("version")
                .and_then(|value| value.as_str())
                .ok_or_else(|| format!("package {index} is missing a locked version"))?;
            let source = package.get("source").and_then(|value| value.as_str());
            let origin =
                match source.and_then(|source| source.split_once('+').map(|(kind, _)| kind)) {
                    Some("registry" | "sparse") => "registry",
                    Some("git") => "git",
                    _ if source.is_some() => {
                        return Err(format!("package {index} has an unsupported source kind"));
                    }
                    _ => "local",
                };
            self.resolved.push(json!({
                "lockfile": path, "manager": "cargo", "locator": index,
                "name": name, "version": version, "origin": origin,
                "checksum": package.get("checksum").and_then(|value| value.as_str()),
            }));
        }
        Ok(())
    }

    fn npm_manifest(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let document = parse_json(bytes)?;
        for section in [
            "dependencies",
            "devDependencies",
            "optionalDependencies",
            "peerDependencies",
        ] {
            let Some(dependencies) = document.get(section) else {
                continue;
            };
            let dependencies = dependencies
                .as_object()
                .ok_or_else(|| format!("{section} must be an object"))?;
            for (alias, specification) in dependencies {
                let requirement = specification.as_str().ok_or_else(|| {
                    format!("{section}.{alias} must have a version specification")
                })?;
                let name = requirement
                    .strip_prefix("npm:")
                    .and_then(|specification| specification.rsplit_once('@'))
                    .filter(|(name, _)| !name.is_empty())
                    .map_or(alias.as_str(), |(name, _)| name);
                self.declared.push(json!({
                    "manifest": path, "manager": "npm", "section": section,
                    "name": name, "alias": alias, "requirement": requirement,
                }));
            }
        }
        Ok(())
    }

    fn npm_lock(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let document = parse_json(bytes)?;
        if !matches!(
            document.get("lockfileVersion").and_then(Value::as_u64),
            Some(2 | 3)
        ) {
            return Err("expected an npm lockfile version 2 or 3".to_owned());
        }
        let packages = document
            .get("packages")
            .and_then(Value::as_object)
            .ok_or("npm lockfile is missing its packages map")?;
        for (locator, package) in packages {
            let is_link = package.get("link").and_then(Value::as_bool) == Some(true);
            let (identity, target) = if is_link {
                let target = package
                    .get("resolved")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("link {locator} has no local destination"))?;
                let identity = packages.get(target).ok_or_else(|| {
                    format!("link {locator} does not reference a package in the lockfile")
                })?;
                (identity, Some(target))
            } else {
                (package, None)
            };
            let installed_name = locator
                .rsplit_once("node_modules/")
                .map(|(_, installed)| installed);
            let origin = match (locator.as_str(), is_link, installed_name) {
                ("", _, _) => "root",
                (_, true, _) => "link",
                (_, false, Some(_)) => "installed",
                (_, false, None) => "workspace",
            };
            let name = identity
                .get("name")
                .and_then(Value::as_str)
                .or_else(|| {
                    locator
                        .is_empty()
                        .then(|| document.get("name").and_then(Value::as_str))
                        .flatten()
                })
                .or(installed_name)
                .or(target)
                .unwrap_or(locator);
            let version = identity.get("version").and_then(Value::as_str);
            self.resolved.push(json!({
                "lockfile": path, "manager": "npm", "locator": locator,
                "name": name, "version": version, "origin": origin, "target": target,
            }));
        }
        Ok(())
    }
}

fn parse_toml(bytes: &[u8]) -> Result<DocumentMut, String> {
    std::str::from_utf8(bytes)
        .map_err(|error| error.to_string())?
        .parse::<DocumentMut>()
        .map_err(|error| error.to_string())
}

fn parse_json(bytes: &[u8]) -> Result<Value, String> {
    let value: Value = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    if !value.is_object() {
        return Err("expected a JSON object".to_owned());
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_duplicate_names_in_cargo_and_distinguishes_declared_ranges() {
        let mut inventory = Inventory::default();
        inventory
            .observe(
                "Cargo.toml",
                br#"
[workspace.dependencies]
alias = { package = "real", version = "1" }
[dependencies]
alias.workspace = true
[target.'cfg(unix)'.build-dependencies]
tool = { path = "tools/generate" }
"#,
            )
            .unwrap();
        inventory
            .observe(
                "Cargo.lock",
                br#"
[[package]]
name = "real"
version = "1.0.1"
source = "registry+https://index.crates.io"
[[package]]
name = "real"
version = "2.0.0"
source = "registry+https://index.crates.io"
"#,
            )
            .unwrap();
        assert_eq!(inventory.declared.len(), 3);
        assert_eq!(inventory.declared[0]["origin"], "workspace");
        assert_eq!(inventory.declared[1]["requirement"], "1");
        assert_eq!(inventory.declared[2]["scope"], "target.cfg(unix)");
        assert_eq!(inventory.resolved.len(), 2);
        assert_eq!(inventory.resolved[0]["version"], "1.0.1");
        assert_eq!(inventory.resolved[1]["version"], "2.0.0");
    }

    #[test]
    fn keeps_npm_roots_exact_locators_workspace_links_and_aliases() {
        let mut inventory = Inventory::default();
        inventory.observe("package-lock.json", br#"{
            "name": "root-project",
            "lockfileVersion": 3,
            "packages": {
                "": {},
                "node_modules/@scope/pkg": {"link": true, "resolved": "packages/pkg"},
                "node_modules/deps/node_modules/alias": {"name": "@scope/actual", "version": "2.0.0"},
                "packages/pkg": {"name": "@scope/pkg", "version": "1.0.0"}
            }
        }"#).unwrap();
        assert_eq!(inventory.resolved.len(), 4);
        assert_eq!(inventory.resolved[0]["name"], "root-project");
        assert!(inventory.resolved[0]["version"].is_null());
        assert_eq!(inventory.resolved[1]["target"], "packages/pkg");
        assert_eq!(inventory.resolved[1]["version"], "1.0.0");
        assert_eq!(
            inventory.resolved[2]["locator"],
            "node_modules/deps/node_modules/alias"
        );
        assert_eq!(inventory.resolved[2]["name"], "@scope/actual");
        assert_eq!(inventory.resolved[3]["origin"], "workspace");
        assert!(
            inventory
                .observe("package-lock.json", br#"{"lockfileVersion":1}"#)
                .is_err()
        );
    }
}
