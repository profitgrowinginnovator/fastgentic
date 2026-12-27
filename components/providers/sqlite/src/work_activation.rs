//! A control receipt alone never grants access to a task, evidence or a vote.
use super::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Instruction {
    controller: String,
    pub(super) subject: String,
    release: String,
    expires_ms: i64,
    workers: Vec<Binding>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    actor: String,
    firm: String,
    policy: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    generation: u32,
    active: bool,
    at_ms: i64,
    execution: String,
}

pub(super) fn hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Instruction {
    fn pin(&self, tenant: &str) -> Result<String> {
        if !identifier(&self.controller)
            || self.subject.trim().is_empty()
            || self.subject.len() > 256
            || self.subject.chars().any(char::is_control)
            || !hash(&self.release)
            || self.expires_ms <= 0
            || !(1..=8).contains(&self.workers.len())
            || self.workers.windows(2).any(|w| w[0].actor >= w[1].actor)
            || self.workers.iter().any(|w| {
                !identifier(&w.actor)
                    || w.actor == self.controller
                    || !identifier(&w.firm)
                    || !hash(&w.policy)
            })
        {
            return Err(E::InvalidInput);
        }
        digest(&json!([tenant, self]))
    }

    // The same enrollment governs both the screen and direct requests.
    pub(super) fn enrolled_pin(&self, db: &Connection, tenant: &str) -> Result<String> {
        let pin = self.pin(tenant)?;
        let enrolled: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM review_receipt WHERE tenant=? AND actor=?
             AND request_id='activation:instruction' AND digest=?)",
                params![tenant, self.controller, pin],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !enrolled {
            return Err(E::Denied);
        }
        Ok(pin)
    }

    fn eligible(&self, db: &Connection, tenant: &str, w: &Binding) -> Result<()> {
        let ok: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM worker w JOIN clearance c USING(tenant,actor)
             WHERE w.tenant=? AND w.actor=? AND w.firm=? AND w.active=1 AND c.case_id=?
             AND NOT EXISTS(SELECT 1 FROM worker_role r WHERE r.tenant=w.tenant AND r.actor=w.actor)
             AND NOT EXISTS(SELECT 1 FROM qualification q WHERE q.tenant=w.tenant AND q.actor=w.actor))",
                params![tenant, w.actor, w.firm, self.subject],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !ok {
            return Err(E::Denied);
        }
        Ok(())
    }

    // The receipt PK orders fixed-width generations. Use an indexed range
    // under the reserved prefix, never a user-supplied LIKE expression.
    fn latest(&self, db: &Connection, tenant: &str, pin: &str) -> Result<Option<State>> {
        let prefix = format!("activation:{pin}:");
        let row = db
            .query_row(
                "SELECT reply FROM review_receipt WHERE tenant=? AND actor=?
             AND request_id>=? AND request_id<? ORDER BY request_id DESC LIMIT 1",
                params![tenant, self.controller, prefix, format!("{prefix}:")],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        row.map(|s| serde_json::from_str(&s).map_err(|_| E::Internal))
            .transpose()
    }

    pub(super) fn transition(
        &self,
        db: &Connection,
        c: &Context,
        expected: u32,
        active: bool,
        now: i64,
    ) -> Result<Value> {
        let pin = self.enrolled_pin(db, &c.tenant)?;
        grant(c, &format!("workforce:activate:{pin}"))?;
        if c.actor != self.controller {
            return Err(E::Denied);
        }
        if active {
            if now >= self.expires_ms {
                return Err(E::Denied);
            }
            for worker in &self.workers {
                self.eligible(db, &c.tenant, worker)?;
            }
        }
        let last = self.latest(db, &c.tenant, &pin)?;
        let generation = expected.checked_add(1).ok_or(E::Exhausted)?;
        if let Some(state) = &last
            && state.execution == c.execution
            && state.generation == generation
            && state.active == active
        {
            return Ok(json!(state));
        }
        if last.as_ref().map_or(0, |s| s.generation) != expected
            || last.as_ref().is_some_and(|s| s.active) == active
        {
            return Err(E::Conflict);
        }
        let state = State {
            generation,
            active,
            at_ms: now,
            execution: c.execution.clone(),
        };
        db.execute(
            "INSERT INTO review_receipt(tenant,actor,request_id,digest,reply) VALUES(?,?,?,?,?)",
            params![
                c.tenant,
                c.actor,
                format!("activation:{pin}:{generation:010}"),
                pin,
                encode(&state)?
            ],
        )
        .map_err(db_error)?;
        Ok(json!(state))
    }

    pub(super) fn controller(&self) -> &str {
        &self.controller
    }

    pub(super) fn matches_task(&self, actor: &str, item: &Item) -> bool {
        self.subject == item.proposal.subject
            && self.workers.iter().any(|w| {
                w.actor == actor && w.firm == item.policy.firm && w.policy == item.policy.digest()
            })
    }

    // A service observer can discover the current generation only for
    // its own enrollment. A paused or expired instruction grants no work.
    pub(super) fn observe(&self, db: &Connection, c: &Context, now: i64) -> Result<Value> {
        let pin = self.enrolled_pin(db, &c.tenant)?;
        grant(c, &format!("workforce:observe:{pin}"))?;
        let worker = self
            .workers
            .iter()
            .find(|w| w.actor == c.actor)
            .ok_or(E::Denied)?;
        self.eligible(db, &c.tenant, worker)?;
        let state = self.latest(db, &c.tenant, &pin)?;
        if now >= self.expires_ms || !state.as_ref().is_some_and(|s| s.active) {
            return Ok(json!({"active":false}));
        }
        let generation = state.ok_or(E::Denied)?.generation;
        Ok(
            json!({"active":true,"generation":generation,"release":self.release,"policy":worker.policy}),
        )
    }

    pub(super) fn check(
        &self,
        db: &Connection,
        c: &Context,
        generation: u32,
        now: i64,
    ) -> Result<Value> {
        let pin = self.enrolled_pin(db, &c.tenant)?;
        grant(c, &format!("workforce:observe:{pin}"))?;
        let worker = self
            .workers
            .iter()
            .find(|w| w.actor == c.actor)
            .ok_or(E::Denied)?;
        self.eligible(db, &c.tenant, worker)?;
        let state = self.latest(db, &c.tenant, &pin)?.ok_or(E::Denied)?;
        if !state.active || now >= self.expires_ms || state.generation != generation {
            return Err(E::Denied);
        }
        Ok(json!({"generation":generation,"release":self.release,"policy":worker.policy}))
    }
}

