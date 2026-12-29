//! All state transitions use a PostgreSQL transaction. A row lock serializes writers
//! for this tenant across host processes, including tree-wide cancellation.
use super::{Binding, Context, ErrorCode, Value, client::Client, file};
use fastgentic_contracts::execution::{Request, Response};

#[path = "../../execution-store.rs"]
mod lifecycle;

impl lifecycle::Transaction for Client {
    const CONVERSATION: &'static str = "(record::jsonb ->> 'conversation')";
    const OUTBOX_EXECUTION: &'static str = "(payload::jsonb ->> 'execution')";
    const WAITING_SQL: &'static str = "SELECT id FROM executions WHERE tenant=$1 AND status='Waiting' AND (record::jsonb ->> 'route')=$2 AND (record::jsonb ->> 'subscription')=$3 ORDER BY rowid LIMIT 25";
    const READY_SQL: &'static str = "SELECT id FROM executions WHERE tenant=$1 AND (status='Runnable' OR (status='Running' AND CAST(record::jsonb ->> 'lease_until' AS BIGINT)<=$2)) ORDER BY rowid LIMIT $3";
    fn run(&mut self, sql: &str, params: &[Value]) -> Result<Vec<Vec<Value>>, ErrorCode> {
        self.state_query(sql, params)
    }
}

pub fn execute(ctx: &Context, input: &[u8]) -> Result<Response, ErrorCode> {
    if !ctx.scopes.iter().any(|s| s == "execution-store.manage")
        || !ctx.scopes.iter().any(|s| s == "fs:execution-store")
    {
        return Err(ErrorCode::Denied);
    }
    let binding: Binding = serde_json::from_slice(&file("config.json", 65536)?)
        .map_err(|_| ErrorCode::Incompatible)?;
    if binding.tenant != ctx.tenant {
        return Err(ErrorCode::Denied);
    }
    let request: Request = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    let mut tx = Client::connect(&binding)?;
    tx.query("BEGIN", &[], None)?;
    tx.query("SET LOCAL statement_timeout = '5s'", &[], None)?;
    tx.query(
        "SET LOCAL idle_in_transaction_session_timeout = '10s'",
        &[],
        None,
    )?;
    tx.query(
        "SET LOCAL search_path = pg_catalog, fastgentic_state",
        &[],
        None,
    )?;
    let meta = tx.query(
        "SELECT schema_version FROM tenants WHERE tenant=$1 FOR UPDATE",
        &[Value::from(ctx.tenant.as_str())],
        None,
    )?;
    match meta.as_slice() {
        [] => return Err(ErrorCode::Denied),
        [row] if row.as_slice() == [Value::from(1)] => {}
        _ => return Err(ErrorCode::Incompatible),
    }
    let response =
        lifecycle::transition(&mut tx, ctx, request, env!("CARGO_PKG_VERSION"), "postgres")?;
    tx.query("COMMIT", &[], None)
        .map_err(|_| ErrorCode::UnknownEffect)?;
    Ok(response)
}
