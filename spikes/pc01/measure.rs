//! Standalone local probe driver. Run from the repository root after fetching
//! the locked spike workspace. No Rust crate under test is loaded by this tool.
use std::{
    collections::BTreeSet,
    env, fs,
    io::Write,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
const MANIFEST: &str = "spikes/pc01/Cargo.toml";
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let target = env::args().nth(1).ok_or("expected target triple")?;
    let p3 = target == "wasm32-wasip3";
    assert!(p3 || target == "aarch64-apple-darwin");
    let dir = format!("target/pc01/{target}");
    fs::create_dir_all(&dir)?;
    let mut report = fs::File::create(format!("{dir}/results.tsv"))?;
    writeln!(report, "feature\tpackages\tbuild_ms\tlinked_bytes\tresult")?;
    for row in fs::read_to_string("docs/evidence/pc01/upstream.tsv")?
        .lines()
        .skip(1)
    {
        let feature = row.split('\t').next().ok_or("missing feature")?;
        if let Ok(list) = env::var("PROBE_ONLY")
            && !list.split(',').any(|f| f == feature)
        {
            continue;
        }
        let args = [
            "--locked",
            "--offline",
            "--manifest-path",
            MANIFEST,
            "--target",
            &target,
            "--features",
            feature,
        ];
        let tree = Command::new("cargo")
            .arg("tree")
            .args(args)
            .args(["-e", "normal", "--prefix", "none", "--format", "{p}"])
            .output()?;
        if !tree.status.success() {
            return Err(String::from_utf8_lossy(&tree.stderr).into_owned().into());
        }
        let text = String::from_utf8(tree.stdout)?;
        let packages = text
            .lines()
            .skip(1)
            .map(|s| s.trim_end_matches(" (*)"))
            .collect::<BTreeSet<_>>();
        fs::write(
            format!("{dir}/{feature}.tree"),
            packages.iter().copied().collect::<Vec<_>>().join("\n"),
        )?;
        let log = fs::File::create(format!("{dir}/{feature}.log"))?;
        let start = Instant::now();
        let mut child = Command::new("cargo")
            .arg("build")
            .args(args)
            .args(["--target-dir", "target/spike-build", "-j1"])
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_INCREMENTAL", "0")
            .stderr(log)
            .spawn()?;
        let result = loop {
            if let Some(status) = child.try_wait()? {
                break if status.success() { "linked" } else { "failed" };
            }
            if start.elapsed() > Duration::from_secs(180) {
                child.kill()?;
                child.wait()?;
                break "timeout";
            }
            thread::sleep(Duration::from_millis(50));
        };
        let ms = start.elapsed().as_millis();
        let mut bytes = 0;
        let mut outcome = result;
        if result == "linked" {
            let file = format!(
                "target/spike-build/{target}/debug/pc01-probe{}",
                if p3 { ".wasm" } else { "" }
            );
            bytes = fs::metadata(&file)?.len();
            {
                let mut command = if p3 {
                    let mut cmd = Command::new(env::var("WASMTIME")?);
                    cmd.args([
                        "run",
                        "-S",
                        "p3=y",
                        "-W",
                        "component-model-async=y,timeout=10s",
                        "-C",
                        "cache=n",
                        &file,
                    ]);
                    cmd
                } else {
                    Command::new(&file)
                };
                let output = command.stdin(Stdio::null()).output()?;
                fs::write(format!("{dir}/{feature}.stderr"), &output.stderr)?;
                outcome = if output.status.success() && output.stdout.ends_with(b"probe passed\n") {
                    "ran"
                } else {
                    "run-failed"
                };
            }
        }
        writeln!(
            report,
            "{feature}\t{}\t{ms}\t{bytes}\t{outcome}",
            packages.len()
        )?;
        println!("{feature} {outcome} {ms}ms");
    }
    Ok(())
}
