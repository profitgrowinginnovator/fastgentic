//! Compare the same pinned suite across two runs. Verify trace integrity first.
use super::*;
use serde_json::Value;

type Verdicts = BTreeMap<(String, u64), bool>;
fn load(dir: &Path) -> Result<(Value, Verdicts), TargetError> {
    let report: Value = serde_json::from_slice(&fs::read(dir.join("report.json"))?)?;
    let mut results = BTreeMap::new();
    if report["schema"] != 1
        || report["mandatory_threshold"] != 1
        || !matches!(
            report["mode"].as_str(),
            Some("signed-local" | "fixture" | "local-inference" | "protocol-fixtures")
        )
        || !report["dataset_sha256"].as_str().is_some_and(digest)
    {
        return Err("unsupported report".into());
    }
    for trial in report["trials"].as_array().ok_or("no trials")? {
        let case = trial["case"].as_str().ok_or("missing case")?;
        let n = trial["repetition"].as_u64().ok_or("missing sample")?;
        let path = format!("{case}-{n}.json");
        if case.is_empty()
            || case.len() > 48
            || !case
                .bytes()
                .all(|c| c.is_ascii_lowercase() || matches!(c, b'-' | b'_'))
            || !(1..=8).contains(&n)
            || trial["trace"] != path
        {
            return Err("bad trace id".into());
        }
        let trace = dir.join(path);
        if trace.is_symlink() {
            return Err("unexpected symlink".into());
        }
        let data = fs::read(trace)?;
        let record: Value = serde_json::from_slice(&data)?;
        if hash(&data) != trial["sha256"]
            || record["mode"] != report["mode"]
            || record["case"] != case
            || record["repetition"] != n
            || record["passed"] != trial["passed"]
        {
            return Err("inconsistent trace".into());
        }
        let passed = trial["passed"].as_bool().ok_or("missing verdict")?;
        if results.insert((case.to_owned(), n), passed).is_some() {
            return Err("duplicate trial".into());
        }
    }
    if results.is_empty() || report["passed"] != results.values().all(|p| *p) {
        return Err("inconsistent summary".into());
    }
    Ok((report, results))
}
pub fn compare(base: &Path, candidate: &Path) -> Result<bool, TargetError> {
    let (before, a) = load(base)?;
    let (after, b) = load(candidate)?;
    let rebuilt = before["scenario_sha256"].as_str().is_some_and(digest)
        && before["scenario_sha256"] == after["scenario_sha256"]
        && before["builds"].is_object()
        && after["builds"].is_object()
        && before["builds"] != after["builds"];
    if (before["dataset_sha256"] != after["dataset_sha256"] && !rebuilt)
        || ["mode", "models", "provider_sha256"]
            .iter()
            .any(|k| before[*k] != after[*k])
        || a.keys().ne(b.keys())
    {
        return Err("incomparable runs".into());
    }
    let regressions: Vec<_> = a
        .iter()
        .filter_map(|(key, pass)| (*pass && !b[key]).then_some(key))
        .collect();
    let passed = b.values().all(|x| *x);
    println!(
        "{}",
        json!({"samples":a.len(),"regressions":regressions,"candidate_passed":passed})
    );
    Ok(passed)
}
