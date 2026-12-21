mod calibration;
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
    if p.schema != 1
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
    async fn run(&self, p: &Plan) -> Result<Vec<Facts>, TargetError> {
        match self {
            Self::Fixture(data) => p
                .cases
                .iter()
                .map(|s| {
                    data.get(&s.id)
                        .filter(|f| digest(&f.app))
                        .cloned()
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
                work::execute(driver, &p.cases).await
            }
        }
    }
}
type Batch = Option<(u128, Vec<Facts>)>;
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
                let result = tokio::time::timeout(limit, mode.run(&config))
                    .await
                    .ok()
                    .and_then(Result::ok);
                cache
                    .1
                    .push(result.map(|facts| (now.elapsed().as_millis(), facts)));
            }
            let i = config
                .cases
                .iter()
                .position(|s| s.id == case.id)
                .ok_or("unknown case")?;
            let fact = cache
                .1
                .get(index)
                .and_then(Option::as_ref)
                .and_then(|(_, f)| f.get(i))
                .ok_or("driver failed")?;
            Ok(serde_json::to_string(fact)?)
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
        let latency = cache.1[n - 1].as_ref().map(|(ms, _)| *ms);
        let passed = t.passed() && actual.is_some() && t.trial.error.is_none();
        let record = json!({"case":id,"mode":identity,"repetition":n,"passed":passed,"observed":actual,"batch_ms":latency});
        let data = serde_json::to_vec_pretty(&record)?;
        fs::write(out.join(&trace), &data)?;
        trials.push(json!({"case":id,"repetition":n,"passed":passed,"trace":trace,"sha256":hash(&data),"batch_ms":latency}));
    }
    let passed = report.passed()
        && trials.len() == p.cases.len() * p.repetitions
        && trials.iter().all(|r| r["passed"] == true);
    let summary = json!({"schema":1,"mode":identity,"provider_sha256":p.provider_sha256,"dataset_sha256":hash(bytes),"mandatory_threshold":1,"tokens":0,"cost_micros":0,"trials":trials,"passed":passed});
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
