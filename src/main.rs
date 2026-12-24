mod operations;
mod record_seed;
use clap::{CommandFactory, Parser, Subcommand};
use fastgentic_kernel::{
    Kernel, Limits, Principal,
    artifact::{Manifest, SignedRelease, TrustRoot},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Parser, Serialize)]
#[command(
    version,
    about = "Build, sign and operate Fastgentic applications",
    after_help = "Start locally: fastgentic init hello"
)]
struct Cli {
    #[arg(long, global = true)]
    json: bool,
    #[arg(long, global = true, conflicts_with = "quiet")]
    verbose: bool,
    #[arg(long, global = true)]
    quiet: bool,
    #[arg(long, global = true, env = "FASTGENTIC_ENV")]
    environment: Option<String>,
    #[command(subcommand)]
    command: Action,
}
#[derive(Subcommand, Serialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
enum Action {
    /// Manage non-secret scoped development configuration and inspect its source.
    Config {
        #[command(flatten)]
        scope: operations::values::ScopeOptions,
        #[arg(long, value_enum, default_value = "tenant-application")]
        layer: operations::values::ConfigLayer,
        #[command(subcommand)]
        action: operations::values::ConfigAction,
    },
    /// Administer private plaintext values for an explicit local development scope.
    #[command(visible_alias = "secrets")]
    Secret {
        #[command(flatten)]
        scope: operations::values::ScopeOptions,
        #[command(subcommand)]
        action: operations::values::SecretAction,
    },
    #[command(hide = true)]
    DemoService { descriptor: PathBuf },
    /// Prepare and supervise immutable, publisher-authenticated local demos.
    Demo {
        #[command(subcommand)]
        action: operations::demo::DemoAction,
    },
    /// List declared registry capabilities and available JSON schemas.
    Catalogue {
        /// Print one versioned JSON Schema instead of listing the registry.
        #[arg(long, value_enum)]
        schema: Option<operations::catalogue::Schema>,
    },
    /// Create a project. Example: fastgentic init hello
    Init {
        directory: PathBuf,
        /// Initialize a bundled example project.
        #[arg(long)]
        example: Option<String>,
    },
    /// Validate with the compiler. Example: fastgentic validate application.json
    Validate {
        source: PathBuf,
        /// Save a new application lock for a subsequent build --locked.
        #[arg(long)]
        write_lock: Option<PathBuf>,
    },
    /// Compose and sign. Example: fastgentic build application.json -o application.wasm
    Build {
        source: PathBuf,
        #[arg(short = 'o', long)]
        output: PathBuf,
        /// Require the exact compiler lock and component digest before signing.
        #[arg(long)]
        locked: Option<PathBuf>,
    },
    /// Sign a composed infrastructure component and its deployment bindings.
    PackageProfile {
        #[command(flatten)]
        options: ProfileOptions,
    },
    /// Verify a signed component. Example: fastgentic inspect application.wasm
    Inspect {
        artifact: PathBuf,
        #[arg(long)]
        release: Option<PathBuf>,
        #[arg(long)]
        trust: Option<PathBuf>,
    },
    /// Read canonical bytes from signed WASM. Example: fastgentic export application.wasm -o exported.json
    Export {
        artifact: PathBuf,
        #[arg(short = 'o', long)]
        output: PathBuf,
        #[arg(long)]
        release: Option<PathBuf>,
        #[arg(long)]
        trust: Option<PathBuf>,
    },
    /// Start local service. Example: fastgentic run application.wasm --profile local
    Run {
        artifact: PathBuf,
        /// Watch a local JSON entry file and approve compatible signed edits.
        #[arg(long, conflicts_with_all = ["deployment", "identity"])]
        watch: Option<PathBuf>,
        #[arg(long, default_value = "local")]
        profile: String,
        #[arg(long)]
        deployment: Option<PathBuf>,
        #[arg(long)]
        identity: Option<String>,
    },
    /// Invoke through local service. Example: fastgentic invoke hello.echo --input input.json
    Invoke {
        capability: String,
        #[arg(long)]
        input: PathBuf,
    },
    /// Stop the foreground project service after the current request, keeping its state.
    Stop,
    /// Resume a durable invocation. Example: fastgentic resume EXECUTION
    Resume { execution: String },
    /// Run declared tests. Example: fastgentic test application.json
    Test {
        source: PathBuf,
        /// Test a signed WASM against an explicitly selected fixture deployment.
        #[arg(long, requires_all=["identity","cases"])]
        deployment: Option<PathBuf>,
        #[arg(long, requires = "deployment")]
        identity: Option<String>,
        #[arg(long, requires = "deployment")]
        cases: Option<PathBuf>,
    },
    /// Generate an embedded client project.
    Sdk {
        #[command(subcommand)]
        action: SdkAction,
    },
    /// Package signed releases. Example: fastgentic package application.wasm --target oci
    Package {
        /// Include the approved native Rig executable in the signed local OCI release.
        #[arg(long)]
        rig_adapter: Option<PathBuf>,
        artifact: PathBuf,
        #[arg(long, default_value = "oci")]
        target: String,
        #[arg(short = 'o', long, default_value = "release.oci")]
        output: PathBuf,
    },
    /// Sign an existing flat release directory as an offline OCI layout.
    Bundle {
        /// Include the approved native Rig executable in the signed local OCI release.
        #[arg(long)]
        rig_adapter: Option<PathBuf>,
        directory: PathBuf,
        #[arg(short = 'o', long)]
        output: PathBuf,
        #[arg(long)]
        signing_key: PathBuf,
    },
    /// Check project-wide side effects before enabling Google Cloud APIs.
    CloudPreflight {
        #[arg(long)]
        project: String,
    },
    /// Verify and atomically approve a signed application registry index.
    ActivateApplications {
        deployment: PathBuf,
        candidate_index: PathBuf,
        #[arg(long)]
        expected_revision: u64,
    },
    /// Operate a local release site and its durable state.
    Site {
        directory: PathBuf,
        #[command(subcommand)]
        action: SiteAction,
    },
    /// Verify and install a signed offline OCI release into a local release directory.
    Install {
        layout: PathBuf,
        releases: PathBuf,
        #[arg(long)]
        trust: PathBuf,
    },
    /// Plan a Cloud Run revision. Example: fastgentic deploy application.wasm --target gcp --dry-run
    Deploy {
        artifact: PathBuf,
        #[command(flatten)]
        cloud: Cloud,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        yes: bool,
    },
    /// Read Cloud Run readiness. Example: fastgentic status --target gcp --service my-service
    Status {
        #[command(flatten)]
        cloud: Cloud,
    },
    /// Read redacted Cloud Run logs. Example: fastgentic logs --target gcp --service my-service
    Logs {
        #[command(flatten)]
        cloud: Cloud,
    },
    /// Plan revision traffic restoration. Example: fastgentic rollback --revision my-service-00001 --dry-run
    Rollback {
        #[command(flatten)]
        cloud: Cloud,
        #[arg(long)]
        revision: String,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        yes: bool,
    },
    /// Check the installed release. Example: fastgentic doctor
    Doctor,
    /// Remove local execution state after stopping the service. Example: fastgentic reset --yes
    Reset {
        #[arg(long)]
        yes: bool,
    },
    /// Generate shell completions. Example: fastgentic completions bash
    Completions {
        #[serde(skip)]
        shell: clap_complete::Shell,
    },
}
#[derive(clap::Args, Serialize)]
struct ProfileOptions {
    #[arg(long)]
    component: PathBuf,
    #[arg(long)]
    lock: PathBuf,
    #[arg(long)]
    bindings: PathBuf,
    #[arg(long)]
    signing_key: PathBuf,
    #[arg(long)]
    key_id: String,
    #[arg(long)]
    tenant: String,
    #[arg(long)]
    expiry_ms: u64,
    #[arg(long)]
    output: PathBuf,
}
#[derive(Subcommand, Serialize)]
enum SiteAction {
    Status,
    Activate {
        release: String,
    },
    Run {
        release: String,
        identity: String,
        route: String,
        contract: String,
        input: PathBuf,
    },
    Wake {
        identity: String,
        #[arg(long, default_value_t = 8)]
        limit: u32,
    },
    Backup {
        destination: PathBuf,
    },
    Restore {
        destination: PathBuf,
        trusted_digest: String,
    },
}
#[derive(Subcommand, Serialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
enum SdkAction {
    /// Serve the offline SDK profile on authenticated loopback HTTP.
    Serve {
        directory: PathBuf,
        #[arg(long, default_value_t = 49414)]
        port: u16,
        #[arg(long)]
        token_file: PathBuf,
        #[arg(long)]
        web_assets: Option<PathBuf>,
        /// Operator-owned JSON object mapping additional workspace identities to bearer SHA-256 digests.
        #[arg(long)]
        principal_digests: Option<PathBuf>,
        /// Accept configured private deliveries from the trusted launcher over stdin and stdout.
        #[arg(long)]
        parent_stdio: bool,
        #[arg(long)]
        state_dir: Option<PathBuf>,
    },
    /// Create a fresh sample database from a typed JSON record declaration.
    Seed {
        definition: PathBuf,
        output: PathBuf,
    },
    /// Copy a React or React Native starter and the local SDK release tarballs.
    Init {
        directory: PathBuf,
        #[arg(long, value_enum)]
        target: SdkTarget,
        #[arg(long)]
        packages: PathBuf,
    },
}
#[derive(Clone, clap::ValueEnum, Serialize)]
#[serde(rename_all = "kebab-case")]
enum SdkTarget {
    React,
    ReactNative,
}

