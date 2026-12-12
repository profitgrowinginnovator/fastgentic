//! Cancellation uses the real prepared factory, not a substitute process.
#![cfg(unix)]
use serde_json::Value;
use std::{
    fs,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires actual prepared Travel package and pinned Ollama on PATH"]
fn interrupt_stops_owned_native_demo_groups() {
    for signal in ["-INT", "-TERM"] {
        check_signal(signal);
    }
}

fn check_signal(signal: &str) {
    let packages =
        std::env::var_os("FASTGENTIC_QUALIFY_PACKAGES").expect("set FASTGENTIC_QUALIFY_PACKAGES");
    let log = tempfile::NamedTempFile::new().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_fastgentic-distribution"))
        .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["qualify-demos"])
        .arg(packages)
        .args(["--demo", "travel"])
        .stdout(log.as_file().try_clone().unwrap())
        .stderr(log.as_file().try_clone().unwrap())
        .spawn()
        .unwrap();
    let started = Instant::now();
    let mut worker = None;
    while started.elapsed() < Duration::from_secs(20) {
        let output = fs::read_to_string(log.path()).unwrap();
        worker = output
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|event| event["event"] == "service-started")
            .and_then(|event| event["pid"].as_u64());
        if worker.is_some() || child.try_wait().unwrap().is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let signalled = Command::new("/bin/kill")
        .args([signal, &child.id().to_string()])
        .status()
        .unwrap()
        .success();
    let deadline = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if deadline.elapsed() >= Duration::from_secs(15) {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(pid) = worker {
                let _ = Command::new("/bin/kill")
                    .args(["-KILL", "--", &format!("-{pid}")])
                    .status();
            }
            panic!("qualification cancellation exceeded 15s");
        }
        thread::sleep(Duration::from_millis(50));
    };
    let output = fs::read_to_string(log.path()).unwrap();
    assert!(signalled, "qualifier exited before the interrupt");
    assert!(!status.success());
    assert!(
        output.contains("Cancelled"),
        "qualifier did not report cancellation"
    );
    let pid = worker.expect("actual prepared factory did not start");
    assert!(
        !Command::new("/bin/kill")
            .args(["-0", "--", &format!("-{pid}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success(),
        "owned demo process group survived cancellation"
    );
}
