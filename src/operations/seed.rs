//! Build a new local example database inside init's private staging directory.
//! Only typed record definitions are accepted. Data never becomes SQL text.
use super::*;
use rusqlite::{Connection, params_from_iter, types::Value as Sql};
use std::collections::{BTreeMap, BTreeSet};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Seed {
    capability: String,
    rows: BTreeMap<String, Vec<BTreeMap<String, Value>>>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Entity {
    key: String,
    fields: BTreeMap<String, String>,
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
    Ok(format!("\"{}\"", id(name)?))
}

/// Lower only explicit insert and primary-key lookup bindings for v1 templates.
/// Existing site recipes continue to carry the exact statement bytes they signed.
fn statement_sql(entities: &BTreeMap<String, Entity>, stmt: &Value) -> Result<String> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Binding {
        id: String,
        entity: String,
        mode: String,
        parameters: Vec<(String, String)>,
        columns: Vec<String>,
    }
    let b: Binding = serde_json::from_value(stmt.clone())?;
    id(&b.id)?;
    let entity = entities.get(&b.entity).ok_or("unknown entity")?;
    let valid = |s: &str| id(s).is_ok() && !s.contains('-');
    let fields: Vec<_> = b.parameters.iter().map(|(col, _)| col.as_str()).collect();
    let unique = |names: &[&str]| {
        names.len() <= 32
            && names.iter().copied().collect::<BTreeSet<_>>().len() == names.len()
            && names
                .iter()
                .all(|n| valid(n) && entity.fields.contains_key(*n))
    };
    let columns: Vec<_> = b.columns.iter().map(String::as_str).collect();
    if !valid(&b.entity) || !unique(&fields) || !unique(&columns) {
        return Err("invalid record identifiers".into());
    }
    match b.mode.as_str() {
        "write"
            if columns.is_empty() && fields.len() == entity.fields.len() && !fields.is_empty() =>
        {
            Ok(format!(
                "INSERT INTO {} ({}) VALUES ({})\n",
                b.entity,
                fields.join(", "),
                vec!["?"; fields.len()].join(", ")
            ))
        }
        "read" if fields == [entity.key.as_str()] && !columns.is_empty() => Ok(format!(
            "SELECT {} FROM {} WHERE {} = ?\n",
            columns.join(", "),
            b.entity,
            entity.key
        )),
        _ => Err("unsupported record binding".into()),
    }
}

