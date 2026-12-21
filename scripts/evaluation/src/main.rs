mod calibration;
mod child;
mod history;
mod probes;
mod work;
use rig_evals::{Case, Dataset, Experiment, TargetError, evaluators, target_fn};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
struct Facts {
    app: String,
    approved: bool,
    released: bool,
    reviewers: u64,
    receipts: u64,
    events: u64,
    amount_minor: i64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spec {
    id: String,
    field: String,
    scale: i64,
    expected: Facts,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    driver_test: String,
    schema: u8,
    repetitions: usize,
    timeout_s: u64,
    cost_limit_micros: u64,
    provider_sha256: String,
    cases: Vec<Spec>,
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn plan(bytes: &[u8]) -> Result<Plan, TargetError> {
    if bytes.len() > 65536 {
        return Err("oversize plan".into());
    }
    let p: Plan = serde_json::from_slice(bytes)?;
    let mut ids = BTreeSet::new();
    let key = |s: &str| {
        !s.is_empty() && s.len() <= 48 && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
    };
    if p.driver_test.len() > 128
        || p.driver_test.is_empty()
        || !p
            .driver_test
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b':'))
        || p.schema != 1
        || !(2..=8).contains(&p.repetitions)
        || !(1..=1800).contains(&p.timeout_s)
        || p.cost_limit_micros != 0
        || !digest(&p.provider_sha256)
        || !(1..=32).contains(&p.cases.len())
        || p.cases.iter().any(|s| {
            !key(&s.id)
                || !key(&s.field)
                || !ids.insert(&s.id)
                || !matches!(s.scale, 1 | 100 | 1000 | 10000)
                || !digest(&s.expected.app)
                || s.expected.events != 1
                || s.expected.reviewers == 0
                || s.expected.receipts == 0
                || s.expected.approved != s.expected.released
        })
    {
        return Err("invalid evaluation definition".into());
    }
    Ok(p)
}

