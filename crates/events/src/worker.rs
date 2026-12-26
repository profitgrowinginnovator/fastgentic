use super::*;
use fastgentic_host::EventInvocation;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize)]
pub struct Disposition {
    pub id: String,
    pub pin: String,
    pub state: String,
    pub execution: Option<String>,
    pub failures: u32,
    pub lag_ms: i64,
    pub reason: Option<String>,
}
struct Lease {
    id: String,
    pin: String,
    body: String,
    fence: i64,
    failures: u32,
    created: i64,
}
impl Journal {
    fn claim(&mut self, at: i64) -> Result<Option<Lease>> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        // A predecessor blocks only its own key. A terminal DLQ disposition releases it.
        let lease=tx.query_row("UPDATE deliveries SET state='leased',fence=fence+1,due=?1 WHERE seq=(
           SELECT d.seq FROM deliveries d WHERE d.name=?2 AND d.state IN ('ready','leased','waiting') AND d.due<=?3
           AND (d.ordering IS NULL OR NOT EXISTS(SELECT 1 FROM deliveries p WHERE p.name=d.name AND p.ordering=d.ordering AND p.seq<d.seq AND p.state NOT IN ('done','dead')))
           ORDER BY d.due,d.seq LIMIT 1)
           RETURNING id,pin,event,fence,failures,created",params![at+60000,self.name,at],|r|Ok(Lease{id:r.get(0)?,pin:r.get(1)?,body:r.get(2)?,fence:r.get(3)?,failures:r.get(4)?,created:r.get(5)?})).optional()?;
        tx.commit()?;
        Ok(lease)
    }
    async fn run(
        host: &ResidentHost,
        job: &Lease,
        plan: &Plan,
        event: &Event,
        authority: Option<fastgentic_host::ScheduledAdmission<'_>>,
    ) -> Result<Value> {
        let input = plan.input(event)?;
        let receipt = host
            .consume_checked_event(
                &plan.consumer,
                EventInvocation {
                    tenant: &plan.tenant,
                    subscription: &plan.subscription,
                    route: &plan.route,
                    capability: &plan.capability,
                    contract: &plan.contract,
                    digest: &plan.digest,
                    policy: &plan.policy,
                    key: &job.id,
                    input: &input,
                },
                authority,
            )
            .await
            .map_err(|_| Error::Busy)?;
        let value: Value = serde_json::from_slice(&receipt)?;
        if value["execution"] != format!("evt-{}", job.id) {
            return Err(Error::Invalid);
        }
        Ok(value)
    }
    pub async fn step(&mut self, host: &ResidentHost) -> Result<Option<Disposition>> {
        let Some(job) = self.claim(now()?)? else {
            return Ok(None);
        };
        let plan = self.plan(&job.pin)?;
        let event = serde_json::from_str(&job.body)?;
        let actor: String;
        let admission: Vec<u8>;
        let authority = if let Some(schedule) = &plan.schedule {
            let (identity,due):(String,i64)=self.db.query_row("SELECT a.identity,o.instant FROM schedule_authority a JOIN occurrences o USING(delivery) WHERE delivery=? AND name=? AND revision=?",params![job.id,self.name,plan.revision],|r|Ok((r.get(0)?,r.get(1)?)))?;
            if event != schedule.event(&plan, due)? {
                return Err(Error::Conflict);
            }
            actor = identity;
            admission = serde_json::to_vec(&(&job.pin, due, hash(&job.body)))?;
            Some(fastgentic_host::ScheduledAdmission {
                identity: &actor,
                emitter: &plan.emitter,
                target: schedule.target,
                reference: &schedule.reference,
                pin: &job.pin,
                admission: &admission,
            })
        } else {
            None
        };
        let receipt = Self::run(host, &job, &plan, &event, authority).await;
        self.finish(job, &plan, &event, receipt).map(Some)
    }
    fn finish(
        &mut self,
        job: Lease,
        plan: &Plan,
        event: &Event,
        receipt: Result<Value>,
    ) -> Result<Disposition> {
        let mut failures = job.failures;
        let mut output = None;
        let mut reason = None;
        let at = now()?;
        let mut due = at;
        // A worker may finish its protocol successfully while refusing the
        // request. Never publish its success event or auto-retry the refusal.
        let refused = plan
            .schedule
            .as_ref()
            .is_some_and(|s| s.target == Target::AgenticWorker)
            && receipt
                .as_ref()
                .ok()
                .and_then(|r| r["output_json"].as_str())
                .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                .is_none_or(|v| v["status"] != "completed");
        let state = match receipt.as_ref().ok().and_then(|r| r["status"].as_str()) {
            Some("completed") if refused => {
                reason = Some("worker_rejected");
                "dead"
            }
            Some("completed") => match plan.follow_up(&job.id, event, receipt.as_ref().unwrap()) {
                Ok(next) => {
                    output = next;
                    "done"
                }
                Err(_) => {
                    reason = Some("projection");
                    "dead"
                }
            },
            Some("waiting" | "running") => {
                due += 1000;
                "waiting"
            }
            Some("runnable") => "ready",
            Some("failed" | "cancelled") => {
                reason = Some("terminal");
                "dead"
            }
            _ => {
                failures += 1;
                reason = Some("unavailable");
                if failures >= plan.attempts {
                    "dead"
                } else {
                    due += plan.retry_ms as i64;
                    "ready"
                }
            }
        };
        let execution = receipt
            .ok()
            .and_then(|r| r["execution"].as_str().map(str::to_owned));
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let updated=tx.execute("UPDATE deliveries SET state=?,failures=?,due=?,execution=coalesce(?,execution),reason=? WHERE id=? AND state='leased' AND fence=?",params![state,failures,due,execution,reason,job.id,job.fence])?;
        if updated != 1 {
            return Err(Error::Conflict);
        }
        if let Some(next) = output {
            tx.execute(
                "INSERT INTO emissions(id,event) VALUES(?,?)",
                params![job.id, serde_json::to_string(&next)?],
            )?;
        }
        audit(&tx, &self.name, &job.id, state, &plan.consumer)?;
        tx.commit()?;
        Ok(Disposition {
            id: job.id,
            pin: job.pin,
            state: state.into(),
            execution,
            failures,
            lag_ms: (at - job.created).max(0),
            reason: reason.map(str::to_owned),
        })
    }
    pub async fn inspect_dead(
        &self,
        host: &ResidentHost,
        identity: &str,
        after: i64,
    ) -> Result<Vec<(i64, String, String, String)>> {
        let actor = self
            .authorize(host, identity, "inspect", &after.to_be_bytes())
            .await?;
        let mut q = self.db.prepare(
            "SELECT a.seq, d.id, d.pin, d.reason
             FROM audit a JOIN deliveries d USING(id)
             WHERE d.name=? AND d.state='dead' AND a.operation='dead' AND a.seq>?
             AND a.seq=(SELECT max(x.seq) FROM audit x WHERE x.id=d.id AND x.operation='dead')
             ORDER BY a.seq LIMIT 32",
        )?;
        let rows = q
            .query_map(params![self.name, after], |r| {
                Ok((
                    r.get(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut page = vec![];
        for (seq, id, pin, reason) in rows {
            page.push((seq, id, self.plan(&pin)?.dead_letter, reason));
        }
        audit(&self.db, &self.name, &after.to_string(), "inspect", &actor)?;
        Ok(page)
    }
    /// Retain the exact subscriber, execution key and all effect receipts.
    pub async fn replay(&mut self, host: &ResidentHost, identity: &str, id: &str) -> Result<()> {
        let actor = match self
            .authorize(host, identity, "replay", id.as_bytes())
            .await
        {
            Ok(actor) => actor,
            Err(error) => {
                audit(&self.db, &self.name, &hash(id), "replay-denied", identity)?;
                return Err(error);
            }
        };
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_capacity(&tx, &self.name)?;
        if tx.execute("UPDATE deliveries SET state='ready',due=?,failures=0,reason=NULL WHERE id=? AND name=? AND state='dead' AND reason='unavailable'
          AND NOT EXISTS(SELECT 1 FROM deliveries later WHERE later.name=deliveries.name AND later.ordering=deliveries.ordering AND later.seq>deliveries.seq AND later.fence>0)",params![now()?,id,self.name])?!=1{return Err(Error::Conflict)}
        audit(&tx, &self.name, id, "replay", &actor)?;
        tx.commit()?;
        Ok(())
    }
    /// Read committed emissions in commit order. Advance the caller checkpoint
    /// only after durable admission or an explicit filter decision.
    pub async fn emissions_after(
        &self,
        host: &ResidentHost,
        identity: &str,
        after: i64,
    ) -> Result<Vec<(i64, String)>> {
        let actor = self
            .authorize(host, identity, "inspect", &after.to_be_bytes())
            .await?;
        let mut q=self.db.prepare("SELECT e.seq,e.id FROM emissions e JOIN deliveries d USING(id) WHERE d.name=? AND e.seq>? ORDER BY e.seq LIMIT 32")?;
        let rows = q
            .query_map(params![self.name, after], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        audit(
            &self.db,
            &self.name,
            &after.to_string(),
            "list-emissions",
            &actor,
        )?;
        Ok(rows)
    }

    /// Both subscriptions must belong to this same tenant journal.
    pub async fn forward(
        &mut self,
        host: &ResidentHost,
        identity: &str,
        origin: &str,
        id: &str,
    ) -> Result<Admission> {
        let actor = self
            .authorize(
                host,
                identity,
                "forward",
                &serde_json::to_vec(&(origin, id))?,
            )
            .await?;
        host.authorize_event_data(
            identity,
            &self.tenant,
            &format!("events:inspect:{origin}"),
            id.as_bytes(),
        )
        .await
        .map_err(|_| Error::Denied)?;
        let (pin, p) = self.active()?;
        if p.emitter != actor
            || p.source != format!("urn:fastgentic:{origin}")
            || origin == self.name
        {
            return Err(Error::Denied);
        }
        let data: String = self.db.query_row(
            "SELECT e.event FROM emissions e JOIN deliveries d USING(id) WHERE d.name=? AND e.id=?",
            params![origin, id],
            |r| r.get(0),
        )?;
        self.stage(&pin, &p, data.as_bytes(), None, &actor)
    }
    /// Advance one committed source result. The durable admission is written
    /// first. A crash before saving the offset repeats the same deduplicated
    /// admission. No transaction spans a host authorization check.
    pub async fn forward_next(
        &mut self,
        host: &ResidentHost,
        identity: &str,
        origin: &str,
    ) -> Result<bool> {
        if !contract::identifier(origin) || origin == self.name {
            return Err(Error::Invalid);
        }
        let actor = self
            .authorize(host, identity, "forward", origin.as_bytes())
            .await?;
        host.authorize_event(identity, &self.tenant, &format!("events:inspect:{origin}"))
            .await
            .map_err(|_| Error::Denied)?;
        let (pin, plan) = self.active()?;
        if plan.schedule.is_some()
            || plan.emitter != actor
            || plan.source != format!("urn:fastgentic:{origin}")
        {
            return Err(Error::Denied);
        }
        let next:Option<(i64,String)>=self.db.query_row(
            "SELECT e.seq,e.id FROM emissions e JOIN deliveries d USING(id)
             WHERE d.name=?1 AND e.seq>coalesce((SELECT last_seq FROM forward_offsets WHERE origin=?1 AND destination=?2),0)
             ORDER BY e.seq LIMIT 1",
            params![origin,self.name],|row|Ok((row.get(0)?,row.get(1)?))
        ).optional()?;
        let Some((seq, id)) = next else {
            return Ok(false);
        };
        let disposition = match self.forward(host, identity, origin, &id).await {
            Ok(_) => "forwarded",
            Err(Error::Filtered) => "filtered",
            Err(e) => return Err(e),
        };
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let active: String = tx.query_row(
            "SELECT pin FROM subscriptions WHERE name=? ORDER BY revision DESC LIMIT 1",
            [&self.name],
            |r| r.get(0),
        )?;
        if active != pin {
            return Err(Error::Conflict);
        }
        let advanced = tx.execute(
            "INSERT INTO forward_offsets(destination,origin,last_seq) VALUES(?,?,?)
            ON CONFLICT(destination,origin) DO UPDATE SET last_seq=excluded.last_seq
            WHERE forward_offsets.last_seq<excluded.last_seq",
            params![self.name, origin, seq],
        )?;
        if advanced == 1 {
            audit(&tx, &self.name, &id, disposition, &actor)?;
        }
        tx.commit()?;
        Ok(advanced == 1)
    }
    pub async fn emission(&self, host: &ResidentHost, identity: &str, id: &str) -> Result<Event> {
        let actor = self
            .authorize(host, identity, "inspect", id.as_bytes())
            .await?;
        let data: String = self.db.query_row(
            "SELECT e.event FROM emissions e JOIN deliveries d USING(id) WHERE name=? AND id=?",
            params![self.name, id],
            |r| r.get(0),
        )?;
        audit(&self.db, &self.name, id, "read-emission", &actor)?;
        Ok(serde_json::from_str(&data)?)
    }
}
#[cfg(test)]
mod tests;
