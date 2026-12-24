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

impl Journal {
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
        if from_ms < 0
            || until_ms <= from_ms
            || until_ms - from_ms > 14 * 86_400_000
            || after.is_some_and(|s| !digest(s))
        {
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
