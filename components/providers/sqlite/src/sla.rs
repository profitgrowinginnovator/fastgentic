//! Optional bounded claim SLA for explicitly provisioned demo profiles.
//! The overall task deadline and production wall clock are unchanged.
use crate::{Context, ErrorCode};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use std::io::Read;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    schema_version: u32,
    mode: String,
    lease_ms: i64,
}
pub fn profile(ctx: &Context) -> Result<Option<i64>, ErrorCode> {
    if !ctx.scopes.iter().any(|s| s == "workforce:sla-profile") {
        return Ok(None);
    }
    if !ctx.scopes.iter().any(|s| s == "fs:sla-profile") {
        return Err(ErrorCode::Denied);
    }
    let mut bytes = Vec::with_capacity(1025);
    std::fs::File::open("/control/sla.json")
        .map_err(|_| ErrorCode::Unavailable)?
        .take(1025)
        .read_to_end(&mut bytes)
        .map_err(|_| ErrorCode::Unavailable)?;
    if bytes.len() > 1024 {
        return Err(ErrorCode::InvalidInput);
    }
    let p: Profile = serde_json::from_slice(&bytes).map_err(|_| ErrorCode::InvalidInput)?;
    if p.schema_version != 1 || p.mode != "bounded-demo-sla" || !(100..=60000).contains(&p.lease_ms)
    {
        return Err(ErrorCode::Incompatible);
    }
    Ok(Some(p.lease_ms))
}
fn exists(db: &Connection) -> Result<bool, ErrorCode> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='claim_lease')",
        [],
        |r| r.get(0),
    )
    .map_err(|_| ErrorCode::Unavailable)
}
pub fn current(
    db: &Connection,
    tenant: &str,
    task: &str,
    actor: &str,
    now: i64,
) -> Result<bool, ErrorCode> {
    if !exists(db)? {
        return Ok(true);
    }
    let row = db
        .query_row(
            "SELECT actor,deadline FROM claim_lease WHERE tenant=? AND task=?",
            params![tenant, task],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )
        .optional()
        .map_err(|_| ErrorCode::Unavailable)?;
    Ok(row.is_none_or(|(holder, deadline)| holder == actor && now < deadline))
}
pub fn due(db: &Connection, tenant: &str, task: &str, now: i64) -> Result<bool, ErrorCode> {
    if !exists(db)? {
        return Ok(false);
    }
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM claim_lease WHERE tenant=? AND task=? AND deadline<=?)",
        params![tenant, task, now],
        |r| r.get(0),
    )
    .map_err(|_| ErrorCode::Unavailable)
}
pub fn install(
    db: &Connection,
    tenant: &str,
    task: &str,
    assignment: (&str, u32, &str),
    now: i64,
    lease_ms: i64,
) -> Result<i64, ErrorCode> {
    let (actor, revision, action) = assignment;
    let deadline = now.checked_add(lease_ms).ok_or(ErrorCode::InvalidInput)?;
    db.execute("INSERT INTO claim_lease VALUES(?,?,?,?,?,?) ON CONFLICT(tenant,task) DO UPDATE SET actor=excluded.actor,claim_revision=excluded.claim_revision,deadline=excluded.deadline,lease_ms=excluded.lease_ms",params![tenant,task,actor,revision,deadline,lease_ms]).map_err(|_|ErrorCode::Unavailable)?;
    db.execute(
        "INSERT INTO claim_lease_history VALUES(?,?,?,?,?,?)",
        params![tenant, task, revision, actor, deadline, action],
    )
    .map_err(|_| ErrorCode::Unavailable)?;
    Ok(deadline)
}
