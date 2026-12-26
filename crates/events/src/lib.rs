//! Operator-bound business event adapter. Each handle names one tenant and subscription.
//! Network transport carries opaque receipts only. No SQL transaction crosses an await.
mod calendar;
mod observations;
pub mod operator;
pub use observations::{DeliveryObservation, DeliverySummary, HealthObservation};
mod schedule;
pub use schedule::{Control, Schedule, ScheduleStatus, Target};
mod contract;
mod worker;
pub use worker::Disposition;
#[cfg(feature = "jetstream")]
pub mod jetstream;
pub use contract::{Event, Field, Output, Plan};
use ed25519_dalek::VerifyingKey;
use fastgentic_host::ResidentHost;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid event or subscription")]
    Invalid,
    #[error("event access denied")]
    Denied,
    #[error("event did not match subscription")]
    Filtered,
    #[error("event conflict")]
    Conflict,
    #[error("journal unavailable")]
    Storage,
    #[error("transport unavailable")]
    Transport,
    #[error("backpressure")]
    Busy,
    #[error("too many deliveries to summarize; narrow the time window or inspect pages")]
    WindowTooLarge,
}
impl From<rusqlite::Error> for Error {
    fn from(_: rusqlite::Error) -> Self {
        Self::Storage
    }
}
impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Self::Invalid
    }
}
pub type Result<T> = std::result::Result<T, Error>;
fn hash(b: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(b))
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn now() -> Result<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::Storage)?
        .as_millis()
        .try_into()
        .map_err(|_| Error::Storage)
}
fn audit(db: &Connection, name: &str, id: &str, op: &str, actor: &str) -> Result<()> {
    db.execute(
        "INSERT INTO audit(name,id,operation,actor,at) VALUES(?,?,?,?,?)",
        params![name, id, op, hash(actor), now()?],
    )?;
    Ok(())
}
pub struct Journal {
    db: Connection,
    tenant: String,
    name: String,
    signer: VerifyingKey,
}
#[derive(Debug, PartialEq, serde::Serialize)]
pub enum Admission {
    Queued(String),
    Duplicate(String),
}
impl Journal {
    /// The file and authority are selected by the operator, outside application input.
    pub fn open(path: &Path, tenant: &str, name: &str, signer: VerifyingKey) -> Result<Self> {
        if !contract::identifier(tenant) || !contract::identifier(name) {
            return Err(Error::Invalid);
        }
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_millis(500))?;
        db.execute_batch(include_str!("schema.sql"))?;
        db.execute(
            "INSERT OR IGNORE INTO authority VALUES(1,?,?)",
            params![tenant, signer.as_bytes()],
        )?;
        if !db.query_row(
            "SELECT tenant=? AND signer=? FROM authority WHERE singleton=1",
            params![tenant, signer.as_bytes()],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::Denied);
        }
        Ok(Self {
            db,
            tenant: tenant.into(),
            name: name.into(),
            signer,
        })
    }
    pub fn install(&mut self, body: &[u8], signature: &[u8]) -> Result<String> {
        let p = Plan::verify(body, signature, &self.signer)?;
        if p.tenant != self.tenant || p.subscription != self.name {
            return Err(Error::Denied);
        }
        let pin = hash(body);
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior:Option<(u64,String)>=tx.query_row("SELECT revision,pin FROM subscriptions WHERE name=? ORDER BY revision DESC LIMIT 1",[&self.name],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
        if let Some((rev, old)) = prior {
            if pin == old {
                return Ok(pin);
            }
            let previous: Vec<u8> =
                tx.query_row("SELECT body FROM subscriptions WHERE pin=?", [old], |r| {
                    r.get(0)
                })?;
            let previous: Plan = serde_json::from_slice(&previous)?;
            // Changing the partition scheme requires a new subscription.
            if p.revision <= rev || previous.order_by != p.order_by {
                return Err(Error::Conflict);
            }
        }
        tx.execute(
            "INSERT INTO subscriptions VALUES(?,?,?,?,?)",
            params![pin, self.name, p.revision, body, signature],
        )?;
        schedule::activate(&tx, &pin, &p)?;
        audit(
            &tx,
            &self.name,
            &pin,
            "activate",
            &hex::encode(self.signer.as_bytes()),
        )?;
        tx.commit()?;
        Ok(pin)
    }
    fn active(&self) -> Result<(String, Plan)> {
        let pin = self.db.query_row(
            "SELECT pin FROM subscriptions WHERE name=? ORDER BY revision DESC LIMIT 1",
            [&self.name],
            |r| r.get::<_, String>(0),
        )?;
        let plan = self.plan(&pin)?;
        Ok((pin, plan))
    }
    fn plan(&self, pin: &str) -> Result<Plan> {
        let (body, sig): (Vec<u8>, Vec<u8>) = self.db.query_row(
            "SELECT body,signature FROM subscriptions WHERE pin=? AND name=?",
            params![pin, self.name],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let p = Plan::verify(&body, &sig, &self.signer)?;
        if hash(&body) != pin || p.tenant != self.tenant || p.subscription != self.name {
            return Err(Error::Denied);
        }
        Ok(p)
    }
    async fn authorize(
        &self,
        host: &ResidentHost,
        identity: &str,
        op: &str,
        data: &[u8],
    ) -> Result<String> {
        host.authorize_event_data(
            identity,
            &self.tenant,
            &format!("events:{op}:{}", self.name),
            data,
        )
        .await
        .map_err(|_| Error::Denied)
    }
    pub async fn emit(
        &mut self,
        host: &ResidentHost,
        identity: &str,
        bytes: &[u8],
        due: Option<i64>,
    ) -> Result<Admission> {
        let actor = self
            .authorize(
                host,
                identity,
                if due.is_some() { "schedule" } else { "emit" },
                &serde_json::to_vec(&(due, hash(bytes)))?,
            )
            .await?;
        let (pin, p) = self.active()?;
        if p.schedule.is_some() || p.source.starts_with("urn:fastgentic:") || actor != p.emitter {
            return Err(Error::Denied);
        }
        self.stage(&pin, &p, bytes, due, &actor)
    }
    /// Detached signature over the unmodified request body, using the signed source binding.
    pub fn webhook(&mut self, bytes: &[u8], sig: &[u8]) -> Result<Admission> {
        let (pin, p) = self.active()?;
        if p.schedule.is_some() || p.source.starts_with("urn:fastgentic:") {
            return Err(Error::Denied);
        }
        let key = hex::decode(p.webhook_public_key.as_ref().ok_or(Error::Denied)?)
            .map_err(|_| Error::Denied)?;
        let public = VerifyingKey::from_bytes(&key.try_into().map_err(|_| Error::Denied)?)
            .map_err(|_| Error::Denied)?;
        contract::signature(&public, b"fastgentic.webhook.v1\0", bytes, sig)?;
        self.stage(&pin, &p, bytes, None, &p.emitter)
    }
    fn stage(
        &mut self,
        pin: &str,
        p: &Plan,
        bytes: &[u8],
        due: Option<i64>,
        actor: &str,
    ) -> Result<Admission> {
        if bytes.len() > 12000 {
            return Err(Error::Invalid);
        }
        let event: Event = serde_json::from_slice(bytes)?;

        let body = serde_json::to_string(&event)?;
        let id = hash(serde_json::to_vec(&(
            &self.tenant,
            &self.name,
            &event.source,
            &event.id,
        ))?);

        let at = now()?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(old) = tx
            .query_row(
                "SELECT event,scheduled FROM deliveries WHERE id=?",
                [&id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?)),
            )
            .optional()?
        {
            return if old == (body, due) {
                Ok(Admission::Duplicate(id))
            } else {
                Err(Error::Conflict)
            };
        }
        let active: String = tx.query_row(
            "SELECT pin FROM subscriptions WHERE name=? ORDER BY revision DESC LIMIT 1",
            [&self.name],
            |r| r.get(0),
        )?;
        if active != pin {
            return Err(Error::Conflict);
        }
        p.input(&event)?;
        if p.schema == observations::SCHEMA {
            observations::sample(&event, at)?;
        }
        let ordering = p.order_by.as_ref().map(|k| hash(event.data[k].to_string()));
        check_capacity(&tx, &self.name)?;
        tx.execute("INSERT INTO deliveries(id,name,pin,event,scheduled,ordering,created,state,due) VALUES(?,?,?,?,?,?,?,'outbox',?)",params![id,self.name,pin,body,due,ordering,at,due.unwrap_or(at)])?;
        audit(
            &tx,
            &self.name,
            &id,
            if due.is_some() { "schedule" } else { "enqueue" },
            actor,
        )?;
        tx.commit()?;
        Ok(Admission::Queued(id))
    }
    fn pending(&self) -> Result<Option<String>> {
        Ok(self.db.query_row("SELECT id FROM deliveries WHERE name=? AND state IN ('outbox','sent') AND due<=? ORDER BY seq LIMIT 1",params![self.name,now()?],|r|r.get(0)).optional()?)
    }
    fn receive(&mut self, id: &str) -> Result<bool> {
        if !digest(id) {
            return Err(Error::Invalid);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let at = now()?;
        let added=tx.execute("INSERT OR IGNORE INTO inbox SELECT id,? FROM deliveries WHERE name=? AND id=? AND state IN ('outbox','sent') AND (state='sent' OR due<=?)",params![at,self.name,id,at])?;
        if added == 1 {
            tx.execute(
                "UPDATE deliveries SET state='ready',due=? WHERE id=?",
                params![at, id],
            )?;
            audit(&tx, &self.name, id, "received", "transport")?;
        } else if !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM inbox JOIN deliveries USING(id) WHERE id=? AND name=?)",
            params![id, self.name],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::Denied);
        }
        tx.commit()?;
        Ok(added == 1)
    }
    pub fn transfer_local(&mut self) -> Result<bool> {
        let Some(id) = self.pending()? else {
            return Ok(false);
        };
        self.receive(&id)
    }
}

fn check_capacity(db: &Connection, name: &str) -> Result<()> {
    let full:bool=db.query_row(
        "SELECT EXISTS(SELECT 1 FROM deliveries WHERE name=? AND state NOT IN ('done','dead') LIMIT 1 OFFSET 4095)",
        [name],|r|r.get(0)
    )?;
    if full { Err(Error::Busy) } else { Ok(()) }
}
