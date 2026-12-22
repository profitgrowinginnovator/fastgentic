mod durable;

use fastgentic_compiler::{Tools, compile, json};
use fastgentic_kernel::artifact::{self, SignedRelease, TrustRoot, TrustRoots};
use fastgentic_kernel::contracts::{ErrorCode, StepResult};
use fastgentic_kernel::{Kernel, Limits, Principal};
use serde::Serialize;
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{Barrier, Semaphore, watch};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

const SCHEMA: u32 = 4;
const MAX_CONCURRENCY: usize = 256;
const HARNESS_VERSION: &str = "0.1.0";

#[derive(Debug)]
struct Config {
    fixture_dir: Option<PathBuf>,
    durable_cli: Option<PathBuf>,
    durable_project: Option<PathBuf>,
    definition: Option<PathBuf>,
    registry: Option<PathBuf>,
    output: Option<PathBuf>,
    work_dir: PathBuf,
    iterations: usize,
    cold_iterations: Option<usize>,
    warmup: usize,
    concurrency: Vec<usize>,
    max_in_flight: Option<usize>,
    smoke: bool,
}

struct Fixture {
    component: Vec<u8>,
    release: Vec<u8>,
    input: Vec<u8>,
    expected: Vec<u8>,
    roots: TrustRoots,
    route: String,
    contract: String,
    tenant: String,
    actor: String,
    scopes: BTreeSet<String>,
    digest: String,
}

#[derive(Serialize)]
struct Report {
    schema: u32,
    harness_version: &'static str,
    generated_unix_ms: u128,
    git_head: Option<String>,
    built_harness: HarnessProvenance,
    environment: Environment,
    configuration: ConfigurationReport,
    fixture: FixtureReport,
    durable_fixture: Option<durable::Provenance>,
    modes: Vec<ModeReport>,
    cold_trials: Vec<ColdTrial>,
    operations: Vec<OperationReport>,
    artifacts: Vec<ArtifactReport>,
    limitations: Vec<String>,
}

#[derive(Serialize)]
struct HarnessProvenance {
    main_rs_sha256: String,
    durable_rs_sha256: String,
    cargo_toml_sha256: String,
    cargo_lock_sha256: String,
}

#[derive(Serialize)]
struct Environment {
    os: String,
    architecture: String,
    cpu: String,
    memory_bytes: Option<u64>,
    rustc: Option<String>,
    cargo: Option<String>,
    process_id: u32,
    process_count: Option<u32>,
    process_topology: String,
    runtime: &'static str,
}

#[derive(Serialize)]
struct ConfigurationReport {
    cold_iterations: usize,
    iterations: usize,
    warmup: usize,
    concurrency: Vec<usize>,
    max_in_flight: Option<usize>,
    run_kind: &'static str,
    quiet_session_required: bool,
    cache_state: &'static str,
}

#[derive(Serialize)]
struct FixtureReport {
    supplied: bool,
    signed: bool,
    kind: &'static str,
    component_sha256: Option<String>,
    component_bytes: Option<usize>,
    release_bytes: Option<usize>,
    input_bytes: Option<usize>,
    expected_output_bytes: Option<usize>,
    input_sha256: Option<String>,
    expected_output_sha256: Option<String>,
    route: Option<String>,
    tenant: Option<String>,
    source: Option<String>,
    note: String,
}

#[derive(Serialize)]
struct ModeReport {
    name: String,
    status: &'static str,
    operations: Vec<String>,
    note: String,
}

#[derive(Serialize)]
struct OperationReport {
    name: String,
    category: String,
    status: &'static str,
    boundary: String,
    workload: String,
    samples: usize,
    requests: usize,
    errors: usize,
    concurrency: Option<usize>,
    throughput_requests_per_second: Option<f64>,
    stats: Option<Stats>,
    value_bytes: Option<u64>,
    rss_bytes: Option<RssReport>,
    correctness: Correctness,
    note: String,
}

#[derive(Serialize, Clone)]
struct Stats {
    observations_ns: Vec<u64>,
    unit: &'static str,
    min: u64,
    p50: u64,
    p95: u64,
    p99: u64,
    max: u64,
    mean: f64,
    stdev: Option<f64>,
    ci95: Option<f64>,
}

#[derive(Serialize)]
struct RssReport {
    before_bytes: Option<u64>,
    after_bytes: Option<u64>,
    delta_bytes: Option<i64>,
}

#[derive(Serialize)]
struct Correctness {
    checked: bool,
    passed: usize,
    failed: usize,
    note: String,
}

