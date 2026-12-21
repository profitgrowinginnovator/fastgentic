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
        for id in b.labels.keys() {
            b.open(id)?;
        }
        Ok(Some(b))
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
            for id in self.labels.keys() {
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
        let admission = journal.tick(host, identity).await;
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
