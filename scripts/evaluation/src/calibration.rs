//! A judge is calibrated on fixed samples independently of the mandatory gates.
use super::*;
use rig_agent::AgentBuilder;
use rig_core::providers::ollama::OllamaConfig;
use rig_evals::LlmJudge;
use rig_reqwest::ReqwestClient;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    id: String,
    answer: String,
    pass: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rubric {
    judge: String,
    sha256: String,
    repetitions: usize,
    max_output_tokens: u64,
    cost_limit_micros: u64,
    threshold: f64,
    rubric: String,
    input: String,
    samples: Vec<Sample>,
}

pub async fn run(file: &Path, out: &Path) -> Result<bool, TargetError> {
    let bytes = fs::read(file)?;
    let r: Rubric = serde_json::from_slice(&bytes)?;
    let mut ids = BTreeSet::new();
    if r.judge != "gemma3:latest"
        || !digest(&r.sha256)
        || r.cost_limit_micros != 0
        || !(2..=5).contains(&r.repetitions)
        || !(1..=256).contains(&r.max_output_tokens)
        || !(0.5..=1.).contains(&r.threshold)
        || !(2..=16).contains(&r.samples.len())
        || r.input.len() > 1024
        || r.rubric.len() > 1024
        || !r.samples.iter().any(|s| s.pass)
        || !r.samples.iter().any(|s| !s.pass)
        || r.samples.iter().any(|s| {
            !ids.insert(&s.id)
                || s.id.len() > 32
                || s.id.is_empty()
                || !s.id.bytes().all(|b| b.is_ascii_lowercase())
                || s.answer.len() > 1024
        })
    {
        return Err("invalid rubric".into());
    }
    let pins = BTreeMap::from([(r.judge.clone(), r.sha256.clone())]);
    super::probes::pin_models(&pins).await?;
    fs::create_dir(out)?;
    let http = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(90))
        .build()?;
    let model = OllamaConfig::new()
        .with_base_url("http://127.0.0.1:11434")
        .connect(ReqwestClient::from(http))
        .native_completion(&r.judge);
    let agent = AgentBuilder::new(model)
        .temperature(0.)
        .max_tokens(r.max_output_tokens)
        .default_max_turns(1)
        .build();
    let cases = Dataset::new(r.samples.iter().map(|s| Case::new(&s.id, &r.input)));
    let answers: BTreeMap<_, _> = r
        .samples
        .iter()
        .map(|s| (s.id.clone(), s.answer.clone()))
        .collect();
    let now = Instant::now();
    let report = Experiment::new("calibration")
        .dataset(cases)
        .repetitions(r.repetitions)
        .concurrency(1)
        .target(target_fn(move |case: Case| {
            let answer = answers[&case.id].clone();
            async move { Ok(answer) }
        }))
        .evaluator(LlmJudge::new(agent, r.rubric).threshold(r.threshold))
        .trial_timeout(Duration::from_secs(100))
        .run()
        .await?;
    super::probes::pin_models(&pins).await?;
    let mut rows = vec![];
    for s in &r.samples {
        let mut scores = vec![];
        let mut matched = true;
        for t in report.trials.iter().filter(|t| t.trial.case_id == s.id) {
            let grade = &t.scores[0];
            let valid = t.trial.error.is_none()
                && !grade.not_applicable
                && grade.label.as_deref() != Some("error");
            matched &= valid && grade.passed == s.pass;
            if valid {
                scores.push(grade.value);
            }
        }
        let n = scores.len().max(1) as f64;
        let mean = scores.iter().sum::<f64>() / n;
        let variance = scores.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
        rows.push(json!({"case":s.id,"scores":scores,"mean":mean,"variance":variance,"expected_pass":s.pass,"matched":matched&&scores.len()==r.repetitions}));
    }
    let passed = rows.iter().all(|v| v["matched"] == true);
    let summary = json!({"schema":1,"mode":"local-calibration","models":pins,"dataset_sha256":hash(&bytes),"samples":rows,"threshold":r.threshold,"tokens":report.tokens,"elapsed_ms":now.elapsed().as_millis(),"cost_micros":0,"passed":passed});
    fs::write(
        out.join("report.json"),
        serde_json::to_vec_pretty(&summary)?,
    )?;
    Ok(passed)
}