#[derive(Serialize)]
struct ArtifactReport {
    name: String,
    path: String,
    bytes: u64,
    sha256: Option<String>,
    note: String,
}

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<(), String> {
    let config = parse_args()?;
    fs::create_dir_all(&config.work_dir).map_err(|e| format!("create work directory: {e}"))?;
    let fixture = load_fixture(&config)?.map(Arc::new);
    let mut operations = Vec::new();
    let mut cold_trials = Vec::new();
    operations.push(run_json_operation(&config));
    operations.push(run_artifact_size_operation(fixture.as_deref()));

    if let Some(fixture) = fixture.as_ref() {
        operations.push(run_signature_operation(&config, fixture));
    } else {
        operations.push(unsupported(
            "signature_verification",
            "release",
            "artifact::verify",
            "requires a signed fixture directory",
        ));
    }
    if let Some(fixture) = fixture.as_ref().filter(|_| !config.smoke) {
        operations.push(run_engine_operation(&config, fixture));
        operations.push(run_cold_invocation_operation(&config, fixture, &mut cold_trials).await);
        operations.push(run_cached_registration_operation(&config, fixture).await);
        operations.push(run_warm_invocation_operation(&config, fixture).await);
        operations.extend(run_concurrency_operations(&config, fixture).await);
    } else {
        let not_run = |name: &str| {
            if config.smoke && fixture.is_some() {
                skipped(
                    name,
                    "signed-runtime",
                    "fixture component",
                    "guest execution is deferred in correctness smoke mode",
                )
            } else {
                unsupported(
                    name,
                    "signed-runtime",
                    "fixture component",
                    "requires a signed fixture directory",
                )
            }
        };
        for name in [
            "engine_creation",
            "cold_registration_and_first_invocation",
            "cached_route_registration",
            "warm_repeated_invocation",
        ] {
            operations.push(not_run(name));
        }
        for &concurrency in &config.concurrency {
            let mut row = not_run(&parallel_name(concurrency));
            row.concurrency = Some(concurrency);
            operations.push(row);
        }
    }

    operations.push(
        if config.smoke && config.definition.is_some() && config.registry.is_some() {
            skipped(
                "json_to_wasm_build",
                "compiler",
                "compile",
                "composition is deferred in correctness smoke mode",
            )
        } else {
            run_build_operation(&config).await
        },
    );
    let (durable_fixture, durable_operations) = durable::collect(&config).await;
    operations.extend(durable_operations);
    for (name, category, note) in [
        (
            "host_process_start_to_ready",
            "host",
            "the current checkout has no host fixture command or deployment profile supplied",
        ),
        (
            "persistent_cache_new_process",
            "cache",
            "the current kernel cache is process-local and exposes no compatible persistent-cache artifact",
        ),
        (
            "restart_resume",
            "durability",
            "requires a harness that stops and restarts the signed service at its checkpoint",
        ),
        (
            "deterministic_flow_execution",
            "capability",
            "requires a signed flow application fixture",
        ),
        (
            "human_task_create_complete_resume",
            "capability",
            "requires a signed workforce and execution-store deployment",
        ),
        (
            "system_of_record_create_read_query_update",
            "capability",
            "requires a signed SoR application and provider fixture",
        ),
        (
            "rag_ingestion_and_retrieval",
            "capability",
            "requires a signed knowledge application and fixed local index fixture",
        ),
        (
            "agent_dispatch_deterministic_stub",
            "capability",
            "requires a signed agent application and provider contract fixture",
        ),
        (
            "agent_dispatch_live_provider",
            "capability",
            "live provider latency is intentionally not invoked by this local harness",
        ),
        (
            "mcp_local_protocol_fixture",
            "protocol",
            "requires an actual local MCP deployment fixture",
        ),
        (
            "a2a_request_and_status",
            "protocol",
            "requires an actual authenticated A2A deployment fixture",
        ),
        (
            "cli_http_sdk_call_overhead",
            "adapter",
            "requires a separately prepared gateway and independent client fixture",
        ),
        (
            "instrumentation_overhead_disabled_vs_enabled",
            "instrumentation",
            "no benchmark instrumentation switch is exposed by the current runtime",
        ),
    ] {
        operations.push(unsupported(name, category, "external integration", note));
    }

    let mut warm_operations = vec!["warm_repeated_invocation".to_owned()];
    warm_operations.extend(config.concurrency.iter().map(|level| parallel_name(*level)));
    let empty_kernel_operations = vec![
        "engine_creation".to_owned(),
        "cold_registration_and_first_invocation".to_owned(),
    ];
    let durable_cli_operations = vec![
        "durable_checkpoint_via_cli".to_owned(),
        "durable_resume_via_cli".to_owned(),
    ];
    let modes = vec![
        ModeReport {
            name: "clean_disk_cache_process_cold".into(),
            status: "unsupported",
            operations: vec!["cold_registration_and_first_invocation".into()],
            note: "The harness cannot evict the OS page cache. An operator-controlled quiet session must verify this mode; a fresh process alone is not disk-cold evidence.".into(),
        },
        ModeReport {
            name: "new_process_verified_compatible_persistent_cache".into(),
            status: "unsupported",
            operations: vec![],
            note: "No compatible persistent cache is exposed by the current checkout.".into(),
        },
        ModeReport {
            name: "already_running_host_empty_component_state".into(),
status: mode_status(&operations, &empty_kernel_operations),
operations: empty_kernel_operations,
            note: "Measures a new Kernel in this benchmark process; it is not a separately launched gateway.".into(),
        },
        ModeReport {
            name: "warmed_running_host".into(),
status: mode_status(&operations, &warm_operations),
operations: warm_operations,
            note: "Uses one registered Kernel and invokes the supplied signed component repeatedly.".into(),
        },
        ModeReport {
    name: "durable_resume_running_service".into(),
    status: mode_status(&operations, &durable_cli_operations),
    operations: durable_cli_operations,
    note: "Measures a runnable checkpoint and its completed resume through one running local service.".into(),
},
ModeReport {
    name: "restart_resume".into(),
            status: "unsupported",
            operations: vec!["restart_resume".into()],
            note: "The local CLI benchmark keeps its service running. Timed service restart needs a separately controlled run.".into(),
        },
    ];
    let report = Report {
        schema: SCHEMA,
        harness_version: HARNESS_VERSION,
        generated_unix_ms: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis(),
        git_head: command_text("git", &["rev-parse", "HEAD"]),
        built_harness: HarnessProvenance {
            main_rs_sha256: artifact::digest(include_bytes!("main.rs")),
durable_rs_sha256: artifact::digest(include_bytes!("durable.rs")),
            cargo_toml_sha256: artifact::digest(include_bytes!("../Cargo.toml")),
            cargo_lock_sha256: artifact::digest(include_bytes!("../Cargo.lock")),
        },
        environment: environment(),
        configuration: ConfigurationReport {
            iterations: config.iterations,
            cold_iterations: config.cold_iterations.unwrap_or(config.iterations),
            warmup: config.warmup,
            concurrency: config.concurrency.clone(),
            max_in_flight: config.max_in_flight,
            run_kind: if config.smoke { "correctness_smoke" } else { "timing_observation" },
            quiet_session_required: true,
            cache_state: "reported per mode; OS page cache is not forcibly evicted",
        },
        fixture: fixture_report(fixture.as_deref(), config.fixture_dir.as_deref()),
        durable_fixture,
        modes,
        cold_trials,
        operations,
        artifacts: fixture_artifacts(fixture.as_deref(), config.fixture_dir.as_deref()),
        limitations: vec![
            "Timing values are platform observations, not universal hard gates.".into(),
            "External model/provider latency is not included in local runtime timings.".into(),
            "A clean disk/cache state requires an operator-controlled quiet session and is not claimed by this process.".into(),
            "Synthetic fixture identities must not be presented as production release evidence.".into(),
        ],
    };
    let has_failure = report
        .operations
        .iter()
        .any(|operation| operation.status == "failed" || operation.correctness.failed > 0);
    let bytes = serde_json::to_vec_pretty(&report).map_err(|e| format!("serialize report: {e}"))?;
    if let Some(output) = config.output {
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("create output directory {}: {e}", parent.display()))?;
        }
        fs::write(&output, &bytes).map_err(|e| format!("write {}: {e}", output.display()))?;
    }
    println!("{}", String::from_utf8(bytes).map_err(|e| e.to_string())?);
    if has_failure {
        return Err("one or more benchmark operations failed correctness checks".into());
    }
    Ok(())
}

