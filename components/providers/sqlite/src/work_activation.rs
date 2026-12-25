//! A control receipt alone never grants access to a task, evidence or a vote.
use super::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Instruction {
    controller: String,
    subject: String,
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

fn hash(s: &str) -> bool {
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

    fn eligible(&self, db: &Connection, tenant: &str, w: &Binding) -> Result<()> {
        let ok: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM worker w JOIN clearance c USING(tenant,actor)
             WHERE w.tenant=? AND w.actor=? AND w.firm=? AND w.active=1 AND c.case_id=?)",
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
        let pin = self.pin(&c.tenant)?;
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

    pub(super) fn check(
        &self,
        db: &Connection,
        c: &Context,
        generation: u32,
        now: i64,
    ) -> Result<Value> {
        let pin = self.pin(&c.tenant)?;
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
