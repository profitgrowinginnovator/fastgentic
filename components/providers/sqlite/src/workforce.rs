use crate::{Context, ErrorCode};
use rusqlite::{Connection, OpenFlags, OptionalExtension, named_params};
use serde::Deserialize;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Claim {
    task: String,
    revision: u32,
}

pub fn claim(context: &Context, bytes: &[u8]) -> Result<Vec<u8>, ErrorCode> {
    if !["workforce:claim", "fs:workforce"]
        .iter()
        .all(|required| context.scopes.iter().any(|scope| scope == required))
    {
        return Err(ErrorCode::Denied);
    }
    let lease_ms = crate::sla::profile(context)?;
    #[cfg(not(feature = "audited-workforce"))]
    if lease_ms.is_some() {
        return Err(ErrorCode::Incompatible);
    }
    let claim: Claim = serde_json::from_slice(bytes).map_err(|_| ErrorCode::InvalidInput)?;
    if claim.task.is_empty() || claim.task.len() > 128 {
        return Err(ErrorCode::InvalidInput);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ErrorCode::Unavailable)?
        .as_millis();
    let now = i64::try_from(now).map_err(|_| ErrorCode::Unavailable)?;
    let db = Connection::open_with_flags("/data/workforce.db", OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|_| ErrorCode::Unavailable)?;
    #[cfg(feature = "audited-workforce")]
    let tx = db
        .unchecked_transaction()
        .map_err(|_| ErrorCode::Unavailable)?;
    #[cfg(feature = "audited-workforce")]
    let claim_db = &tx;
    #[cfg(not(feature = "audited-workforce"))]
    let claim_db = &db;
    let revision: u32 = claim_db.query_row(
        include_str!("../workforce/claim.sql"),
        named_params! {":tenant":context.tenant, ":actor":context.actor, ":now":now, ":task":claim.task, ":revision":claim.revision},
        |row| row.get(0),
    ).optional().map_err(|_| ErrorCode::Unavailable)?.ok_or(ErrorCode::Denied)?;
    #[cfg(feature = "audited-workforce")]
    {
        tx.execute("INSERT INTO review_history(tenant,task,revision,actor,action,artifact) VALUES(?,?,?,?,'claim',NULL)",
            rusqlite::params![context.tenant,claim.task,revision,context.actor]).map_err(|_|ErrorCode::Unavailable)?;
        if let Some(lease_ms) = lease_ms {
            crate::sla::install(
                &tx,
                &context.tenant,
                &claim.task,
                (&context.actor, revision, "claim"),
                now,
                lease_ms,
            )?;
        }
        tx.commit().map_err(|_| ErrorCode::Unavailable)?;
    }
    Ok(serde_json::json!({"task":claim.task, "revision":revision})
        .to_string()
        .into_bytes())
}

pub fn list(context: &Context, list: &str) -> Result<Vec<u8>, ErrorCode> {
    let peer_reviews = list == "list_peer_reviews";
    if peer_reviews && !context.scopes.iter().any(|s| s == "workforce:peer") {
        return Err(ErrorCode::Denied);
    }
    if !["workforce:list", "fs:workforce"]
        .iter()
        .all(|scope| context.scopes.iter().any(|s| s == scope))
    {
        return Err(ErrorCode::Denied);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ErrorCode::Unavailable)?
        .as_millis();
    let db = Connection::open_with_flags("/data/workforce.db", OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|_| ErrorCode::Unavailable)?;
    let mut query = db.prepare("SELECT o.task,o.revision,r.original,o.assignee,o.case_id,r.phase,r.reviewed FROM offer o JOIN worker w ON w.tenant=o.tenant AND w.firm=o.firm
        JOIN clearance c ON c.tenant=o.tenant AND c.actor=w.actor AND c.case_id=o.case_id
        JOIN qualification q ON q.tenant=o.tenant AND q.actor=w.actor AND q.skill=o.skill AND q.jurisdiction=o.jurisdiction
        JOIN review r ON r.tenant=o.tenant AND r.task=o.task
        WHERE o.tenant=?1 AND w.actor=?2 AND w.active=1 AND o.deadline>?3 AND ((?4 AND r.phase='submitted' AND r.reviewer<>w.actor) OR (NOT ?4 AND (o.assignee=w.actor OR
        (o.assignee IS NULL AND r.phase='claimed' AND w.capacity>(SELECT count(*) FROM offer held WHERE held.tenant=w.tenant AND held.assignee=w.actor AND held.deadline>?3)))))
        ORDER BY o.deadline,o.task LIMIT 32").map_err(|_|ErrorCode::Unavailable)?;
    let rows = query
        .query_map(
            rusqlite::params![
                context.tenant,
                context.actor,
                i64::try_from(now).map_err(|_| ErrorCode::Unavailable)?,
                peer_reviews
            ],
            |r| {
                let mut row =
                    serde_json::json!({"task":r.get::<_,String>(0)?,"revision":r.get::<_,u32>(1)?});
                let assigned: Option<String> = r.get(3)?;
                let case_id: String = r.get(4)?;
                if peer_reviews
                    || (list == "list_contract_reviews"
                        && assigned.as_deref() == Some(&context.actor)
                        && context.scopes.contains(&format!("fs:editor:{case_id}")))
                {
                    if !peer_reviews && r.get::<_, String>(5)? == "submitted" {
                        row["submitted"] = r.get::<_, String>(6)?.into();
                    }
                    row["original"] = r.get::<_, String>(2)?.into();
                }
                Ok(row)
            },
        )
        .map_err(|_| ErrorCode::Unavailable)?;
    let tasks = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ErrorCode::Unavailable)?;
    serde_json::to_vec(&serde_json::json!({"tasks":tasks})).map_err(|_| ErrorCode::Internal)
}