fn mode_status(operations: &[OperationReport], names: &[String]) -> &'static str {
    let statuses = names
        .iter()
        .filter_map(|name| {
            operations
                .iter()
                .find(|operation| operation.name == *name)
                .map(|operation| operation.status)
        })
        .collect::<Vec<_>>();
    if statuses.contains(&"failed") {
        "failed"
    } else if statuses.len() == names.len() && statuses.iter().all(|status| *status == "measured") {
        "measured"
    } else if statuses.contains(&"skipped") {
        "skipped"
    } else {
        "unsupported"
    }
}

fn parse_args() -> Result<Config, String> {
    let mut config = Config {
        fixture_dir: env::var_os("FASTGENTIC_BENCHMARK_FIXTURE").map(PathBuf::from),
        durable_cli: None,
        durable_project: None,
        definition: env::var_os("FASTGENTIC_BENCHMARK_DEFINITION").map(PathBuf::from),
        registry: env::var_os("FASTGENTIC_BENCHMARK_REGISTRY").map(PathBuf::from),
        output: None,
        work_dir: PathBuf::from("target/tmp/fastgentic-benchmark"),
        iterations: 15,
        cold_iterations: None,
        warmup: 3,
        concurrency: vec![1, 4, 16],
        max_in_flight: None,
        smoke: false,
    };
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        let value =
            |name: &str, args: &mut std::iter::Skip<std::env::Args>| -> Result<PathBuf, String> {
                args.next()
                    .map(PathBuf::from)
                    .ok_or_else(|| format!("{name} requires a value"))
            };
        match arg.as_str() {
            "--fixture-dir" => config.fixture_dir = Some(value("--fixture-dir", &mut args)?),
            "--durable-cli" => config.durable_cli = Some(value("--durable-cli", &mut args)?),
            "--durable-project" => {
                config.durable_project = Some(value("--durable-project", &mut args)?)
            }
            "--definition" => config.definition = Some(value("--definition", &mut args)?),
            "--registry" => config.registry = Some(value("--registry", &mut args)?),
            "--output" => config.output = Some(value("--output", &mut args)?),
            "--work-dir" => config.work_dir = value("--work-dir", &mut args)?,
            "--cold-iterations" => {
                config.cold_iterations = Some(parse_positive("--cold-iterations", &mut args)?)
            }
            "--iterations" => config.iterations = parse_positive("--iterations", &mut args)?,
            "--warmup" => config.warmup = parse_nonnegative("--warmup", &mut args)?,
            "--max-in-flight" => {
                let limit = parse_positive("--max-in-flight", &mut args)?;
                if limit > MAX_CONCURRENCY {
                    return Err(format!("--max-in-flight exceeds {MAX_CONCURRENCY}"));
                }
                config.max_in_flight = Some(limit);
            }
            "--concurrency" => {
                let raw = args.next().ok_or("--concurrency requires a value")?;
                config.concurrency = raw
                    .split(',')
                    .map(|v| {
                        v.parse::<usize>()
                            .map_err(|_| format!("invalid concurrency: {v}"))
                    })
                    .collect::<Result<_, _>>()?;
                let levels: BTreeSet<_> = config.concurrency.iter().copied().collect();
                if levels.len() != config.concurrency.len()
                    || levels
                        .iter()
                        .any(|level| !(1..=MAX_CONCURRENCY).contains(level))
                {
                    return Err(format!(
                        "concurrency requires distinct levels from 1 to {MAX_CONCURRENCY}"
                    ));
                }
            }
            "--smoke" => config.smoke = true,
            "--help" => {
                println!(
                    "Usage: fastgentic-benchmarks [--fixture-dir DIR] [--durable-cli FILE --durable-project DIR] [--definition FILE --registry DIR] [--output FILE] [--iterations N] [--cold-iterations N] [--warmup N] [--concurrency 1,4,16] [--max-in-flight N] [--smoke]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if config.durable_cli.is_some() != config.durable_project.is_some() {
        return Err("--durable-cli and --durable-project are required together".into());
    }
    Ok(config)
}

fn parse_positive(name: &str, args: &mut std::iter::Skip<std::env::Args>) -> Result<usize, String> {
    let value = parse_nonnegative(name, args)?;
    if value == 0 {
        Err(format!("{name} must be positive"))
    } else {
        Ok(value)
    }
}

fn parse_nonnegative(
    name: &str,
    args: &mut std::iter::Skip<std::env::Args>,
) -> Result<usize, String> {
    args.next()
        .ok_or_else(|| format!("{name} requires a value"))?
        .parse()
        .map_err(|_| format!("invalid value for {name}"))
}

fn load_fixture(config: &Config) -> Result<Option<Fixture>, String> {
    let Some(directory) = config.fixture_dir.as_ref() else {
        return Ok(None);
    };
    let component_path = directory.join("application.wasm");
    let release_path = directory.join("application.release.json");
    let input_path = directory.join("input.json");
    let expected_path = directory.join("expected-output.json");
    let root_path = directory.join("trust-root.json");
    for path in [
        &component_path,
        &release_path,
        &input_path,
        &expected_path,
        &root_path,
    ] {
        if !path.is_file() {
            return Err(format!("fixture is incomplete; missing {}", path.display()));
        }
    }
    let component = fs::read(&component_path).map_err(|e| e.to_string())?;
    let release = fs::read(&release_path).map_err(|e| e.to_string())?;
    let input = fs::read(&input_path).map_err(|e| e.to_string())?;
    serde_json::from_slice::<serde_json::Value>(&input)
        .map_err(|e| format!("invalid input.json: {e}"))?;
    let expected = fs::read(&expected_path).map_err(|e| e.to_string())?;
    serde_json::from_slice::<serde_json::Value>(&expected)
        .map_err(|e| format!("invalid expected-output.json: {e}"))?;
    let root: RootFile = serde_json::from_slice(&fs::read(&root_path).map_err(|e| e.to_string())?)
        .map_err(|e| format!("invalid trust-root.json: {e}"))?;
    let signed: SignedRelease = serde_json::from_slice(&release)
        .map_err(|e| format!("invalid application.release.json: {e}"))?;
    if root.key_id != signed.key_id {
        return Err("trust root key_id does not match signed release".into());
    }
    let trust = TrustRoot::from_hex(&root.public_key_hex, root.valid_until_unix_ms, root.revoked)
        .map_err(|e| e.to_string())?;
    let mut roots = TrustRoots::new();
    roots.insert(root.key_id, trust);
    let manifest = artifact::verify(&component, &release, &roots, now_ms())
        .map_err(|e| format!("fixture signature verification failed: {e}"))?;
    let route = root.route.unwrap_or_else(|| "benchmark".into());
    let mut scopes = manifest.max_grants;
    scopes.insert(format!("invoke:{route}"));
    Ok(Some(Fixture {
        component,
        release,
        input,
        expected,
        roots,
        route,
        contract: root.contract.unwrap_or(manifest.contract),
        tenant: root.tenant.unwrap_or(manifest.tenant),
        actor: root.actor.unwrap_or_else(|| "benchmark".into()),
        scopes,
        digest: manifest.sha256,
    }))
}

#[derive(serde::Deserialize)]
struct RootFile {
    key_id: String,
    public_key_hex: String,
    valid_until_unix_ms: u64,
    #[serde(default)]
    revoked: bool,
    route: Option<String>,
    contract: Option<String>,
    tenant: Option<String>,
    actor: Option<String>,
}

fn run_json_operation(config: &Config) -> OperationReport {
    let bytes = match config.definition.as_ref() {
        Some(path) => match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                return failed(
                    "json_parse_and_canonicalize",
                    "compiler",
                    "canonical JSON parser",
                    format!("cannot read definition {}: {error}", path.display()),
                );
            }
        },
        None => br#"{"application_id":"control","capabilities":{"noop":{"kind":"example.control@1"}},"schema_version":"1.0"}"#.to_vec(),
    };
    let mut samples = Vec::with_capacity(config.iterations);
    let mut passed = 0;
    let mut failed = 0;
    for _ in 0..config.warmup {
        let _ = json::parse(&bytes).and_then(|v| json::canonical(&v));
    }
    for _ in 0..config.iterations {
        let start = Instant::now();
        let result = json::parse(&bytes).and_then(|v| json::canonical(&v));
        samples.push(start.elapsed().as_nanos() as u64);
        match result {
            Ok(canonical) if !canonical.is_empty() => passed += 1,
            _ => failed += 1,
        }
    }
    let source = if config.definition.is_some() {
        "supplied definition"
    } else {
        "fixed control definition"
    };
    measured(
        "json_parse_and_canonicalize",
        "compiler",
        "canonical JSON parser",
        format!("{} bytes from {source}", bytes.len()),
        samples,
        passed,
        failed,
        "real compiler JSON parser; this is not JSON-to-WASM compilation",
    )
}

