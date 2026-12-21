use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
fn run(plan: &Path, out: &Path, fixture: &Path) -> bool {
    Command::new(env!("CARGO_BIN_EXE_fastgentic-evaluation"))
        .arg("fixture")
        .arg(plan)
        .arg(out)
        .arg(fixture)
        .status()
        .unwrap()
        .success()
}
#[test]
fn one_penny_and_replay_fail_with_evidence() {
    let base = std::env::temp_dir().join(format!("fastgentic-gate-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    let data = base.join("data.json");
    let plan = Path::new("work.json");
    for (name, field, value) in [
        ("control", "amount_minor", 62500000),
        ("penny", "amount_minor", 62499999),
        ("repeat", "events", 2),
        ("review", "reviewers", 1),
    ] {
        let mut fixture: Value = serde_json::from_str(include_str!("../fixture.json")).unwrap();
        fixture["sale"][field] = json!(value);
        fs::write(&data, fixture.to_string()).unwrap();
        let out = base.join(name);
        assert_eq!(run(plan, &out, &data), name == "control");
        let report: Value =
            serde_json::from_slice(&fs::read(out.join("report.json")).unwrap()).unwrap();
        assert_eq!(report["mode"], "fixture");
        let trials = report["trials"].as_array().unwrap();
        assert_eq!(trials.len(), 4);
        for t in trials {
            let record: Value =
                serde_json::from_slice(&fs::read(out.join(t["trace"].as_str().unwrap())).unwrap())
                    .unwrap();
            assert_eq!(
                record["passed"],
                name == "control" || t["case"] == "discount"
            );
            assert_eq!(
                record["observed"]["events"],
                fixture[t["case"].as_str().unwrap()]["events"]
            );
        }
    }
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn comparison_binds_trace_and_dataset() {
    let base = std::env::temp_dir().join(format!("fastgentic-compare-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    let before = base.join("before");
    let after = base.join("after");
    for dir in [&before, &after] {
        assert!(run(Path::new("work.json"), dir, Path::new("fixture.json")));
    }
    let compare = || {
        Command::new(env!("CARGO_BIN_EXE_fastgentic-evaluation"))
            .arg("compare")
            .arg(&before)
            .arg(&after)
            .status()
            .unwrap()
            .success()
    };
    assert!(compare());
    let file = after.join("report.json");
    let original = fs::read(&file).unwrap();
    let mut report: Value = serde_json::from_slice(&original).unwrap();
    report["dataset_sha256"] = json!("a".repeat(64));
    fs::write(&file, report.to_string()).unwrap();
    assert!(!compare());
    fs::write(&file, original).unwrap();
    fs::write(after.join("sale-1.json"), "{}").unwrap();
    assert!(!compare());
    let mut plan: Value = serde_json::from_str(include_str!("../work.json")).unwrap();
    let mut observations: Value = serde_json::from_str(include_str!("../fixture.json")).unwrap();
    plan["cases"][0]["expected"]["app"] = json!("b".repeat(64));
    observations["sale"]["app"] = json!("b".repeat(64));
    let input = base.join("plan.json");
    let fixture = base.join("fixture.json");
    fs::write(&fixture, observations.to_string()).unwrap();
    for (name, expected) in [("rebuild", true), ("changed", false)] {
        if !expected {
            plan["timeout_s"] = json!(1200);
        }
        fs::write(&input, plan.to_string()).unwrap();
        let out = base.join(name);
        assert!(run(&input, &out, &fixture));
        assert_eq!(
            Command::new(env!("CARGO_BIN_EXE_fastgentic-evaluation"))
                .arg("compare")
                .arg(&before)
                .arg(out)
                .status()
                .unwrap()
                .success(),
            expected
        );
    }
    fs::remove_dir_all(base).unwrap();
}
