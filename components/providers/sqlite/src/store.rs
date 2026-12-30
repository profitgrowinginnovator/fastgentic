use crate::fastgentic::runtime::types::{Context, ErrorCode};
use fastgentic_contracts::execution::{Request, Response};
use rusqlite::{
    Connection, TransactionBehavior, params_from_iter,
    types::{Value as Sql, ValueRef},
};
use serde_json::Value;
#[path = "../../execution-store.rs"]
pub(super) mod lifecycle;
type Result<T> = std::result::Result<T, ErrorCode>;
const AUDIT_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS execution_audit(tenant TEXT NOT NULL,execution TEXT NOT NULL,handle TEXT NOT NULL,seq BIGINT NOT NULL,at_ms BIGINT NOT NULL,body TEXT NOT NULL,checksum TEXT NOT NULL,PRIMARY KEY(tenant,execution,seq),UNIQUE(tenant,handle,seq));
CREATE INDEX IF NOT EXISTS audit_started ON execution_audit(tenant,seq,at_ms,handle);
CREATE INDEX IF NOT EXISTS audit_cursor ON execution_audit(tenant,handle,checksum);
CREATE TRIGGER IF NOT EXISTS audit_no_update BEFORE UPDATE ON execution_audit BEGIN SELECT RAISE(ABORT,'audit is append only'); END;
CREATE TRIGGER IF NOT EXISTS audit_no_delete BEFORE DELETE ON execution_audit BEGIN SELECT RAISE(ABORT,'audit is append only'); END;";
fn database_error(_: rusqlite::Error) -> ErrorCode {
    ErrorCode::Unavailable
}
impl lifecycle::Transaction for rusqlite::Transaction<'_> {
    const CONVERSATION: &'static str = "json_extract(record,'$.conversation')";
    const OUTBOX_EXECUTION: &'static str = "json_extract(payload,'$.execution')";
    const WAITING_SQL: &'static str = "SELECT id FROM executions WHERE tenant=$1 AND status='Waiting' AND (record ->> 'route')=$2 AND (record ->> 'subscription')=$3 ORDER BY rowid LIMIT 25";
    const READY_SQL: &'static str = "SELECT id FROM executions WHERE tenant=$1 AND (status='Runnable' OR (status='Running' AND CAST(record ->> 'lease_until' AS BIGINT)<=$2)) ORDER BY rowid LIMIT $3";
    fn run(&mut self, sql: &str, params: &[Value]) -> Result<Vec<Vec<Value>>> {
        let params = params
            .iter()
            .map(|value| match value {
                Value::Null => Ok(Sql::Null),
                Value::String(s) => Ok(Sql::Text(s.clone())),
                Value::Number(n) => n.as_i64().map(Sql::Integer).ok_or(ErrorCode::InvalidInput),
                _ => Err(ErrorCode::InvalidInput),
            })
            .collect::<Result<Vec<_>>>()?;
        let mut statement = self.prepare(sql).map_err(database_error)?;
        let columns = statement.column_count();
        let mut query = statement
            .query(params_from_iter(params))
            .map_err(database_error)?;
        let mut rows = Vec::new();
        while let Some(row) = query.next().map_err(database_error)? {
            let mut values = Vec::with_capacity(columns);
            for i in 0..columns {
                values.push(match row.get_ref(i).map_err(database_error)? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(n) => Value::from(n),
                    ValueRef::Text(bytes) => Value::from(
                        std::str::from_utf8(bytes).map_err(|_| ErrorCode::Incompatible)?,
                    ),
                    _ => return Err(ErrorCode::Incompatible),
                });
            }
            rows.push(values);
        }
        Ok(rows)
    }
}
pub fn execute(ctx: &Context, request: Request) -> Result<Response> {
    if !ctx.scopes.iter().any(|s| s == "execution-store.manage") {
        return Err(ErrorCode::Denied);
    }

    let mut db = Connection::open("/data/executions.sqlite").map_err(database_error)?;
    let version: u32 = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(database_error)?;
    if version > 1 {
        return Err(ErrorCode::Incompatible);
    }
    if version == 0 {
        let tables:u32=db.query_row("SELECT count(*) FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%'",[],|row|row.get(0)).map_err(database_error)?;
        if tables != 0 {
            return Err(ErrorCode::Incompatible);
        }
        db.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; BEGIN IMMEDIATE;
        CREATE TABLE executions(tenant TEXT NOT NULL,id TEXT NOT NULL,record TEXT NOT NULL,status TEXT NOT NULL,revision INTEGER NOT NULL,fence INTEGER NOT NULL,parent TEXT,PRIMARY KEY(tenant,id));
        CREATE TABLE events(tenant TEXT NOT NULL,event_id TEXT NOT NULL,body TEXT NOT NULL,PRIMARY KEY(tenant,event_id));
        CREATE TABLE outbox(tenant TEXT NOT NULL,event_id TEXT NOT NULL,payload TEXT NOT NULL,delivered INTEGER NOT NULL,PRIMARY KEY(tenant,event_id));
        CREATE TABLE timers(tenant TEXT NOT NULL,execution TEXT NOT NULL,due INTEGER NOT NULL,revision INTEGER NOT NULL,payload TEXT NOT NULL,PRIMARY KEY(tenant,execution));
        CREATE TABLE effects(tenant TEXT NOT NULL,execution TEXT NOT NULL,effect_id TEXT NOT NULL,target TEXT NOT NULL,input_digest TEXT NOT NULL,state TEXT NOT NULL,receipt TEXT,resolved_by TEXT,PRIMARY KEY(tenant,execution,effect_id)); PRAGMA user_version=1; COMMIT;") .map_err(database_error)?;
    } else {
        let journal: String = db
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .map_err(database_error)?;
        if journal != "delete" {
            return Err(ErrorCode::Incompatible);
        }
        for statement in [
            "SELECT record,status,revision,fence,parent FROM executions LIMIT 0",
            "SELECT event_id,body FROM events LIMIT 0",
            "SELECT event_id,payload,delivered FROM outbox LIMIT 0",
            "SELECT execution,due,revision,payload FROM timers LIMIT 0",
            "SELECT execution,effect_id,target,input_digest,state,receipt,resolved_by FROM effects LIMIT 0",
        ] {
            db.prepare(statement).map_err(|_| ErrorCode::Incompatible)?;
        }
    }
    db.execute_batch("PRAGMA synchronous=FULL; PRAGMA temp_store=MEMORY;")
        .map_err(database_error)?;
    let mut tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(database_error)?;
    tx.execute_batch(AUDIT_SCHEMA).map_err(database_error)?;
    let result = lifecycle::transition(&mut tx, ctx, request, rusqlite::version(), "sqlite")?;
    tx.commit().map_err(database_error)?;
    Ok(result)
}