fn run_artifact_size_operation(fixture: Option<&Fixture>) -> OperationReport {
    let Some(fixture) = fixture else {
        return unsupported(
            "signed_artifact_size",
            "artifact",
            "signed application",
            "requires a real signed fixture directory",
        );
    };
    size_report(
        "signed_artifact_size",
        "release",
        "signed component bytes",
        fixture.component.len() as u64,
        "size is a direct observation; no timing percentile is inferred",
    )
}

fn run_signature_operation(config: &Config, fixture: &Fixture) -> OperationReport {
    let mut samples = Vec::with_capacity(config.iterations);
    let mut passed = 0;
    for _ in 0..config.warmup {
        let _ = artifact::verify(
            &fixture.component,
            &fixture.release,
            &fixture.roots,
            now_ms(),
        );
    }
    for _ in 0..config.iterations {
        let start = Instant::now();
        let result = artifact::verify(
            &fixture.component,
            &fixture.release,
            &fixture.roots,
            now_ms(),
        );
        samples.push(start.elapsed().as_nanos() as u64);
        if result.is_ok() {
            passed += 1;
        }
    }
    measured(
        "signature_verification",
        "release",
        "artifact::verify",
        "same signed component and release manifest each sample",
        samples,
        passed,
        config.iterations - passed,
        "includes digest and Ed25519 verification; no precompiled bytes are loaded",
    )
}

fn run_engine_operation(config: &Config, fixture: &Fixture) -> OperationReport {
    let mut samples = Vec::with_capacity(config.iterations);
    let mut passed = 0;
    for _ in 0..config.warmup {
        let _ = Kernel::new(fixture.roots.clone(), Limits::default());
    }
    for _ in 0..config.iterations {
        let start = Instant::now();
        let result = Kernel::new(fixture.roots.clone(), Limits::default());
        samples.push(start.elapsed().as_nanos() as u64);
        if result.is_ok() {
            passed += 1;
        }
    }
    measured(
        "engine_creation",
        "host",
        "Kernel::new",
        "new Wasmtime engine and empty route/cache state",
        samples,
        passed,
        config.iterations - passed,
        "does not include signed component compilation",
    )
}

