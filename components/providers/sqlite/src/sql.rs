//! Only plan-pinned generated operations or operator-installed legacy statements may run.
#[path = "../../catalog.rs"]
mod catalog;
use fastgentic_records::catalog::{Database, Error, Request, Rows};
struct Local<'a, 'db>(&'a mut rusqlite::Transaction<'db>);
impl Database for Local<'_, '_> {
    fn postgres(&self) -> bool {
        false
    }
    fn query(&mut self, sql: &str, args: &[Value]) -> Result<Rows, Error> {
        // SQLite numbers named parameters by first appearance. Preserve the
        // explicit positional numbering even for UPDATE ... WHERE bindings.
        crate::store::lifecycle::Transaction::run(self.0, &sql.replace('$', "?"), args)
            .map_err(|_| Error::Conflict)
    }
}
use crate::fastgentic::runtime::types::{Context, ErrorCode};
use rusqlite::{
    Connection, params_from_iter,
    types::{Value as Sql, ValueRef},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Read;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Query {
    statement: String,
    parameters: Vec<Value>,
    #[serde(default)]
    read_only: Option<bool>,
    #[serde(default)]
    columns: Option<Vec<(String, ColumnType)>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum ColumnType {
    Text,
    Integer,
    Boolean,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Operation {
    Single(Query),
    Batch(Batch),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    statements: Vec<Query>,
    schema_version: u32,
    #[serde(default)]
    migrate_to: Option<u32>,
}
fn statement(ctx: &Context, q: &Query) -> Result<String, ErrorCode> {
    if q.statement.is_empty()
        || q.statement.len() > 80
        || !q
            .statement
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || q.parameters.len() > 32
    {
        return Err(ErrorCode::InvalidInput);
    }
    if !ctx.scopes.contains(&format!("sql:{}", q.statement))
        || !ctx.scopes.iter().any(|s| s == "fs:sql")
    {
        return Err(ErrorCode::Denied);
    }
    let mut sql = String::new();
    std::fs::File::open(format!("/statements/{}.sql", q.statement))
        .map_err(|_| ErrorCode::Unavailable)?
        .take(8193)
        .read_to_string(&mut sql)
        .map_err(|_| ErrorCode::Incompatible)?;
    if sql.len() > 8192 {
        return Err(ErrorCode::Exhausted);
    }
    Ok(sql)
}
fn run(tx: &rusqlite::Transaction, q: Query, sql: &str) -> Result<Value, ErrorCode> {
    let params = q
        .parameters
        .into_iter()
        .map(|v| match v {
            Value::Null => Ok(Sql::Null),
            Value::String(s) => Ok(Sql::Text(s)),
            Value::Bool(b) => Ok(Sql::Integer(i64::from(b))),
            Value::Number(n) => n.as_i64().map(Sql::Integer).ok_or(ErrorCode::InvalidInput),
            _ => Err(ErrorCode::InvalidInput),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut result = Vec::new();
    let mut bytes = 0;
    {
        let mut stmt = tx.prepare(sql).map_err(|_| ErrorCode::Incompatible)?;
        if q.read_only.is_some_and(|read| read != stmt.readonly()) {
            return Err(ErrorCode::Incompatible);
        }
        let count = stmt.column_count();
        if count > 32 {
            return Err(ErrorCode::Exhausted);
        }
        if let Some(columns) = &q.columns
            && (columns.len() != count
                || columns
                    .iter()
                    .enumerate()
                    .any(|(i, (name, _))| stmt.column_name(i).ok() != Some(name.as_str())))
        {
            return Err(ErrorCode::Incompatible);
        }
        let mut rows = stmt
            .query(params_from_iter(params))
            .map_err(|_| ErrorCode::InvalidInput)?;
        while let Some(row) = rows.next().map_err(|_| ErrorCode::Conflict)? {
            let mut record = Vec::new();
            for i in 0..count {
                let v = match row.get_ref(i).map_err(|_| ErrorCode::Incompatible)? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(n) => json!(n),
                    ValueRef::Text(b) if b.len() <= 8192 => {
                        json!(std::str::from_utf8(b).map_err(|_| ErrorCode::Incompatible)?)
                    }
                    _ => return Err(ErrorCode::Incompatible),
                };
                let v = match q.columns.as_ref().map(|cols| &cols[i].1) {
                    None => v,
                    Some(ColumnType::Text) if v.is_string() => v,
                    Some(ColumnType::Integer) if v.is_i64() => v,
                    Some(ColumnType::Boolean) if v == 1 => Value::Bool(true),
                    Some(ColumnType::Boolean) if v == 0 => Value::Bool(false),
                    _ => return Err(ErrorCode::Incompatible),
                };
                bytes += v.to_string().len();
                if bytes > 24000 {
                    return Err(ErrorCode::Exhausted);
                }
                record.push(v);
            }
            if result.len() >= 128 {
                return Err(ErrorCode::Exhausted);
            }
            result.push(record)
        }
    }
    Ok(json!({"rows":result}))
}
pub fn execute(ctx: &Context, input: &[u8]) -> Result<Vec<u8>, ErrorCode> {
    use sha2::{Digest, Sha256};
    if let Ok(request) = serde_json::from_slice::<Request>(input) {
        let dry = request.authorize(&ctx.scopes).map_err(catalog::map)?;
        let mut db =
            Connection::open("/data/business.sqlite").map_err(|_| ErrorCode::Unavailable)?;
        db.execute_batch("PRAGMA foreign_keys=ON")
            .map_err(|_| ErrorCode::Unavailable)?;
        let mut tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| ErrorCode::Unavailable)?;
        let result = request
            .execute(&mut Local(&mut tx), &ctx.tenant, &ctx.actor, &ctx.scopes)
            .map_err(catalog::map)?;
        let bytes = serde_json::to_vec(&result).map_err(|_| ErrorCode::Internal)?;
        if bytes.len() > 24000 {
            return Err(ErrorCode::Exhausted);
        }
        if dry {
            tx.rollback().map_err(|_| ErrorCode::Unavailable)?
        } else {
            tx.commit().map_err(|_| ErrorCode::UnknownEffect)?
        }
        return Ok(bytes);
    }
    let op: Operation = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    let (queries, schema, migration, single) = match op {
        Operation::Single(q) => (vec![q], None, None, true),
        Operation::Batch(b) => (b.statements, Some(b.schema_version), b.migrate_to, false),
    };
    if queries.is_empty() || queries.len() > 16 {
        return Err(ErrorCode::InvalidInput);
    }
    let scripts = queries
        .iter()
        .map(|q| statement(ctx, q))
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(to) = migration
        && (!ctx.scopes.contains(&format!("sql:migrate:{to}"))
            || schema.and_then(|v| v.checked_add(1)) != Some(to))
    {
        return Err(ErrorCode::Denied);
    }
    let mut db = Connection::open("/data/business.sqlite").map_err(|_| ErrorCode::Unavailable)?;
    db.execute_batch("PRAGMA foreign_keys=ON")
        .map_err(|_| ErrorCode::Unavailable)?;
    let tx = db.transaction().map_err(|_| ErrorCode::Unavailable)?;
    let version: u32 = tx
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(|_| ErrorCode::Unavailable)?;
    let hash = hex::encode(Sha256::digest(
        serde_json::to_vec(&(&scripts, &queries, schema, migration))
            .map_err(|_| ErrorCode::InvalidInput)?,
    ));
    if migration == Some(version) {
        let recorded: String = tx
            .query_row(
                "SELECT digest FROM fastgentic_migration WHERE version=?",
                [version],
                |r| r.get(0),
            )
            .map_err(|_| ErrorCode::Incompatible)?;
        if recorded != hash {
            return Err(ErrorCode::Incompatible);
        }
        return Ok(json!({"version":version,"replayed":true})
            .to_string()
            .into_bytes());
    }
    if schema.is_some_and(|v| v != version) {
        return Err(ErrorCode::Incompatible);
    }
    let mut results = vec![];
    for (q, sql) in queries.into_iter().zip(scripts) {
        results.push(run(&tx, q, &sql)?);
    }
    let response = if let Some(to) = migration {
        tx.execute_batch("CREATE TABLE IF NOT EXISTS fastgentic_migration(version INTEGER PRIMARY KEY,digest TEXT NOT NULL)").map_err(|_|ErrorCode::Conflict)?;
        tx.execute(
            "INSERT INTO fastgentic_migration VALUES(?,?)",
            rusqlite::params![to, hash],
        )
        .map_err(|_| ErrorCode::Conflict)?;
        tx.pragma_update(None, "user_version", to)
            .map_err(|_| ErrorCode::Unavailable)?;
        json!({"version":to,"replayed":false})
    } else if single {
        results.pop().ok_or(ErrorCode::Internal)?
    } else {
        json!({"results":results})
    };
    let bytes = serde_json::to_vec(&response).map_err(|_| ErrorCode::Internal)?;
    if bytes.len() > 24000 {
        return Err(ErrorCode::Exhausted);
    }
    tx.commit().map_err(|_| ErrorCode::Unavailable)?;
    Ok(bytes)
}

#[cfg(test)]
#[path = "record_transitions.rs"]
mod record_transitions;

#[cfg(test)]
mod tests {
    use super::*;

    struct Interrupt<'a, 'db>(Local<'a, 'db>);
    impl Database for Interrupt<'_, '_> {
        fn postgres(&self) -> bool {
            false
        }
        fn query(&mut self, sql: &str, args: &[Value]) -> Result<Rows, Error> {
            let rows = self.0.query(sql, args)?;
            if sql.starts_with("ALTER TABLE") {
                return Err(Error::Unavailable);
            }
            Ok(rows)
        }
    }

    #[test]
    fn interruption_after_ddl_rolls_back_and_retries() {
        let mut connection = Connection::open_in_memory().unwrap();
        let first = json!({"version":1,"entities":{"book":{"fields":{"title":"text"}}}});
        let mut next = first.clone();
        next["version"] = json!(2);
        next["entities"]["book"]["fields"]["edition"] = json!("integer");
        let request = |history| {
            serde_json::from_value::<Request>(json!({
            "records":{"namespace":"library","history":history,"operation":{"op":"migrate","dry_run":false}},
            "arguments":{}
        })).unwrap()
        };
        let original = request(json!([first]));
        let upgrade = request(json!([first, next]));
        let scopes = [
            "fs:sql".into(),
            original.records.grant().unwrap(),
            upgrade.records.grant().unwrap(),
        ];
        {
            let mut tx = connection.transaction().unwrap();
            original
                .execute(&mut Local(&mut tx), "tenant", "admin", &scopes)
                .unwrap();
            tx.commit().unwrap();
        }
        let mut tx = connection.transaction().unwrap();
        assert_eq!(
            upgrade.execute(&mut Interrupt(Local(&mut tx)), "tenant", "admin", &scopes),
            Err(Error::Unavailable)
        );
        drop(tx);
        assert!(
            connection
                .prepare("SELECT c_edition FROM fg7library_e_book")
                .is_err()
        );
        for _ in 0..2 {
            let mut tx = connection.transaction().unwrap();
            upgrade
                .execute(&mut Local(&mut tx), "tenant", "admin", &scopes)
                .unwrap();
            tx.commit().unwrap();
        }
        assert!(
            connection
                .prepare("SELECT c_edition FROM fg7library_e_book")
                .is_ok()
        );
        assert_eq!(
            connection
                .query_row("SELECT COUNT(*) FROM fg7library_schema", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            2
        );
    }
}
