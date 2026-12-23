//! Initial rows for an authenticated synthetic database, inside fresh private staging only.
//! The recipe supplies typed data, never SQL. Resuming a session never calls this code.
use super::*;
use rusqlite::{Connection, OpenFlags, types::Value as Cell};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Batch {
    pub(super) database: String,
    table: String,
    rows: Vec<BTreeMap<String, Value>>,
}
pub(super) fn insert(work: &Path, batch: Batch, expires: u64) -> Result<()> {
    let path = work.join(relative(&batch.database)?);
    if !path.symlink_metadata()?.is_file()
        || fs::metadata(&path)?.len() > 64 << 20
        || batch.rows.is_empty()
        || batch.rows.len() > 256
    {
        return Err("invalid demo seed size".into());
    }
    let table = id(&batch.table)?;
    if table.to_ascii_lowercase().starts_with("sqlite_") {
        return Err("invalid demo seed table".into());
    }
    let mut db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.execute_batch(
        "PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA recursive_triggers=OFF;",
    )?;
    let tx = db.transaction()?;
    let ordinary:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_list WHERE schema='main' AND name=?1 AND type='table')",[table],|r|r.get(0))?;
    if !ordinary {
        return Err("invalid demo seed table".into());
    }
    for row in batch.rows {
        if row.is_empty() || row.len() > 64 {
            return Err("invalid demo seed row".into());
        }
        let mut fields = Vec::new();
        let mut values = Vec::new();
        for (field, value) in row {
            fields.push(format!("\"{}\"", id(&field)?));
            values.push(match value {
                Value::Null => Cell::Null,
                Value::Number(n) => Cell::Integer(n.as_i64().ok_or("invalid seed integer")?),
                Value::String(s) if s == "{{expires_unix_ms}}" => {
                    Cell::Integer(expires.try_into()?)
                }
                Value::String(s) if s.len() <= 16384 && !s.contains("{{") => Cell::Text(s),
                _ => return Err("invalid demo seed field".into()),
            });
        }
        let sql = format!(
            "INSERT INTO \"{table}\" ({}) VALUES ({})",
            fields.join(","),
            vec!["?"; values.len()].join(",")
        );
        if tx.execute(&sql, rusqlite::params_from_iter(values))? != 1 {
            return Err("demo seed row was not inserted".into());
        }
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_seed_uses_session_expiry_and_rejects_sql_and_partial_batches() {
        let dir = tempfile::tempdir().unwrap();
        let db = Connection::open(dir.path().join("seed.sqlite")).unwrap();
        db.execute_batch("create table jobs(id integer primary key, until integer);")
            .unwrap();
        let run = |table: &str, rows: Value| {
            insert(
                dir.path(),
                Batch {
                    database: "seed.sqlite".into(),
                    table: table.into(),
                    rows: serde_json::from_value(rows).unwrap(),
                },
                123456,
            )
        };
        run("jobs", json!([{"id":1,"until":"{{expires_unix_ms}}"}])).unwrap();
        assert!(run("jobs", json!([{"id":2},{"id":1}])).is_err());
        assert!(run("jobs; drop table jobs", json!([{"id":4}])).is_err());
        assert!(run("jobs", json!([{"id":4,"until":"{{secret:example}}"}])).is_err());
        assert_eq!(
            db.query_row("select count(*),max(until) from jobs", [], |r| Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?
            )))
            .unwrap(),
            (1, 123456)
        );
    }
}