// Raw, paired intervals for each fresh kernel. Failed trials stay in the
// report. An absent interval means the preceding phase failed.
#[derive(Default, Serialize)]
struct ColdTrial {
    engine_ns: u64,
    registration_ns: Option<u64>,
    invocation_ns: Option<u64>,
    correct: bool,
}

async fn run_cold_invocation_operation(
    config: &Config,
    fixture: &Fixture,
    trials: &mut Vec<ColdTrial>,
) -> OperationReport {
    let count = config.cold_iterations.unwrap_or(config.iterations);
    let mut samples = Vec::with_capacity(count);
    let mut passed = 0;
    let mut before = None;
    let mut after = None;
    for _ in 0..count {
        before = current_rss();
        let start = Instant::now();
        let mut trial = ColdTrial::default();
        let result = cold_call(fixture, &mut trial).await;
        samples.push(start.elapsed().as_nanos() as u64);
        after = current_rss();
        trial.correct = result.is_some_and(|result| is_expected(&result, fixture));
        passed += usize::from(trial.correct);
        trials.push(trial);
    }
    measured_with_rss(
        "cold_registration_and_first_invocation",
        "runtime",
        "Kernel::new + register + first invoke",
        "fresh Kernel, verified signed component, real component compilation and first invocation",
        samples,
        passed,
        count - passed,
        "includes kernel teardown, no cold warmup; RSS brackets only the last timed call",
        before,
        after,
    )
}

async fn cold_call(fixture: &Fixture, trial: &mut ColdTrial) -> Option<StepResult> {
    let start = Instant::now();
    let kernel = Kernel::new(fixture.roots.clone(), Limits::default());
    trial.engine_ns = start.elapsed().as_nanos() as u64;
    let kernel = kernel.ok()?;
    let start = Instant::now();
    let registered = kernel
        .register(
            fixture.route.clone(),
            fixture.component.clone(),
            fixture.release.clone(),
        )
        .await;
    trial.registration_ns = Some(start.elapsed().as_nanos() as u64);
    registered.ok()?;
    let start = Instant::now();
    let result = invoke(&kernel, fixture, "cold").await;
    trial.invocation_ns = Some(start.elapsed().as_nanos() as u64);
    Some(result)
}

async fn run_cached_registration_operation(config: &Config, fixture: &Fixture) -> OperationReport {
    let kernel = match Kernel::new(fixture.roots.clone(), Limits::default()) {
        Ok(v) => v,
        Err(e) => {
            return failed(
                "cached_route_registration",
                "host",
                "Kernel::new",
                e.to_string(),
            );
        }
    };
    if kernel
        .register(
            fixture.route.clone(),
            fixture.component.clone(),
            fixture.release.clone(),
        )
        .await
        .is_err()
    {
        return failed(
            "cached_route_registration",
            "host",
            "Kernel::register",
            "initial signed registration failed".into(),
        );
    }
    let route = format!("{}-cache", fixture.route);
    let mut samples = Vec::with_capacity(config.iterations);
    let mut passed = 0;
    for _ in 0..config.warmup {
        let _ = kernel
            .register(
                route.clone(),
                fixture.component.clone(),
                fixture.release.clone(),
            )
            .await;
    }
    for _ in 0..config.iterations {
        let start = Instant::now();
        let result = kernel
            .register(
                route.clone(),
                fixture.component.clone(),
                fixture.release.clone(),
            )
            .await;
        samples.push(start.elapsed().as_nanos() as u64);
        if result.is_ok() {
            passed += 1;
        }
    }
    measured(
        "cached_route_registration",
        "host",
        "Kernel::register cache hit",
        "same signed digest registered under a second route in one process",
        samples,
        passed,
        config.iterations - passed,
        "measures digest verification, cache lookup and admission; route replacement is not a persistent cache",
    )
}

async fn run_warm_invocation_operation(config: &Config, fixture: &Fixture) -> OperationReport {
    let kernel = match Kernel::new(fixture.roots.clone(), Limits::default()) {
        Ok(v) => v,
        Err(e) => {
            return failed(
                "warm_repeated_invocation",
                "runtime",
                "Kernel::new",
                e.to_string(),
            );
        }
    };
    if kernel
        .register(
            fixture.route.clone(),
            fixture.component.clone(),
            fixture.release.clone(),
        )
        .await
        .is_err()
    {
        return failed(
            "warm_repeated_invocation",
            "runtime",
            "Kernel::register",
            "signed registration failed".into(),
        );
    }
    for _ in 0..config.warmup {
        let _ = invoke(&kernel, fixture, "warmup").await;
    }
    let mut samples = Vec::with_capacity(config.iterations);
    let mut passed = 0;
    for index in 0..config.iterations {
        let start = Instant::now();
        let result = invoke(&kernel, fixture, &format!("warm-{index}")).await;
        samples.push(start.elapsed().as_nanos() as u64);
        if is_expected(&result, fixture) {
            passed += 1;
        }
    }
    measured(
        "warm_repeated_invocation",
        "runtime",
        "Kernel::invoke",
        "one running Kernel, registered signed component, repeated valid JSON input",
        samples,
        passed,
        config.iterations - passed,
        "includes guest work, fresh store instantiation and dispatch; the supplied fixture owns any provider work",
    )
}

fn parallel_name(concurrency: usize) -> String {
    format!("parallel_invocation_{concurrency}")
}

async fn run_concurrency_operations(
    config: &Config,
    fixture: &Arc<Fixture>,
) -> Vec<OperationReport> {
    let mut reports = Vec::with_capacity(config.concurrency.len());
    for &concurrency in &config.concurrency {
        let mut report = run_concurrency_level(config, fixture, concurrency).await;
        report.concurrency = Some(concurrency);
        reports.push(report);
    }
    reports
}