// New installations may enroll one instruction in the signed directory.
// The receipt is a descriptor, never a credential.
impl Instruction {
    pub(super) fn enroll(&self, db: &Connection, tenant: &str) -> Result<()> {
        let pin = self.pin(tenant)?;
        for worker in &self.workers {
            self.eligible(db, tenant, worker)?;
        }
        db.execute("INSERT INTO review_receipt(tenant,actor,request_id,digest,reply) VALUES(?,?,'activation:instruction',?,?)",
            params![tenant,self.controller,pin,encode(self)?]).map_err(db_error)?;
        Ok(())
    }
}

pub(super) fn screen(
    db: &Connection,
    c: &Context,
    reference: Option<String>,
    now: i64,
) -> Result<Value> {
    let watch = c
        .scopes
        .iter()
        .find_map(|s| s.strip_prefix("workforce:watch:"));
    if watch.is_some() && reference.is_some() {
        return Err(E::Denied);
    }
    let (pin,raw):(String,String)=db.query_row("SELECT digest,reply FROM review_receipt WHERE tenant=?1 AND request_id='activation:instruction' AND ((?3 IS NULL AND actor=?2) OR digest=?3)",
        params![c.tenant,c.actor,watch],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?.ok_or(E::Denied)?;
    let instruction: Instruction = serde_json::from_str(&raw).map_err(|_| E::Internal)?;
    if instruction.pin(&c.tenant)? != pin {
        return Err(E::Denied);
    }
    if watch.is_none() {
        grant(c, &format!("workforce:activate:{pin}"))?;
        if instruction.controller != c.actor {
            return Err(E::Denied);
        }
    }
    let mut state = instruction.latest(db, &c.tenant, &pin)?;
    let command = |state: &Option<State>| {
        let expected = state.as_ref().map_or(0, |s| s.generation);
        let active = !state.as_ref().is_some_and(|s| s.active);
        Ok::<_, E>((
            expected,
            active,
            digest(&("activation", &pin, expected, active))?,
        ))
    };
    if let Some(sent) = reference {
        let (expected, active, offered) = command(&state)?;
        if sent != offered {
            return Err(E::Conflict);
        }
        instruction.transition(db, c, expected, active, now)?;
        state = instruction.latest(db, &c.tenant, &pin)?;
    }
    let (generation, start, reference) = command(&state)?;
    let expired = now >= instruction.expires_ms;
    let mut ready = !expired;
    for worker in &instruction.workers {
        match instruction.eligible(db, &c.tenant, worker) {
            Ok(()) => {}
            Err(E::Denied) => ready = false,
            Err(e) => return Err(e),
        }
    }
    let status = if expired {
        "Authorisation expired"
    } else if !ready {
        "Access changed"
    } else if generation == 0 {
        "Ready to start"
    } else if start {
        "Paused"
    } else {
        "Automation enabled"
    };
    let mut elements = json!({
        "card":{"type":"Card","props":{"title":instruction.subject},"children":["status","detail"]},
        "status":{"type":"StatusBadge","props":{"label":status,"tone":if ready && !start {"success"} else {"warning"}}},
        "detail":{"type":"Answer","props":{"text":format!("{} authorised agent roles. Decisions that require a person stay with that person.",instruction.workers.len())}}
    });
    let mut actions = vec![];
    if watch.is_none() && (ready || !start) {
        let label = if !start {
            "Pause automation"
        } else if generation > 0 {
            "Resume automation"
        } else {
            "Start automation"
        };
        actions.push(json!({"id":"toggle","reference":reference,"label":label}));
        elements["card"]["children"] = json!(["status", "detail", "toggle"]);
        elements["toggle"] = json!({"type":"ActionButton","props":{"actionId":"toggle","emphasis":"primary"},"on":{"press":{"action":"toggle"}}});
    }
    Ok(
        json!({"page":{"queues":["@authorized"],"task":null,"history":false,"page":0},"actions":actions,
        "spec":{"catalogue":"fastgentic.presentation@1","root":"card","elements":elements}}),
    )
}

// A finding is advisory only. No assignment, review or vote is written.
pub(super) fn read_finding(
    db: &Connection,
    c: &Context,
    worker: &str,
    key: &str,
    now: i64,
) -> Result<Value> {
    let binding = digest(&json!([c.tenant, worker, c.actor, key]))?;
    grant(c, &format!("workforce:read:{binding}"))?;
    // A signed review has no interactive screen grant. Resolve the
    // tenant's single authenticated directory independently of the UI.
    let (pin,raw):(String,String)=db.query_row(
        "SELECT digest,reply FROM review_receipt WHERE tenant=? AND request_id='activation:instruction'",
        params![c.tenant], |r|Ok((r.get(0)?,r.get(1)?))
    ).optional().map_err(db_error)?.ok_or(E::Denied)?;
    let instruction: Instruction = serde_json::from_str(&raw).map_err(|_| E::Internal)?;
    if instruction.enrolled_pin(db, &c.tenant)? != pin || now >= instruction.expires_ms {
        return Err(E::Denied);
    }
    instruction.eligible(
        db,
        &c.tenant,
        instruction
            .workers
            .iter()
            .find(|w| w.actor == worker)
            .ok_or(E::Denied)?,
    )?;
    let id = format!("finding:{pin}:{binding}");
    let reply:Option<String>=db.query_row("SELECT reply FROM review_receipt WHERE tenant=? AND actor=? AND request_id=? AND digest=?",params![c.tenant,worker,id,binding],|r|r.get(0)).optional().map_err(db_error)?;
    match reply {
        Some(raw) => serde_json::from_str(&raw).map_err(|_| E::Internal),
        None => Ok(json!({"text":"","execution":""})),
    }
}
