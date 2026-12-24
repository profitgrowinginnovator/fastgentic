//! One schedule per signed subscription. The journal binds the tenant and
//! authority. The outbox and the next occurrence advance in the same commit.
use super::*;
use crate::calendar::Trigger;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub use fastgentic_host::ScheduledTarget as Target;
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Missed {
    Skip,
    Coalesce,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Overlap {
    Forbid,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    pub version: u8,
    pub id: String,
    pub enabled: bool,
    pub target: Target,
    pub reference: String,
    pub trigger: Trigger,
    pub missed: Missed,
    pub overlap: Overlap,
    #[serde(with = "serde_with::rust::maps_duplicate_key_is_error")]
    pub input: BTreeMap<String, Value>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    Pause,
    Resume,
    Cancel,
}
#[derive(Debug, Serialize)]
pub struct ScheduleStatus {
    pub id: String,
    pub revision: u64,
    pub generation: i64,
    pub state: String,
    pub next_ms: Option<i64>,
    pub target: Target,
    pub reference: String,
    pub digest: String,
    pub trigger: Trigger,
    pub last_ms: Option<i64>,
    pub last_result: Option<String>,
    pub error: Option<String>,
    pub receipt: Option<String>,
}
impl Schedule {
    pub(super) fn validate(&self, p: &Plan) -> Result<()> {
        // Status and control receipts carry revision as a JSON number.
        if p.revision > 9_007_199_254_740_991
            || self.version != 1
            || self.id != p.subscription
            // A repeating constant cannot attest to a live measurement.
            || p.schema == observations::SCHEMA
            || p.webhook_public_key.is_some()
            || p.source.starts_with("urn:fastgentic:")
            || self.reference
                != if self.target == Target::BusinessEvent {
                    &p.kind
                } else {
                    &p.capability
                }
                .as_str()
        {
            return Err(Error::Invalid);
        }
        self.event(p, self.trigger.first()?)?;
        Ok(())
    }
    pub(super) fn event(&self, p: &Plan, ms: i64) -> Result<Event> {
        let id = hash(serde_json::to_vec(&(&p.tenant, &self.id, p.revision, ms))?);
        let time = OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1000000)
            .map_err(|_| Error::Invalid)?
            .format(&Rfc3339)
            .map_err(|_| Error::Invalid)?;
        let e = Event {
            specversion: "1.0".into(),
            id: id.clone(),
            source: p.source.clone(),
            kind: p.kind.clone(),
            subject: self.id.clone(),
            tenant: p.tenant.clone(),
            dataschema: p.schema.clone(),
            time,
            correlation: id,
            causation: None,
            data: self.input.clone(),
        };
        p.input(&e)?;
        if serde_json::to_vec(&e)?.len() > 12000 {
            return Err(Error::Invalid);
        }
        Ok(e)
    }
}
pub(super) fn activate(tx: &Connection, pin: &str, p: &Plan) -> Result<()> {
    if let Some(s) = &p.schedule {
        tx.execute("INSERT INTO schedules(name,pin,state,next_ms) VALUES(?,?,?,?) ON CONFLICT(name) DO UPDATE SET pin=excluded.pin,state=excluded.state,next_ms=excluded.next_ms,generation=generation+1",params![p.subscription,pin,if s.enabled{"active"}else{"paused"},s.trigger.first()?])?;
    } else {
        tx.execute("DELETE FROM schedules WHERE name=?", [&p.subscription])?;
    }
    Ok(())
}
impl Journal {
    pub async fn schedule_status(
        &self,
        host: &ResidentHost,
        identity: &str,
    ) -> Result<ScheduleStatus> {
        self.authorize(host, identity, "inspect", b"schedule")
            .await?;
        let (pin, p) = self.active()?;
        let s = p.schedule.ok_or(Error::Invalid)?;
        Ok(self.db.query_row("SELECT generation,s.state,next_ms,d.scheduled,d.state,d.reason,last_id FROM schedules s LEFT JOIN deliveries d ON d.id=s.last_id WHERE s.name=? AND s.pin=?",params![self.name,pin],|r|Ok(ScheduleStatus{id:self.name.clone(),revision:p.revision,generation:r.get(0)?,state:r.get(1)?,next_ms:r.get(2)?,target:s.target,reference:s.reference,digest:p.digest,trigger:s.trigger,last_ms:r.get(3)?,last_result:r.get(4)?,error:r.get(5)?,receipt:r.get(6)?}))?)
    }
    pub async fn control_schedule(
        &mut self,
        host: &ResidentHost,
        identity: &str,
        revision: u64,
        generation: i64,
        control: Control,
    ) -> Result<()> {
        let request = serde_json::to_vec(&(revision, generation, control))?;
        let denied = || {
            audit(
                &self.db,
                &self.name,
                &hash(&request),
                "schedule-denied",
                identity,
            )
        };
        let actor = match self.authorize(host, identity, "schedule", &request).await {
            Ok(actor) => actor,
            Err(error) => {
                denied()?;
                return Err(error);
            }
        };
        let (pin, p) = self.active()?;
        if actor != p.emitter {
            denied()?;
            return Err(Error::Denied);
        }
        if p.revision != revision {
            return Err(Error::Conflict);
        }
        let (from, to, op) = match control {
            Control::Pause => ("active", "paused", "pause"),
            Control::Resume => ("paused", "active", "resume"),
            Control::Cancel => ("active", "cancelled", "cancel"),
        };
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute("UPDATE schedules SET state=?1,generation=generation+1,next_ms=CASE WHEN ?1='cancelled' THEN NULL ELSE next_ms END WHERE name=?2 AND pin=?3 AND generation=?4 AND (state=?5 OR (?1='cancelled' AND state='paused'))",params![to,self.name,pin,generation,from])?!=1{return Err(Error::Conflict)}
        audit(&tx, &self.name, &pin, op, &actor)?;
        tx.commit()?;
        Ok(())
    }
    pub async fn tick(&mut self, host: &ResidentHost, identity: &str) -> Result<Option<String>> {
        self.tick_at(host, identity, now()?).await
    }
    pub(crate) async fn tick_at(
        &mut self,
        host: &ResidentHost,
        identity: &str,
        at: i64,
    ) -> Result<Option<String>> {
        let (pin, p) = self.active()?;
        let Some(s) = &p.schedule else {
            return Ok(None);
        };
        let Some((due,generation))=self.db.query_row("SELECT next_ms,generation FROM schedules WHERE name=? AND pin=? AND state='active' AND next_ms<=?",params![self.name,pin,at],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?))).optional()? else{return Ok(None)};
        let event = s.event(&p, due)?;
        let body = serde_json::to_string(&event)?;
        let actor = self
            .authorize(
                host,
                identity,
                "schedule",
                &serde_json::to_vec(&(&pin, due, hash(&body)))?,
            )
            .await?;
        if actor != p.emitter {
            return Err(Error::Denied);
        }
        let permission = s.target.permission(&s.reference);
        let target_actor = host
            .authorize_event_data(identity, &self.tenant, &permission, pin.as_bytes())
            .await
            .map_err(|_| Error::Denied)?;
        if target_actor != actor {
            return Err(Error::Denied);
        }
        let next = s.trigger.after(at)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let pending:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM occurrences o JOIN deliveries d ON d.id=o.delivery WHERE o.name=? AND (d.state NOT IN ('done','dead') OR d.reason='unavailable' AND d.state='dead'))",[&self.name],|r|r.get(0))?;
        if pending {
            return Ok(None);
        }
        if tx.execute("UPDATE schedules SET next_ms=?,state=?,generation=generation+1 WHERE name=? AND pin=? AND state='active' AND next_ms=? AND generation=?",params![next,if next.is_some(){"active"}else{"finished"},self.name,pin,due,generation])?!=1{return Ok(None)}
        if matches!(s.missed, Missed::Skip) && at - due >= 60000 {
            audit(&tx, &self.name, &event.id, "skip", &actor)?;
            tx.commit()?;
            return Ok(None);
        }
        let id = hash(serde_json::to_vec(&(
            &self.tenant,
            &self.name,
            &event.source,
            &event.id,
        ))?);
        let ordering = p.order_by.as_ref().map(|k| hash(event.data[k].to_string()));
        check_capacity(&tx, &self.name)?;
        tx.execute("INSERT INTO deliveries(id,name,pin,event,scheduled,ordering,created,state,due) VALUES(?,?,?,?,?,?,?,'outbox',?)",params![id,self.name,pin,body,due,ordering,at,due])?;
        tx.execute(
            "INSERT INTO occurrences VALUES(?,?,?,?)",
            params![id, self.name, p.revision, due],
        )?;
        tx.execute(
            "INSERT INTO schedule_authority(delivery,identity) VALUES(?,?)",
            params![id, identity],
        )?;
        tx.execute(
            "UPDATE schedules SET last_id=? WHERE name=?",
            params![id, self.name],
        )?;
        audit(&tx, &self.name, &id, "dispatch", &actor)?;
        tx.commit()?;
        Ok(Some(id))
    }
}

