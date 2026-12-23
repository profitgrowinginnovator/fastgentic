use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use fastgentic_kernel::artifact;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::process::Command;
use tokio::time::timeout;

use super::{Config, OperationReport, failed, measured, unsupported};

const BOUNDARY: &str = "local public Fastgentic CLI and signed execution-store deployment";
const CHECKPOINT: &str = "durable_checkpoint_via_cli";
const RESUME: &str = "durable_resume_via_cli";
const COMMAND_TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    cli_version: String,
    capability: String,
}

#[derive(Serialize)]
pub(super) struct Provenance {
    cli_version: String,
    cli_sha256: String,
    application_sha256: String,
    application_release_sha256: String,
    route_bindings_sha256: String,
    project_config_sha256: String,
    infrastructure_sha256: String,
    infrastructure_release_sha256: String,
    input_sha256: String,
    expected_output_sha256: String,
    capability: String,
}

struct Fixture {
    cli: PathBuf,
    project: PathBuf,
    expected: Value,
    provenance: Provenance,
}

pub(super) async fn collect(config: &Config) -> (Option<Provenance>, Vec<OperationReport>) {
    let (Some(cli), Some(project)) = (&config.durable_cli, &config.durable_project) else {
        let note =
            "requires --durable-cli and --durable-project with a running local signed service";
        return (
            None,
            vec![
                unsupported(CHECKPOINT, "durability", BOUNDARY, note),
                unsupported(RESUME, "durability", BOUNDARY, note),
            ],
        );
    };
    let fixture = match Fixture::load(cli, project).await {
        Ok(fixture) => fixture,
        Err(error) => return (None, failed_rows(error)),
    };
    let reports = match fixture.measure(config).await {
        Ok((checkpoints, resumes)) => vec![
            operation(CHECKPOINT, "invoke to runnable checkpoint", checkpoints),
            operation(RESUME, "resume checkpoint to verified completion", resumes),
        ],
        Err(error) => failed_rows(error),
    };
    (Some(fixture.provenance), reports)
}

fn operation(name: &str, workload: &str, samples: Vec<u64>) -> OperationReport {
    let passed = samples.len();
    measured(
        name,
        "durability",
        BOUNDARY,
        workload,
        samples,
        passed,
        0,
        "includes CLI process startup, local transport and signed runtime work; one service stays running",
    )
}

fn failed_rows(error: String) -> Vec<OperationReport> {
    vec![
        failed(CHECKPOINT, "durability", BOUNDARY, error.clone()),
        failed(RESUME, "durability", BOUNDARY, error),
    ]
}

impl Fixture {
    async fn load(cli: &Path, project: &Path) -> Result<Self, String> {
        let cli = cli
            .canonicalize()
            .map_err(|error| format!("invalid durable CLI path: {error}"))?;
        let project = project
            .canonicalize()
            .map_err(|error| format!("invalid durable project: {error}"))?;
        let read = |name: &str| {
            fs::read(project.join(name)).map_err(|error| format!("durable project {name}: {error}"))
        };
        let scenario: Scenario = serde_json::from_slice(&read("durable-benchmark.json")?)
            .map_err(|error| format!("invalid durable-benchmark.json: {error}"))?;
        if !valid_identifier(&scenario.capability) {
            return Err("invalid durable capability name".into());
        }
        let version = command(&cli, &project, &["--version"]).await?;
        let version =
            std::str::from_utf8(&version).map_err(|_| "durable CLI version is not UTF-8")?;
        if version.trim() != format!("fastgentic {}", scenario.cli_version) {
            return Err("durable CLI version does not match durable-benchmark.json".into());
        }
        let project_config = read("fastgentic.json")?;
        let bindings: Value = serde_json::from_slice(&project_config)
            .map_err(|error| format!("invalid durable fastgentic.json: {error}"))?;
        if bindings["public"][&scenario.capability].as_str().is_none() {
            return Err("durable capability is absent from the project's public bindings".into());
        }
        let application_sha256 = artifact::digest(&read("application.wasm")?);
        let inspected = json_command(
            &cli,
            &project,
            &["--environment", "local", "inspect", "application.wasm"],
        )
        .await?;
        if inspected["verified"] != true
            || inspected["manifest"]["sha256"] != application_sha256.as_str()
        {
            return Err("durable CLI did not verify the prepared application".into());
        }
        let expected = read("expected-output.json")?;
        let expected_value = serde_json::from_slice(&expected)
            .map_err(|error| format!("invalid durable expected-output.json: {error}"))?;
        let provenance = Provenance {
            cli_version: scenario.cli_version,
            cli_sha256: artifact::digest(
                &fs::read(&cli).map_err(|error| format!("cannot hash durable CLI: {error}"))?,
            ),
            application_sha256,
            application_release_sha256: artifact::digest(&read("application.release.json")?),
            route_bindings_sha256: artifact::digest(&read("application.routes.json")?),
            project_config_sha256: artifact::digest(&project_config),
            infrastructure_sha256: artifact::digest(&read("infrastructure.wasm")?),
            infrastructure_release_sha256: artifact::digest(&read("infrastructure.release.json")?),
            input_sha256: artifact::digest(&read("input.json")?),
            expected_output_sha256: artifact::digest(&expected),
            capability: scenario.capability,
        };
        Ok(Self {
            cli,
            project,
            expected: expected_value,
            provenance,
        })
    }

