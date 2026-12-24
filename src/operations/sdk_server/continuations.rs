//! Operator-selected existing executions only. No browser input or event synthesis.
use super::*;
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Continuations {
    runner: String,
    executions: Vec<String>,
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
            || string(runner, "tenant")? != string(service, "tenant")?
            || string(runner, "actor")? == string(service, "actor")?
            || credentials
                .values()
                .map(String::as_str)
                .chain([string(profile, "actor")?])
                .any(|key| identities[key]["actor"] == runner["actor"])
            || !(1..=32).contains(&set.executions.len())
            || set.executions.iter().collect::<BTreeSet<_>>().len() != set.executions.len()
        {
            return Err("invalid continuation authority or execution set".into());
        }
        for execution in &set.executions {
            id(execution)?;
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
            "runnable" => {
                let revision = state["revision"]
                    .as_u64()
                    .ok_or("missing execution revision")?;
                host.dispatch(
                    &self.runner,
                    HostOperation::Resume {
                        execution: execution.into(),
                        expected_revision: Some(revision),
                    },
                )
                .await?;
                Ok(false)
            }
            _ => Err("execution needs operator review".into()),
        }
    }

    pub(super) async fn run(&self, host: &ResidentHost) {
        let mut pending: BTreeSet<_> = self.executions.iter().collect();
        let mut timer = tokio::time::interval(Duration::from_secs(2));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        while !pending.is_empty() {
            timer.tick().await;
            if host.wake_due_timers().await.is_err() {
                eprintln!(
                    "Continuation timer unavailable. Check the execution store before restarting."
                );
                return;
            }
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_separate_same_tenant_runner_can_resume_named_work() {
        let workspace = json!({"execution_store":{"identity":"store"},"identities":{
            "store":{"actor":"service","tenant":"a"},"operator":{"actor":"operator","tenant":"a"},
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
            profile["continuations"] = json!({"runner":runner,"executions":["first","second"]});
            assert_eq!(
                Continuations::prepare(&profile, &workspace, &credentials).is_ok(),
                runner == "worker"
            );
        }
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
