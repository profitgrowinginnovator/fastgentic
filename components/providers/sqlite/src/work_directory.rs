//! One-time initialization on a dedicated fresh provider mount. This never
//! imports decisions, assignments, tasks or user-supplied SQL.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Directory {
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
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    subject: String,
    title: String,
    preview: String,
}

fn text(s: &str, limit: usize) -> bool {
    !s.trim().is_empty() && s.len() <= limit && !s.chars().any(char::is_control)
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