#[derive(clap::Args, Serialize)]
struct Cloud {
    #[arg(long, default_value = "gcp")]
    target: String,
    #[arg(long, env = "FASTGENTIC_PROJECT")]
    project: Option<String>,
    #[arg(long, env = "FASTGENTIC_REGION")]
    region: Option<String>,
    #[arg(long, env = "FASTGENTIC_SERVICE")]
    service: Option<String>,
}
type Failure = Box<dyn Error>;
struct VerifiedComponent {
    bytes: Vec<u8>,
    release: Vec<u8>,
    roots: fastgentic_kernel::artifact::TrustRoots,
    manifest: Manifest,
}

fn verify_component(
    path: &Path,
    root_path: &Path,
    release_file: Option<&Path>,
) -> Result<VerifiedComponent, Failure> {
    if fs::metadata(path)?.len() > 32 << 20 {
        return Err("component exceeds 32 MiB".into());
    }
    let bytes = fs::read(path)?;
    let release_path = release_file
        .map(Path::to_owned)
        .unwrap_or_else(|| path.with_extension("release.json"));
    if fs::metadata(&release_path)?.len() > 65536 {
        return Err("oversized release".into());
    }
    let release = fs::read(release_path)?;
    let signed: SignedRelease = serde_json::from_slice(&release)?;
    let roots: Value = serde_json::from_slice(&fs::read(root_path)?)?;
    let key = &roots[&signed.key_id];
    let trust = TrustRoot::from_hex(
        key["public_key"].as_str().ok_or("unknown signing key")?,
        key["valid_until_unix_ms"]
            .as_u64()
            .ok_or("missing trust expiry")?,
        key["revoked"]
            .as_bool()
            .ok_or("missing revocation status")?,
    )?;
    let roots = [(signed.key_id, trust)].into();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis() as u64;
    let m = fastgentic_kernel::artifact::verify(&bytes, &release, &roots, now)?;
    Ok(VerifiedComponent {
        bytes,
        release,
        roots,
        manifest: m,
    })
}
async fn definition(
    path: &Path,
    root_path: &Path,
    release_file: Option<&Path>,
) -> Result<
    (
        Vec<u8>,
        Manifest,
        fastgentic_kernel::resources::InstanceCounts,
    ),
    Failure,
