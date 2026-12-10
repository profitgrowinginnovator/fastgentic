use crate::{Context, ErrorCode};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Assignment {
    Offer {
        case_id: String,
        original: String,
        firm: String,
        jurisdiction: String,
        skill: String,
        analysis: Option<serde_json::Value>,
        deadline: i64,
    },
    ImportReview {
        case_id: String,
        task: String,
    },
    Collect {
        case_id: String,
        original: String,
    },
}

pub fn execute(ctx: &Context, input: &[u8]) -> Result<Vec<u8>, ErrorCode> {
    let request: Assignment = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    let (case, grant) = match &request {
        Assignment::Offer { case_id, .. } => (case_id, "offer"),
        Assignment::ImportReview { case_id, .. } => (case_id, "collaborate"),
        Assignment::Collect { case_id, .. } => (case_id, "collect"),
    };
    if !ctx.scopes.contains(&format!("workforce:{grant}:{case}"))
        || !ctx.scopes.iter().any(|s| s == "fs:workforce")
    {
        return Err(ErrorCode::Denied);
    }
    let mut db =
        Connection::open_with_flags("/data/workforce.db", OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|_| ErrorCode::Unavailable)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| ErrorCode::Unavailable)?;
    let task = &ctx.execution;
    let response = match request {
        Assignment::Offer {
            case_id,
            original,
            firm,
            jurisdiction,
            skill,
            analysis,
            deadline,
        } => {
            if original.len() != 64
                || !original.bytes().all(|c| c.is_ascii_hexdigit())
                || [case_id.as_str(), &firm, &jurisdiction, &skill]
                    .iter()
                    .any(|s| s.is_empty() || s.len() > 128)
            {
                return Err(ErrorCode::InvalidInput);
            }
            tx.execute("INSERT INTO offer(tenant,task,case_id,firm,jurisdiction,skill,deadline) VALUES(?,?,?,?,?,?,?) ON CONFLICT(tenant,task) DO NOTHING",params![ctx.tenant,task,case_id,firm,jurisdiction,skill,deadline]).map_err(|_|ErrorCode::Unavailable)?;
            tx.execute("INSERT INTO review(tenant,task,original) VALUES(?,?,?) ON CONFLICT(tenant,task) DO NOTHING",params![ctx.tenant,task,original]).map_err(|_|ErrorCode::Unavailable)?;
            let matches:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM offer JOIN review USING(tenant,task) WHERE tenant=? AND task=? AND case_id=? AND firm=? AND jurisdiction=? AND skill=? AND deadline=? AND original=?)",params![ctx.tenant,task,case_id,firm,jurisdiction,skill,deadline,original],|r|r.get(0)).map_err(|_|ErrorCode::Unavailable)?;
            if !matches {
                return Err(ErrorCode::Conflict);
            }
            if let Some(value) = analysis {
                tx.execute(
                    "INSERT INTO case_analysis VALUES(?,?,?) ON CONFLICT DO NOTHING",
                    params![ctx.tenant, task, value.to_string()],
                )
                .map_err(|_| ErrorCode::Unavailable)?;
            }
            json!({"task":task})
        }
        Assignment::ImportReview { case_id, task } => {
            if !ctx.scopes.contains(&format!("fs:editor:{case_id}"))
                || case_id.is_empty()
                || !case_id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            {
                return Err(ErrorCode::Denied);
            }
            let (original, reviewed) = verified_versions(&case_id)?;
            let authorized:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM offer JOIN review USING(tenant,task) WHERE tenant=? AND case_id=? AND task=? AND original=? AND phase='claimed' AND assignee IS NOT NULL)",params![ctx.tenant,case_id,task,original],|r|r.get(0)).map_err(|_|ErrorCode::Unavailable)?;
            if !authorized {
                return Err(ErrorCode::Denied);
            }
            tx.execute(
                "INSERT INTO document_version VALUES(?,?,?,?) ON CONFLICT DO NOTHING",
                params![ctx.tenant, task, original, reviewed],
            )
            .map_err(|_| ErrorCode::Unavailable)?;
            json!({"original":original,"reviewed":reviewed})
        }
        Assignment::Collect { case_id, original } => {
            let row=tx.query_row("SELECT phase,reviewed,reviewer,peer,draft FROM review JOIN offer USING (tenant,task) WHERE tenant=? AND task=? AND case_id=? AND original=?", params![ctx.tenant,task,case_id,original],|r| Ok((r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?,r.get::<_,Option<String>>(2)?,r.get::<_,Option<String>>(3)?,r.get::<_,Option<String>>(4)?))).optional().map_err(|_|ErrorCode::Unavailable)?.ok_or(ErrorCode::Denied)?;
            if row.0 == "cancelled" {
                json!({"phase":"cancelled","case_id":case_id,"original":original})
            } else if row.0 != "completed" {
                json!({"phase":"pending"})
            } else {
                json!({"phase":"completed","case_id":case_id,"original":original,"reviewed":row.1,"reviewer":row.2,"peer":row.3,"findings":row.4,"structured_findings":[{"document":original,"reviewed":row.1,"author":row.2,"text":row.4}],"outstanding_enquiries":crate::review::enquiries(&tx,&ctx.tenant,task)?})
            }
        }
    };
    tx.commit().map_err(|_| ErrorCode::Unavailable)?;
    Ok(response.to_string().into_bytes())
}

pub(crate) fn verified_versions(case_id: &str) -> Result<(String, String), ErrorCode> {
    if case_id.is_empty()
        || !case_id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err(ErrorCode::Denied);
    }
    let folder = std::path::Path::new("/editor").join(case_id);
    let report: serde_json::Value =
        serde_json::from_slice(&read_file(&folder.join("editor.json"), 4096)?)
            .map_err(|_| ErrorCode::Incompatible)?;
    use sha2::{Digest, Sha256};
    let original = hex::encode(Sha256::digest(read_file(
        &folder.join("original.docx"),
        8 << 20,
    )?));
    let reviewed = hex::encode(Sha256::digest(read_file(
        &folder.join("reviewed.docx"),
        8 << 20,
    )?));
    if report["reopened_changes"].as_u64().unwrap_or(0) == 0
        || report["original"] != original
        || report["reviewed"] != reviewed
        || original == reviewed
    {
        return Err(ErrorCode::Conflict);
    }
    Ok((original, reviewed))
}

pub(crate) fn read_file(path: &std::path::Path, limit: u64) -> Result<Vec<u8>, ErrorCode> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| ErrorCode::Unavailable)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ErrorCode::Unavailable)?;
    if bytes.len() as u64 > limit {
        return Err(ErrorCode::Exhausted);
    }
    Ok(bytes)
}
