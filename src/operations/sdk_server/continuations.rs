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
    #[serde(default)]
    evidence: Option<Evidence>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    component: String,
    publication: String,
    reader: String,
    #[serde(default)]
    submission: Option<Submission>,
    #[serde(default)]
    passage: Option<Passage>,
}

// A policy-bound range in the already authorised, content-addressed file.
// The worker receives only the selected UTF-8 bytes, never a path or file grant.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Passage {
    field: String,
    offset: usize,
    length: usize,
    sha256: String,
}

impl Passage {
    fn render(&self, template: &Value, bytes: &[u8]) -> Result<Value> {
        id(&self.field)?;
        if !(1..=12000).contains(&self.length) {
            return Err("invalid passage length".into());
        }
        let selected = self
            .offset
            .checked_add(self.length)
            .and_then(|end| bytes.get(self.offset..end))
            .ok_or("invalid passage bounds")?;
        if hex::encode(Sha256::digest(selected)) != self.sha256 {
            return Err("changed passage".into());
        }
        let text = std::str::from_utf8(selected).map_err(|_| "invalid passage encoding")?;
        let mut input = template.clone();
        let Some(Value::String(prefix)) = input.get_mut(&self.field) else {
            return Err("missing passage field".into());
        };
        prefix.push_str(text);
        if serde_json::to_vec(&input)?.len() > 12000 {
            return Err("initial execution input too large".into());
        }
        Ok(input)
    }
}

// A private receipt reader can query one enrolled route. The analyst
// itself never receives the reader's store permissions or credentials.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    identity: String,
    component: String,
    route: String,
    contract: String,
    permission: String,
    input: Value,
}

impl Submission {
    fn validate(
        &self,
        workspace: &Value,
        credentials: &Credentials,
        profile: &Value,
        runner: &Value,
        digest: &str,
    ) -> Result<()> {
        id(&self.identity)?;
        id(&self.route)?;
        let reader = &workspace["identities"][&self.identity];
        let route = &workspace["routes"][&self.route];
        let grants = reader["scopes"]
            .as_array()
            .ok_or("missing receipt grants")?;
        if digest.len() != 64
            || !digest
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            || reader["tenant"] != runner["tenant"]
            || reader["actor"] != self.identity
            || reader["actor"] == runner["actor"]
            || credentials
                .values()
                .map(String::as_str)
                .chain([string(profile, "actor")?])
                .any(|key| workspace["identities"][key]["actor"] == reader["actor"])
            || !profile["artifact_upload"].is_object()
            || route["infrastructure"] != false
            || self.contract.is_empty()
            || self.contract.len() > 128
            || !self.permission.starts_with("sql:")
            || self.permission.contains('*')
            || grants.len() != 4
            || ![
                "fs:sql",
                "invoke:sql",
                &format!("invoke:{}", self.route),
                &self.permission,
            ]
            .iter()
            .all(|g| grants.contains(&json!(g)))
            || self
                .input
                .as_object()
                .is_none_or(|map| !map.values().any(|v| v == digest))
            || serde_json::to_vec(&self.input)?.len() > 4096
            || hex::encode(Sha256::digest(fs::read(string(route, "component")?)?))
                != string(&profile["activated_components"], &self.component)?
        {
            return Err("invalid submission reader".into());
        }
        Ok(())
    }

    async fn ready(
        &self,
        host: &ResidentHost,
        root: &Path,
        digest: &str,
        tenant: &str,
    ) -> Result<Option<Vec<u8>>> {
        let path = root.join(digest);
        if !path.try_exists()? {
            return Ok(None);
        }
        let bytes = verified_publication(root, digest, None).ok_or("invalid staged evidence")?;
        let result = host
            .dispatch(
                &self.identity,
                HostOperation::Run {
                    route: self.route.clone(),
                    contract: self.contract.clone(),
                    input: serde_json::to_vec(&self.input)?,
                    idempotency_key: None,
                },
            )
            .await?;
        let receipt = completed_output(&result).ok_or("submission receipt unavailable")?;
        Ok(self
            .accepts(&receipt, tenant, bytes.len())?
            .then_some(bytes))
    }
    fn accepts(&self, receipt: &Value, tenant: &str, size: usize) -> Result<bool> {
        if receipt == &json!({"tenant":tenant,"actor":self.identity,"byte_count":0}) {
            return Ok(false);
        }
        if size == 0 || receipt != &json!({"tenant":tenant,"actor":self.identity,"byte_count":size})
        {
            return Err("invalid submission receipt".into());
        }
        Ok(true)
    }
}

