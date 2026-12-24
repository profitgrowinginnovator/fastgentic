//! Typed, transactional construction of fresh local SQLite sample stores.
use rusqlite::{Connection, params_from_iter, types::Value as Sql};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seed {
    pub schema_version: u32,
    pub entities: BTreeMap<String, Entity>,
    pub rows: BTreeMap<String, Vec<BTreeMap<String, Value>>>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entity {
    pub key: String,
    pub fields: BTreeMap<String, String>,
    relations: Vec<Relation>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Relation {
    field: String,
    entity: String,
    key: String,
}

fn quoted(name: &str) -> Result<String> {
    if name.len() > 64
        || !name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("invalid record identifier".into());
    }
    Ok(format!("\"{name}\""))
}

fn check_destination(output: &Path) -> Result<()> {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut path = output.as_os_str().to_owned();
        path.push(suffix);
        match std::fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
            Ok(_) => return Err("database or SQLite sidecar already exists".into()),
        }
    }
    Ok(())
}

/// Publish only a completely initialized database. Never replace an existing path.
pub fn create(seed: &Seed, output: &Path) -> Result<()> {
    check_destination(output)?;
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let tmp = tempfile::NamedTempFile::new_in(parent)?;
    let mut db = Connection::open(tmp.path())?;
    let entities = &seed.entities;
    let version = seed.schema_version;
    if !(1..=2147483647).contains(&version)
        || entities.is_empty()
        || entities.len() > 64
        || seed.rows.keys().any(|k| !entities.contains_key(k))
        || seed.rows.values().map(Vec::len).sum::<usize>() > 10000
    {
        return Err("invalid local record seed".into());
    }
    db.pragma_update(None, "foreign_keys", true)?;
    let tx = db.transaction()?;
    for (name, entity) in entities {
        if !entity.fields.contains_key(&entity.key) || entity.fields.len() > 128 {
            return Err("invalid record key or fields".into());
        }
        let mut columns = Vec::new();
        for (field, kind) in &entity.fields {
            let ty = match kind.as_str() {
                "text" => "TEXT",
                "integer" => "INTEGER",
                _ => return Err("unsupported local record type".into()),
            };
            columns.push(format!("{} {ty} NOT NULL", quoted(field)?));
        }
        columns.push(format!("PRIMARY KEY ({})", quoted(&entity.key)?));
        for rel in &entity.relations {
            let parent = entities.get(&rel.entity).ok_or("unknown record relation")?;
            if rel.key != parent.key
                || !entity.fields.contains_key(&rel.field)
                || entity.fields.get(&rel.field) != parent.fields.get(&rel.key)
            {
                return Err("incompatible record relation".into());
            }
            columns.push(format!(
                "FOREIGN KEY ({}) REFERENCES {}({}) DEFERRABLE INITIALLY DEFERRED",
                quoted(&rel.field)?,
                quoted(&rel.entity)?,
                quoted(&rel.key)?
            ));
        }
        tx.execute(
            &format!(
                "CREATE TABLE {} ({}) STRICT",
                quoted(name)?,
                columns.join(",")
            ),
            [],
        )?;
    }
    for (name, rows) in &seed.rows {
        let fields = &entities[name].fields;
        let placeholders = vec!["?"; fields.len()].join(",");
        let mut insert = tx.prepare(&format!(
            "INSERT INTO {} VALUES ({placeholders})",
            quoted(name)?
        ))?;
        for row in rows {
            if row.keys().ne(fields.keys()) {
                return Err("seed row does not match record fields".into());
            }
            let values = fields
                .iter()
                .map(|(key, kind)| -> Result<Sql> {
                    match (kind.as_str(), &row[key]) {
                        ("text", Value::String(v)) => Ok(Sql::Text(v.clone())),
                        ("integer", v) if v.is_i64() => {
                            Ok(Sql::Integer(v.as_i64().ok_or("invalid integer")?))
                        }
                        _ => Err("wrong seed field type".into()),
                    }
                })
                .collect::<Result<Vec<_>>>()?;
            insert.execute(params_from_iter(values))?;
        }
    }
    tx.pragma_update(None, "user_version", version)?;
    tx.commit()?;
    db.close().map_err(|(_, e)| e)?;
    check_destination(output)?;
    tmp.persist_noclobber(output)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orphaned_sidecars_block_publication() -> Result<()> {
        let seed: Seed = serde_json::from_str(
            r#"{"schema_version":1,"entities":{"stock":{"key":"sku","fields":{"sku":"text"},"relations":[]}},"rows":{}}"#,
        )?;
        for suffix in ["-wal", "-shm", "-journal"] {
            let dir = tempfile::tempdir()?;
            let file = dir.path().join("sample.db");
            let sidecar = dir.path().join(format!("sample.db{suffix}"));
            std::fs::write(&sidecar, b"preserve")?;
            assert!(create(&seed, &file).is_err());
            assert!(!file.exists());
            assert_eq!(std::fs::read(sidecar)?, b"preserve");
        }
        Ok(())
    }
}
