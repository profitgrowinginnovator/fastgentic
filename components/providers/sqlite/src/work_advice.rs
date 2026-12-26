//! Non-disclosing reservations. No model dispatch, evidence reads by callers,
//! human task mutations or automatic retries are authorized by this ledger.
use super::*;
use activation::{Instruction, hash};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ticket {
    generation: u32,
    task: String,
    revision: u32,
    binding: String,
    original: String,
    extraction: String,
    request: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, tag = "op", rename_all = "snake_case")]
pub(super) enum Action {
    Reserve,
    Refer,
    Propose { digest: String },
}

pub(super) fn install(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE work_source(
        tenant TEXT NOT NULL, subject TEXT NOT NULL, document TEXT NOT NULL,
        original TEXT NOT NULL, extraction TEXT NOT NULL,
        PRIMARY KEY(tenant,subject,document),
        FOREIGN KEY(tenant,subject,document) REFERENCES work_evidence(tenant,subject,document)
    );
    CREATE TABLE work_advice(
        tenant TEXT NOT NULL,task TEXT NOT NULL,revision INTEGER NOT NULL,
        actor TEXT NOT NULL,execution TEXT NOT NULL,request TEXT NOT NULL,
        instruction TEXT NOT NULL,ticket TEXT NOT NULL,reservation TEXT NOT NULL,
        opened INTEGER NOT NULL,closed INTEGER,disposition TEXT,closed_by TEXT,
        PRIMARY KEY(tenant,task,revision), UNIQUE(tenant,actor,execution),
        UNIQUE(tenant,actor,request), UNIQUE(tenant,reservation),
        FOREIGN KEY(tenant,task) REFERENCES work_item,
        FOREIGN KEY(tenant,actor) REFERENCES worker
    );
    CREATE INDEX advice_capacity ON work_advice(tenant,actor) WHERE closed IS NULL;",
    )
    .map_err(db_error)
}

pub(super) fn compatible(db: &Connection, require_source: bool) -> Result<()> {
    let ready: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='work_advice') AND (NOT ? OR EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='work_source'))",
            [require_source],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    if ready { Ok(()) } else { Err(E::Incompatible) }
}

impl Ticket {
    pub(super) fn grant_pin(&self, c: &Context, pin: &str) -> Result<String> {
        digest(&(
            "advice-v1",
            &c.tenant,
            &c.actor,
            pin,
            self.generation,
            &self.task,
            self.revision,
            &self.binding,
            &self.original,
            &self.extraction,
            &self.request,
        ))
    }
}

fn eligible(
    db: &Connection,
    c: &Context,
    instruction: &Instruction,
    generation: u32,
    task: &str,
    revision: u32,
    now: i64,
) -> Result<Item> {
    instruction.check(db, c, generation, now)?;
    compatible(db, true)?;
    let item = load(db, &c.tenant, task)?.ok_or(E::Denied)?;
    if item.requester == c.actor || !instruction.matches_task(&c.actor, &item) {
        return Err(E::Denied);
    }
    if item.revision != revision
        || item.owner.is_some()
        || !item.votes.is_empty()
        || item.outcome.is_some()
        || item.escalated
        || now >= item.due
        || now >= item.expiry
    {
        return Err(E::Conflict);
    }
    evidence(db, &c.tenant, &item.proposal, true)?;
    Ok(item)
}