impl Evidence {
    fn verify(&self, root: Option<&Path>) -> Result<Vec<u8>> {
        verified_publication(
            root.ok_or("missing evidence store")?,
            &self.publication,
            None,
        )
        .ok_or_else(|| "missing or changed publication".into())
    }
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
        // Older gateways reject this variant through deny_unknown_fields.
        if config.get("activated").is_some() && config.as_object().is_some_and(|o| o.len() == 1) {
            return Ok(None);
        }
        Self::parse(config, profile, workspace, credentials, false).map(Some)
    }

    fn parse(
        config: &Value,
        profile: &Value,
        workspace: &Value,
        credentials: &Credentials,
        activated: bool,
    ) -> Result<Self> {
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
            if start.evidence.is_some() != activated
                || !keys.insert(&start.key)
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
        Ok(set)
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
            executions.push(self.start(host, start, &start.input).await?);
        }
        Ok(executions)
    }

    async fn start(&self, host: &ResidentHost, start: &Start, input: &Value) -> Result<String> {
        let answer = host
            .dispatch(
                &self.runner,
                HostOperation::Run {
                    route: start.route.clone(),
                    contract: start.contract.clone(),
                    input: serde_json::to_vec(input)?,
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
        Ok(string(&receipt, "execution")?.to_string())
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

// A controller may enable an enrolled set of signed demo jobs. Neither
// identity, input nor invocation key can be supplied by a browser request.
pub(super) struct Activated {
    tenant: String,
    jobs: Continuations,
    instruction: Value,
    policy: String,
}

impl Activated {
    pub(super) fn prepare(
        profile: &Value,
        workspace: &Value,
        credentials: &Credentials,
    ) -> Result<Vec<Self>> {
        let Some(config) = profile["continuations"].get("activated") else {
            return Ok(vec![]);
        };
        let groups = config
            .as_array()
            .filter(|v| (1..=8).contains(&v.len()))
            .ok_or("invalid activated continuations")?;
        let instruction = &profile["workforce_directory"]["activation"];
        let workers = instruction["workers"]
            .as_array()
            .ok_or("missing instruction")?;
        let provider = &workspace["routes"]["workforce"];
        if profile["continuations"]
            .as_object()
            .is_none_or(|v| v.len() != 1)
            || profile["workforce_review"]
                != json!(["workforce", "local.workforce@1", "fs:workforce"])
            || provider["infrastructure"] != true
            || workers.len() != groups.len()
            || hex::encode(Sha256::digest(fs::read(string(provider, "component")?)?))
                != string(instruction, "release")?
        {
            return Err("incompatible workforce release or enrollment".into());
        }
        let mut actors = BTreeSet::new();
        let mut result = vec![];
        for value in groups {
            let jobs = Continuations::parse(value, profile, workspace, credentials, true)?;
            for start in &jobs.starts {
                let evidence = start
                    .evidence
                    .as_ref()
                    .ok_or("missing activated job evidence")?;
                let component = string(&workspace["routes"][&start.route], "component")?;
                let expected = string(&profile["activated_components"], &evidence.component)?;
                if hex::encode(Sha256::digest(fs::read(component)?)) != expected {
                    return Err("activated worker release changed".into());
                }
            }
            let identity = &workspace["identities"][&jobs.runner];
            let actor = string(identity, "actor")?;
            let worker = workers
                .iter()
                .find(|w| w["actor"] == actor)
                .ok_or("runner is not enrolled")?;
            let mut canonical = value.clone();
            canonical.sort_all_objects();
            let policy = hex::encode(Sha256::digest(serde_json::to_vec(&canonical)?));
            let mut pin = json!([identity["tenant"], instruction]);
            pin.sort_all_objects();
            let observe = format!(
                "workforce:observe:{}",
                hex::encode(Sha256::digest(serde_json::to_vec(&pin)?))
            );
            let scopes = identity["scopes"]
                .as_array()
                .ok_or("missing service grants")?;
            let mut publish = BTreeSet::new();
            for start in &jobs.starts {
                let evidence = start.evidence.as_ref().ok_or("missing evidence")?;
                if let Some(submission) = &evidence.submission {
                    submission.validate(
                        workspace,
                        credentials,
                        profile,
                        identity,
                        &evidence.publication,
                    )?;
                }
                let reader = &evidence.reader;
                id(reader)?;
                if reader == actor {
                    return Err("service cannot review its own work".into());
                }
                let binding = json!([identity["tenant"], actor, reader, start.key]);
                let digest = hex::encode(Sha256::digest(serde_json::to_vec(&binding)?));
                let recipient = &workspace["identities"][reader];
                let permission = format!("workforce:publish:{digest}");
                if recipient["actor"] != reader.as_str()
                    || recipient["tenant"] != identity["tenant"]
                    || !recipient["scopes"].as_array().is_some_and(|grants| {
                        grants.contains(&json!(format!("workforce:read:{digest}")))
                    })
                    || !scopes.contains(&json!(permission))
                {
                    return Err("incomplete finding delivery authority".into());
                }
                publish.insert(permission);
            }
            if !actors.insert(actor)
                || !jobs.executions.is_empty()
                || worker["policy"] != policy
                || ![observe.as_str(), "fs:workforce", "invoke:workforce"]
                    .iter()
                    .all(|s| scopes.contains(&json!(s)))
                || scopes.iter().any(|s| {
                    s.as_str().is_none_or(|v| {
                        !(v == observe
                            || publish.contains(v)
                            || matches!(
                                v,
                                "fs:workforce"
                                    | "invoke:workforce"
                                    | "fs:model"
                                    | "model:tools"
                                    | "model:continuations"
                            )
                            || v.starts_with("model:profile:")
                            || v.starts_with("tool:plan:")
                            || v.starts_with("tcp:connect:127.0.0.1:")
                            || v.strip_prefix("invoke:").is_some_and(|route| {
                                jobs.starts.iter().any(|start| start.route == route)
                                    || workspace["routes"][route]["files"].as_array().is_some_and(
                                        |files| {
                                            !files.is_empty()
                                                && files
                                                    .iter()
                                                    .all(|file| file["scope"] == "fs:model")
                                        },
                                    )
                            }))
                    })
                })
            {
                return Err("invalid activated service grants or plan".into());
            }
            result.push(Self {
                tenant: string(identity, "tenant")?.into(),
                jobs,
                instruction: instruction.clone(),
                policy,
            });
        }
        Ok(result)
    }

    async fn generation(&self, host: &ResidentHost) -> Result<Option<u64>> {
        let bytes = host
            .dispatch_provider(
                &self.jobs.runner,
                HostOperation::Run {
                    route: "workforce".into(),
                    contract: "local.workforce@1".into(),
                    input: serde_json::to_vec(
                        &json!({"work":"observe_activation","instruction":self.instruction}),
                    )?,
                    idempotency_key: None,
                },
                "fs:workforce",
            )
            .await?;
        let ack: Value = serde_json::from_slice(&bytes)?;
        if ack == json!({"active":false}) {
            return Ok(None);
        }
        if ack["active"] != true
            || ack["generation"].as_u64().unwrap_or_default() == 0
            || ack["release"] != self.instruction["release"]
            || ack["policy"] != self.policy
        {
            return Err("unverified activation response".into());
        }
        Ok(ack["generation"].as_u64())
    }

    async fn publish(
        &self,
        host: &ResidentHost,
        start: &Start,
        execution: &str,
        generation: u64,
    ) -> Result<()> {
        let bytes = host
            .dispatch(
                &self.jobs.runner,
                HostOperation::Status {
                    execution: execution.into(),
                },
            )
            .await?;
        let state: Value = serde_json::from_slice(&bytes)?;
        if state["status"] != "completed" || state["execution"] != execution {
            return Err("incomplete worker result".into());
        }
        let output: Value = serde_json::from_str(string(&state, "output_json")?)?;
        let reader = &start.evidence.as_ref().ok_or("missing evidence")?.reader;
        let request = json!({"work":"publish_finding","instruction":self.instruction,"generation":generation,"reader":reader,"key":start.key,"execution":execution,"text":string(&output,"text")?});
        let reply = host
            .dispatch_provider(
                &self.jobs.runner,
                HostOperation::Run {
                    route: "workforce".into(),
                    contract: "local.workforce@1".into(),
                    input: serde_json::to_vec(&request)?,
                    idempotency_key: None,
                },
                "fs:workforce",
            )
            .await?;
        if serde_json::from_slice::<Value>(&reply)? != json!({"saved":true}) {
            return Err("finding was not acknowledged".into());
        }
        Ok(())
    }

    pub(super) async fn run(&self, host: &ResidentHost, server: &Server) -> Result<()> {
        // Subscribe before the first scan. A wakeup carries no authority.
        // A restart repeats the signed receipt check against the durable store.
        let mut changes = server.submissions.subscribe();
        let publications = server.artifact_root.as_deref();
        let incoming = server
            .artifact_upload
            .as_ref()
            .map(|store| store.root.as_path());
        let mut pending: Vec<_> = self.jobs.starts.iter().collect();
        while !pending.is_empty() {
            let mut unavailable = 0;
            for start in pending.clone() {
                let Some(mut generation) = self.generation(host).await? else {
                    break;
                };
                let evidence = start.evidence.as_ref().ok_or("missing evidence")?;
                let mut execution = None::<String>;
                loop {
                    let bytes = if let Some(submission) = &evidence.submission {
                        let Some(bytes) = submission
                            .ready(
                                host,
                                incoming.ok_or("missing incoming store")?,
                                &evidence.publication,
                                &self.tenant,
                            )
                            .await?
                        else {
                            unavailable += 1;
                            if execution.is_some() {
                                return Err("submission no longer available".into());
                            }
                            break;
                        };
                        if self.generation(host).await? != Some(generation) {
                            break;
                        }
                        bytes
                    } else {
                        evidence.verify(publications)?
                    };
                    if let Some(id) = execution.as_deref() {
                        if self.jobs.advance(host, id).await? {
                            let result = self.publish(host, start, id, generation).await;
                            if publication_saved(result, generation, self.generation(host)).await? {
                                pending.retain(|job| job.key != start.key);
                            }
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(250)).await;
                    } else {
                        let rendered = evidence
                            .passage
                            .as_ref()
                            .map(|passage| passage.render(&start.input, &bytes))
                            .transpose()?;
                        execution = Some(
                            self.jobs
                                .start(host, start, rendered.as_ref().unwrap_or(&start.input))
                                .await?,
                        );
                    }
                    let Some(next) = self.generation(host).await? else {
                        break;
                    };
                    generation = next;
                }
            }
            if !pending.is_empty() && unavailable == pending.len() {
                changes
                    .changed()
                    .await
                    .map_err(|_| "submission channel closed")?;
            } else if !pending.is_empty() {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
        Ok(())
    }
}

// Pause can race the provider's generation check. Only revisit the
// same completed execution when the control changed during delivery.
async fn publication_saved(
    result: Result<()>,
    generation: u64,
    observe: impl std::future::Future<Output = Result<Option<u64>>>,
) -> Result<bool> {
    match result {
        Ok(()) => Ok(true),
        Err(error) => match observe.await? {
            None => Ok(false),
            Some(current) if current > generation => Ok(false),
            Some(_) => Err(error),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_passage_is_bounded_and_preserves_the_template() {
        let source = "private £12 unrelated";
        let mut range = Passage {
            field: "question".into(),
            offset: 8,
            length: 4,
            sha256: hex::encode(Sha256::digest("£12".as_bytes())),
        };
        let template = json!({"question":"Cost: ","count":2});
        assert_eq!(
            range.render(&template, source.as_bytes()).unwrap(),
            json!({"question":"Cost: £12","count":2})
        );
        assert_eq!(template["question"], "Cost: ");
        assert!(range.render(&template, b"private 1234").is_err());
        assert!(
            range
                .render(&json!({"question":false}), source.as_bytes())
                .is_err()
        );
        assert!(
            range
                .render(&json!({"question":"x".repeat(11986)}), source.as_bytes())
                .is_err()
        );
        range.offset = usize::MAX;
        assert!(range.render(&template, source.as_bytes()).is_err());
        range.offset = 9;
        range.length = 1;
        range.sha256 = hex::encode(Sha256::digest(&source.as_bytes()[9..10]));
        assert!(range.render(&template, source.as_bytes()).is_err());
        range.length = 0;
        assert!(range.render(&template, source.as_bytes()).is_err());
    }

    #[test]
    fn submission_requires_the_private_reader_and_matching_receipt() {
        let component = tempfile::NamedTempFile::new().unwrap();
        let pin = hex::encode(Sha256::digest([]));
        let digest = hex::encode(Sha256::digest(b"file"));
        let reader: Submission=serde_json::from_value(json!({"identity":"observer","component":pin,"route":"lookup","contract":"documents.lookup@1","permission":"sql:receipt","input":{"sha256":digest}})).unwrap();
        let profile = json!({"actor":"admin","artifact_upload":{},"activated_components":{(pin.clone()):pin}});
        let runner = json!({"tenant":"org","actor":"worker"});
        let workspace = json!({"identities":{"observer":{"actor":"observer","tenant":"org","scopes":["fs:sql","invoke:sql","invoke:lookup","sql:receipt"]}},"routes":{"lookup":{"infrastructure":false,"component":component.path()}}});
        let validate =
            |w: &Value, c: &Credentials, d: &str| reader.validate(w, c, &profile, &runner, d);
        let mut credentials = Credentials::new();
        validate(&workspace, &credentials, &digest).unwrap();
        assert!(validate(&workspace, &credentials, &pin).is_err());
        for (field, value) in [
            ("tenant", json!("other")),
            ("actor", json!("worker")),
            (
                "scopes",
                json!(["fs:sql", "invoke:sql", "invoke:lookup", "sql:write"]),
            ),
        ] {
            let mut changed = workspace.clone();
            changed["identities"]["observer"][field] = value;
            assert!(validate(&changed, &credentials, &digest).is_err());
        }
        credentials.insert([1; 32], "observer".into());
        assert!(validate(&workspace, &credentials, &digest).is_err());
        let mut receipt = json!({"actor":"observer","tenant":"org","byte_count":0});
        assert!(!reader.accepts(&receipt, "org", 4).unwrap());
        receipt["byte_count"] = json!(4);
        assert!(reader.accepts(&receipt, "org", 4).unwrap());
        assert!(reader.accepts(&receipt, "other", 4).is_err());
        assert!(reader.accepts(&receipt, "org", 5).is_err());
        receipt["actor"] = json!("other");
        assert!(reader.accepts(&receipt, "org", 4).is_err());
    }

    #[test]
    fn publication_rechecks_pause_after_completion() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(async {
            for observed in [None, Some(4)] {
                assert!(
                    !publication_saved(Err("stale".into()), 3, async { Ok(observed) })
                        .await
                        .unwrap()
                );
            }
            for observed in [Ok(Some(3)), Ok(Some(2)), Err("unavailable".into())] {
                assert!(
                    publication_saved(Err("denied".into()), 3, async { observed })
                        .await
                        .is_err()
                );
            }
            assert!(
                publication_saved(Ok(()), 4, async { panic!("already saved") })
                    .await
                    .unwrap()
            );
        });
    }

    #[test]
    fn activation_binds_private_runner_release_and_input() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let digest = |mut v: Value| {
            v.sort_all_objects();
            hex::encode(Sha256::digest(serde_json::to_vec(&v).unwrap()))
        };
        let job = json!({"runner":"agent","dedicated_timer_store":"state","executions":[],"starts":[{"route":"analyse","contract":"test.analyse@1","key":"once","evidence":{"reader":"owner","component":hex::encode(Sha256::digest([])),"publication":hex::encode(Sha256::digest(b"source"))},"input":{"prompt":"sample"}}]});
        let instruction = json!({"workers":[{"actor":"bot","policy":digest(job.clone())}],"release":hex::encode(Sha256::digest([]))});
        let grant = format!(
            "workforce:observe:{}",
            digest(json!(["local", instruction]))
        );
        let profile = json!({"activated_components":{(hex::encode(Sha256::digest([]))):hex::encode(Sha256::digest([]))},"actor":"owner","workspace_deployment":"workspace.json","continuations":{"activated":[job]},"workforce_directory":{"activation":instruction},"workforce_review":["workforce","local.workforce@1","fs:workforce"]});
        let binding = digest(json!(["local", "bot", "owner", "once"]));
        let workspace = json!({"execution_store":{"identity":"store","route":"state"},"routes":{"workforce":{"infrastructure":true,"component":file.path()},"analyse":{"component":file.path()}},"identities":{
            "store":{"actor":"store","tenant":"local","scopes":["execution-store.manage"]},
            "owner":{"actor":"owner","tenant":"local","scopes":[format!("workforce:read:{binding}")]},"alias":{"actor":"bot"},
            "agent":{"actor":"bot","tenant":"local","scopes":[grant,format!("workforce:publish:{binding}"),"invoke:analyse","invoke:workforce","fs:workforce"]}}});
        let mut credentials = Credentials::new();
        assert_eq!(
            Activated::prepare(&profile, &workspace, &credentials)
                .unwrap()
                .len(),
            1
        );
        assert!(
            Continuations::prepare(&profile, &workspace, &credentials)
                .unwrap()
                .is_none()
        );
        for (principal, field, replacement) in [
            ("owner", "tenant", json!("other")),
            ("owner", "actor", json!("alias")),
            ("owner", "scopes", json!([])),
            (
                "agent",
                "scopes",
                json!([grant, "invoke:analyse", "invoke:workforce", "fs:workforce"]),
            ),
        ] {
            let mut changed = workspace.clone();
            changed["identities"][principal][field] = replacement;
            assert!(Activated::prepare(&profile, &changed, &credentials).is_err());
        }
        for extra in [
            "deliver:review",
            "tool:approve:payment",
            "workforce:activate:any",
            "invoke:other",
            "execution-store.manage",
        ] {
            let mut changed = workspace.clone();
            changed["identities"]["agent"]["scopes"]
                .as_array_mut()
                .unwrap()
                .push(json!(extra));
            assert!(Activated::prepare(&profile, &changed, &credentials).is_err());
        }
        let alternate = tempfile::NamedTempFile::new().unwrap();
        fs::write(alternate.path(), b"other").unwrap();
        let mut substituted = workspace.clone();
        substituted["routes"]["analyse"]["component"] = json!(alternate.path());
        assert!(Activated::prepare(&profile, &substituted, &credentials).is_err());
        let root = tempfile::tempdir().unwrap();
        let agents = Activated::prepare(&profile, &workspace, &credentials).unwrap();
        let evidence = agents[0].jobs.starts[0].evidence.as_ref().unwrap();
        let path = root.path().join(&evidence.publication);
        assert!(evidence.verify(Some(root.path())).is_err());
        fs::write(&path, b"source").unwrap();
        evidence.verify(Some(root.path())).unwrap();
        fs::write(&path, b"forged").unwrap();
        assert!(evidence.verify(Some(root.path())).is_err());
        let mut changed = profile.clone();
        changed["continuations"]["activated"][0]["starts"][0]["input"]["prompt"] = json!("changed");
        assert!(Activated::prepare(&changed, &workspace, &credentials).is_err());
        credentials.insert([0; 32], "alias".into());
        assert!(Activated::prepare(&profile, &workspace, &credentials).is_err());
        credentials.clear();
        fs::write(file.path(), b"changed").unwrap();
        assert!(Activated::prepare(&profile, &workspace, &credentials).is_err());
    }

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
