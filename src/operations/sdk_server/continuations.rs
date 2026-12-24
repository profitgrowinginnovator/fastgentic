//! Operator-selected executions and idempotent local demo starts. No browser input.
use super::*;
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Continuations {
    runner: String,
    // Explicit opt-in to waking every due timer in this dedicated tenant store.
    dedicated_timer_store: String,
    executions: Vec<String>,
    #[serde(default)]
    starts: Vec<Start>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    route: String,
    contract: String,
    key: String,
    input: Value,
}

impl Continuations {
    pub(super) fn prepare(
        profile: &Value,
        workspace: &Value,
        credentials: &Credentials,
    ) -> Result<Option<Self>> {
        let Some(config) = profile.get("continuations") else {
            return Ok(None);
        };
        let set: Self = serde_json::from_value(config.clone())?;
        id(&set.runner)?;
        let identities = &workspace["identities"];
        let runner = &identities[&set.runner];
        let store = &workspace["execution_store"];
        let service = &identities[string(store, "identity")?];
        if !profile["workspace_deployment"].is_string()
            || workspace.get("execution_stores").is_some()
            || set.dedicated_timer_store != string(store, "route")?
            || !service["scopes"]
                .as_array()
                .is_some_and(|s| s.contains(&json!("execution-store.manage")))
            || string(runner, "tenant")? != string(service, "tenant")?
            || string(runner, "actor")? == string(service, "actor")?
            || credentials
                .values()
                .map(String::as_str)
                .chain([string(profile, "actor")?])
                .any(|key| identities[key]["actor"] == runner["actor"])
            || !(1..=32).contains(&(set.executions.len() + set.starts.len()))
            || set.executions.iter().collect::<BTreeSet<_>>().len() != set.executions.len()
        {
            return Err("invalid continuation authority or execution set".into());
        }
        for execution in &set.executions {
            id(execution)?;
        }
        let mut keys = BTreeSet::new();
        for start in &set.starts {
            id(&start.route)?;
            id(&start.key)?;
            if !keys.insert(&start.key)
                || start.contract.is_empty()
                || start.contract.len() > 128
                || !start.input.is_object()
                || serde_json::to_vec(&start.input)?.len() > 12000
                || !workspace["routes"][&start.route].is_object()
                || workspace["routes"][&start.route]["infrastructure"] == true
                || !runner["scopes"]
                    .as_array()
                    .is_some_and(|v| v.contains(&json!(format!("invoke:{}", start.route))))
            {
                return Err("invalid initial execution binding".into());
            }
        }
        Ok(Some(set))
    }

    async fn advance(&self, host: &ResidentHost, execution: &str) -> Result<bool> {
        let bytes = host
            .dispatch(
                &self.runner,
                HostOperation::Status {
                    execution: execution.into(),
                },
            )
            .await?;
        let state: Value = serde_json::from_slice(&bytes)?;
        match string(&state, "status")? {
            "completed" | "failed" | "cancelled" => Ok(true),
            "waiting" => Ok(false),
            "runnable" | "running" => {
                let revision = state["revision"]
                    .as_u64()
                    .ok_or("missing execution revision")?;
                let attempt = host
                    .dispatch(
                        &self.runner,
                        HostOperation::Resume {
                            execution: execution.into(),
                            expected_revision: Some(revision),
                        },
                    )
                    .await;
                // The signed store alone knows the lease deadline. A live claim
                // conflicts without modifying the execution. Re-read on the next
                // tick. A reclaimed step checks pending effects in the kernel.
                if state["status"] == "running"
                    && matches!(&attempt, Err(error) if error == "step failed Conflict")
                {
                    return Ok(false);
                }
                attempt?;
                Ok(false)
            }
            _ => Err("execution needs operator review".into()),
        }
    }

    // Only a local demo may opt into running synthetic inputs at startup.
    // A stable key returns the original execution and never repeats a completed effect.
    pub(super) async fn initialize(&self, host: &ResidentHost, demo: bool) -> Result<Vec<String>> {
        if !demo && !self.starts.is_empty() {
            return Err("initial executions require a demo workspace".into());
        }
        let mut executions = self.executions.clone();
        for start in &self.starts {
            let answer = host
                .dispatch(
                    &self.runner,
                    HostOperation::Run {
                        route: start.route.clone(),
                        contract: start.contract.clone(),
                        input: serde_json::to_vec(&start.input)?,
                        idempotency_key: Some(start.key.clone()),
                    },
                )
                .await
                .map_err(|_| "initial execution denied or unavailable")?;
            let receipt: Value = serde_json::from_slice(&answer)?;
            if !matches!(
                string(&receipt, "status")?,
                "runnable" | "running" | "waiting" | "completed" | "cancelled"
            ) {
                return Err("initial execution needs operator review".into());
            }
            executions.push(string(&receipt, "execution")?.into());
        }
        Ok(executions)
    }

    pub(super) async fn run(&self, host: &ResidentHost, executions: Vec<String>) {
        let mut pending: BTreeSet<_> = executions.iter().collect();
        let mut timer = tokio::time::interval(Duration::from_secs(2));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        while !pending.is_empty() {
            timer.tick().await;
            for execution in pending.clone() {
                match self.advance(host, execution).await {
                    Ok(false) => continue,
                    Ok(true) => (),
                    Err(_) => eprintln!(
                        "Continuation suspended. Check the saved execution and grants before restarting."
                    ),
                }
                pending.remove(execution);
            }
            if !pending.is_empty() && host.wake_due_timers().await.is_err() {
                eprintln!(
                    "Continuation timer unavailable. Check the execution store before restarting."
                );
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_separate_same_tenant_runner_can_resume_named_work() {
        let workspace = json!({"execution_store":{"identity":"store","route":"store-route"},"identities":{
            "store":{"actor":"service","tenant":"a","scopes":["execution-store.manage"]},"operator":{"actor":"operator","tenant":"a"},
            "worker":{"actor":"parent","tenant":"a"},"other":{"actor":"parent","tenant":"b"},
            "alias":{"actor":"parent","tenant":"a"}}});
        let mut profile = json!({"actor":"operator","workspace_deployment":"deployment.json"});
        let mut credentials = Credentials::new();
        assert!(
            Continuations::prepare(&profile, &workspace, &credentials)
                .unwrap()
                .is_none()
        );
        for runner in ["operator", "store", "other", "unknown", "worker"] {
            profile["continuations"] = json!({"runner":runner,"dedicated_timer_store":"store-route","executions":["first","second"]});
            assert_eq!(
                Continuations::prepare(&profile, &workspace, &credentials).is_ok(),
                runner == "worker"
            );
        }
        let mut other_store = workspace.clone();
        other_store["execution_store"]["route"] = json!("unrelated");
        assert!(Continuations::prepare(&profile, &other_store, &credentials).is_err());
        credentials.insert([0; 32], "alias".into());
        assert!(Continuations::prepare(&profile, &workspace, &credentials).is_err());
        credentials.clear();
        for invalid in [
            json!([]),
            json!(["a", "a"]),
            json!(["../a"]),
            json!(vec!["a"; 33]),
        ] {
            profile["continuations"]["executions"] = invalid;
            assert!(Continuations::prepare(&profile, &workspace, &credentials).is_err());
        }
    }
}
