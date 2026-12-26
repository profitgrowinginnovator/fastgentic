//! One-time initialization and separately authorized changes to the trusted
//! directory. No imports of decisions, assignments, tasks or user-supplied SQL.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Directory {
    activation: Option<activation::Instruction>,
    workers: Vec<Worker>,
    evidence: Vec<Evidence>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Worker {
    actor: String,
    firm: String,
    capacity: u8,
    qualifications: Vec<[String; 2]>,
    roles: Vec<String>,
    clearance: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    original: String,
    extraction: String,
}
impl Source {
    fn record(&self, db: &Connection, tenant: &str, subject: &str, document: &str) -> Result<()> {
        if !activation::hash(&self.original) || !activation::hash(&self.extraction) {
            return Err(E::InvalidInput);
        }
        db.execute("INSERT INTO work_source(tenant,subject,document,original,extraction) VALUES(?,?,?,?,?)",
            params![tenant,subject,document,self.original,self.extraction]).map_err(db_error)?;
        Ok(())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    source: Option<Source>,
    subject: String,
    title: String,
    preview: String,
}

fn text(s: &str, limit: usize) -> bool {
    !s.trim().is_empty() && s.len() <= limit && !s.chars().any(char::is_control)
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Change {
    Revoke {
        worker: String,
        subject: String,
    },
    Supersede {
        subject: String,
        previous: String,
        title: String,
        preview: String,
        // Omitting source preserves existing change pins and human-only directories.
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Source>,
    },
}

// The grant covers one exact operation by one service in one tenant. A
// receipt acknowledges that operation only, never the current entitlement.
pub(super) fn apply(db: &Connection, c: &Context, change: Change, now: i64) -> Result<Value> {
    let tenant = &c.tenant;
    let pin = digest(&json!([tenant, c.actor, change]))?;
    grant(c, &format!("workforce:change:{pin}"))?;
    // The document review protocol admits only alphanumeric, '-' and '_'
    // request IDs, so these receipts cannot collide with its namespace.
    let key = format!("directory:{pin}");
    let prior: Option<String> = db.query_row(
        "SELECT reply FROM review_receipt WHERE tenant=? AND actor=? AND request_id=? AND digest=?",
        params![tenant,c.actor,key,pin], |r| r.get(0)
    ).optional().map_err(db_error)?;
    if let Some(prior) = prior {
        return serde_json::from_str(&prior).map_err(|_| E::Incompatible);
    }
    let (subject, worker, document, action) = match &change {
        Change::Revoke { worker, subject } => {
            if !identifier(worker) || !text(subject, 256) {
                return Err(E::InvalidInput);
            }
            if db
                .execute(
                    "DELETE FROM clearance WHERE tenant=? AND actor=? AND case_id=?",
                    params![tenant, worker, subject],
                )
                .map_err(db_error)?
                != 1
            {
                return Err(E::Conflict);
            }
            (subject, Some(worker), None, "revoke")
        }
        Change::Supersede {
            subject,
            previous,
            title,
            preview,
            source,
        } => {
            if !text(subject, 256)
                || !text(title, 120)
                || !text(preview, 2000)
                || previous.len() != 64
                || !previous
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            {
                return Err(E::InvalidInput);
            }
            let next = hex::encode(Sha256::digest(preview.as_bytes()));
            if db.execute("UPDATE work_evidence SET current=0 WHERE tenant=? AND subject=? AND document=? AND current=1",
                params![tenant,subject,previous]).map_err(db_error)? != 1
                || db.execute("INSERT INTO work_evidence VALUES(?,?,?,?,?,1) ON CONFLICT(tenant,subject,document) DO NOTHING",
                    params![tenant,subject,next,title,preview]).map_err(db_error)? != 1 {
                return Err(E::Conflict);
            }
            if let Some(source) = source {
                advice::compatible(db, true)?;
                source.record(db, tenant, subject, &next)?;
            }
            (subject, None, Some(previous), "supersede")
        }
    };
    // Release capacity and invalidate stale references under the same write
    // transaction. Only the requester may cancel or replace a proposal.
    let tasks = db
        .prepare(
            "SELECT task FROM work_item WHERE tenant=?1 AND terminal=0
         AND json_extract(state,'$.proposal.subject')=?2 AND
         (json_extract(state,'$.proposal.document')=?3 OR assignee=?4
          OR EXISTS(SELECT 1 FROM json_each(state,'$.votes') WHERE value=?4))
         ORDER BY task LIMIT 65",
        )
        .map_err(db_error)?
        .query_map(params![tenant, subject, document, worker], |r| {
            r.get::<_, String>(0)
        })
        .map_err(db_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_error)?;
    if tasks.len() > 64 {
        return Err(E::Exhausted);
    }
    for task in &tasks {
        let mut item = load(db, tenant, task)?.ok_or(E::Conflict)?;
        if let Some(worker) = worker {
            if item.owner.as_ref() == Some(worker) {
                item.owner = None;
            }
            item.votes.retain(|v| v != worker);
        } else {
            item.owner = None;
            item.votes.clear();
        }
        item.save(db, tenant, &c.actor, action, json!({"change":pin}), now)?;
    }
    let receipt = json!({"change":pin,"action":action,"at_ms":now,"affected":tasks.len()});
    db.execute(
        "INSERT INTO review_receipt(tenant,actor,request_id,digest,reply) VALUES(?,?,?,?,?)",
        params![tenant, c.actor, key, pin, encode(&receipt)?],
    )
    .map_err(db_error)?;
    Ok(receipt)
}

pub(super) fn authorize(c: &Context, data: &Value) -> Result<String> {
    let pin = digest(data)?;
    grant(c, &format!("workforce:initialize:{pin}"))?;
    Ok(pin)
}

pub(super) fn initialize(db: &Connection, c: &Context, data: Value) -> Result<Value> {
    let pin = authorize(c, &data)?;
    let tenant = &c.tenant;
    let directory: Directory = serde_json::from_value(data).map_err(|_| E::InvalidInput)?;
    if !(1..=64).contains(&directory.workers.len()) || directory.evidence.len() > 64 {
        return Err(E::InvalidInput);
    }
    let initialized:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='work_directory_seed')",[],|r|r.get(0)).map_err(db_error)?;
    if initialized {
        let matches: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM work_directory_seed WHERE tenant=? AND digest=?)",
                params![tenant, pin],
                |r| r.get(0),
            )
            .map_err(db_error)?;
        if !matches {
            return Err(E::Conflict);
        }
        return Ok(json!({"initialized":pin}));
    }
    let occupied: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table')",
            [],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    if occupied {
        return Err(E::Conflict);
    }
    db.execute_batch(include_str!("../workforce/schema.sql"))
        .map_err(db_error)?;
    for w in directory.workers {
        if !identifier(&w.actor)
            || !identifier(&w.firm)
            || w.capacity == 0
            || w.qualifications.len() > 64
            || w.roles.len() > 64
            || w.clearance.len() > 64
        {
            return Err(E::InvalidInput);
        }
        db.execute(
            "INSERT INTO worker(tenant,actor,firm,capacity,active) VALUES(?,?,?,?,1)",
            params![tenant, w.actor, w.firm, w.capacity],
        )
        .map_err(db_error)?;
        for [jurisdiction, skill] in w.qualifications {
            if !identifier(&jurisdiction) || !identifier(&skill) {
                return Err(E::InvalidInput);
            }
            db.execute(
                "INSERT INTO qualification VALUES(?,?,?,?)",
                params![tenant, w.actor, jurisdiction, skill],
            )
            .map_err(db_error)?;
        }
        for role in w.roles {
            if !identifier(&role) {
                return Err(E::InvalidInput);
            }
            db.execute(
                "INSERT INTO worker_role VALUES(?,?,?)",
                params![tenant, w.actor, role],
            )
            .map_err(db_error)?;
        }
        for case in w.clearance {
            if !text(&case, 256) {
                return Err(E::InvalidInput);
            }
            db.execute(
                "INSERT INTO clearance VALUES(?,?,?)",
                params![tenant, w.actor, case],
            )
            .map_err(db_error)?;
        }
    }
    if let Some(instruction) = &directory.activation {
        instruction.enroll(db, tenant)?;
        advice::install(db)?;
    }
    for e in directory.evidence {
        if !text(&e.subject, 256) || !text(&e.title, 120) || !text(&e.preview, 2000) {
            return Err(E::InvalidInput);
        }
        let hash = hex::encode(Sha256::digest(e.preview.as_bytes()));
        db.execute(
            "INSERT INTO work_evidence VALUES(?,?,?,?,?,1)",
            params![tenant, e.subject, hash, e.title, e.preview],
        )
        .map_err(db_error)?;
        if let Some(source) = e.source {
            if directory.activation.is_none() {
                return Err(E::InvalidInput);
            }
            source.record(db, tenant, &e.subject, &hash)?;
        }
    }
    db.execute_batch(
        "CREATE TABLE work_directory_seed(tenant TEXT PRIMARY KEY,digest TEXT NOT NULL)",
    )
    .map_err(db_error)?;
    db.execute(
        "INSERT INTO work_directory_seed VALUES(?,?)",
        params![tenant, pin],
    )
    .map_err(db_error)?;
    Ok(json!({"initialized":pin}))
}
