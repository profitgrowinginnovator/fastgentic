//! Only the trusted workspace profile selects a tenant, journal and authority.
//! A browser can inspect the configured subset or submit a versioned control.
use super::*;
use ed25519_dalek::VerifyingKey;
use fastgentic_events::{Control, Error, Journal};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Board {
    database: PathBuf,
    runner: Option<String>,
    #[serde(default)]
    forward_from: BTreeMap<String, String>,
    #[serde(default = "default_layout")]
    layout: Vec<String>,
    tenant: String,
    public_key: String,
    labels: BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum RequestBody {
    List {},
    Control {
        id: String,
        revision: u64,
        generation: i64,
        control: Control,
    },
}
fn default_layout() -> Vec<String> {
    vec!["chart".into(), "records".into()]
}
impl Board {
    pub(super) fn prepare(source: &Path, profile: &Value) -> Result<Option<Self>> {
        let Some(config) = profile.get("schedules") else {
            return Ok(None);
        };
        let mut b: Self = serde_json::from_value(config.clone())?;
        b.database =
            relative(source, b.database.to_str().ok_or("invalid journal")?)?.canonicalize()?;
        if !b.database.starts_with(source)
            || !b.database.is_file()
            || !(b.layout == ["records"]
                || b.layout == ["records", "chart"]
                || b.layout == ["chart", "records"])
            || b.labels.is_empty()
            || b.labels.len() > 32
            || b.labels
                .values()
                .any(|v| v.is_empty() || v.len() > 100 || v.chars().any(char::is_control))
            || profile.get("workspace_deployment").is_none()
        {
            return Err("invalid schedule profile".into());
        }
        if !b.forward_from.is_empty() && (b.runner.is_none() || !b.valid_links()) {
            return Err("invalid scheduled follow-up".into());
        }
        for id in b.labels.keys().chain(b.forward_from.keys()) {
            b.open(id)?;
        }
        Ok(Some(b))
    }
    // Only acyclic chains rooted at an operator-selected schedule. The
    // destination is never added to the browser's list of controls.
    fn root_for(&self, id: &str) -> Option<&str> {
        if self.labels.contains_key(id) {
            return None;
        }
        let mut cursor = id;
        for _ in 0..self.forward_from.len() {
            let parent = self.forward_from.get(cursor)?;
            if self.labels.contains_key(parent) {
                return Some(parent);
            }
            cursor = parent;
        }
        None
    }
    fn valid_links(&self) -> bool {
        self.forward_from.len() <= 32
            && self
                .forward_from
                .keys()
                .all(|id| self.root_for(id).is_some())
    }
    pub(super) fn runs_locally(&self) -> bool {
        self.runner.is_some()
    }
    fn open(&self, id: &str) -> Result<Journal> {
        let key: [u8; 32] = hex::decode(&self.public_key)?
            .try_into()
            .map_err(|_| "invalid schedule authority")?;
        Ok(Journal::open(
            &self.database,
            &self.tenant,
            id,
            VerifyingKey::from_bytes(&key)?,
        )?)
    }
    // Opt-in resident execution. The operator selects the service identity,
    // never the browser. Old outbox entries keep their subscription pin.
    pub(super) async fn run(&self, host: &ResidentHost) {
        let Some(identity) = &self.runner else { return };
        let mut timer = tokio::time::interval(Duration::from_secs(2));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut failing = false;
        loop {
            timer.tick().await;
            let mut failed = false;
            for id in self.labels.keys().chain(self.forward_from.keys()) {
                if self.cycle(host, identity, id).await.is_err() {
                    failed = true
                }
            }
            if failed && !failing {
                eprintln!(
                    "Schedule processing interrupted. Check the service identity and journal."
                )
            }
            failing = failed;
        }
    }
    async fn cycle(&self, host: &ResidentHost, identity: &str, id: &str) -> Result<()> {
        for op in ["transfer", "step"] {
            host.authorize_event(identity, &self.tenant, &format!("events:{op}:{id}"))
                .await?;
        }
        let mut journal = self.open(id)?;
        let admission = if let Some(origin) = self.forward_from.get(id) {
            let root = self.root_for(id).ok_or("invalid follow-up origin")?;
            self.open(root)?.schedule_status(host, identity).await?;
            journal
                .forward_next(host, identity, origin)
                .await
                .map(|_| ())
        } else {
            journal.tick(host, identity).await.map(|_| ())
        };
        journal.transfer_local()?;
        journal.step(host).await?;
        admission?;
        Ok(())
    }
    pub(super) async fn handle(
        &self,
        host: &ResidentHost,
        actor: &str,
        raw: &[u8],
    ) -> Result<Response<Body>> {
        let Ok(request) = serde_json::from_slice::<RequestBody>(raw) else {
            return Ok(reply(400, json!({})));
        };
        match request {
            RequestBody::List {} => {
                let mut items = vec![];
                for (id, label) in &self.labels {
                    match self.open(id)?.schedule_view(host, actor).await {
                        Ok(view) => items.push(json!({"label":label,"view":view})),
                        Err(Error::Denied) => continue,
                        Err(_) => return Ok(reply(503, json!({"error":"schedule unavailable"}))),
                    }
                }
                Ok(reply(
                    200,
                    json!({"schema":1,"layout":self.layout,"items":items,"as_of":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis()}),
                ))
            }
            RequestBody::Control {
                id,
                revision,
                generation,
                control,
            } => {
                if !self.labels.contains_key(&id) {
                    return Ok(reply(403, json!({})));
                }
                let mut journal = self.open(&id)?;
                if journal.schedule_status(host, actor).await.is_err() {
                    return Ok(reply(403, json!({})));
                }
                match journal
                    .control_schedule(host, actor, revision, generation, control)
                    .await
                {
                    Ok(()) => Ok(reply(200, json!({"updated":true}))),
                    Err(Error::Conflict) => Ok(reply(409, json!({"error":"stale schedule"}))),
                    Err(Error::Denied) => Ok(reply(403, json!({}))),
                    Err(_) => Ok(reply(503, json!({}))),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follow_ups_require_a_bound_acyclic_chain() {
        let board = |links: Value| {
            serde_json::from_value::<Board>(json!({
                "database":"events.db","tenant":"demo","runner":"operator",
                "public_key":"unused","labels":{"start":"Daily intake"},
                "forward_from":links
            }))
            .unwrap()
        };
        let accepted = board(json!({"buyer":"start","seller":"start","notify":"buyer"}));
        assert!(accepted.valid_links());
        assert_eq!(accepted.root_for("notify"), Some("start"));
        assert!(!accepted.labels.contains_key("buyer"));
        for bad in [
            json!({"buyer":"unknown"}),
            json!({"start":"start"}),
            json!({"a":"b","b":"a"}),
            json!({"a":"a"}),
            json!({"start":"a","a":"start"}),
        ] {
            assert!(!board(bad).valid_links());
        }
    }
}