    async fn measure(&self, config: &Config) -> Result<(Vec<u64>, Vec<u64>), String> {
        for _ in 0..config.warmup {
            self.sample().await?;
        }
        let mut checkpoints = Vec::with_capacity(config.iterations);
        let mut resumes = Vec::with_capacity(config.iterations);
        for _ in 0..config.iterations {
            let (checkpoint, resume) = self.sample().await?;
            checkpoints.push(checkpoint);
            resumes.push(resume);
        }
        Ok((checkpoints, resumes))
    }

    async fn sample(&self) -> Result<(u64, u64), String> {
        let started = Instant::now();
        let receipt = json_command(
            &self.cli,
            &self.project,
            &[
                "--environment",
                "local",
                "invoke",
                &self.provenance.capability,
                "--input",
                "input.json",
            ],
        )
        .await?;
        let checkpoint_ns = started.elapsed().as_nanos() as u64;
        let execution = receipt["execution"]
            .as_str()
            .filter(|id| valid_identifier(id))
            .ok_or("invoke did not return a valid execution ID")?;
        if receipt["status"] != "runnable" {
            return Err("invoke did not return the expected runnable checkpoint".into());
        }

        let started = Instant::now();
        let resumed = json_command(
            &self.cli,
            &self.project,
            &["--environment", "local", "resume", execution],
        )
        .await?;
        let resume_ns = started.elapsed().as_nanos() as u64;
        if resumed["status"] != "completed" || resumed["execution"] != execution {
            return Err("resume did not complete the same execution".into());
        }
        let output: Value = serde_json::from_str(
            resumed["output_json"]
                .as_str()
                .ok_or("completed receipt has no output_json")?,
        )
        .map_err(|_| "completed receipt contains invalid output JSON")?;
        if output != self.expected {
            return Err("completed durable output differs from expected-output.json".into());
        }
        Ok((checkpoint_ns, resume_ns))
    }
}

fn valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.starts_with('-')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

async fn json_command(cli: &Path, project: &Path, arguments: &[&str]) -> Result<Value, String> {
    let bytes = command(cli, project, arguments).await?;
    serde_json::from_slice(&bytes).map_err(|_| "durable CLI command did not return JSON".into())
}

async fn command(cli: &Path, project: &Path, arguments: &[&str]) -> Result<Vec<u8>, String> {
    let operation = arguments.get(2).unwrap_or(&arguments[0]);
    let result = timeout(
        COMMAND_TIMEOUT,
        Command::new(cli)
            .current_dir(project)
            .args(arguments)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| format!("durable CLI {operation} timed out"))?
    .map_err(|error| format!("cannot run durable CLI {operation}: {error}"))?;
    if !result.status.success() {
        return Err(format!(
            "durable CLI {operation} exited with {}",
            result.status
        ));
    }
    Ok(result.stdout)
}
