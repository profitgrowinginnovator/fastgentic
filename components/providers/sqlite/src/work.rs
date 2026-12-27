//! Generic workforce commands. All state, audit and completion writes share
//! a single immediate transaction. No user-supplied actor or tenant.
use crate::{Context, ErrorCode as E};
use fastgentic_records::{
    Vars, check, identifier,
    work::{Policy, Proposal},
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};
#[path = "work_activation.rs"]
mod activation;
#[path = "work_advice.rs"]
mod advice;
#[path = "work_directory.rs"]
mod directory;
#[path = "work_screen.rs"]
mod screen;
type Result<T> = std::result::Result<T, E>;
fn db_error(_: rusqlite::Error) -> E {
    E::Unavailable
}
fn encode(v: &impl Serialize) -> Result<String> {
    serde_json::to_string(v).map_err(|_| E::Internal)
}
fn digest(v: &impl Serialize) -> Result<String> {
    Ok(hex::encode(Sha256::digest(encode(v)?)))
}
fn grant(ctx: &Context, key: &str) -> Result<()> {
    if ctx.scopes.iter().any(|s| s == key) {
        Ok(())
    } else {
        Err(E::Denied)
    }
}

#[derive(Deserialize)]
#[serde(tag = "work", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    NextAdvice {
        instruction: activation::Instruction,
        generation: u32,
        policy: Box<Policy>,
    },
    PrepareAdvice {
        instruction: activation::Instruction,
        generation: u32,
        task: String,
        revision: u32,
        request: String,
    },
    Advice {
        instruction: activation::Instruction,
        ticket: advice::Ticket,
        action: advice::Action,
    },
    ReconcileAdvice {
        instruction: activation::Instruction,
        reservation: String,
    },
    Activation {
        instruction: activation::Instruction,
        expected: u32,
        active: bool,
    },
    PublishFinding {
        instruction: activation::Instruction,
        generation: u32,
        key: String,
        reader: String,
        execution: String,
        text: String,
    },
    ReadFinding {
        worker: String,
        key: String,
    },
    ObserveActivation {
        instruction: activation::Instruction,
    },
    CheckActivation {
        instruction: activation::Instruction,
        generation: u32,
    },
    Initialize {
        directory: Value,
    },
    DirectoryChange {
        change: directory::Change,
    },
    Screen {
        queues: Vec<String>,
        history: bool,
        task: Option<String>,
        page: u32,
        submit: Option<screen::Submit>,
    },
    Start {
        step: u32,
        policy: Box<Policy>,
        proposal: Proposal,
    },
    Collect {
        step: u32,
        policy_digest: String,
    },
    List {
        queue: String,
        history: bool,
        after: Option<String>,
    },
    Act {
        task: String,
        revision: u32,
        binding: String,
        action: Action,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Claim,
    Reassign { to: String },
    Decide { choice: String, form: Vars },
    Cancel,
    Replace { proposal: Proposal },
}
#[derive(Serialize, Deserialize)]
struct Item {
    task: String,
    requester: String,
    policy: Policy,
    proposal: Proposal,
    revision: u32,
    owner: Option<String>,
    votes: Vec<String>,
    due: i64,
    expiry: i64,
    escalated: bool,
    outcome: Option<String>,
}
impl Item {
    fn binding(&self) -> Result<String> {
        digest(&(&self.task, &self.policy, &self.proposal, self.revision))
    }
    fn allowed(
        &self,
        db: &Connection,
        tenant: &str,
        actor: &str,
        capacity: bool,
        now: i64,
    ) -> Result<bool> {
        if actor == self.requester {
            return Ok(false);
        }
        let p = &self.policy;
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM worker w JOIN qualification q USING(tenant,actor)
 JOIN clearance c USING(tenant,actor) JOIN worker_role r USING(tenant,actor)
 WHERE w.tenant=?1 AND w.actor=?2 AND w.active=1 AND w.firm=?3 AND q.jurisdiction=?4
 AND q.skill=?5 AND c.case_id=?6 AND r.role=?7 AND (NOT ?8 OR w.capacity >
 (SELECT count(*) FROM work_item WHERE tenant=?1 AND assignee=?2 AND terminal=0 AND expiry>?9)
 + (SELECT count(*) FROM offer WHERE tenant=?1 AND assignee=?2 AND deadline>?9)))",
            params![
                tenant,
                actor,
                p.firm,
                p.jurisdiction,
                p.skill,
                self.proposal.subject,
                if self.escalated {
                    &p.escalation_role
                } else {
                    &p.role
                },
                capacity,
                now
            ],
            |r| r.get(0),
        )
        .map_err(db_error)
    }
    fn view(&self) -> Result<Value> {
        Ok(
            json!({"task":self.task,"revision":self.revision,"binding":self.binding()?,"owner":self.owner,"queue":self.policy.queue,"skill":self.policy.skill,"proposal":self.proposal,"due":self.due,"expiry":self.expiry,"escalated":self.escalated,"votes":self.votes.len(),"quorum":self.policy.quorum,"outcome":self.outcome,"decisions":self.policy.decisions}),
        )
    }
    fn save(
        &mut self,
        db: &Connection,
        tenant: &str,
        actor: &str,
        action: &str,
        payload: Value,
        now: i64,
    ) -> Result<()> {
        let binding = self.binding()?;
        self.revision = self.revision.checked_add(1).ok_or(E::Exhausted)?;
        let count=db.execute("INSERT INTO work_item VALUES(?,?,?,?,?,?,?,?,?,?)
 ON CONFLICT(tenant,task) DO UPDATE SET revision=excluded.revision,assignee=excluded.assignee,terminal=excluded.terminal,state=excluded.state WHERE work_item.revision=excluded.revision-1 AND work_item.terminal=0",
 params![tenant,self.task,self.policy.queue,self.requester,self.revision,self.owner,self.due,self.expiry,self.outcome.is_some(),encode(self)?]).map_err(db_error)?;
        if count != 1 {
            return Err(E::Conflict);
        }
        db.execute(
            "INSERT INTO work_audit VALUES(?,?,?,?,?,?,?,?)",
            params![
                tenant,
                self.task,
                self.revision,
                actor,
                action,
                now,
                binding,
                encode(&payload)?
            ],
        )
        .map_err(db_error)?;
        if let Some(outcome) = &self.outcome {
            let receipt = json!({"task":self.task,"revision":self.revision,"policy":self.policy.digest(),"reviewer":actor,"outcome":outcome,"proposal":self.proposal,"approvals":self.votes,"binding":binding});
            db.execute(
                "INSERT INTO work_event VALUES(?,?,?,?)",
                params![
                    tenant,
                    self.task,
                    self.policy.subscription,
                    encode(&receipt)?
                ],
            )
            .map_err(db_error)?;
        }
        Ok(())
    }
    fn tick(&mut self, db: &Connection, tenant: &str, now: i64) -> Result<()> {
        if self.outcome.is_some() {
            return Ok(());
        }
        if now >= self.expiry {
            self.outcome = Some("expired".into());
            self.owner = None;
            self.save(db, tenant, "", "expiry", Value::Null, now)?
        } else if !self.escalated && now >= self.due {
            // The escalation role is a new quorum. Earlier votes stay in audit.
            self.votes.clear();
            self.escalated = true;
            self.owner = None;
            self.save(db, tenant, "", "escalate", Value::Null, now)?
        }
        Ok(())
    }
    fn reauthorize(&self, db: &Connection, tenant: &str, now: i64) -> Result<()> {
        for voter in &self.votes {
            if !self.allowed(db, tenant, voter, false, now)? {
                return Err(E::Denied);
            }
        }
        Ok(())
    }
    fn act(&mut self, db: &Connection, c: &Context, action: Action, now: i64) -> Result<()> {
        let actor = &c.actor;
        let payload = serde_json::to_value(&action).map_err(|_| E::Internal)?;
        let op = match action {
            Action::Cancel | Action::Replace { .. } => {
                if actor != &self.requester {
                    return Err(E::Denied);
                }
                self.owner = None;
                if let Action::Replace { proposal } = action {
                    grant(c, &format!("workforce:revise:{}", self.policy.queue))?;
                    if proposal.subject != self.proposal.subject || !proposal.valid(&self.policy) {
                        return Err(E::InvalidInput);
                    }
                    evidence(db, &c.tenant, &proposal, true)?;
                    // A changed proposal requires a new signed parent execution.
                    // The old parent must collect cancellation against its original values.
                    self.outcome = Some("cancelled".into());
                    self.votes.clear();
                    "replace"
                } else {
                    grant(c, &format!("workforce:cancel:{}", self.policy.queue))?;
                    self.outcome = Some("cancelled".into());
                    "cancel"
                }
            }
            action => {
                grant(c, &format!("workforce:review:{}", self.policy.queue))?;
                evidence(db, &c.tenant, &self.proposal, true)?;
                self.reauthorize(db, &c.tenant, now)?;
                if !self.allowed(db, &c.tenant, actor, matches!(action, Action::Claim), now)?
                    || self.votes.contains(actor)
                {
                    return Err(E::Denied);
                }
                match action {
                    Action::Claim if self.owner.is_none() => {
                        self.owner = Some(actor.clone());
                        "claim"
                    }
                    Action::Reassign { to } if self.owner.as_ref() == Some(actor) => {
                        grant(c, &format!("workforce:delegate:{}", self.policy.queue))?;
                        if &to == actor
                            || self.votes.contains(&to)
                            || !self.allowed(db, &c.tenant, &to, true, now)?
                        {
                            return Err(E::Denied);
                        }
                        self.owner = Some(to);
                        "reassign"
                    }
                    Action::Decide { choice, form } if self.owner.as_ref() == Some(actor) => {
                        let rule = self.policy.decisions.get(&choice).ok_or(E::InvalidInput)?;
                        if !check(&rule.form, &form)
                            || form.values().any(|v| {
                                v.as_str().is_some_and(|s| {
                                    s.trim().is_empty() || s.chars().any(char::is_control)
                                })
                            })
                        {
                            return Err(E::InvalidInput);
                        }
                        if rule.approve {
                            self.votes.push(actor.clone())
                        }
                        self.owner = None;
                        if !rule.approve || self.votes.len() == usize::from(self.policy.quorum) {
                            self.outcome = Some(choice)
                        }
                        "decide"
                    }
                    _ => return Err(E::Denied),
                }
            }
        };
        self.save(db, &c.tenant, actor, op, payload, now)
    }
}
fn load(db: &Connection, tenant: &str, task: &str) -> Result<Option<Item>> {
    db.query_row(
        "SELECT state FROM work_item WHERE tenant=? AND task=?",
        [tenant, task],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map_err(db_error)?
    .map(|s| serde_json::from_str(&s).map_err(|_| E::Internal))
    .transpose()
}
fn evidence(
    db: &Connection,
    tenant: &str,
    proposal: &Proposal,
    current: bool,
) -> Result<(String, String)> {
    let row:(String,String)=db.query_row("SELECT title,preview FROM work_evidence WHERE tenant=? AND subject=? AND document=? AND (current=1 OR NOT ?)",params![tenant,proposal.subject,proposal.document,current],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?.ok_or(E::Conflict)?;
    if hex::encode(Sha256::digest(row.1.as_bytes())) != proposal.document {
        return Err(E::Conflict);
    }
    Ok(row)
}
fn run(db: &Connection, c: &Context, cmd: Command, now: i64) -> Result<Value> {
    let tenant = &c.tenant;
    match cmd {
        Command::NextAdvice {
            instruction,
            generation,
            policy,
        } => advice::next(db, c, &instruction, generation, &policy, now),
        Command::PrepareAdvice {
            instruction,
            generation,
            task,
            revision,
            request,
        } => advice::prepare(
            db,
            c,
            &instruction,
            (generation, task, revision, request),
            now,
        ),
        Command::Advice {
            instruction,
            ticket,
            action,
        } => advice::apply(db, c, &instruction, ticket, action, now),
        Command::ReconcileAdvice {
            instruction,
            reservation,
        } => advice::reconcile(db, c, &instruction, &reservation, now),
        Command::Activation {
            instruction,
            expected,
            active,
        } => instruction.transition(db, c, expected, active, now),
        Command::PublishFinding {
            instruction,
            generation,
            key,
            reader,
            execution,
            text,
        } => {
            instruction.check(db, c, generation, now)?;
            let pin = instruction.enrolled_pin(db, &c.tenant)?;
            if !identifier(&reader)
                || reader == c.actor
                || !identifier(&key)
                || execution.is_empty()
                || execution.len() > 128
                || text.len() > 2048
                || text.trim().is_empty()
            {
                return Err(E::InvalidInput);
            }
            let binding = digest(&json!([c.tenant, c.actor, reader, key]))?;
            grant(c, &format!("workforce:publish:{binding}"))?;
            let id = format!("finding:{pin}:{binding}");
            let reply = encode(&json!({"text":text,"execution":execution}))?;
            let inserted=db.execute("INSERT OR IGNORE INTO review_receipt(tenant,actor,request_id,digest,reply) VALUES(?,?,?,?,?)",params![c.tenant,c.actor,id,binding,reply]).map_err(db_error)?;
            if inserted == 0 {
                let same:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM review_receipt WHERE tenant=? AND actor=? AND request_id=? AND digest=? AND reply=?)",params![c.tenant,c.actor,id,binding,reply],|r|r.get(0)).map_err(db_error)?;
                if !same {
                    return Err(E::Conflict);
                }
            }
            Ok(json!({"saved":true}))
        }
        Command::ReadFinding { worker, key } => activation::read_finding(db, c, &worker, &key, now),
        Command::ObserveActivation { instruction } => instruction.observe(db, c, now),
        Command::CheckActivation {
            instruction,
            generation,
        } => instruction.check(db, c, generation, now),
        Command::Initialize { directory } => directory::initialize(db, c, directory),
        Command::DirectoryChange { change } => directory::apply(db, c, change, now),
        Command::Screen {
            queues,
            history,
            task,
            page,
            submit,
        } => screen::render(
            db,
            c,
            screen::Page {
                queues,
                history,
                task,
                page,
            },
            submit,
            now,
        ),
        Command::Start {
            step,
            policy,
            proposal,
        } => {
            if !policy.valid() || !proposal.valid(&policy) || step >= 32 {
                return Err(E::InvalidInput);
            }
            grant(c, &format!("workforce:start:{}", policy.digest()))?;
            evidence(db, tenant, &proposal, true)?;
            let task = format!("{}.{step}", c.execution);
            if let Some(existing) = load(db, tenant, &task)? {
                if existing.requester != c.actor
                    || existing.policy.digest() != policy.digest()
                    || digest(&existing.proposal)? != digest(&proposal)?
                {
                    return Err(E::Conflict);
                }
                return existing.view();
            }
            let mut item = Item {
                task,
                requester: c.actor.clone(),
                revision: 0,
                due: now
                    .checked_add(policy.due_ms as i64)
                    .ok_or(E::InvalidInput)?,
                expiry: now
                    .checked_add(policy.timeout_ms as i64)
                    .ok_or(E::InvalidInput)?,
                policy: *policy,
                proposal,
                owner: None,
                votes: vec![],
                escalated: false,
                outcome: None,
            };
            if let Some(actor) = &item.policy.assign_to {
                if !item.allowed(db, tenant, actor, true, now)? {
                    return Err(E::Denied);
                }
                item.owner = Some(actor.clone());
            }
            item.save(
                db,
                tenant,
                &c.actor,
                "start",
                json!({"policy":item.policy.digest(),"proposal":digest(&item.proposal)?}),
                now,
            )?;
            item.view()
        }
        Command::Collect {
            step,
            policy_digest,
        } => {
            let task = format!("{}.{step}", c.execution);
            let mut item = load(db, tenant, &task)?.ok_or(E::Denied)?;
            if item.requester != c.actor || item.policy.digest() != policy_digest {
                return Err(E::Denied);
            }
            grant(c, &format!("workforce:start:{policy_digest}"))?;
            item.tick(db, tenant, now)?;
            if item
                .outcome
                .as_ref()
                .is_some_and(|answer| item.policy.decisions.contains_key(answer))
            {
                evidence(db, tenant, &item.proposal, true)?;
                item.reauthorize(db, tenant, now)?;
            }
            if item.outcome.is_some() {
                let receipt: String = db
                    .query_row(
                        "SELECT receipt FROM work_event WHERE tenant=? AND task=?",
                        [tenant, &task],
                        |r| r.get(0),
                    )
                    .map_err(db_error)?;
                let decoded: fastgentic_records::work::Receipt =
                    serde_json::from_str(&receipt).map_err(|_| E::Internal)?;
                let (actor,binding):(String,String)=db.query_row(
                    "SELECT actor,binding FROM work_audit WHERE tenant=? AND task=? AND revision=?",
                    params![tenant,task,item.revision],|r|Ok((r.get(0)?,r.get(1)?))
                ).map_err(db_error)?;
                if decoded.revision != item.revision
                    || item.outcome.as_ref() != Some(&decoded.outcome)
                    || decoded.approvals != item.votes
                    || encode(&decoded.proposal)? != encode(&item.proposal)?
                    || decoded.reviewer != actor
                    || decoded.binding != binding
                    || !decoded.verify(&item.policy, &item.task, &item.requester)
                    || (item.policy.decisions.contains_key(&decoded.outcome)
                        && !item.allowed(db, tenant, &decoded.reviewer, false, now)?)
                {
                    return Err(E::Denied);
                }
                return serde_json::to_value(decoded).map_err(|_| E::Internal);
            }
            item.view()
        }
        Command::Act {
            task,
            revision,
            binding,
            action,
        } => {
            let mut item = load(db, tenant, &task)?.ok_or(E::Denied)?;
            if item.revision != revision
                || item.binding()? != binding
                || item.outcome.is_some()
                || now >= item.expiry
                || (!item.escalated && now >= item.due)
            {
                return Err(E::Conflict);
            }
            item.act(db, c, action, now)?;
            item.view()
        }
        Command::List {
            queue,
            history,
            after,
        } => {
            if !identifier(&queue) {
                return Err(E::InvalidInput);
            }
            grant(c, &format!("workforce:review:{queue}"))?;
            let mut stmt = db
                .prepare(include_str!("../workforce/eligible.sql"))
                .map_err(db_error)?;
            let tasks = stmt
                .query_map(
                    params![
                        tenant,
                        c.actor,
                        history,
                        encode(&[queue])?,
                        now,
                        after.unwrap_or_default(),
                        false,
                        26,
                        0
                    ],
                    |r| r.get::<_, String>(0),
                )
                .map_err(db_error)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(db_error)?;
            let mut rows = vec![];
            for task in tasks.iter().take(25) {
                let mut item = load(db, tenant, task)?.ok_or(E::Internal)?;
                item.tick(db, tenant, now)?;
                if history == item.outcome.is_some()
                    && item.allowed(db, tenant, &c.actor, false, now)?
                    && (history || !item.votes.contains(&c.actor))
                {
                    rows.push(item.view()?);
                }
            }
            Ok(json!({"items":rows,"next":if tasks.len()>25{tasks.get(24)}else{None}}))
        }
    }
}
fn transaction(
    db: &mut Connection,
    c: &Context,
    input: &[u8],
    clock: impl FnOnce() -> Result<i64>,
) -> Result<Vec<u8>> {
    grant(c, "fs:workforce")?;
    if input.len() > 16384 || c.actor.is_empty() || c.tenant.is_empty() || c.execution.is_empty() {
        return Err(E::InvalidInput);
    }
    let cmd = serde_json::from_slice(input).map_err(|_| E::InvalidInput)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let now = clock()?;
    let response = run(&tx, c, cmd, now)?;
    let bytes = serde_json::to_vec(&response).map_err(|_| E::Internal)?;
    if bytes.len() > 524288 {
        return Err(E::Exhausted);
    }
    tx.commit().map_err(db_error)?;
    Ok(bytes)
}
pub fn execute(c: &Context, input: &[u8]) -> Result<Vec<u8>> {
    grant(c, "fs:workforce")?;
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
    if input.len() <= 16384
        && let Ok(Command::Initialize { directory }) = serde_json::from_slice(input)
    {
        directory::authorize(c, &directory)?;
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let mut db = Connection::open_with_flags("/data/workforce.db", flags).map_err(db_error)?;
    transaction(&mut db, c, input, || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| E::Unavailable)?
            .as_millis()
            .try_into()
            .map_err(|_| E::Unavailable)
    })
}

#[cfg(test)]
#[path = "work_tests.rs"]
mod tests;
