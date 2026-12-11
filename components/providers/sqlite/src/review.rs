use crate::{Context, ErrorCode};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    task: String,
    revision: u32,
    original: String,
    action: Action,
    request_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Open,
    DownloadOriginal,
    DownloadReviewed,
    ImportAttested {
        base64: String,
    },
    AuthorizeResearch {
        case_id: String,
    },
    RecordResearch {
        case_id: String,
        child: String,
        result: serde_json::Value,
    },
    Draft {
        findings: String,
        #[serde(default)]
        outstanding_enquiries: Vec<String>,
    },
    CancelReview,
    Release,
    Escalate,
    ExpireClaim,
    Reassign {
        actor: String,
    },
    Submit {
        reviewed: String,
    },
    WithdrawSubmission {
        reviewed: String,
    },
    RequestRevision {
        reviewed: String,
    },
    PeerApprove {
        reviewed: String,
    },
}

fn has(ctx: &Context, grant: &str) -> bool {
    ctx.scopes.iter().any(|scope| scope == grant)
}

pub fn enquiries(db: &Connection, tenant: &str, task: &str) -> Result<Vec<String>, ErrorCode> {
    db.prepare("SELECT question FROM review_enquiry WHERE tenant=? AND task=? ORDER BY position")
        .and_then(|mut q| q.query_map(params![tenant, task], |r| r.get(0))?.collect())
        .map_err(|_| ErrorCode::Unavailable)
}