// Resolve only the exact event authorized by the service issuer. Never
// return document text or turn this read into a reservation or retry.
pub(super) fn prepare(
    db: &Connection,
    c: &Context,
    instruction: &Instruction,
    (generation, task, revision, request): (u32, String, u32, String),
    now: i64,
) -> Result<Value> {
    if !identifier(&request)
        || task.is_empty()
        || task.len() > 256
        || task.chars().any(char::is_control)
    {
        return Err(E::InvalidInput);
    }
    let pin = instruction.enrolled_pin(db, &c.tenant)?;
    let key = digest(&(
        "prepare-v1",
        &c.tenant,
        &c.actor,
        pin,
        generation,
        &task,
        revision,
        &request,
    ))?;
    grant(c, &format!("workforce:prepare:{key}"))?;
    let item = eligible(db, c, instruction, generation, &task, revision, now)?;
    let (original,extraction):(String,String)=db.query_row(
        "SELECT original,extraction FROM work_source WHERE tenant=?1 AND subject=?2 AND document=?3
         AND NOT EXISTS(SELECT 1 FROM work_advice WHERE tenant=?1 AND task=?4 AND revision=?5)",
        params![c.tenant,item.proposal.subject,item.proposal.document,task,revision],
        |row| Ok((row.get(0)?,row.get(1)?))
    ).optional().map_err(db_error)?.ok_or(E::Conflict)?;
    if !hash(&original) || !hash(&extraction) {
        return Err(E::Conflict);
    }
    let ticket = Ticket {
        generation,
        task,
        revision,
        request,
        binding: item.binding()?,
        original,
        extraction,
    };
    Ok(json!({"ticket":ticket}))
}

pub(super) fn apply(
    db: &Connection,
    c: &Context,
    instruction: &Instruction,
    t: Ticket,
    action: Action,
    now: i64,
) -> Result<Value> {
    if !identifier(&t.request)
        || t.task.is_empty()
        || t.task.len() > 256
        || t.task.chars().any(char::is_control)
        || !hash(&t.binding)
        || !hash(&t.original)
        || !hash(&t.extraction)
        || c.execution.len() > 256
    {
        return Err(E::InvalidInput);
    }
    let pin = instruction.enrolled_pin(db, &c.tenant)?;
    let authorization = t.grant_pin(c, &pin)?;
    grant(c, &format!("workforce:reserve:{authorization}"))?;
    let item = eligible(db, c, instruction, t.generation, &t.task, t.revision, now)?;
    if item.binding()? != t.binding {
        return Err(E::Conflict);
    }
    let matches:bool=db.query_row(
        "SELECT EXISTS(SELECT 1 FROM work_source WHERE tenant=? AND subject=? AND document=? AND original=? AND extraction=?)",
        params![c.tenant,item.proposal.subject,item.proposal.document,t.original,t.extraction], |row|row.get(0)
    ).map_err(db_error)?;
    if !matches {
        return Err(E::Conflict);
    }
    let reservation = digest(&("reservation-v1", &authorization, &c.execution))?;
    let prior:Option<(String,Option<String>)>=db.query_row(
        "SELECT reservation,disposition FROM work_advice WHERE tenant=? AND task=? AND revision=?",
        params![c.tenant,t.task,t.revision],|r|Ok((r.get(0)?,r.get(1)?))
    ).optional().map_err(db_error)?;
    if let Some((existing, closed)) = prior {
        if existing != reservation {
            return Err(E::Conflict);
        }
        let disposition = match action {
            Action::Reserve => {
                return Ok(
                    json!({"reservation":reservation,"status":if closed.is_some(){"closed"}else{"pending"}}),
                );
            }
            Action::Refer => "referred".to_owned(),
            Action::Propose { digest } if hash(&digest) => format!("proposed:{digest}"),
            Action::Propose { .. } => return Err(E::InvalidInput),
        };
        if let Some(previous) = closed {
            if previous != disposition {
                return Err(E::Conflict);
            }
        } else {
            close(db, c, &pin, &reservation, &disposition, now)?;
        }
        return Ok(json!({"reservation":reservation,"status":"closed"}));
    }
    if !matches!(action, Action::Reserve) {
        return Err(E::Conflict);
    }
    // Service identities cannot own human assignments. Count all unresolved
    // slots, including earlier generations and work awaiting reconciliation.
    let available = capacity(db, c)?;
    if !available {
        return Err(E::Exhausted);
    }
    let inserted=db.execute("INSERT INTO work_advice(tenant,task,revision,actor,execution,request,instruction,ticket,reservation,opened)
        VALUES(?,?,?,?,?,?,?,?,?,?) ON CONFLICT DO NOTHING",
        params![c.tenant,t.task,t.revision,c.actor,c.execution,t.request,pin,encode(&t)?,reservation,now]).map_err(db_error)?;
    if inserted != 1 {
        return Err(E::Conflict);
    }
    Ok(json!({"reservation":reservation,"status":"reserved"}))
}