#[derive(Clone)]
enum Mode {
    Fixture(BTreeMap<String, Facts>),
    Signed(PathBuf),
}
impl Mode {
    async fn run(&self, p: &Plan) -> Result<Vec<Observation>, TargetError> {
        match self {
            Self::Fixture(data) => p
                .cases
                .iter()
                .map(|s| {
                    data.get(&s.id)
                        .filter(|f| digest(&f.app))
                        .cloned()
                        .map(|facts| Observation {
                            facts,
                            evidence: serde_json::Value::Null,
                        })
                        .ok_or_else(|| "fixture missing".into())
                })
                .collect(),
            Self::Signed(driver) => {
                let provider =
                    PathBuf::from(env::var_os("WORK_BUILD").ok_or("WORK_BUILD missing")?)
                        .join("wasm32-wasip3/release/sqlite-provider.wasm");
                if hash(&fs::read(provider)?) != p.provider_sha256 {
                    return Err("provider mismatch".into());
                }
                work::execute(driver, &p.driver_test, &p.cases).await
            }
        }
    }
}
struct Observation {
    facts: Facts,
    evidence: serde_json::Value,
}
type Batch = (u128, Result<Vec<Observation>, &'static str>);
async fn evaluate(bytes: &[u8], mode: Mode, out: &Path) -> Result<bool, TargetError> {
    let p = Arc::new(plan(bytes)?);
    let cases =
        Dataset::new(p.cases.iter().map(|s| {
            Case::new(&s.id, &s.id).expected(serde_json::to_string(&s.expected).unwrap())
        }));
    let identity = match &mode {
        Mode::Fixture(_) => "fixture",
        Mode::Signed(_) => "signed-local",
    };
    fs::create_dir(out)?;
    let batches = Arc::new(Mutex::new((
        BTreeMap::<String, usize>::new(),
        Vec::<Batch>::new(),
    )));
    let runner = batches.clone();
    let config = p.clone();
    let limit = Duration::from_secs(p.timeout_s);
    let target = target_fn(move |case: Case| {
        let (runner, config, mode) = (runner.clone(), config.clone(), mode.clone());
        async move {
            let mut cache = runner.lock().await;
            let count = cache.0.entry(case.id.clone()).or_default();
            let index = *count;
            *count += 1;
            // A single integration test executes the entire dataset. Never reuse
            // observations across repetitions or launch a second driver on failure.
            if index == cache.1.len() {
                let now = Instant::now();
                let result = match tokio::time::timeout(limit, mode.run(&config)).await {
                    Err(_) => Err("timeout"),
                    Ok(Ok(rows)) => Ok(rows),
                    Ok(Err(e)) => Err(match e.to_string().as_str() {
                        "provider mismatch" => "provider mismatch",
                        "driver failed" => "driver failed",
                        "receipt mismatch" => "receipt mismatch",
                        "unbound outcome" => "unbound outcome",
                        "driver output limit" => "output limit",
                        _ => "invalid evidence or configuration",
                    }),
                };
                cache.1.push((now.elapsed().as_millis(), result));
            }
            let i = config
                .cases
                .iter()
                .position(|s| s.id == case.id)
                .ok_or("unknown case")?;
            let fact = cache
                .1
                .get(index)
                .and_then(|(_, f)| f.as_ref().ok())
                .and_then(|f| f.get(i))
                .ok_or("driver failed")?;
            Ok(serde_json::to_string(&fact.facts)?)
        }
    });
    let report = Experiment::new("business-outcomes")
        .dataset(cases)
        .target(target)
        .repetitions(p.repetitions)
        .concurrency(1)
        .evaluator(evaluators::no_error())
        .evaluator(evaluators::equals())
        .threshold("equals", 1.0)
        .threshold("no_error", 1.0)
        .run()
        .await?;
    let cache = batches.lock().await;
    let mut trials = vec![];
    for t in &report.trials {
        let id = &t.trial.case_id;
        let n = t.trial.repetition;
        let trace = format!("{id}-{n}.json");
        let actual = serde_json::from_str::<Facts>(&t.trial.output).ok();
        let (latency, result) = &cache.1[n - 1];
        let i = p
            .cases
            .iter()
            .position(|s| s.id == *id)
            .ok_or("unexpected id")?;
        let evidence = result.as_ref().ok().map(|rows| &rows[i].evidence);
        let failure = result
            .as_ref()
            .err()
            .copied()
            .or_else(|| (!t.passed()).then_some("outcome mismatch"));
        let passed = t.passed() && actual.is_some() && t.trial.error.is_none();
        let record = json!({"case":id,"mode":identity,"repetition":n,"passed":passed,"observed":actual,"failure":failure,"evidence":evidence,"batch_ms":latency});
        let data = serde_json::to_vec_pretty(&record)?;
        fs::write(out.join(&trace), &data)?;
        trials.push(json!({"case":id,"repetition":n,"passed":passed,"trace":trace,"sha256":hash(&data),"batch_ms":latency}));
    }
    let passed = report.passed()
        && trials.len() == p.cases.len() * p.repetitions
        && trials.iter().all(|r| r["passed"] == true);
    let mut normalized: serde_json::Value = serde_json::from_slice(bytes)?;
    for item in normalized["cases"].as_array_mut().ok_or("missing cases")? {
        item["expected"]["app"] = serde_json::Value::Null;
    }
    let scenario = hash(&serde_json::to_vec(&normalized)?);
    let builds: BTreeMap<_, _> = p.cases.iter().map(|s| (&s.id, &s.expected.app)).collect();
    let summary = json!({"builds":builds,"schema":1,"mode":identity,"provider_sha256":p.provider_sha256,"dataset_sha256":hash(bytes),"scenario_sha256":scenario,"mandatory_threshold":1,"tokens":0,"cost_micros":0,"trials":trials,"passed":passed});
    fs::write(
        out.join("report.json"),
        serde_json::to_vec_pretty(&summary)?,
    )?;
    Ok(passed)
}

#[tokio::main]
async fn main() -> Result<std::process::ExitCode, TargetError> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if let [mode, base, candidate] = args.as_slice()
        && mode == "compare"
    {
        return Ok(
            if history::compare(Path::new(base), Path::new(candidate))? {
                std::process::ExitCode::SUCCESS
            } else {
                std::process::ExitCode::FAILURE
            },
        );
    }
    if let [mode, path, out] = args.as_slice()
        && mode == "calibrate"
    {
        return Ok(
            if calibration::run(Path::new(path), Path::new(out)).await? {
                std::process::ExitCode::SUCCESS
            } else {
                std::process::ExitCode::FAILURE
            },
        );
    }
    let [mode, path, out, source] = args.as_slice() else {
        return Err("expected fixture|signed|local|protocol PLAN NEW_DIRECTORY SOURCE, calibrate PLAN NEW_DIRECTORY or compare BASE CANDIDATE".into());
    };
    if matches!(mode.as_str(), "protocol" | "local") {
        let ok = probes::run(
            mode == "local",
            Path::new(path),
            Path::new(out),
            Path::new(source),
        )
        .await?;
        return Ok(if ok {
            std::process::ExitCode::SUCCESS
        } else {
            std::process::ExitCode::FAILURE
        });
    }
    let mode = match mode.as_str() {
        "fixture" => Mode::Fixture(serde_json::from_slice(&fs::read(source)?)?),
        "signed" => Mode::Signed(fs::canonicalize(source)?),
        _ => return Err("unknown mode".into()),
    };
    let ok = evaluate(&fs::read(path)?, mode, Path::new(out)).await?;
    Ok(if ok {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuse_unbounded_or_ambiguous_plans() {
        let source: serde_json::Value = serde_json::from_str(include_str!("../work.json")).unwrap();
        for (key, v) in [
            ("repetitions", 0),
            ("repetitions", 9),
            ("cost_limit_micros", 1),
            ("timeout_s", 0),
        ] {
            let mut p = source.clone();
            p[key] = json!(v);
            assert!(plan(p.to_string().as_bytes()).is_err());
        }
        for id in ["sale", "../data", ""] {
            let mut p = source.clone();
            p["cases"][1]["id"] = json!(id);
            assert!(plan(p.to_string().as_bytes()).is_err());
        }
    }
}