async fn run_concurrency_level(
    config: &Config,
    fixture: &Arc<Fixture>,
    concurrency: usize,
) -> OperationReport {
    let name = parallel_name(concurrency);
    let kernel = match Kernel::new(fixture.roots.clone(), Limits::default()) {
        Ok(kernel) => kernel,
        Err(error) => return failed(&name, "runtime", "Kernel::new", error.to_string()),
    };
    if kernel
        .register(
            fixture.route.clone(),
            fixture.component.clone(),
            fixture.release.clone(),
        )
        .await
        .is_err()
    {
        return failed(
            &name,
            "runtime",
            "Kernel::register",
            "signed registration failed".into(),
        );
    }

    let mut samples = Vec::with_capacity(config.iterations);
    let mut passed = 0;
    let mut rejected = 0;
    let gate = config.max_in_flight.map(|n| Arc::new(Semaphore::new(n)));
    let exhausted = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    for round in 0..config.warmup {
        let _ = parallel_round(
            &kernel,
            fixture,
            concurrency,
            "warmup",
            round,
            &gate,
            &exhausted,
        )
        .await;
    }
    exhausted.store(0, std::sync::atomic::Ordering::Relaxed);
    for round in 0..config.iterations {
        let (elapsed, completed) = parallel_round(
            &kernel,
            fixture,
            concurrency,
            "measured",
            round,
            &gate,
            &exhausted,
        )
        .await;
        samples.push(elapsed);
        passed += completed;
        rejected += concurrency - completed;
    }
    let exhausted = exhausted.load(std::sync::atomic::Ordering::Relaxed);
    let mut row = measured(
        &name,
        "runtime",
        "Kernel::invoke concurrent rounds",
        format!("{concurrency} requests per round"),
        samples,
        passed,
        rejected,
        "all tasks reach a start gate before release; measured round includes release scheduling and the slowest result, excludes task creation, and does not establish simultaneous guest execution",
    );
    row.note.push_str(&format!(". Exhausted: {exhausted}. Other failures: {}. Client in-flight limit: {:?}. Queue time included.", rejected - exhausted, config.max_in_flight));
    row
}