pub fn execute(ctx: &Context, input: &[u8]) -> Result<Vec<u8>, ErrorCode> {
    let req: Request = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    let check_only = matches!(&req.action, Action::AuthorizeResearch { .. })
        && has(ctx, "workforce:verify-claim");
    if !has(ctx, "fs:workforce") || !(has(ctx, "workforce:human") || check_only) {
        return Err(ErrorCode::Denied);
    }
    let mut db =
        Connection::open_with_flags("/data/workforce.db", OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|_| ErrorCode::Unavailable)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| ErrorCode::Unavailable)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ErrorCode::Unavailable)?
        .as_millis() as i64;
    let row=tx.query_row(
        "SELECT o.revision,o.assignee,r.original,r.phase,r.draft,r.reviewed,r.reviewer,r.peer,o.case_id FROM offer o
         JOIN review r USING(tenant,task) JOIN worker w ON w.tenant=o.tenant AND w.actor=?3 AND w.active=1 AND w.firm=o.firm
         JOIN qualification q ON q.tenant=w.tenant AND q.actor=w.actor AND q.jurisdiction=o.jurisdiction AND q.skill=o.skill
         JOIN clearance c ON c.tenant=w.tenant AND c.actor=w.actor AND c.case_id=o.case_id
         WHERE o.tenant=?1 AND o.task=?2 AND o.deadline>?4",
        params![ctx.tenant,req.task,ctx.actor,now], |r|Ok((r.get::<_,u32>(0)?,r.get::<_,Option<String>>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,Option<String>>(4)?,r.get::<_,Option<String>>(5)?,r.get::<_,Option<String>>(6)?,r.get::<_,Option<String>>(7)?,r.get::<_,String>(8)?))
    ).optional().map_err(|_|ErrorCode::Unavailable)?.ok_or(ErrorCode::Denied)?;
    let (revision, assignee, original, phase, draft, reviewed, reviewer, peer, case_id) = row;
    let assigned = assignee.as_deref() == Some(&ctx.actor);
    let peer_access = has(ctx, "workforce:peer")
        && phase == "submitted"
        && reviewer.as_deref() != Some(&ctx.actor);
    let supervisor = has(ctx, "workforce:supervise");
    if !(assigned || peer_access || supervisor || peer.as_deref() == Some(&ctx.actor)) {
        return Err(ErrorCode::Denied);
    }
    if assigned
        && phase == "claimed"
        && !matches!(req.action, Action::ExpireClaim)
        && !crate::sla::current(&tx, &ctx.tenant, &req.task, &ctx.actor, now)?
    {
        return Err(ErrorCode::Denied);
    }
    // Receipt lookup follows current assignment and directory clearance checks.
    let fingerprint = if let Some(key) = &req.request_id {
        if !assigned || !matches!(req.action, Action::Draft { .. } | Action::Submit { .. }) {
            return Err(ErrorCode::Denied);
        }
        if key.is_empty()
            || key.len() > 128
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(ErrorCode::InvalidInput);
        }
        use sha2::{Digest, Sha256};
        let value: serde_json::Value =
            serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
        let digest = hex::encode(Sha256::digest(value.to_string().as_bytes()));
        let receipt = tx.query_row("SELECT digest,reply FROM review_receipt WHERE tenant=? AND actor=? AND request_id=?",
            params![ctx.tenant,ctx.actor,key],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional().map_err(|_|ErrorCode::Unavailable)?;
        if let Some((saved, reply)) = receipt {
            return if digest == saved {
                Ok(reply.into_bytes())
            } else {
                Err(ErrorCode::Conflict)
            };
        }
        Some(digest)
    } else {
        None
    };
    if revision != req.revision || original != req.original {
        return Err(ErrorCode::Conflict);
    }
    let mut holder = assignee;
    let mut findings = draft;
    let mut document = reviewed;
    let mut author = reviewer;
    let mut attestor = peer;
    let (op,next)=match req.action {
        Action::AuthorizeResearch {case_id:case} if assigned && phase=="claimed" && case==case_id && (has(ctx,"workforce:research") || check_only) => {
            return Ok(json!({"authorized":true}).to_string().into_bytes());
        }
        Action::RecordResearch{case_id:case,child,result} if assigned && phase=="claimed" && case==case_id && has(ctx,"workforce:research")=>{
            if child.len()>128 || result.to_string().len()>4096 {return Err(ErrorCode::InvalidInput);}
            tx.execute("INSERT INTO research VALUES(?,?,?,?,?,?,?,?)",params![ctx.tenant,req.task,case,ctx.execution,ctx.actor,child,original,result.to_string()]).map_err(|_|ErrorCode::Conflict)?;
            ("research","claimed")
        }
        action @ (Action::DownloadOriginal | Action::DownloadReviewed) => {
            let (filename,expected)=match action {
                Action::DownloadOriginal if assigned && phase=="claimed" => ("original.docx",original.as_str()),
                Action::DownloadReviewed if peer_access => ("reviewed.docx",document.as_deref().ok_or(ErrorCode::Incompatible)?),
                _ => return Err(ErrorCode::Denied),
            };
            if case_id.is_empty() || !case_id.bytes().all(|c| c.is_ascii_alphanumeric() || c==b'-') || !has(ctx,&format!("fs:editor:{case_id}")) {
                return Err(ErrorCode::Denied);
            }
            // Keep the encoded reply within the signed local adapter's 8 KiB message budget.
            let file=std::path::Path::new("/editor").join(&case_id).join(filename);
            let bytes=crate::assignment::read_file(&file,6000)?;
            use sha2::{Digest,Sha256};
            use base64::{Engine,engine::general_purpose::STANDARD};
            if hex::encode(Sha256::digest(&bytes))!=expected {return Err(ErrorCode::Incompatible);}
            return Ok(json!({"digest":expected,"base64":STANDARD.encode(&bytes)}).to_string().into_bytes());
        }
        Action::ImportAttested{base64} if assigned && phase=="claimed" => {
            if !has(ctx, "workforce:attach-version") || !has(ctx,&format!("fs:editor:{case_id}")) {return Err(ErrorCode::Denied);}
            if base64.is_empty() || base64.len()>8000 {return Err(ErrorCode::Exhausted);}
            use base64::{Engine,engine::general_purpose::STANDARD};
            use sha2::{Digest,Sha256};
            let bytes=STANDARD.decode(&base64).map_err(|_|ErrorCode::InvalidInput)?;
            let (source,reviewed)=crate::assignment::verified_versions(&case_id)?;
            if source!=original || hex::encode(Sha256::digest(&bytes))!=reviewed{return Err(ErrorCode::Conflict);}
            tx.execute("INSERT INTO document_version VALUES(?,?,?,?) ON CONFLICT DO NOTHING",params![ctx.tenant,req.task,source,reviewed]).map_err(|_|ErrorCode::Unavailable)?;
            tx.commit().map_err(|_|ErrorCode::Unavailable)?;
            return Ok(json!({"original":source,"reviewed":reviewed}).to_string().into_bytes());
        }
        Action::Open => return Ok(json!({"revision":revision,"phase":phase,"original":original,"reviewed":document,"reviewer":author,"peer":attestor,"findings":findings,"outstanding_enquiries":enquiries(&tx,&ctx.tenant,&req.task)?}).to_string().into_bytes()),
        Action::Draft{findings:text,outstanding_enquiries} if assigned && phase=="claimed" => {
            if text.trim().is_empty() || text.len()>8192 || outstanding_enquiries.len()>16 || outstanding_enquiries.iter().any(|q|q.trim().is_empty() || q.len()>512) {return Err(ErrorCode::InvalidInput);}
            tx.execute("DELETE FROM review_enquiry WHERE tenant=? AND task=?",params![ctx.tenant,req.task]).map_err(|_| ErrorCode::Unavailable)?;
            for (index, question) in outstanding_enquiries.iter().enumerate() {
                tx.execute("INSERT INTO review_enquiry VALUES(?,?,?,?)",params![ctx.tenant,req.task,index,question]).map_err(|_|ErrorCode::Unavailable)?;
            }
            findings=Some(text); ("draft","claimed")
        }
        Action::CancelReview if assigned && phase=="claimed" => {
            holder=None; ("cancel_review","cancelled")
        }
        Action::Release if (assigned || supervisor) && phase=="claimed" => {
            holder=None;findings=None;("release","claimed")
        }
        Action::Escalate if assigned && phase=="claimed" => {("escalate","escalated")}
        Action::ExpireClaim if supervisor && phase=="claimed" && crate::sla::due(&tx,&ctx.tenant,&req.task,now)? => {
            holder=None; ("expire_claim","escalated")
        }
        Action::Reassign{actor} if supervisor && phase=="escalated" => {
            if actor.is_empty() || actor.len()>128 || holder.as_deref()==Some(actor.as_str()) {return Err(ErrorCode::InvalidInput);}
            let eligible:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM offer o JOIN worker w ON w.tenant=o.tenant AND w.firm=o.firm AND w.actor=?3 AND w.active=1 JOIN qualification q ON q.tenant=w.tenant AND q.actor=w.actor AND q.jurisdiction=o.jurisdiction AND q.skill=o.skill JOIN clearance c ON c.tenant=w.tenant AND c.actor=w.actor AND c.case_id=o.case_id WHERE o.tenant=?1 AND o.task=?2 AND o.deadline>?4 AND w.capacity>(SELECT count(*) FROM offer held WHERE held.tenant=w.tenant AND held.assignee=w.actor AND held.deadline>?4))",params![ctx.tenant,req.task,actor,now],|r|r.get(0)).map_err(|_|ErrorCode::Unavailable)?;
            if !eligible {return Err(ErrorCode::Denied);}
            let lease_ms=crate::sla::profile(ctx)?.ok_or(ErrorCode::Incompatible)?;
            crate::sla::install(&tx,&ctx.tenant,&req.task,(&actor,revision+1,"reassign"),now,lease_ms)?;
            holder=Some(actor);findings=None;document=None;author=None;attestor=None;("reassign","claimed")
        }
        Action::Release if supervisor && phase=="escalated" => {holder=None;findings=None;("release","claimed")}
        Action::Submit{reviewed} if assigned && phase=="claimed" && findings.is_some() => {
            let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM document_version WHERE tenant=? AND task=? AND original=? AND reviewed=? AND original<>reviewed)",
                params![ctx.tenant,req.task,original,reviewed],|r|r.get(0)).map_err(|_|ErrorCode::Unavailable)?;
            if !exists {return Err(ErrorCode::Conflict);}
            document=Some(reviewed); author=Some(ctx.actor.clone());("submit","submitted")
        }
        Action::WithdrawSubmission{reviewed} if assigned && phase=="submitted" && author.as_deref()==Some(&ctx.actor) => {
            if document.as_deref()!=Some(&reviewed) {return Err(ErrorCode::Conflict);}
            ("withdraw_submission","claimed")
        }
        Action::RequestRevision{reviewed} if peer_access => {
            if document.as_deref()!=Some(&reviewed) {return Err(ErrorCode::Conflict);}
            ("request_revision","claimed")
        }
        Action::PeerApprove{reviewed} if peer_access => {
            if document.as_deref()!=Some(&reviewed) {return Err(ErrorCode::Conflict);}
            holder=None;attestor=Some(ctx.actor.clone());("peer_approve","completed")
        }
        _ => return Err(ErrorCode::Denied),
    };
    if matches!(op, "release" | "reassign") {
        tx.execute(
            "DELETE FROM review_enquiry WHERE tenant=? AND task=?",
            params![ctx.tenant, req.task],
        )
        .map_err(|_| ErrorCode::Unavailable)?;
    }
    let changed=tx.execute("UPDATE offer SET revision=revision+1,assignee=? WHERE tenant=? AND task=? AND revision=?",params![holder,ctx.tenant,req.task,revision]).map_err(|_|ErrorCode::Unavailable)?;
    if changed != 1 {
        return Err(ErrorCode::Conflict);
    }
    tx.execute(
        "UPDATE review SET phase=?,draft=?,reviewed=?,reviewer=?,peer=? WHERE tenant=? AND task=?",
        params![
            next, findings, document, author, attestor, ctx.tenant, req.task
        ],
    )
    .map_err(|_| ErrorCode::Unavailable)?;
    tx.execute("INSERT INTO review_history(tenant,task,revision,actor,action,artifact) VALUES(?,?,?,?,?,?)",
        params![ctx.tenant,req.task,revision+1,ctx.actor,op,document]).map_err(|_|ErrorCode::Unavailable)?;
    let reply = json!({"revision":revision+1,"phase":next,"reviewed":document,"reviewer":author,"peer":attestor}).to_string();
    if let (Some(key), Some(digest)) = (&req.request_id, fingerprint) {
        tx.execute(
            "INSERT INTO review_receipt(tenant,actor,request_id,digest,reply) VALUES(?,?,?,?,?)",
            params![ctx.tenant, ctx.actor, key, digest, reply],
        )
        .map_err(|_| ErrorCode::Unavailable)?;
    }
    tx.commit().map_err(|_| ErrorCode::Unavailable)?;
    Ok(reply.into_bytes())
}