> {
    let VerifiedComponent {
        bytes,
        release,
        roots,
        manifest: m,
    } = verify_component(path, root_path, release_file)?;
    let k = Kernel::new(roots, Limits::default())?;
    let route = m.capability.clone();
    let counts = fastgentic_kernel::resources::instance_counts(&bytes, &Default::default())?;
    k.register(route.clone(), bytes, release).await?;
    let actor = Principal {
        actor: "inspector".into(),
        tenant: m.tenant.clone(),
        scopes: [format!("invoke:{route}")].into(),
    };
    let canonical = k
        .export_definition(actor, route)
        .await
        .map_err(|e| format!("export failed {e:?}"))?;
    Ok((canonical, m, counts))
}
async fn execute(cli: Cli) -> Result<(), Failure> {
    if let Action::Completions { shell } = cli.command {
        clap_complete::generate(
            shell,
            &mut Cli::command(),
            "fastgentic",
            &mut std::io::stdout(),
        );
        return Ok(());
    }
    let install = std::env::current_exe()?
        .parent()
        .and_then(Path::parent)
        .ok_or("invalid installation")?
        .join("libexec/fastgentic");
    if let Action::Inspect { artifact, .. } | Action::Export { artifact, .. } = &cli.command {
        let (release, trust) = match &cli.command {
            Action::Inspect { release, trust, .. } | Action::Export { release, trust, .. } => {
                (release.as_deref(), trust.as_deref())
            }
            _ => (None, None),
        };
        let (data, m, counts) = definition(
            artifact,
            trust.unwrap_or(Path::new(".fastgentic/trust.json")),
            release,
        )
        .await?;
        if let Action::Export { output, .. } = &cli.command {
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(output)?
                .write_all(&data)?;
            if !cli.quiet {
                println!("{}", json!({"bytes":data.len(),"output":output}));
            }
        } else {
            let d: Value = serde_json::from_slice(&data)?;
            if !cli.quiet {
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &json!({"verified":true,"resources":counts,"manifest":m,"exports":d["exports"],"dependencies":d["dependencies"],"definition_sha256":fastgentic_kernel::artifact::digest(&data)})
                    )?
                );
            }
        }
        return Ok(());
    }
    if let Some(result) = operations::dispatch(&cli, &install).await? {
        if !cli.quiet && !result.is_null() {
            println!(
                "{}",
                if cli.json {
                    serde_json::to_string(&result)?
                } else {
                    serde_json::to_string_pretty(&result)?
                }
            );
        }
        return Ok(());
    }
    Err("unsupported command or package target; see fastgentic --help".into())
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    #[cfg(unix)]
    rustix::process::umask(rustix::fs::Mode::from_bits_truncate(0o077));
    if let Err(e) = execute(Cli::parse()).await {
        eprintln!("fastgentic: {e}");
        std::process::exit(1)
    }
}