#[derive(Debug, Serialize)]
pub struct HistoryEntry {
    pub at: i64,
    pub operation: String,
    pub receipt: String,
}
#[derive(Debug, Serialize)]
pub struct ScheduleView {
    pub status: ScheduleStatus,
    pub controls: Vec<Control>,
    pub history: Vec<HistoryEntry>,
    pub daily: Vec<(i64, u64, u64, u64)>,
}
impl Journal {
    /// Inspect the last fourteen UTC dates and a bounded audit page. Never
    /// serialize event bodies, identity bindings, input values or credentials.
    pub async fn schedule_view(&self, host: &ResidentHost, identity: &str) -> Result<ScheduleView> {
        let status = self.schedule_status(host, identity).await?;
        let (_, plan) = self.active()?;
        if plan.revision != status.revision {
            return Err(Error::Conflict);
        }
        let controls = if self
            .authorize(host, identity, "schedule", b"controls")
            .await
            .is_ok_and(|a| a == plan.emitter)
        {
            match status.state.as_str() {
                "active" => vec![Control::Pause, Control::Cancel],
                "paused" => vec![Control::Resume, Control::Cancel],
                _ => vec![],
            }
        } else {
            vec![]
        };
        let mut stmt=self.db.prepare("SELECT at,operation,id FROM audit WHERE name=? AND operation IN ('activate','dispatch','skip','pause','resume','cancel','dead','done','replay') ORDER BY seq DESC LIMIT 20")?;
        let history = stmt
            .query_map([&self.name], |r| {
                Ok(HistoryEntry {
                    at: r.get(0)?,
                    operation: r.get(1)?,
                    receipt: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let today = now()? / 86400000;
        let mut stmt=self.db.prepare("SELECT d.created/86400000 AS day,count(*),sum(d.state='done'),sum(d.state='dead') FROM deliveries d JOIN occurrences o ON o.delivery=d.id WHERE d.name=? AND d.created>=? AND d.created<? GROUP BY day ORDER BY day")?;
        let daily = stmt
            .query_map(
                params![self.name, (today - 13) * 86400000, (today + 1) * 86400000],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?
            .collect::<rusqlite::Result<_>>()?;
        Ok(ScheduleView {
            status,
            controls,
            history,
            daily,
        })
    }
}