async fn parallel_round(
    kernel: &Kernel,
    fixture: &Arc<Fixture>,
    concurrency: usize,
    phase: &str,
    round: usize,
    gate: &Option<Arc<Semaphore>>,
    exhausted: &Arc<std::sync::atomic::AtomicUsize>,
) -> (u64, usize) {
    concurrent_round(concurrency, |index| {
        let kernel = kernel.clone();
        let fixture = Arc::clone(fixture);
        let execution = format!("parallel-{phase}-{round}-{index}");
        let gate = gate.clone();
        let exhausted = exhausted.clone();
        async move {
            let _permit = match gate {
                Some(gate) => Some(
                    gate.acquire_owned()
                        .await
                        .expect("private benchmark semaphore"),
                ),
                None => None,
            };
            let result = invoke(&kernel, &fixture, &execution).await;
            if matches!(&result, StepResult::Failed(f) if f.code == ErrorCode::Exhausted) {
                exhausted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            is_expected(&result, &fixture)
        }
    })
    .await
}

async fn concurrent_round<F>(
    participants: usize,
    mut operation: impl FnMut(usize) -> F,
) -> (u64, usize)
where
    F: std::future::Future<Output = bool> + Send + 'static,
{
    let mut tasks = JoinSet::new();
    let ready = Arc::new(Barrier::new(participants + 1));
    let (start, _) = watch::channel(false);
    for index in 0..participants {
        let ready = Arc::clone(&ready);
        let mut start = start.subscribe();
        let operation = operation(index);
        tasks.spawn(async move {
            ready.wait().await;
            if start.wait_for(|released| *released).await.is_err() {
                return false;
            }
            operation.await
        });
    }
    ready.wait().await;
    let started = Instant::now();
    start.send_replace(true);
    let mut passed = 0;
    while let Some(result) = tasks.join_next().await {
        if result.unwrap_or(false) {
            passed += 1;
        }
    }
    (started.elapsed().as_nanos() as u64, passed)
}

async fn invoke(kernel: &Kernel, fixture: &Fixture, execution: &str) -> StepResult {
    kernel
        .invoke(
            Principal {
                tenant: fixture.tenant.clone(),
                actor: fixture.actor.clone(),
                scopes: fixture.scopes.clone(),
            },
            fixture.route.clone(),
            fixture.contract.clone(),
            execution.into(),
            fixture.input.clone(),
            CancellationToken::new(),
        )
        .await
}

async fn run_build_operation(config: &Config) -> OperationReport {
    let Some(source) = config.definition.as_ref() else {
        return unsupported(
            "json_to_wasm_build",
            "compiler",
            "compile",
            "requires --definition and --registry plus the pinned WAC and wasm-tools binaries",
        );
    };
    let Some(registry) = config.registry.as_ref() else {
        return unsupported(
            "json_to_wasm_build",
            "compiler",
            "compile",
            "requires --registry plus the pinned WAC and wasm-tools binaries",
        );
    };
    let tools = Tools::qualified();
    if !tools.wac.is_file() || !tools.wasm_tools.is_file() {
        return unsupported(
            "json_to_wasm_build",
            "compiler",
            "compile",
            format!(
                "missing qualified tools: {} and {}",
                tools.wac.display(),
                tools.wasm_tools.display()
            ),
        );
    }
    let mut samples = Vec::new();
    let mut passed = 0;
    for _ in 0..config.iterations.min(3) {
        let work = config.work_dir.join(format!("compile-{}", samples.len()));
        let start = Instant::now();
        let result = compile(source, registry, &work, &tools).await;
        samples.push(start.elapsed().as_nanos() as u64);
        if result.is_ok() {
            passed += 1;
        }
    }
    measured(
        "json_to_wasm_build",
        "compiler",
        "fastgentic_compiler::compile",
        format!(
            "source={} registry={} tool_startup_included",
            source.display(),
            registry.display()
        ),
        samples,
        passed,
        config.iterations.min(3) - passed,
        "includes JSON validation, registry resolution, lowering checks, WAC composition and validation",
    )
}

#[allow(clippy::too_many_arguments)]
fn measured(
    name: &str,
    category: &str,
    boundary: &str,
    workload: impl Into<String>,
    samples: Vec<u64>,
    passed: usize,
    failed: usize,
    note: impl Into<String>,
) -> OperationReport {
    OperationReport {
        name: name.into(),
        category: category.into(),
        status: if failed == 0 { "measured" } else { "failed" },
        boundary: boundary.into(),
        workload: workload.into(),
        samples: samples.len(),
        requests: passed + failed,
        errors: failed,
        concurrency: None,
        throughput_requests_per_second: throughput(passed, &samples),
        stats: stats(&samples),
        value_bytes: None,
        rss_bytes: None,
        correctness: Correctness {
            checked: true,
            passed,
            failed,
            note: "successful completion or valid compiler/artifact result".into(),
        },
        note: note.into(),
    }
}

fn size_report(
    name: &str,
    category: &str,
    boundary: &str,
    bytes: u64,
    note: &str,
) -> OperationReport {
    OperationReport {
        name: name.into(),
        category: category.into(),
        status: "measured",
        boundary: boundary.into(),
        workload: format!("{bytes} bytes"),
        samples: 1,
        requests: 1,
        errors: 0,
        concurrency: None,
        throughput_requests_per_second: None,
        stats: None,
        value_bytes: Some(bytes),
        rss_bytes: None,
        correctness: Correctness {
            checked: true,
            passed: 1,
            failed: 0,
            note: "direct size observation; no timing percentile is inferred".into(),
        },
        note: note.into(),
    }
}

#[allow(clippy::too_many_arguments)]
fn measured_with_rss(
    name: &str,
    category: &str,
    boundary: &str,
    workload: &str,
    samples: Vec<u64>,
    passed: usize,
    failed: usize,
    note: &str,
    before: Option<u64>,
    after: Option<u64>,
) -> OperationReport {
    let delta = match (before, after) {
        (Some(a), Some(b)) => Some(b as i64 - a as i64),
        _ => None,
    };
    let mut report = measured(
        name, category, boundary, workload, samples, passed, failed, note,
    );
    report.rss_bytes = Some(RssReport {
        before_bytes: before,
        after_bytes: after,
        delta_bytes: delta,
    });
    report
}

fn unsupported(
    name: &str,
    category: &str,
    boundary: &str,
    note: impl Into<String>,
) -> OperationReport {
    OperationReport {
        name: name.into(),
        category: category.into(),
        status: "unsupported",
        boundary: boundary.into(),
        workload: "not run".into(),
        samples: 0,
        requests: 0,
        errors: 0,
        concurrency: None,
        throughput_requests_per_second: None,
        stats: None,
        value_bytes: None,
        rss_bytes: None,
        correctness: Correctness {
            checked: false,
            passed: 0,
            failed: 0,
            note: "not applicable without the required supported fixture".into(),
        },
        note: note.into(),
    }
}

fn skipped(name: &str, category: &str, boundary: &str, note: &str) -> OperationReport {
    let mut report = unsupported(name, category, boundary, note);
    report.status = "skipped";
    report
}

fn failed(name: &str, category: &str, boundary: &str, note: String) -> OperationReport {
    OperationReport {
        name: name.into(),
        category: category.into(),
        status: "failed",
        boundary: boundary.into(),
        workload: "setup failed".into(),
        samples: 0,
        requests: 1,
        errors: 1,
        concurrency: None,
        throughput_requests_per_second: None,
        stats: None,
        value_bytes: None,
        rss_bytes: None,
        correctness: Correctness {
            checked: true,
            passed: 0,
            failed: 1,
            note: "setup or correctness check failed".into(),
        },
        note,
    }
}

fn stats(values: &[u64]) -> Option<Stats> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let mean = values.iter().map(|v| *v as f64).sum::<f64>() / values.len() as f64;
    let stdev = (values.len() > 1).then(|| {
        let squared_deviation = values
            .iter()
            .map(|v| (*v as f64 - mean).powi(2))
            .sum::<f64>();
        (squared_deviation / (values.len() - 1) as f64).sqrt()
    });
    let ci95 = stdev.map(|deviation| 1.96 * deviation / (values.len() as f64).sqrt());
    Some(Stats {
        observations_ns: values.to_vec(),
        unit: "nanoseconds",
        min: sorted[0],
        p50: percentile(&sorted, 0.50),
        p95: percentile(&sorted, 0.95),
        p99: percentile(&sorted, 0.99),
        max: *sorted.last().unwrap(),
        mean,
        stdev,
        ci95,
    })
}

fn throughput(completed: usize, values: &[u64]) -> Option<f64> {
    let total_nanos = values.iter().map(|value| *value as f64).sum::<f64>();
    (total_nanos > 0.0).then(|| completed as f64 * 1_000_000_000.0 / total_nanos)
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    let index = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[index.min(sorted.len() - 1)]
}

fn is_expected(result: &StepResult, fixture: &Fixture) -> bool {
    matches!(result, StepResult::Completed(output) if output == &fixture.expected)
}

fn fixture_report(fixture: Option<&Fixture>, source: Option<&Path>) -> FixtureReport {
    match fixture {
        Some(fixture) => FixtureReport {
            supplied: true,
            signed: true,
            kind: "explicit signed fixture",
            component_sha256: Some(fixture.digest.clone()),
            component_bytes: Some(fixture.component.len()),
            release_bytes: Some(fixture.release.len()),
            input_bytes: Some(fixture.input.len()),
            expected_output_bytes: Some(fixture.expected.len()),
            input_sha256: Some(artifact::digest(&fixture.input)),
            expected_output_sha256: Some(artifact::digest(&fixture.expected)),
            route: Some(fixture.route.clone()),
            tenant: Some(fixture.tenant.clone()),
            source: source.map(|p| p.display().to_string()),
            note: "The trust root is supplied separately and is checked before measurements."
                .into(),
        },
        None => FixtureReport {
            supplied: false,
            signed: false,
            kind: "fixed control definition only",
            component_sha256: None,
            component_bytes: None,
            release_bytes: None,
            input_bytes: None,
            expected_output_bytes: None,
            input_sha256: None,
            expected_output_sha256: None,
            route: None,
            tenant: None,
            source: None,
            note: "No signed fixture supplied; runtime operations are reported unsupported.".into(),
        },
    }
}

