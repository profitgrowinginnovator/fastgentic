//! Operator-only local observations. A journal is pinned to a single tenant.
//! Never expose the event body, ordering key, identity or internal row sequence.
use super::*;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct DeliveryObservation {
    pub receipt: String,
    pub subscription_pin: String,
    pub created_ms: i64,
    pub due_ms: i64,
    pub state: String,
    pub failures: u32,
}

#[derive(Debug, Serialize)]
pub struct DeliverySummary {
    pub observed_ms: i64,
    pub pending: u32,
    pub done: u32,
    pub dead: u32,
    pub retrying: u32,
    pub oldest_pending_age_ms: Option<i64>,
}

fn check_window(from: i64, until: i64) -> Result<()> {
    if from < 0 || until <= from || until - from > 14 * 86_400_000 {
        return Err(Error::Invalid);
    }
    Ok(())
}

impl Journal {
    /// Count a single admission window in one SQLite snapshot. Never report
    /// partial totals when a window exceeds the inspection budget.
    pub async fn delivery_summary(
        &self,
        host: &ResidentHost,
        identity: &str,
        from_ms: i64,
        until_ms: i64,
    ) -> Result<DeliverySummary> {
        let data = serde_json::to_vec(&("delivery_summary", from_ms, until_ms))?;
        let actor = self.authorize(host, identity, "inspect", &data).await?;
        check_window(from_ms, until_ms)?;
        let observed_ms = now()?;
        let (pending, done, dead, retrying, oldest) = self.db.query_row(
            "SELECT count(*) FILTER (WHERE active), count(*) FILTER (WHERE state='done'),
                    count(*) FILTER (WHERE state='dead'), count(*) FILTER (WHERE active AND failures>0),
                    min(created) FILTER (WHERE active)
             FROM (SELECT state, failures, created, state NOT IN ('done','dead') AS active
                   FROM deliveries WHERE name=?1 AND created>=?2 AND created<?3 LIMIT 4097)",
            params![self.name,from_ms,until_ms],
            |row| Ok((row.get::<_,u32>(0)?, row.get::<_,u32>(1)?, row.get::<_,u32>(2)?,
                      row.get::<_,u32>(3)?, row.get::<_,Option<i64>>(4)?)),
        )?;
        if pending + done + dead > 4096 {
            return Err(Error::WindowTooLarge);
        }
        audit(&self.db, &self.name, &hash(data), "inspect-summary", &actor)?;
        Ok(DeliverySummary {
            observed_ms,
            pending,
            done,
            dead,
            retrying,
            oldest_pending_age_ms: oldest.map(|at| (observed_ms - at).max(0)),
        })
    }

    /// Return at most 32 deliveries ordered by admission time and receipt.
    /// Continue with the last receipt, keeping the same half-open window.
    pub async fn deliveries(
        &self,
        host: &ResidentHost,
        identity: &str,
        from_ms: i64,
        until_ms: i64,
        after: Option<&str>,
    ) -> Result<Vec<DeliveryObservation>> {
        let data = serde_json::to_vec(&(from_ms, until_ms, after))?;
        let actor = self.authorize(host, identity, "inspect", &data).await?;
        check_window(from_ms, until_ms)?;
        if after.is_some_and(|s| !digest(s)) {
            return Err(Error::Invalid);
        }
        let (start, cursor) = if let Some(id) = after {
            let start = self.db.query_row(
                "SELECT created FROM deliveries WHERE name=?1 AND id=?2 AND created>=?3 AND created<?4",
                params![self.name,id,from_ms,until_ms], |row| row.get::<_,i64>(0)
            ).optional()?.ok_or(Error::Invalid)?;
            (start, id)
        } else {
            (from_ms, "")
        };
        let mut query = self.db.prepare(
            "SELECT id,pin,created,due,state,failures FROM deliveries
             WHERE name=?1 AND (created,id)>(?2,?3) AND created<?4
             ORDER BY created,id LIMIT 32",
        )?;
        let page = query
            .query_map(params![self.name, start, cursor, until_ms], |row| {
                Ok(DeliveryObservation {
                    receipt: row.get(0)?,
                    subscription_pin: row.get(1)?,
                    created_ms: row.get(2)?,
                    due_ms: row.get(3)?,
                    state: row.get(4)?,
                    failures: row.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        audit(
            &self.db,
            &self.name,
            &hash(data),
            "inspect-deliveries",
            &actor,
        )?;
        Ok(page)
    }
}
