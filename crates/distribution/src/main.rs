//! Maintainer-side release construction. Never installed as a sibling of the public CLI.
use clap::{Parser, Subcommand};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::Command,
};
mod build;
mod build_provenance;
mod codeql;
mod demo_publication;
mod engines;
mod fingerprints;
mod independent_origin;
mod inspect;
mod installation_check;
mod isolated_runner;
#[path = "../../../src/operations/demo/payload.rs"]
mod payload;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod production_image;
#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
))]
mod public_smoke;
mod publish;
mod qualification;
mod receipt_signing;
mod receipt_verification;
mod receipts;
#[path = "../../../src/record_seed.rs"]
mod record_seed;
#[path = "../../../src/operations/demo/rig.rs"]
mod rig;
mod sdk;
mod service_check;
mod signing;
mod source_build;
mod vault_build;
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const REPO: &str = "profitgrowinginnovator/fastgentic";
const MAC: &str = "aarch64-apple-darwin";
const LINUX: &str = "x86_64-unknown-linux-gnu";
const TARGETS: [&str; 6] = [
    MAC,
    "x86_64-apple-darwin",
    "aarch64-pc-windows-msvc",
    "x86_64-pc-windows-msvc",
    LINUX,
    "aarch64-unknown-linux-gnu",
];
const TOOLS: [(&str, &str); 2] = [
    ("wac", "wac/bin/wac"),
    ("wasm-tools", "wasm-tools-1.264.0-aarch64-macos/wasm-tools"),
];

// Only offline inspection and signing may target a different platform.
// The builder, live qualification, cache reader and publisher stay native.
#[derive(Clone, Copy, clap::ValueEnum)]
enum DemoTarget {
    Native,
    MacosAarch64,
}
impl DemoTarget {
    fn platform(self) -> String {
        match self {
            Self::Native => build_provenance::platform(),
            Self::MacosAarch64 => "macos-aarch64".to_owned(),
        }
    }
}

