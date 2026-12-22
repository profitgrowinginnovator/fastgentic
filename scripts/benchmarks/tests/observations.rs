use std::process::Command;

#[test]
fn smoke_records_independent_trial_counts_without_running_unsigned_code() {
    for (options, expected) in [
        (vec!["--iterations", "30"], 30),
        (vec!["--cold-iterations", "5", "--iterations", "30"], 5),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_fastgentic-benchmarks"))
            .args(["--smoke", "--warmup", "0"])
            .args(options)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["schema"], 4);
        assert_eq!(report["configuration"]["cold_iterations"], expected);
        assert_eq!(report["configuration"]["iterations"], 30);
        assert_eq!(report["cold_trials"], serde_json::json!([]));
    }
}

#[test]
fn no_empty_cold_sample_set() {
    let result = Command::new(env!("CARGO_BIN_EXE_fastgentic-benchmarks"))
        .args(["--cold-iterations", "0"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("--cold-iterations must be positive"));
}

#[test]
fn client_limit_rejects_empty_or_excessive_capacity() {
    for value in ["0", "257"] {
        let result = Command::new(env!("CARGO_BIN_EXE_fastgentic-benchmarks"))
            .args(["--max-in-flight", value, "--smoke"])
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("--max-in-flight"));
    }
}
