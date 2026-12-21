//! Run exact existing Rust tests. Plans cannot name executables or supply arguments.
use super::*;
use serde_json::Value;
use std::process::Stdio;
use tokio::process::Command;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    repetitions: usize,
    timeout_s: u64,
    cost_limit_micros: u64,
    cases: BTreeSet<String>,
    models: BTreeMap<String, String>,
    minimum_pass_percent: u8,
    max_answer_tokens: u64,
}
fn binding(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "stale-approval" => (
            "human",
            "work::tests::change_invalidates_prior_vote_and_cancellation_closes_once",
        ),
        "access" => (
            "human",
            "work::tests::tampering_revocation_and_replay_never_release",
        ),
        "events" => (
            "events",
            "worker::tests::recovery_fencing_order_and_follow_up",
        ),
        "replay" => (
            "events",
            "worker::tests::scheduled_delivery_and_audited_replay",
        ),
        "arguments" => (
            "policy",
            "model::protocol::tests::malformed_and_oversized_tool_payloads_fail_before_use",
        ),
        "deadline" => (
            "timeout",
            "asynchronous_profile_lookup_shares_the_credential_and_inference_deadline",
        ),
        "retrieval" => (
            "signed",
            "signed_rag::signed_rag_uses_real_rig_vectors_and_explicit_authorized_reindex",
        ),
        "judgment" => ("signed", "signed_tools::signed_local_judgments"),
        _ => return None,
    })
}
pub(super) async fn pin_models(models: &BTreeMap<String, String>) -> Result<(), TargetError> {
    let response = crate::child::Driver::start(
        Command::new("curl")
            .args([
                "-q",
                "--noproxy",
                "*",
                "--max-time",
                "5",
                "-fsS",
                "http://127.0.0.1:11434/api/tags",
            ])
            .kill_on_drop(true),
    )?
    .finish()
    .await?;
    let tags: Value = serde_json::from_slice(&response)?;
    if !models.iter().all(|(name, pin)| {
        digest(pin)
            && tags["models"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v["name"] == *name && v["digest"] == *pin))
    }) {
        return Err("local model identity mismatch".into());
    }
    Ok(())
}
async fn check(id: &str, root: &Path, plan: &Suite) -> Result<String, TargetError> {
    let (key, name) = binding(id).ok_or("missing driver")?;
    let bin = fs::read_to_string(root.join(format!("{key}.path")))?;
    let bin = fs::canonicalize(bin.trim())?;
    let driver_sha = hash(&fs::read(&bin)?);
    let mut command = Command::new(bin);
    command
        .args(["--exact", name, "--nocapture"])
        .env_remove("PC08_CRASH")
        .env_remove("PC08_CRASH_CHILD")
        .env_remove("FASTGENTIC_WORKER_CLI")
        .stdin(Stdio::null())
        .kill_on_drop(true);
    if key == "signed" {
        command.arg("--ignored");
    }
    if id == "judgment" {
        pin_models(&plan.models).await?;
    }
    let result = crate::child::Driver::start(&mut command)?.finish().await?;
    let text = std::str::from_utf8(&result)?;
    if !text
        .lines()
        .any(|line| line.starts_with("test result: ok. 1 passed; 0 failed; 0 ignored;"))
    {
        return Err("required probe did not pass".into());
    }
    let mut observation = json!({"driver_sha256":driver_sha,"test":name,"passed":true});
    if id == "retrieval" {
        if !text.contains("4 labels passed recall@2 and exact citation checks") {
            return Err("missing labels".into());
        }
        observation["citation_checks"] = json!(4);
        observation["recall_at_2"] = json!(1);
    }
    if id == "judgment" {
        pin_models(&plan.models).await?;
        let raw = text
            .lines()
            .find_map(|l| l.strip_prefix("tool-agent 0 Completed None Some("))
            .and_then(|v| v.strip_suffix(')'))
            .ok_or("missing signed answer")?;
        let answer: Value = serde_json::from_str(&serde_json::from_str::<String>(raw)?)?;
        let input = answer["usage"]["input_tokens"]
            .as_u64()
            .ok_or("input tokens")?;
        let output = answer["usage"]["output_tokens"]
            .as_u64()
            .ok_or("output tokens")?;
        if answer["provider"] != "ollama"
            || answer["model"] != "llama3.2:1b"
            || answer["text"] != "billing"
            || answer["value"] != "billing"
            || answer["tools_executed"] != 1
            || input == 0
            || output == 0
            || output > plan.max_answer_tokens
        {
            return Err("answer outside rubric".into());
        }
        observation["answer_tokens"] = json!({"input":input,"output":output});
        observation["model_agreed"] = json!(
            answer["model_agreed"]
                .as_bool()
                .ok_or("missing model agreement")?
        );
    }
    Ok(observation.to_string())
}
pub async fn run(live: bool, file: &Path, out: &Path, drivers: &Path) -> Result<bool, TargetError> {
    let bytes = fs::read(file)?;
    let p: Suite = serde_json::from_slice(&bytes)?;
    let expected = if live {
        vec!["judgment"]
    } else {
        vec![
            "stale-approval",
            "access",
            "events",
            "replay",
            "arguments",
            "deadline",
            "retrieval",
        ]
    };
    if p.cases != expected.into_iter().map(String::from).collect()
        || p.cost_limit_micros != 0
        || p.minimum_pass_percent != 100
        || !(2..=5).contains(&p.repetitions)
        || !(1..=1200).contains(&p.timeout_s)
        || (live
            && (p.models.len() != 2
                || !p.models.contains_key("gemma3:latest")
                || !p.models.contains_key("llama3.2:1b")
                || !(1..=256).contains(&p.max_answer_tokens)))
        || (!live && (!p.models.is_empty() || p.max_answer_tokens != 0))
    {
        return Err("invalid conformance plan".into());
    }
    fs::create_dir(out)?;
    let plan = Arc::new(p);
    let config = plan.clone();
    let root = drivers.to_owned();
    let target = target_fn(move |case: Case| {
        let (root, cfg) = (root.clone(), config.clone());
        async move { check(&case.id, &root, &cfg).await }
    });
    let mode = if live {
        "local-inference"
    } else {
        "protocol-fixtures"
    };
    let report = Experiment::new(mode)
        .dataset(Dataset::new(plan.cases.iter().map(|id| Case::new(id, id))))
        .target(target)
        .evaluator(evaluators::no_error())
        .evaluator(evaluators::json().require("passed"))
        .threshold("no_error", 1.0)
        .repetitions(plan.repetitions)
        .concurrency(1)
        .trial_timeout(Duration::from_secs(plan.timeout_s))
        .run()
        .await?;
    let mut trials = vec![];
    let mut agreements = 0usize;
    for t in &report.trials {
        let id = &t.trial.case_id;
        let n = t.trial.repetition;
        let trace = format!("{id}-{n}.json");
        let result = serde_json::from_str::<Value>(&t.trial.output).unwrap_or(Value::Null);
        let passed = t.passed() && t.trial.error.is_none() && result["passed"] == true;
        agreements += usize::from(result["model_agreed"] == true);
        let data = serde_json::to_vec_pretty(
            &json!({"case":id,"mode":mode,"repetition":n,"passed":passed,"observation":result}),
        )?;
        fs::write(out.join(&trace), &data)?;
        trials.push(json!({"case":id,"repetition":n,"passed":passed,"trace":trace,"sha256":hash(&data),"latency_ms":t.trial.latency.as_millis()}));
    }
    let passed = report.passed()
        && trials.len() == plan.repetitions * plan.cases.len()
        && trials.iter().all(|t| t["passed"] == true);
    let mut summary = json!({"schema":1,"mode":mode,"dataset_sha256":hash(&bytes),"models":plan.models,"cost_micros":0,"mandatory_threshold":1,"trials":trials,"passed":passed});
    if live {
        summary["proposal_agreement"] = json!({"matched":agreements,"trials":trials.len()});
    }
    fs::write(
        out.join("report.json"),
        serde_json::to_vec_pretty(&summary)?,
    )?;
    Ok(passed)
}