fn close(
    db: &Connection,
    c: &Context,
    pin: &str,
    reservation: &str,
    disposition: &str,
    now: i64,
) -> Result<()> {
    let changed=db.execute("UPDATE work_advice SET closed=?,disposition=?,closed_by=? WHERE tenant=? AND instruction=? AND reservation=? AND closed IS NULL",
        params![now,disposition,c.actor,c.tenant,pin,reservation]).map_err(db_error)?;
    if changed == 1 {
        Ok(())
    } else {
        Err(E::Conflict)
    }
}

pub(super) fn reconcile(
    db: &Connection,
    c: &Context,
    instruction: &Instruction,
    reservation: &str,
    now: i64,
) -> Result<Value> {
    if !hash(reservation) {
        return Err(E::InvalidInput);
    }
    grant(c, &format!("workforce:reconcile:{reservation}"))?;
    if c.actor != instruction.controller() {
        return Err(E::Denied);
    }
    let pin = instruction.enrolled_pin(db, &c.tenant)?;
    // Recovery closes a slot without disclosing evidence, even on older ledgers.
    compatible(db, false)?;
    close(db, c, &pin, reservation, "reconciled", now)?;
    Ok(json!({"status":"reconciled"}))
}

fn capacity(db: &Connection, c: &Context) -> Result<bool> {
    db.query_row(
        "SELECT capacity >
        (SELECT count(*) FROM work_advice WHERE tenant=?1 AND actor=?2 AND closed IS NULL)
        FROM worker WHERE tenant=?1 AND actor=?2",
        params![c.tenant, c.actor],
        |r| r.get(0),
    )
    .map_err(db_error)
}

// Discovery only supplies a candidate. Preparation and reservation each
// require separate event grants and recheck the current human revision.
pub(super) fn next(
    db: &Connection,
    c: &Context,
    instruction: &Instruction,
    generation: u32,
    policy: &Policy,
    now: i64,
) -> Result<Value> {
    let pin = instruction.enrolled_pin(db, &c.tenant)?;
    let key = digest(&("discover-v1", &c.tenant, &c.actor, pin, generation))?;
    grant(c, &format!("workforce:discover:{key}"))?;
    let active = instruction.check(db, c, generation, now)?;
    if !policy.valid() || active["policy"] != policy.digest() {
        return Err(E::Denied);
    }
    compatible(db, true)?;
    let empty = json!({"available":false,"task":"","revision":0});
    if !capacity(db, c)? {
        return Ok(empty);
    }
    let candidate:Option<(String,u32)>=db.query_row(
 "SELECT i.task,i.revision FROM work_item i
 JOIN work_evidence e ON e.tenant=i.tenant AND e.subject=?5 AND e.current=1
 AND e.document=json_extract(i.state,'$.proposal.document')
 JOIN work_source s ON s.tenant=e.tenant AND s.subject=e.subject AND s.document=e.document
 WHERE i.tenant=?1 AND i.queue=?2 AND i.requester<>?3 AND i.terminal=0
 AND i.assignee IS NULL AND i.due>?4 AND i.expiry>?4
 AND json_extract(i.state,'$.proposal.subject')=?5 AND json_extract(i.state,'$.policy')=?6
 AND json_extract(i.state,'$.escalated')=0 AND json_array_length(i.state,'$.votes')=0
 AND NOT EXISTS (SELECT 1 FROM work_advice a WHERE a.tenant=i.tenant AND a.task=i.task AND a.revision=i.revision)
 ORDER BY i.due,i.task LIMIT 1",params![c.tenant,policy.queue,c.actor,now,instruction.subject,encode(policy)?],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
    let Some((task, revision)) = candidate else {
        return Ok(empty);
    };
    eligible(db, c, instruction, generation, &task, revision, now)?;
    Ok(json!({"available":true,"task":task,"revision":revision}))
}