pub(super) fn initialize(
    root: &Path,
    template: &Path,
    app: &Value,
    data: Value,
) -> Result<Vec<String>> {
    let descriptor = template.join("example.json");
    let generate = if descriptor.is_file() {
        match read(&descriptor)?.get("statement_source") {
            None => false,
            Some(v) if v == "bindings-v1" && !template.join("statements").try_exists()? => true,
            _ => return Err("invalid or ambiguous statement source".into()),
        }
    } else {
        false
    };
    let seed: Seed = serde_json::from_value(data)?;
    let cap = &app["capabilities"][id(&seed.capability)?];
    let cfg = &cap["config"];
    let version = cfg["schema_version"]
        .as_u64()
        .filter(|v| (1..=2147483647).contains(v))
        .ok_or("invalid record schema version")?;
    let entities: BTreeMap<String, Entity> = serde_json::from_value(cfg["entities"].clone())?;
    if cap["kind"] != "fastgentic.sor@1"
        || entities.is_empty()
        || entities.len() > 64
        || seed.rows.keys().any(|k| !entities.contains_key(k))
        || seed.rows.values().map(Vec::len).sum::<usize>() > 10000
    {
        return Err("invalid local record seed".into());
    }
    let mut db = Connection::open(root.join(".fastgentic/seed.sqlite"))?;
    db.pragma_update(None, "foreign_keys", true)?;
    let tx = db.transaction()?;
    for (name, entity) in &entities {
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
    for (name, rows) in seed.rows {
        let fields = &entities[&name].fields;
        let placeholders = vec!["?"; fields.len()].join(",");
        let mut insert = tx.prepare(&format!(
            "INSERT INTO {} VALUES ({placeholders})",
            quoted(&name)?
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
    let mut names = BTreeSet::new();
    let dest = root.join("statements");
    fs::create_dir(&dest)?;
    for stmt in cfg["statements"]
        .as_array()
        .ok_or("missing statement catalogue")?
    {
        let name = id(string(stmt, "id")?)?;
        if !cap["permissions"]
            .as_array()
            .is_some_and(|v| v.contains(&json!(format!("sql:{name}"))))
            || !names.insert(name.to_owned())
        {
            return Err("undeclared or repeated statement".into());
        }
        let file = format!("{name}.sql");
        if generate {
            let sql = statement_sql(&entities, stmt)?;
            db.prepare(&sql)?;
            fs::write(dest.join(file), sql)?;
            continue;
        }
        let path = template.join("statements").join(&file);
        if !fs::symlink_metadata(&path)?.is_file() {
            return Err("expected statement file".into());
        }
        fs::copy(path, dest.join(file))?;
    }
    if names.is_empty() {
        return Err("empty record statement catalogue".into());
    }
    Ok(names.into_iter().collect())
}

pub(super) fn contract(app: &Value, capability: &str) -> Result<Value> {
    let cap = &app["capabilities"][id(capability)?];
    if cap["kind"] != "fastgentic.sor@1" {
        return Err("missing record capability".into());
    }
    let cfg = &cap["config"];
    if cfg.get("history").is_some() {
        let mut permissions: Vec<String> = serde_json::from_value(cap["permissions"].clone())?;
        permissions.sort();
        return Ok(
            json!({"application":string(app,"application_id")?,"capability":capability,"plan":cfg,"permissions":permissions}),
        );
    }
    Ok(
        json!({"application":string(app,"application_id")?,"capability":capability,
        "version":cfg["schema_version"],"entities":cfg["entities"],"statements":cfg["statements"]}),
    )
}

pub(super) fn compatible(config: &Value, app: &Value) -> Result<()> {
    if let Some(expected) = config.get("local_record_contract")
        && contract(app, string(expected, "capability")?)? != *expected
    {
        return Err("local record definition requires migration".into());
    }
    Ok(())
}

/// Sign the immutable initialization recipe alongside the deployment. Never
/// copy the working database, its journal, or arbitrary files from the project.
pub(super) fn package(assets: &Path, app: &Value, config: &Value) -> Result<String> {
    if !Path::new("statements").symlink_metadata()?.is_dir() {
        return Err("expected a local statements directory".into());
    }
    compatible(config, app)?;
    let plan = read("example.json")?;
    let data = plan
        .get("local_records")
        .ok_or("portable packaging requires a typed local record declaration")?;
    let cap = id(string(data, "capability")?)?;
    let record = &app["capabilities"][cap];
    let mut statements = BTreeMap::new();
    for item in config["local_sql_statements"]
        .as_array()
        .ok_or("missing SQL grants")?
    {
        let name = id(item.as_str().ok_or("invalid statement name")?)?;
        let path = Path::new("statements").join(format!("{name}.sql"));
        if !path.symlink_metadata()?.is_file()
            || path.metadata()?.len() > 65536
            || statements.len() >= 128
        {
            return Err("invalid local statement".into());
        }
        if statements.insert(name, fs::read_to_string(path)?).is_some() {
            return Err("duplicate statement".into());
        }
    }
    let recipe = json!({"application_id":string(app,"application_id")?,"declaration":data,"record":record,"statements":statements});
    let bytes = json_file_bytes(&recipe)?;
    if bytes.len() > 4 << 20 {
        return Err("record recipe exceeds budget".into());
    }
    let digest = fastgentic_kernel::artifact::digest(&bytes);
    fs::write(assets.join("records.json"), bytes)?;
    Ok(format!("../../statements-{digest}"))
}

pub(super) fn activate(site: &Path, release: &Path, deployment: &Value) -> Result<()> {
    prepare_records(site, release, deployment, true)
}

pub(super) fn check(site: &Path, release: &Path, deployment: &Value) -> Result<()> {
    prepare_records(site, release, deployment, false)
}

fn prepare_records(
    site: &Path,
    release: &Path,
    deployment: &Value,
    initialize_missing: bool,
) -> Result<()> {
    let file = release.join("records.json");
    if !file.try_exists()? {
        if deployment["routes"]["sql"]["files"]
            .as_array()
            .is_some_and(|files| files.iter().any(|m| m["path"] == "../../records"))
        {
            return Err("missing record recipe".into());
        }
        return Ok(());
    }
    if !file.symlink_metadata()?.is_file() || file.metadata()?.len() > 4 << 20 {
        return Err("invalid record recipe".into());
    }
    let bytes = fs::read(file)?;
    let digest = fastgentic_kernel::artifact::digest(&bytes);
    let name = format!("statements-{digest}");
    let recipe: Value = serde_json::from_slice(&bytes)?;
    let mounts = &deployment["routes"]["sql"]["files"];
    if *mounts
        != json!([
           {"scope":"fs:sql","path":"../../records","guest_path":"/data","read_only":false},
           {"scope":"fs:sql","path":format!("../../{name}"),"guest_path":"/statements","read_only":true}
        ])
    {
        return Err("record mount does not match signed recipe".into());
    }
    let statements = recipe["statements"]
        .as_object()
        .ok_or("invalid statements")?;
    let data = &recipe["declaration"];
    let cap = id(string(data, "capability")?)?;
    let dest = site.join(&name);
    let db = site.join("records");
    let needs_statements = !dest.try_exists()?;
    let needs_database = !db.try_exists()?;
    if !initialize_missing && (needs_statements || needs_database) {
        return Err("incomplete site records".into());
    }
    if needs_database && site.join("records.initialized").try_exists()? {
        return Err("missing existing records, restore a backup".into());
    }
    let staging = if needs_statements || needs_database {
        let temp = tempfile::tempdir_in(site)?;
        let stage = temp.path().join("project");
        fs::create_dir_all(stage.join(".fastgentic"))?;
        let inputs = temp.path().join("statements");
        fs::create_dir(&inputs)?;
        for (k, v) in statements {
            fs::write(
                inputs.join(format!("{}.sql", id(k)?)),
                v.as_str().ok_or("expected SQL text")?,
            )?;
        }
        let app = json!({"capabilities":{(cap):recipe["record"]}});
        let names = initialize(&stage, temp.path(), &app, data.clone())?;
        if names.len() != statements.len() {
            return Err("record statement mismatch".into());
        }
        Some((temp, stage))
    } else {
        None
    };
    if dest.try_exists()? {
        if !dest.symlink_metadata()?.is_dir() || fs::read_dir(&dest)?.count() != statements.len() {
            return Err("installed statements changed".into());
        }
        for n in statements.keys() {
            id(n)?;
            let p = dest.join(format!("{n}.sql"));
            if !p.symlink_metadata()?.is_file()
                || p.metadata()?.len() > 65536
                || fs::read_to_string(p)? != statements[n]
            {
                return Err("installed statement changed".into());
            }
        }
    } else {
        let (_, stage) = staging.as_ref().ok_or("missing staged statements")?;
        publish_directory(&stage.join("statements"), &dest)?;
    }
    let cfg = &recipe["record"]["config"];
    let identity = json!({"application":string(&recipe,"application_id")?,"capability":cap,"version":cfg["schema_version"],"entities":cfg["entities"]});
    if db.try_exists()? {
        if !db.symlink_metadata()?.is_dir()
            || !db.join("schema.json").symlink_metadata()?.is_file()
            || read(db.join("schema.json"))? != identity
            || !db.join("business.sqlite").symlink_metadata()?.is_file()
        {
            return Err("existing record schema requires migration".into());
        }
        let conn = Connection::open_with_flags(
            db.join("business.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        let version = conn.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))?;
        if cfg["schema_version"] != version {
            return Err("incompatible record version".into());
        }
    } else {
        let (_, stage) = staging.as_ref().ok_or("missing staged records")?;
        let fresh = stage.join(".fastgentic");
        write(fresh.join("schema.json"), &identity)?;
        fs::rename(fresh.join("seed.sqlite"), fresh.join("business.sqlite"))?;
        publish_directory(&fresh, &db)?;
    }
    if initialize_missing && !site.join("records.initialized").try_exists()? {
        fs::File::create_new(site.join("records.initialized"))?.sync_all()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stage(app: &Value, data: Value) -> Result<tempfile::TempDir> {
        let temp = tempfile::tempdir()?;
        fs::create_dir(temp.path().join(".fastgentic"))?;
        initialize(temp.path(), Path::new("examples/invoice"), app, data)?;
        Ok(temp)
    }
    #[test]
    fn bindings_support_unrelated_stock_and_reject_unsafe_shapes() -> Result<()> {
        let entities = serde_json::from_value(
            json!({"stock":{"key":"sku","fields":{"sku":"text","units":"integer"},"relations":[]}}),
        )?;
        let read = json!({"id":"lookup","entity":"stock","mode":"read","parameters":[["sku","code"]],"columns":["units"]});
        let write = json!({"id":"insert","entity":"stock","mode":"write","parameters":[["units","amount"],["sku","code"]],"columns":[]});
        let db = Connection::open_in_memory()?;
        db.execute(
            "CREATE TABLE stock(sku TEXT PRIMARY KEY, units INTEGER NOT NULL)",
            [],
        )?;
        let code = "test' OR 1=1 --";
        db.execute(&statement_sql(&entities, &write)?, (42, code))?;
        assert_eq!(
            db.query_row(&statement_sql(&entities, &read)?, [code], |row| row
                .get::<_, i64>(0))?,
            42
        );
        for (mut stmt, field, value) in [
            (read.clone(), "columns", json!(["units FROM stock --"])),
            (read.clone(), "parameters", json!([["units", "amount"]])),
            (read, "columns", json!(["units", "units"])),
            (write, "parameters", json!([["sku", "code"]])),
        ] {
            stmt[field] = value;
            assert!(statement_sql(&entities, &stmt).is_err());
        }
        Ok(())
    }

    #[test]
    fn portable_records_bind_values_and_validate_relations() {
        let app = read("examples/invoice/application.json").unwrap();
        let mut data = read("examples/invoice/example.json").unwrap()["local_records"].clone();
        let temp = stage(&app, data.clone()).unwrap();
        let db = Connection::open(temp.path().join(".fastgentic/seed.sqlite")).unwrap();
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            db.query_row("SELECT id FROM supplier", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "Acme"
        );
        assert!(!temp.path().join("statements/create_invoice.sql").exists());
        for name in ["find_invoice.sql", "save_invoice.sql"] {
            assert_eq!(
                fs::read(temp.path().join("statements").join(name)).unwrap(),
                fs::read(Path::new("tests/fixtures/invoice-v1").join(name)).unwrap()
            );
        }
        data["rows"]["invoice"] = json!([{"id":"other","total":7,"supplier":"missing"}]);
        assert!(stage(&app, data.clone()).is_err());
        data["rows"]["invoice"][0]["supplier"] = json!("Acme");
        assert!(stage(&app, data.clone()).is_ok());
        data["rows"]["invoice"][0]["total"] = json!("7");
        assert!(stage(&app, data).is_err());
    }
}

#[cfg(test)]
mod project_tests {
    use super::*;
    #[test]
    fn declares_private_routes_and_publishes_only_complete_projects() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let lib = dir.path();
        let template = lib.join("examples/stock");
        fs::create_dir_all(template.join("statements"))?;
        write(lib.join("local.json"), &json!({}))?;
        let mut app = json!({"application_id":"stock","exports":{"count":{}},"capabilities":{
            "count":{"permissions":["invoke:record"]},
            "record":{"kind":"fastgentic.sor@1","permissions":["sql:find","fs:sql","invoke:sql"],"config":{
                "schema_version":4,
                "entities":{"item":{"fields":{"code":"text","units":"integer"},"key":"code","relations":[]}},
                "statements":[{"id":"find"}]
            }}
        }});
        write(template.join("application.json"), &app)?;
        let sample = "O'Reilly";
        let mut descriptor = json!({"public":["count"],"local_records":{"capability":"record",
            "rows":{"item":[{"code":sample,"units":4}]}}});
        write(template.join("example.json"), &descriptor)?;
        let work = lib.join("project");
        assert!(init(lib, &work, Some("stock")).is_err());
        assert!(!work.exists());
        fs::write(
            template.join("statements/find.sql"),
            "SELECT units FROM item WHERE code=?",
        )?;
        init(lib, &work, Some("stock"))?;
        let config = read(work.join("fastgentic.json"))?;
        assert_eq!(config["public"], json!({"stock.count":"count"}));
        assert!(
            config["scopes"]
                .as_array()
                .unwrap()
                .contains(&json!("invoke:record"))
        );
        let db = Connection::open(work.join(".fastgentic/seed.sqlite"))?;
        assert_eq!(
            db.query_row("SELECT units FROM item WHERE code=?", [sample], |r| r
                .get::<_, i64>(0))?,
            4
        );
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
            4
        );
        assert!(init(lib, &work, Some("stock")).is_err());
        let bad = lib.join("invalid");
        app["capabilities"]["count"]["permissions"] = json!([]);
        write(template.join("application.json"), &app)?;
        assert!(init(lib, &bad, Some("stock")).is_err());
        assert!(!bad.exists());
        descriptor["local_records"]["rows"]["other"] = json!([]);
        app["capabilities"]["count"]["permissions"] = json!(["invoke:record"]);
        write(template.join("application.json"), &app)?;
        write(template.join("example.json"), &descriptor)?;
        assert!(init(lib, &bad, Some("stock")).is_err());
        assert!(!bad.exists());
        Ok(())
    }
}