// A signed adapter may cancel an owned child of its own submission route. This
// path never accepts an owner from the wire or grants general store management.
#[cfg(feature = "execution-history")]
pub(super) fn history_transitions(
    tx: &mut rusqlite::Transaction<'_>,
    tenant: &str,
    execution: &str,
    after: Option<String>,
) -> Result<fastgentic_contracts::execution::TransitionPage> {
    lifecycle::transitions(tx, tenant, execution, after)
}

#[cfg(feature = "execution-history")]
pub fn cancel_child(ctx: &Context, input: &[u8]) -> Result<Vec<u8>> {
    use fastgentic_contracts::execution::Status;
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Child {
        execution: String,
        parent_route: String,
        target: String,
        contract: String,
    }
    let child: Child = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    for field in [
        &child.execution,
        &child.parent_route,
        &child.target,
        &child.contract,
    ] {
        if field.is_empty() || field.len() > 160 {
            return Err(ErrorCode::InvalidInput);
        }
    }
    if ![
        format!("cancel:{}", child.target),
        format!("delegate:{}", child.target),
        format!("control-children:{}", child.parent_route),
    ]
    .iter()
    .all(|grant| ctx.scopes.contains(grant))
    {
        return Err(ErrorCode::Denied);
    }
    let mut db = Connection::open_with_flags(
        "/data/executions.sqlite",
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
    )
    .map_err(database_error)?;
    let mode: String = db
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .map_err(database_error)?;
    let version: u32 = db
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(database_error)?;
    if version != 1 || mode != "delete" {
        return Err(ErrorCode::Incompatible);
    }
    db.execute_batch("PRAGMA synchronous=FULL; PRAGMA temp_store=MEMORY;")
        .map_err(database_error)?;
    let mut tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(database_error)?;
    tx.execute_batch(AUDIT_SCHEMA).map_err(database_error)?;
    let record =
        lifecycle::lookup(&mut tx, &ctx.tenant, &child.execution)?.ok_or(ErrorCode::Denied)?;
    let parent_id = record.parent.as_deref().ok_or(ErrorCode::Denied)?;
    let parent = lifecycle::lookup(&mut tx, &ctx.tenant, parent_id)?.ok_or(ErrorCode::Denied)?;
    if record.actor != ctx.actor
        || parent.actor != ctx.actor
        || parent.route != child.parent_route
        || record.contract != child.contract
        || record.route != child.target
    {
        return Err(ErrorCode::Denied);
    }
    match record.status {
        Status::Runnable | Status::Waiting => {
            lifecycle::cancel_owned(&mut tx, ctx, &record.id, &ctx.actor, record.revision)?;
        }
        Status::Cancelled => {}
        _ => return Err(ErrorCode::Conflict),
    }
    tx.commit().map_err(database_error)?;
    serde_json::to_vec(
        &serde_json::json!({"execution":record.id,"parent":parent_id,"status":"cancelled"}),
    )
    .map_err(|_| ErrorCode::Internal)
}