#[derive(Parser)]
struct Cli {
    /// Limit packaging and verification to one declared example. Omit for release qualification.
    #[arg(long, env = "FASTGENTIC_ONLY_DEMO")]
    only_demo: Option<String>,
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Verify frozen engines and all qualified guest source inputs before building.
    CheckSources,
    /// Build portable P3 registry extensions once for all native installers.
    InstallerCatalogue,
    /// Collect dependency notices for the locked native model adapter.
    RigNotices {
        output: PathBuf,
    },
    /// Emit the reviewed run ID for downloading pinned engine artifacts.
    EngineRun,
    /// Print proposed pins for independent review. Never modifies the checkout.
    ProposeEnginePins {
        run: u64,
        directory: PathBuf,
    },
    /// Build the existing Vault signing provider with its pinned P3 entropy setup.
    BuildVaultSigning {
        /// Audited upstream getrandom 0.2.17 crate archive from Cargo's cache.
        entropy_archive: PathBuf,
        /// New output directory; existing files are never replaced.
        output: PathBuf,
    },
    /// Build the existing signed OIDC identity provider using its pinned P3 setup.
    BuildIdentity {
        entropy_archive: PathBuf,
        output: PathBuf,
    },
    /// Build the internal envelope-key provider with the existing audited P3 entropy binding.
    BuildEnvelopeKey {
        entropy_archive: PathBuf,
        output: PathBuf,
    },
    /// Serve one isolated Apple Silicon engine build from a reviewed release branch.
    RunIsolatedMacEngines {
        run_id: u64,
        head: String,
        #[arg(long)]
        attempt: u64,
        #[arg(long)]
        check_only: bool,
    },
    /// Serve one opted-in Apple Silicon installer job on the exact main push.
    RunIsolatedMacBuild {
        run_id: u64,
        head: String,
        #[arg(long)]
        attempt: u64,
        #[arg(long)]
        check_only: bool,
    },
    /// Admit one adequate-memory native website job with a run-specific label.
    RunIsolatedWebsiteGate {
        run_id: u64,
        head: String,
        #[arg(long)]
        runner: PathBuf,
        #[arg(long)]
        check_only: bool,
    },
    /// Exercise the real isolated PostgreSQL image and replacement/resume path.
    QualifyProductionImage {
        cli: PathBuf,
        #[arg(long)]
        packaging_fixture: Option<PathBuf>,
    },
    /// Provision one-use runners for one reviewed main release attempt.
    ProvisionRelease {
        run_id: u64,
        head: String,
        #[arg(long)]
        assets: Option<PathBuf>,
        #[arg(long)]
        lima_home: Option<PathBuf>,
        /// Create and remove a mount-free qualification VM, including during check-only.
        #[arg(long, conflicts_with = "lima_home")]
        temporary_vm: bool,
        /// Verify prerequisites without advertising capacity or registering.
        #[arg(long)]
        check_only: bool,
    },
    /// Admit exactly one final-main production fixture to the isolated native runner.
    RunIsolatedReleaseGate {
        run_id: u64,
        head: String,
        #[arg(long)]
        assets: PathBuf,
        #[arg(long)]
        runner: PathBuf,
        #[arg(long)]
        lima_home: PathBuf,
        #[arg(long)]
        check_only: bool,
    },
    /// Verify a cached build without treating a cache hit as a journey pass.
    CheckDemoCache {
        packages: PathBuf,
    },
    /// Reuse a signed journey only when runtime, assertions, tools and expiry match.
    CheckDemoQualification {
        packages: PathBuf,
        demo: String,
        records: PathBuf,
    },
    /// Sign only complete real qualification records using the existing release root.
    SignDemoReceipts {
        #[arg(long, value_enum, default_value = "native")]
        target: DemoTarget,
        packages: PathBuf,
        records: PathBuf,
    },
    /// Record fresh build origin and runtime byte identities without overwriting stamps.
    RecordDemoBuild {
        packages: PathBuf,
        #[arg(long)]
        expected_inputs: Option<PathBuf>,
    },
    /// Check public demo packages for private material before any artifact upload.
    InspectDemoPackages {
        #[arg(long, value_enum, default_value = "native")]
        target: DemoTarget,
        packages: PathBuf,
    },
    /// Exercise actual public GitHub demos in an isolated native-only home.
    PublicSmoke {
        cli: PathBuf,
        #[arg(long)]
        disable_checkout: bool,
    },
    /// Compare the approved public origin with the trusted JSON build inputs.
    CheckIndependentOrigin,
    /// Sign immutable public demo objects and append them without Python or Node.
    PublishDemos {
        packages: PathBuf,
    },
    /// Verify/install the pinned publisher-only P3 tools without Python.
    InstallP3 {
        directory: PathBuf,
    },
    /// Build a real source qualification bundle without a historical installation.
    BootstrapSource {
        output: PathBuf,
        #[arg(long)]
        offline: bool,
    },
    /// Report optional packaging and model tools for the admitted catalogue scope.
    DemoTools,
    /// Print explicit source/build/qualification input identities.
    InputFingerprints {
        #[arg(default_value = ".")]
        repository: PathBuf,
    },
    /// Read the exact SHA-256 release identity from an OCI layout.
    OciReleaseId {
        layout: PathBuf,
    },
    /// Verify independent original/restored execution counts read-only.
    CheckInstallState {
        directory: PathBuf,
    },
    /// Reject Python payloads, including renamed content and nested archives.
    InspectPayload {
        #[arg(value_parser = ["archive", "image"])]
        mode: String,
        file: PathBuf,
        #[arg(long)]
        embedded_in: Option<PathBuf>,
    },
    /// Require this exact main commit's successful /language:rust upload.
    WaitCodeql,
    /// Run the real prepared website journeys with owned native workers.
    QualifyDemos {
        packages: PathBuf,
        #[arg(long)]
        demo: Option<String>,
        #[arg(long)]
        cli: Option<PathBuf>,
        #[arg(long)]
        receipt_directory: Option<PathBuf>,
    },
    /// Verify the existing release identity before expensive qualification.
    CheckSigning,
    /// Sign and verify the complete native asset set with the existing identity.
    Sign {
        directory: PathBuf,
        version: String,
    },
    /// Qualify the installed local service without any tools on PATH.
    CheckService {
        asset: PathBuf,
        /// Also qualify a live JSON change and rollback on the resident host.
        #[arg(long)]
        watch: bool,
        /// Record additional pairs of JSON edits and warm calls, including CLI overhead.
        #[arg(long, requires = "watch", value_parser = clap::value_parser!(u8).range(1..=30))]
        watch_pairs: Option<u8>,
    },
    /// Freeze rebuilt SDK fixture digests before running acceptance.
    SdkCandidate {
        manifest: PathBuf,
    },
    Sdk {
        manifest: PathBuf,
        archive: PathBuf,
    },
    Build {
        target: String,
        version: String,
    },
    /// Compare the verified development package to the immutable registry entry.
    DevPublished {
        number: u64,
    },
    /// Prepare a separately signed, single-target development installer crate.
    PackageDev {
        target: String,
        number: u64,
        commit: String,
        directory: PathBuf,
    },
    Publish {
        version: String,
        #[arg(long)]
        prepare_only: bool,
        /// Publish a GitHub prerelease without stable promotion or Cargo publication.
        #[arg(long)]
        preview: bool,
    },
}
fn run(cmd: &mut Command) -> Result<()> {
    if !cmd.status()?.success() {
        return Err(format!("{} failed", cmd.get_program().to_string_lossy()).into());
    }
    Ok(())
}
fn capture(cmd: &mut Command) -> Result<Vec<u8>> {
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(format!(
            "{} failed: {}",
            cmd.get_program().to_string_lossy(),
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(out.stdout)
}
fn hash(file: &Path) -> Result<String> {
    let mut sha = Sha256::new();
    let mut input = fs::File::open(file)?;
    let mut buffer = [0; 65536];
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        sha.update(&buffer[..count]);
    }
    Ok(hex::encode(sha.finalize()))
}
fn read(p: impl AsRef<Path>) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}
fn write(p: impl AsRef<Path>, v: &Value) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(v)?;
    bytes.push(b'\n');
    fs::write(p, bytes)?;
    Ok(())
}
fn copy(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> Result<()> {
    let (src, dst) = (src.as_ref(), dst.as_ref());
    let md = src.symlink_metadata()?;
    if md.is_dir() {
        fs::create_dir_all(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy(e.path(), dst.join(e.file_name()))?;
        }
    } else if md.is_file() {
        fs::create_dir_all(dst.parent().ok_or("invalid destination")?)?;
        fs::copy(src, dst)?;
    } else {
        return Err(format!("unexpected release input {}", src.display()).into());
    }
    Ok(())
}
fn fetch(url: &str, dest: &Path, max: u64) -> Result<()> {
    run(Command::new("curl")
        .args([
            "--disable",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--retry",
            "2",
            "--max-time",
            "180",
            "--max-filesize",
            &max.to_string(),
            "-o",
        ])
        .arg(dest)
        .arg(url))
}
fn supported_version(version: &str) -> Result<()> {
    validate_series(
        include_str!("../../../scripts/distribution/release-series").trim(),
        version,
    )
}

fn validate_series(floor: &str, version: &str) -> Result<()> {
    fn parts(value: &str) -> Option<[u64; 3]> {
        let mut parsed = [0; 3];
        let mut fields = value.split('.');
        for part in &mut parsed {
            let field = fields.next()?;
            *part = field.parse().ok()?;
            if part.to_string() != field {
                return None;
            }
        }
        fields.next().is_none().then_some(parsed)
    }
    let [major, minor, patch] = parts(floor).ok_or("invalid release series")?;
    let [candidate_major, candidate_minor, candidate_patch] =
        parts(version).ok_or("invalid release version")?;
    if (candidate_major, candidate_minor) != (major, minor) || candidate_patch < patch {
        return Err("release version outside configured series".into());
    }
    Ok(())
}
// Independent acceptance consumes an existing release. It cannot select
// a narrower set for any build, receipt, signing or publication action.
fn acceptance_scope(action: &Action, workflow: &str) -> bool {
    if !matches!(
        action,
        Action::DemoTools
            | Action::PublicSmoke {
                disable_checkout: true,
                ..
            }
    ) {
        return false;
    }
    let prefix = format!("{REPO}/.github/workflows/independent-acceptance.yml@");
    let Some(reference) = workflow.strip_prefix(&prefix) else {
        return false;
    };
    reference == "refs/heads/main"
        || reference
            .strip_prefix("refs/pull/")
            .and_then(|v| v.strip_suffix("/merge"))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

#[test]
fn independent_acceptance_cannot_scope_a_publication() {
    let prefix = format!("{REPO}/.github/workflows/independent-acceptance.yml@");
    let smoke = |disable_checkout| Action::PublicSmoke {
        cli: "fastgentic".into(),
        disable_checkout,
    };
    for reference in ["refs/heads/main", "refs/pull/123/merge"] {
        let workflow = format!("{prefix}{reference}");
        assert!(acceptance_scope(&smoke(true), &workflow));
        assert!(acceptance_scope(&Action::DemoTools, &workflow));
        assert!(!acceptance_scope(&smoke(false), &workflow));
        assert!(!acceptance_scope(
            &Action::PublishDemos {
                packages: ".".into()
            },
            &workflow
        ));
    }
    for reference in [
        "refs/heads/topic",
        "refs/pull//merge",
        "refs/pull/1/head",
        "refs/pull/1/2/merge",
    ] {
        assert!(!acceptance_scope(
            &smoke(true),
            &format!("{prefix}{reference}")
        ));
    }
    assert!(!acceptance_scope(
        &smoke(true),
        &format!("{REPO}/.github/workflows/production.yml@refs/heads/main")
    ));
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Some(id) = cli.only_demo.filter(|id| !id.is_empty()) {
        let mut acceptance = false;
        if std::env::var_os("GITHUB_ACTIONS").is_some() {
            let workflow = std::env::var("GITHUB_WORKFLOW_REF")?;
            acceptance = acceptance_scope(&cli.action, &workflow);
            if !acceptance
                && workflow != format!("{REPO}/.github/workflows/example.yml@refs/heads/main")
            {
                return Err(
                    "single-example scope is forbidden in aggregate release workflows".into(),
                );
            }
        }
        build_provenance::select(&id)?;
        if acceptance && independent_origin::selected()?.is_none() {
            return Err("independent acceptance requires the enrolled source".into());
        }
    }
    match cli.action {
        Action::ProposeEnginePins { run, directory } => {
            engines::check_sources()?;
            let proposal = engines::propose(run, &directory)?;
            println!("{}", serde_json::to_string_pretty(&proposal)?);
            Ok(())
        }
        Action::EngineRun => {
            engines::check_sources()?;
            println!("{}", engines::pins()?["workflow_run"]);
            Ok(())
        }
        Action::CheckSources => build::check_sources(),
        Action::RigNotices { output } => build::rig_notices(&output),
        Action::InstallerCatalogue => source_build::installer_catalogue(),
        Action::BuildIdentity {
            entropy_archive,
            output,
        } => vault_build::build_identity(&entropy_archive, &output),
        Action::BuildVaultSigning {
            entropy_archive,
            output,
        } => vault_build::build(&entropy_archive, &output),
        Action::BuildEnvelopeKey {
            entropy_archive,
            output,
        } => vault_build::build_envelope(&entropy_archive, &output),
        Action::ProvisionRelease {
            run_id,
            head,
            assets,
            lima_home,
            temporary_vm,
            check_only,
        } => isolated_runner::provision::watch(
            run_id,
            &head,
            assets,
            lima_home,
            temporary_vm,
            check_only,
        ),
        Action::RunIsolatedMacEngines {
            run_id,
            head,
            attempt,
            check_only,
        } => isolated_runner::provision::mac_engines(run_id, &head, attempt, check_only),
        Action::RunIsolatedMacBuild {
            run_id,
            head,
            attempt,
            check_only,
        } => isolated_runner::provision::mac_build(run_id, &head, attempt, check_only),
        Action::RunIsolatedWebsiteGate {
            run_id,
            head,
            runner,
            check_only,
        } => isolated_runner::run_website(run_id, &head, &runner, check_only),
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        Action::QualifyProductionImage {
            cli,
            packaging_fixture,
        } => production_image::qualify(&cli, packaging_fixture.as_deref()),
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        Action::QualifyProductionImage { .. } => Err(
            "isolated production image qualification requires native Apple Silicon macOS".into(),
        ),
        Action::RunIsolatedReleaseGate {
            run_id,
            head,
            assets,
            runner,
            lima_home,
            check_only,
        } => isolated_runner::run(run_id, &head, &assets, &runner, &lima_home, check_only),
        Action::CheckDemoCache { packages } => receipt_verification::report_build(&packages),
        Action::CheckDemoQualification {
            packages,
            demo,
            records,
        } => receipt_verification::report_qualification(&packages, &demo, &records),
        Action::SignDemoReceipts {
            packages,
            records,
            target,
        } => receipt_signing::sign(&packages, &records, &target.platform()),
        Action::RecordDemoBuild {
            packages,
            expected_inputs,
        } => build_provenance::record(&packages, expected_inputs.as_deref()),
        Action::InspectDemoPackages { packages, target } => {
            demo_publication::inspect_packages(&packages, &target.platform())
        }
        #[cfg(any(
            all(target_os = "macos", target_arch = "aarch64"),
            all(target_os = "linux", target_arch = "x86_64")
        ))]
        Action::PublicSmoke {
            cli,
            disable_checkout,
        } => public_smoke::qualify(&cli, disable_checkout),
        #[cfg(not(any(
            all(target_os = "macos", target_arch = "aarch64"),
            all(target_os = "linux", target_arch = "x86_64")
        )))]
        Action::PublicSmoke { .. } => Err("unsupported native website acceptance platform".into()),
        Action::CheckIndependentOrigin => independent_origin::check(),
        Action::PublishDemos { packages } => demo_publication::publish(&packages),
        Action::InstallP3 { directory } => source_build::install(&directory),
        Action::BootstrapSource { output, offline } => source_build::bootstrap(&output, offline),
        Action::DemoTools => {
            println!(
                "{}",
                serde_json::to_string(&build_provenance::demo_tools(Path::new("."))?)?
            );
            Ok(())
        }
        Action::InputFingerprints { repository } => fingerprints::report(&repository),
        Action::OciReleaseId { layout } => installation_check::oci_release_id(&layout),
        Action::CheckInstallState { directory } => installation_check::state(&directory),
        Action::InspectPayload {
            mode,
            file,
            embedded_in,
        } => inspect::inspect(&mode, &file, embedded_in.as_deref()),
        Action::WaitCodeql => codeql::wait(),
        Action::QualifyDemos {
            packages,
            demo,
            cli,
            receipt_directory,
        } => qualification::qualify(
            &packages,
            demo.as_deref(),
            cli.as_deref(),
            receipt_directory.as_deref(),
        ),
        Action::CheckSigning => signing::preflight(),
        Action::Sign { directory, version } => {
            supported_version(&version)?;
            signing::sign(&directory, &version)
        }
        Action::CheckService {
            asset,
            watch,
            watch_pairs,
        } => service_check::check(&asset, watch, watch_pairs.unwrap_or(0)),
        Action::SdkCandidate { manifest } => sdk::candidate(&manifest),
        Action::Sdk { manifest, archive } => sdk::package(&manifest, &archive),
        Action::Build { target, version } => {
            supported_version(&version)?;
            build::build(&target, &version)
        }
        Action::DevPublished { number } => {
            println!("{}", publish::dev_published(number)?);
            Ok(())
        }
        Action::PackageDev {
            target,
            number,
            commit,
            directory,
        } => publish::development(&target, number, &commit, &directory),
        Action::Publish {
            version,
            prepare_only,
            preview,
        } => {
            supported_version(&version)?;
            publish::publish(&version, prepare_only, preview)
        }
    }
}

#[cfg(test)]
mod release_versions {
    use super::validate_series;

    #[test]
    fn accepts_only_canonical_versions_at_or_above_the_configured_floor() {
        for version in ["0.2.0", "0.2.5"] {
            assert!(validate_series("0.2.0", version).is_ok());
        }
        assert!(validate_series("1.3.7", "1.3.8").is_ok());
        for invalid in [
            "0.2",
            "0.2.01",
            "0.2.+5",
            "0.2.4-beta",
            "0.2.4.1",
            "0.3.5",
            "0.1.20",
        ] {
            assert!(validate_series("0.2.0", invalid).is_err(), "{invalid}");
        }
        assert!(validate_series("1.3.7", "1.3.6").is_err());
        assert!(validate_series("invalid", "0.2.5").is_err());
    }
}