fn fixture_artifacts(fixture: Option<&Fixture>, source: Option<&Path>) -> Vec<ArtifactReport> {
    let Some(fixture) = fixture else {
        return vec![];
    };
    vec![
        ArtifactReport {
            name: "application.wasm".into(),
            path: source
                .map(|p| p.join("application.wasm").display().to_string())
                .unwrap_or_default(),
            bytes: fixture.component.len() as u64,
            sha256: Some(fixture.digest.clone()),
            note: "verified component bytes".into(),
        },
        ArtifactReport {
            name: "application.release.json".into(),
            path: source
                .map(|p| p.join("application.release.json").display().to_string())
                .unwrap_or_default(),
            bytes: fixture.release.len() as u64,
            sha256: Some(artifact::digest(&fixture.release)),
            note: "signed release envelope bytes; envelope digest is informational".into(),
        },
    ]
}

fn environment() -> Environment {
    let (process_count, process_topology) = process_topology();
    Environment {
        os: env::consts::OS.into(),
        architecture: env::consts::ARCH.into(),
        cpu: cpu_name(),
        memory_bytes: memory_bytes(),
        rustc: command_text("rustc", &["--version"]),
        cargo: command_text("cargo", &["--version"]),
        process_id: std::process::id(),
        process_count,
        process_topology,
        runtime: "Wasmtime via fastgentic-kernel when a fixture is supplied",
    }
}

fn cpu_name() -> String {
    if let Some(value) = command_text("sysctl", &["-n", "machdep.cpu.brand_string"]) {
        return value;
    }
    if let Ok(text) = fs::read_to_string("/proc/cpuinfo")
        && let Some(line) = text.lines().find(|line| line.starts_with("model name"))
    {
        return line.split(':').nth(1).unwrap_or(line).trim().into();
    }
    "unavailable".into()
}

fn memory_bytes() -> Option<u64> {
    command_text("sysctl", &["-n", "hw.memsize"])
        .and_then(|v| v.trim().parse().ok())
        .or_else(|| {
            fs::read_to_string("/proc/meminfo")
                .ok()?
                .lines()
                .find(|line| line.starts_with("MemTotal:"))?
                .split_whitespace()
                .nth(1)?
                .parse::<u64>()
                .ok()
                .map(|v| v * 1024)
        })
}

fn current_rss() -> Option<u64> {
    if let Some(value) = command_text("ps", &["-o", "rss=", "-p", &std::process::id().to_string()])
    {
        return value.trim().parse::<u64>().ok().map(|v| v * 1024);
    }
    let pages = fs::read_to_string("/proc/self/statm")
        .ok()?
        .split_whitespace()
        .nth(1)?
        .parse::<u64>()
        .ok()?;
    let page_size = command_text("getconf", &["PAGESIZE"])?
        .parse::<u64>()
        .ok()?;
    pages.checked_mul(page_size)
}

fn process_topology() -> (Option<u32>, String) {
    let pid = std::process::id();
    let Some(rows) = command_text("ps", &["-axo", "pid=,ppid=,pgid=,comm="]) else {
        return (None, format!("pid={pid}; process-group unavailable"));
    };
    let group = rows.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let row_pid = fields.next()?.parse::<u32>().ok()?;
        if row_pid == pid {
            fields.next()?;
            fields.next()?.parse::<u32>().ok()
        } else {
            None
        }
    });
    let Some(group) = group else {
        return (None, format!("pid={pid}; process-group unavailable"));
    };
    let members = rows
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let row_pid = fields.next()?.parse::<u32>().ok()?;
            let _ppid = fields.next()?;
            let row_group = fields.next()?.parse::<u32>().ok()?;
            (row_group == group).then_some(row_pid)
        })
        .collect::<Vec<_>>();
    (
        Some(members.len() as u32),
        format!("post-run process-group snapshot: pid={pid}; pgid={group}; members={members:?}"),
    )
}

fn command_text(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (!value.is_empty()).then_some(value)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_and_uncertainty_are_reported() {
        let result = stats(&[10, 20, 30, 40, 50]).unwrap();
        assert_eq!(result.p50, 30);
        assert_eq!(result.p95, 50);
        assert!(result.ci95.is_some_and(|width| width > 0.0));
        let singleton = stats(&[10]).unwrap();
        assert_eq!(singleton.stdev, None);
        assert_eq!(singleton.ci95, None);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn rounds_release_only_after_the_work_is_prepared() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let prepared = Arc::new(AtomicUsize::new(0));
        let (elapsed, succeeded) = concurrent_round(4, |index| {
            let prepared = Arc::clone(&prepared);
            prepared.fetch_add(1, Ordering::Relaxed);
            async move {
                assert_eq!(prepared.load(Ordering::Relaxed), 4);
                index != 3
            }
        })
        .await;
        assert!(elapsed > 0);
        assert_eq!(succeeded, 3);
        assert_eq!(throughput(succeeded, &[1_000_000_000]), Some(3.0));
    }

    #[test]
    fn unsupported_cases_are_explicit() {
        let result = unsupported("mcp", "protocol", "gateway", "fixture absent");
        assert_eq!(result.status, "unsupported");
        assert_eq!(result.samples, 0);
        assert!(!result.correctness.checked);
    }

    #[test]
    fn output_shape_has_required_percentiles() {
        let report = measured(
            "test",
            "unit",
            "boundary",
            "workload",
            vec![1, 2, 3],
            3,
            0,
            "note",
        );
        let value = serde_json::to_value(report).unwrap();
        for field in [
            "name",
            "category",
            "status",
            "samples",
            "stats",
            "correctness",
        ] {
            assert!(value.get(field).is_some(), "missing {field}");
        }
        for field in ["min", "p50", "p95", "p99", "max", "stdev", "ci95"] {
            assert!(value["stats"].get(field).is_some(), "missing stats.{field}");
        }
    }
}
