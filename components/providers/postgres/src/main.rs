wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::Read, net::SocketAddr};
#[path = "../../catalog.rs"]
mod catalog;
mod client;
use fastgentic_records::catalog::{Database, Error, Request, Rows};
impl Database for client::Client {
    fn postgres(&self) -> bool {
        true
    }
    fn query(&mut self, sql: &str, args: &[Value]) -> Result<Rows, Error> {
        self.state_query(sql, args).map_err(|e| match e {
            ErrorCode::Conflict => Error::Conflict,
            ErrorCode::Exhausted => Error::Limit,
            _ => Error::Unavailable,
        })
    }
}
mod store;
type Column = (String, String);
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    tenant: String,
    endpoint: SocketAddr,
    server_name: String,
    database: String,
    user: String,
    statements: BTreeMap<String, Statement>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Statement {
    sql: String,
    read_only: bool,
    columns: Vec<Column>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Query {
    statement: String,
    parameters: Vec<Value>,
    read_only: Option<bool>,
    columns: Option<Vec<Column>>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Input {
    Single(Query),
    Batch(Batch),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    statements: Vec<Query>,
    schema_version: u32,
    migrate_to: Option<u32>,
}
fn file(name: &str, limit: u64) -> Result<Vec<u8>, ErrorCode> {
    let mut bytes = Vec::new();
    std::fs::File::open(std::path::Path::new("/binding").join(name))
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|_| ErrorCode::Unavailable)?;
    if bytes.len() as u64 > limit {
        return Err(ErrorCode::Exhausted);
    }
    Ok(bytes)
}
fn execute(ctx: &Context, input: &[u8]) -> Result<Value, ErrorCode> {
    if !ctx.scopes.iter().any(|s| s == "fs:sql") {
        return Err(ErrorCode::Denied);
    }
    let binding: Binding = serde_json::from_slice(&file("config.json", 65536)?)
        .map_err(|_| ErrorCode::Incompatible)?;
    if binding.tenant != ctx.tenant {
        return Err(ErrorCode::Denied);
    }
    if let Ok(request) = serde_json::from_slice::<Request>(input) {
        let dry = request.authorize(&ctx.scopes).map_err(catalog::map)?;
        let mut db = client::Client::connect(&binding)?;
        db.query("BEGIN", &[], None)?;
        db.query("SET LOCAL statement_timeout='5s'", &[], None)?;
        db.query(
            "SET LOCAL idle_in_transaction_session_timeout='10s'",
            &[],
            None,
        )?;
        db.query("SET LOCAL search_path=fastgentic_records", &[], None)?;
        let result = request
            .execute(&mut db, &ctx.tenant, &ctx.actor, &ctx.scopes)
            .map_err(catalog::map)?;
        if result.to_string().len() > 24000 {
            return Err(ErrorCode::Exhausted);
        }
        db.query(if dry { "ROLLBACK" } else { "COMMIT" }, &[], None)
            .map_err(|_| ErrorCode::UnknownEffect)?;
        return Ok(result);
    }
    let (queries, version, migration) =
        match serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)? {
            Input::Single(q) => (vec![q], None, None),
            Input::Batch(b) => (b.statements, Some(b.schema_version), b.migrate_to),
        };
    if queries.is_empty() || queries.len() > 16 {
        return Err(ErrorCode::InvalidInput);
    }
    let mut scripts = Vec::new();
    for q in &queries {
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
        if !ctx.scopes.contains(&format!("sql:{}", q.statement)) {
            return Err(ErrorCode::Denied);
        }
        let stmt = binding
            .statements
            .get(&q.statement)
            .ok_or(ErrorCode::Incompatible)?;
        if stmt.sql.len() > 8192
            || q.read_only.is_some_and(|r| r != stmt.read_only)
            || q.columns.as_ref().is_some_and(|cols| cols != &stmt.columns)
        {
            return Err(ErrorCode::Incompatible);
        }
        scripts.push(stmt);
    }
    if let Some(to) = migration
        && (version.and_then(|v| v.checked_add(1)) != Some(to)
            || !ctx.scopes.contains(&format!("sql:migrate:{to}")))
    {
        return Err(ErrorCode::Denied);
    }
    let mut conn = client::Client::connect(&binding)?;
    let all_read = scripts.iter().all(|s| s.read_only) && migration.is_none();
    conn.query(
        if all_read { "BEGIN READ ONLY" } else { "BEGIN" },
        &[],
        None,
    )?;
    conn.query("SET LOCAL statement_timeout = '5s'", &[], None)?;
    conn.query(
        "SET LOCAL idle_in_transaction_session_timeout = '10s'",
        &[],
        None,
    )?;
    // The version check and the statements it authorizes share one schema epoch.
    // An access-share lock is permitted inside a PostgreSQL read-only transaction.
    conn.query(
        if migration.is_some() {
            "LOCK TABLE fastgentic_schema IN ACCESS EXCLUSIVE MODE"
        } else {
            "LOCK TABLE fastgentic_schema IN ACCESS SHARE MODE"
        },
        &[],
        None,
    )?;
    let mut replay = false;
    let mut digest = String::new();
    if let Some(expected) = version {
        let state = conn.query(
            "SELECT version, digest FROM fastgentic_schema WHERE singleton",
            &[],
            None,
        )?;
        let [row] = state.as_slice() else {
            return Err(ErrorCode::Incompatible);
        };
        let [current, previous] = row.as_slice() else {
            return Err(ErrorCode::Incompatible);
        };
        if migration.is_some() {
            use sha2::{Digest, Sha256};
            digest = hex::encode(Sha256::digest(
                serde_json::to_vec(&(&queries, &scripts, version, migration))
                    .map_err(|_| ErrorCode::Internal)?,
            ));
            replay =
                migration.map(u64::from) == current.as_u64() && previous.as_str() == Some(&digest);
        }
        if !replay && current.as_u64() != Some(expected.into()) {
            return Err(ErrorCode::Incompatible);
        }
    }
    let mut results = Vec::new();
    if !replay {
        for (q, s) in queries.iter().zip(scripts) {
            let rows = conn.query(&s.sql, &q.parameters, Some(&s.columns))?;
            results.push(json!({"rows":rows}));
        }
        if let Some(to) = migration {
            conn.query(
                "UPDATE fastgentic_schema SET version=$1,digest=$2 WHERE singleton",
                &[Value::from(to), Value::from(digest)],
                None,
            )?;
        }
    }
    let out = if let Some(to) = migration {
        json!({"version":to,"replayed":replay})
    } else if version.is_some() {
        json!({"results":results})
    } else {
        results.pop().ok_or(ErrorCode::Internal)?
    };
    if out.to_string().len() > 24000 {
        return Err(ErrorCode::Exhausted);
    }
    conn.query("COMMIT", &[], None)
        .map_err(|_| ErrorCode::UnknownEffect)?;
    Ok(out)
}
struct Postgres;
impl exports::fastgentic::runtime::application::Guest for Postgres {
    fn describe() -> Vec<u8> {
        br#"{"provider":"postgres","contract":"local.sql@1"}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        let response = match ctx.capability.as_str() {
            "execution-store" => store::execute(&ctx, &input)
                .and_then(|r| serde_json::to_vec(&r).map_err(|_| ErrorCode::Internal)),
            "sql" => execute(&ctx, &input).map(|v| v.to_string().into_bytes()),
            _ => Err(ErrorCode::Incompatible),
        };
        match response {
            Ok(bytes) => StepResult::Completed(bytes),
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}
export!(Postgres);
fn main() {}
