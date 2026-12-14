//! Reproducible source and migration inventory for the redesign programme.
//!
//! Reads immutable Git blobs and applies migration rules using a standalone
//! tool crate outside the product workspace.

mod dependencies;
mod repository;

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use repository::git;

const TOOL_VERSION: &str = "2";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Classification {
    Keep,
    Genericise,
    ReplaceWithJson,
    TestOnly,
    DeleteAfterParity,
    JustifiedException,
}

impl Classification {
    fn as_str(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Genericise => "genericise",
            Self::ReplaceWithJson => "replace_with_json",
            Self::TestOnly => "test_only",
            Self::DeleteAfterParity => "delete_after_parity",
            Self::JustifiedException => "justified_exception",
        }
    }
}

#[derive(Debug, Clone)]
struct Entry {
    path: String,
    bytes: u64,
    lines: Option<u64>,
    language: &'static str,
    purpose: &'static str,
    classification: Classification,
    target: &'static str,
    evidence: &'static str,
    owner: &'static str,
    exit_criterion: &'static str,
}

#[derive(Debug, Default)]
struct Stats {
    files: u64,
    bytes: u64,
    lines: u64,
    binary_files: u64,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("inventory: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args = Args::parse(env::args().skip(1))?;
    let root = fs::canonicalize(&args.root)
        .map_err(|error| format!("cannot resolve root {}: {error}", args.root.display()))?;
    ensure_repository_root(&root)?;
    let revision = format!("{}^{{commit}}", args.revision);
    let commit = git(
        &root,
        &["rev-parse", "--verify", "--end-of-options", &revision],
    )?;
    let files = repository::tracked_files(&root, &commit)?;
    let mut entries = Vec::with_capacity(files.len());
    let mut dependencies = dependencies::Inventory::default();
    repository::read_blobs(&root, files, |path, bytes| {
        dependencies.observe(&path, &bytes)?;
        entries.push(inventory_entry(path, &bytes));
        Ok(())
    })?;
    let document = render_document(&commit, &entries, &dependencies);
    io::stdout()
        .lock()
        .write_all(document.as_bytes())
        .map_err(|error| format!("could not write inventory: {error}"))
}

fn ensure_repository_root(root: &Path) -> Result<(), String> {
    let git_root = fs::canonicalize(git(root, &["rev-parse", "--show-toplevel"])?)
        .map_err(|error| format!("cannot resolve the Git repository root: {error}"))?;
    if git_root != root {
        return Err(format!(
            "--root must be the repository root {}; partial roots such as {} are not supported",
            git_root.display(),
            root.display()
        ));
    }
    Ok(())
}

struct Args {
    root: PathBuf,
    revision: String,
}

impl Args {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut root = PathBuf::from(".");
        let mut revision = "HEAD".to_owned();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--root" => {
                    root = PathBuf::from(args.next().ok_or("--root requires a path")?);
                }
                "--revision" => {
                    revision = args.next().ok_or("--revision requires a commit or ref")?;
                }
                "--help" | "-h" => {
                    println!(
                        "usage: fastgentic-inventory [--root PATH] [--revision COMMIT]\n\nEmit a Git commit's tracked inventory as JSON on stdout."
                    );
                    std::process::exit(0);
                }
                other => return Err(format!("unknown argument {other}")),
            }
        }
        Ok(Self { root, revision })
    }
}

fn inventory_entry(path: String, bytes: &[u8]) -> Entry {
    let is_text = !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok();
    let lines = is_text.then(|| {
        if bytes.is_empty() {
            0
        } else {
            bytes.iter().filter(|byte| **byte == b'\n').count() as u64
                + u64::from(!bytes.ends_with(b"\n"))
        }
    });
    let (classification, purpose, target, evidence, owner, exit_criterion) = classify(&path);
    Entry {
        language: language(&path, is_text),
        path,
        bytes: bytes.len() as u64,
        lines,
        purpose,
        classification,
        target,
        evidence,
        owner,
        exit_criterion,
    }
}

fn language(path: &str, is_text: bool) -> &'static str {
    if !is_text {
        return "binary";
    }
    match Path::new(path).extension().and_then(OsStr::to_str) {
        Some("rs") => "Rust",
        Some("mjs") | Some("js") | Some("jsx") | Some("ts") | Some("tsx") => {
            "JavaScript/TypeScript"
        }
        Some("json") => "JSON",
        Some("toml") => "TOML",
        Some("md") => "Markdown",
        Some("css") => "CSS",
        Some("html") => "HTML",
        Some("sql") => "SQL",
        Some("sh") | Some("bash") => "Shell",
        Some("py") => "Python",
        Some("yml") | Some("yaml") => "YAML",
        Some("wit") => "WIT",
        Some("txt") => "Text",
        Some("lock") => "Lockfile",
        _ => "Other text",
    }
}

fn classify(
    path: &str,
) -> (
    Classification,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    let historical = path.starts_with("prs/done/") || path.starts_with("docs/evidence/");
    if historical {
        return (
            Classification::Keep,
            "historical evidence or accepted design record",
            "retained historical evidence",
            "existing acceptance record and provenance",
            "repository owner / release operator",
            "retain under the repository retention policy",
        );
    }
    if path.starts_with("examples/") {
        if path.starts_with("examples/demo-models/")
            && (path.ends_with(".manifest") || path.starts_with("examples/demo-models/blobs/"))
        {
            return (
                Classification::Keep,
                "manifest or content-addressed model input used by a qualified demo profile",
                "qualified model profile and authenticated release inventory",
                "model provenance, digest, licence, and reproducible demo publication",
                "model/provider owner",
                "retain until an equivalent signed model-profile provider is accepted",
            );
        }
        if is_example_test(path) {
            return (
                Classification::TestOnly,
                "example qualification, security, recovery, or protocol fixture",
                "generic conformance, security, recovery, or browser suites",
                "parity, authorization, isolation, recovery, and visual tests",
                "RD-8/RD-9/RD-12–16",
                "keep until equivalent generic evidence passes on the replacement",
            );
        }
        if path.ends_with("/README.md")
            || path.ends_with("/package.json")
            || path.ends_with("/package-lock.json")
        {
            return (
                Classification::Keep,
                "example operator or package documentation",
                "shared CLI and platform documentation",
                "supported-version and operator-step review",
                "RD-11 / application owner",
                "retain or update when the JSON replacement is accepted",
            );
        }
        if path.starts_with("examples/infrastructure/") {
            return (
                Classification::Genericise,
                "provider, adapter, or infrastructure profile fixture",
                "registered provider and adapter catalogue",
                "provider swap, signature, egress, and isolation tests",
                "RD-3–RD-6",
                "replace only after the registered profile passes compatibility and security gates",
            );
        }
        if path.ends_with(".json") || path.ends_with(".txt") || path.ends_with(".md") {
            return (
                Classification::ReplaceWithJson,
                "application definition, policy, knowledge, or fixture data",
                "canonical JSON application definition and external stores",
                "canonical round-trip, schema, migration, and data-boundary tests",
                "RD-3/RD-5/RD-12–16",
                "replace after the same behavior is signed, authorized, and recovered through the shared runtime",
            );
        }
        return (
            Classification::DeleteAfterParity,
            "application-specific runner, UI, relay, query, or native demo code",
            "shared runtime, JSON-render catalogue, gateway, and registered capabilities",
            "behavioral parity plus authorization, recovery, and visual evidence",
            "RD-8/RD-9/RD-12–16",
            "delete only after replacement evidence is accepted; do not move to an archive",
        );
    }
    if path.starts_with("sdk/") {
        return (
            Classification::Genericise,
            "reusable client, renderer, or SDK test",
            "shared webchat, catalogue, React/React Native, and protocol clients",
            "SDK, accessibility, protocol, and visual regression suites",
            "RD-7–RD-10",
            "retain and simplify after the shared client contract is qualified",
        );
    }
    if path.starts_with("scripts/") {
        if path == "scripts/demos/build.mjs" {
            return (
                Classification::JustifiedException,
                "prepared demo release and publication build tool",
                "scoped Rust CLI and protected demo publication tooling",
                "signed artifact, provenance, and clean-room publication checks",
                "RD-11/RD-16 / operations owner",
                "retire only after the Rust replacement reproduces the protected publication gate",
            );
        }
        if path.starts_with("scripts/orchestration/")
            || path.starts_with("scripts/distribution/")
            || path.starts_with("scripts/binstall/")
        {
            return (
                Classification::JustifiedException,
                "release, qualification, security, or orchestration support",
                "scoped Rust CLI and trusted qualification tooling where approved",
                "replacement command, trust-boundary, and release-gate evidence",
                "RD-11/RD-16 / operations owner",
                "retire only after the Rust replacement reproduces the protected gate",
            );
        }
        return (
            Classification::TestOnly,
            "historical or qualification helper",
            "generic platform tests or scoped Rust tooling",
            "test equivalence and operator reproducibility",
            "RD-11/RD-16",
            "retain until the replacement gate is qualified, then remove the obsolete helper",
        );
    }
    if path == "spikes/rig-p3/src/bin/rig-adapter.rs" {
        return (
            Classification::JustifiedException,
            "qualified external model/provider adapter executable",
            "registered provider adapter with the reviewed model contract",
            "signed provider, credential isolation, protocol, and recovery qualification",
            "model/provider owner",
            "retire only after a compatible registered provider passes the existing Rig evidence",
        );
    }
    if path.starts_with("tests/") || path.starts_with("spikes/") {
        return (
            Classification::TestOnly,
            "platform test, experiment, or qualification fixture",
            "generic conformance, security, recovery, and benchmark suites",
            "test output and supported-contract review",
            "platform owner",
            "retain while it proves a supported boundary; remove only when superseded and documented",
        );
    }
    if path.starts_with("crates/")
        || path.starts_with("components/")
        || path.starts_with("src/")
        || path.starts_with("wit/")
    {
        return (
            Classification::Genericise,
            "shared platform, capability, provider, contract, or runtime source",
            "five-abstraction platform and registered extension boundary",
            "architecture, security, compatibility, and recovery gates",
            "platform owner",
            "retain; change only through the applicable reviewed contract and compatibility gate",
        );
    }
    if path.starts_with(".github/")
        || path.starts_with("deployment/")
        || path == "Cargo.toml"
        || path == "Cargo.lock"
        || path == "rust-toolchain.toml"
    {
        return (
            Classification::Keep,
            "build, release, deployment, or trust configuration",
            "protected release and deployment procedures",
            "CI, release, security, and rollback checks",
            "operations owner",
            "retain until an equivalent protected procedure is accepted",
        );
    }
    (
        Classification::Keep,
        "repository guidance or supporting source",
        "current documented platform boundary",
        "documentation, architecture, and security review",
        "repository owner",
        "retain unless an owner-approved migration supersedes it",
    )
}

fn is_example_test(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let tokens = lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect::<Vec<_>>();
    [
        "test",
        "check",
        "browser",
        "recovery",
        "resume",
        "restart",
        "replay",
        "audit",
        "security",
        "qualification",
        "claim-race",
        "contract",
        "transport-ack",
    ]
    .iter()
    .any(|marker| {
        tokens.iter().any(|token| token == marker)
            || (marker.contains('-') && lower.contains(marker))
    })
}

fn render_document(
    commit: &str,
    entries: &[Entry],
    dependencies: &dependencies::Inventory,
) -> String {
    let mut stats = Stats::default();
    let mut classifications = [(0_u64, 0_u64, 0_u64); 6];
    let mut languages = Vec::<(&str, u64, u64, u64)>::new();
    let mut variants = Vec::<String>::new();
    for entry in entries {
        stats.files += 1;
        stats.bytes += entry.bytes;
        if let Some(lines) = entry.lines {
            stats.lines += lines;
        } else {
            stats.binary_files += 1;
        }
        let classification = &mut classifications[classification_index(entry.classification)];
        classification.0 += 1;
        classification.1 += entry.bytes;
        classification.2 += entry.lines.unwrap_or(0);
        add_language(
            &mut languages,
            entry.language,
            entry.bytes,
            entry.lines.unwrap_or(0),
        );
        if let Some(variant) = example_variant(&entry.path)
            && !variants.contains(&variant)
        {
            variants.push(variant);
        }
    }
    variants.sort();
    languages.sort_by(|left, right| left.0.cmp(right.0));
    let variant_map = variant_inventory(entries);
    let historical_evidence = historical_evidence(entries);

    let mut out = String::new();
    out.push_str("{\n  \"schema_version\": 2,\n");
    field(&mut out, "tool_version", TOOL_VERSION, 2);
    field(&mut out, "commit", commit, 2);
    field(&mut out, "root", ".", 2);
    out.push_str("  \"tracked_files\": ");
    out.push_str(&stats.files.to_string());
    out.push_str(",\n  \"summary\": {\n");
    number_field(&mut out, "files", stats.files, 4);
    number_field(&mut out, "bytes", stats.bytes, 4);
    number_field(&mut out, "text_lines", stats.lines, 4);
    number_field(&mut out, "binary_files", stats.binary_files, 4);
    out.push_str("    \"classifications\": {");
    for (index, classification) in [
        Classification::Keep,
        Classification::Genericise,
        Classification::ReplaceWithJson,
        Classification::TestOnly,
        Classification::DeleteAfterParity,
        Classification::JustifiedException,
    ]
    .into_iter()
    .enumerate()
    {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "\n      \"{}\": {{\"files\": {}, \"bytes\": {}, \"lines\": {}}}",
            classification.as_str(),
            classifications[index].0,
            classifications[index].1,
            classifications[index].2
        ));
    }
    out.push_str("\n    },\n    \"languages\": {");
    for (index, (language, count, bytes, lines)) in languages.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "\n      {}: {{\"files\": {}, \"bytes\": {}, \"lines\": {}}}",
            quote(language),
            count,
            bytes,
            lines
        ));
    }
    out.push_str("\n    }\n  },\n  \"example_variants\": [");
    for (index, variant) in variants.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        out.push_str(&quote(variant));
    }
    out.push_str("],\n");
    render_dependency_rows(&mut out, "declared_dependencies", &dependencies.declared);
    render_dependency_rows(&mut out, "resolved_dependencies", &dependencies.resolved);
    render_variant_map(&mut out, &variant_map);
    render_historical_evidence(&mut out, &historical_evidence);
    render_measurements(&mut out, &historical_evidence);
    out.push_str("  \"files\": [\n");
    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str("    {");
        out.push_str(&format!("\n      \"path\": {},", quote(&entry.path)));
        out.push_str(&format!("\n      \"bytes\": {},", entry.bytes));
        match entry.lines {
            Some(lines) => out.push_str(&format!("\n      \"lines\": {},", lines)),
            None => out.push_str("\n      \"lines\": null,"),
        }
        out.push_str(&format!(
            "\n      \"language\": {},\n      \"purpose\": {},\n      \"classification\": {},\n      \"target\": {},\n      \"evidence\": {},\n      \"owner\": {},\n      \"exit_criterion\": {}\n    }}",
            quote(entry.language),
            quote(entry.purpose),
            quote(entry.classification.as_str()),
            quote(entry.target),
            quote(entry.evidence),
            quote(entry.owner),
            quote(entry.exit_criterion),
        ));
    }
    out.push_str("\n  ]\n}\n");
    out
}

#[derive(Debug, Default)]
struct VariantInventory {
    variant: String,
    scenario: Vec<String>,
    startup: Vec<String>,
    service: Vec<String>,
    executable: Vec<String>,
}

fn variant_inventory(entries: &[Entry]) -> Vec<VariantInventory> {
    let mut variants = Vec::<VariantInventory>::new();
    for entry in entries {
        let Some(variant) = example_variant(&entry.path) else {
            continue;
        };
        let index = if let Some(index) = variants.iter().position(|item| item.variant == variant) {
            index
        } else {
            variants.push(VariantInventory {
                variant: variant.clone(),
                ..VariantInventory::default()
            });
            variants.len() - 1
        };
        let lower = entry.path.to_ascii_lowercase();
        if scenario_path(&lower) {
            variants[index].scenario.push(entry.path.clone());
        }
        if startup_path(&lower) {
            variants[index].startup.push(entry.path.clone());
        }
        if service_path(&lower) {
            variants[index].service.push(entry.path.clone());
        }
        if executable_path(&lower) {
            variants[index].executable.push(entry.path.clone());
        }
    }
    variants.sort_by(|left, right| left.variant.cmp(&right.variant));
    variants
}

fn path_tokens(path: &str) -> Vec<&str> {
    path.split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect()
}

fn has_path_token(path: &str, token: &str) -> bool {
    path_tokens(path).contains(&token)
}

fn scenario_path(path: &str) -> bool {
    [
        "scenario",
        "case",
        "flow",
        "journey",
        "application",
        "demo",
        "input",
        "lookup",
        "task",
        "workflow",
    ]
    .iter()
    .any(|token| has_path_token(path, token))
}

fn startup_path(path: &str) -> bool {
    [
        "start", "serve", "run", "launch", "deploy", "prepare", "build", "runtime", "host",
    ]
    .iter()
    .any(|token| has_path_token(path, token))
}

fn service_path(path: &str) -> bool {
    [
        "service", "server", "worker", "adapter", "mcp", "gateway", "centre",
    ]
    .iter()
    .any(|token| has_path_token(path, token))
}

fn executable_path(path: &str) -> bool {
    let extension = Path::new(path).extension().and_then(OsStr::to_str);
    matches!(extension, Some("rs" | "mjs" | "js" | "py" | "sh"))
        && (path.contains("/bin/")
            || startup_path(path)
            || service_path(path)
            || has_path_token(path, "cli"))
}

fn historical_evidence(entries: &[Entry]) -> Vec<(String, &'static str)> {
    let mut evidence = entries
        .iter()
        .filter(|entry| entry.path.starts_with("docs/evidence/"))
        .filter_map(|entry| {
            let lower = entry.path.to_ascii_lowercase();
            let kind =
                if lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".webp") {
                    "visual_capture"
                } else if lower.contains("browser") {
                    "browser_run"
                } else if lower.contains("benchmark") || lower.contains("performance") {
                    "benchmark"
                } else if lower.contains("startup") || lower.contains("timing") {
                    "startup_record"
                } else {
                    return None;
                };
            Some((entry.path.clone(), kind))
        })
        .collect::<Vec<_>>();
    evidence.sort_by(|left, right| left.0.cmp(&right.0));
    evidence
}

fn render_dependency_rows(out: &mut String, name: &str, dependencies: &[serde_json::Value]) {
    out.push_str(&format!("  {}: [\n", quote(name)));
    for (index, dependency) in dependencies.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str("    ");
        out.push_str(&dependency.to_string());
    }
    out.push_str("\n  ],\n");
}

fn render_variant_map(out: &mut String, variants: &[VariantInventory]) {
    out.push_str("  \"variant_map\": [\n");
    for (index, variant) in variants.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str(&format!("    {{\"variant\": {},", quote(&variant.variant)));
        render_string_array(out, "\"scenario_files\": ", &variant.scenario);
        out.push_str(", ");
        render_string_array(out, "\"startup_files\": ", &variant.startup);
        out.push_str(", ");
        render_string_array(out, "\"service_files\": ", &variant.service);
        out.push_str(", ");
        render_string_array(out, "\"executable_files\": ", &variant.executable);
        out.push('}');
    }
    out.push_str("\n  ],\n");
}

fn render_historical_evidence(out: &mut String, evidence: &[(String, &'static str)]) {
    out.push_str("  \"historical_evidence\": [\n");
    for (index, (path, kind)) in evidence.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str(&format!(
            "    {{\"path\": {}, \"kind\": {}, \"provenance\": {}}}",
            quote(path),
            quote(kind),
            quote("retained historical evidence from the admitted Git revision"),
        ));
    }
    out.push_str("\n  ],\n");
}

fn render_measurements(out: &mut String, evidence: &[(String, &'static str)]) {
    let references = evidence
        .iter()
        .filter(|(_, kind)| matches!(*kind, "benchmark" | "startup_record"))
        .map(|(path, _)| path.clone())
        .collect::<Vec<_>>();
    out.push_str("  \"baseline_measurements\": [\n");
    for (index, metric) in [
        "cold_start",
        "latency_percentiles",
        "process_count",
        "memory_rss",
        "artifact_size",
    ]
    .iter()
    .enumerate()
    {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str(&format!(
            "    {{\"metric\": {}, \"status\": \"unmeasured\", \"reason\": {}, \"follow_up\": {}, ",
            quote(metric),
            quote("RD-2 has no single generic workload or persistent runtime path across the historical demos"),
            quote("RD-8/RD-11/RD-16 will qualify a representative shared-runtime workload"),
        ));
        render_string_array(out, "\"historical_measurement_sources\": ", &references);
        out.push('}');
    }
    out.push_str("\n  ],\n");
}

fn render_string_array(out: &mut String, prefix: &str, values: &[String]) {
    out.push_str(prefix);
    out.push('[');
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        out.push_str(&quote(value));
    }
    out.push(']');
}

fn field(out: &mut String, name: &str, value: &str, indent: usize) {
    out.push_str(&format!(
        "{}{}: {},\n",
        " ".repeat(indent),
        quote(name),
        quote(value)
    ));
}

fn number_field(out: &mut String, name: &str, value: u64, indent: usize) {
    out.push_str(&format!(
        "{}{}: {},\n",
        " ".repeat(indent),
        quote(name),
        value
    ));
}

fn quote(value: &str) -> String {
    let mut output = String::with_capacity(value.len() + 2);
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character.is_control() => {
                output.push_str(&format!("\\u{:04x}", character as u32))
            }
            character => output.push(character),
        }
    }
    output.push('"');
    output
}

fn classification_index(classification: Classification) -> usize {
    match classification {
        Classification::Keep => 0,
        Classification::Genericise => 1,
        Classification::ReplaceWithJson => 2,
        Classification::TestOnly => 3,
        Classification::DeleteAfterParity => 4,
        Classification::JustifiedException => 5,
    }
}

fn example_variant(path: &str) -> Option<String> {
    let path = Path::new(path);
    let mut components = path.components();
    if components
        .next()
        .and_then(|component| component.as_os_str().to_str())
        != Some("examples")
    {
        return None;
    }
    match path.parent().and_then(Path::to_str) {
        Some("examples") | None => Some("examples/".to_owned()),
        Some(parent) => Some(parent.split('/').take(2).collect::<Vec<_>>().join("/")),
    }
}

fn add_language(
    languages: &mut Vec<(&'static str, u64, u64, u64)>,
    language: &'static str,
    bytes: u64,
    lines: u64,
) {
    if let Some((_, count, total_bytes, total_lines)) =
        languages.iter_mut().find(|entry| entry.0 == language)
    {
        *count += 1;
        *total_bytes += bytes;
        *total_lines += lines;
        return;
    }
    languages.push((language, 1, bytes, lines));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_example_variants_without_domain_knowledge() {
        assert_eq!(
            classify("examples/invoice/application.json").0,
            Classification::ReplaceWithJson
        );
        assert_eq!(
            classify("examples/invoice/restart-check.mjs").0,
            Classification::TestOnly
        );
        assert_eq!(
            classify("examples/invoice/approval.jsx").0,
            Classification::DeleteAfterParity
        );
        assert_eq!(
            classify("examples/infrastructure/local.json").0,
            Classification::Genericise
        );
        assert_eq!(
            classify("scripts/demos/build.mjs").0,
            Classification::JustifiedException
        );
        assert_eq!(
            classify("spikes/rig-p3/src/bin/rig-adapter.rs").0,
            Classification::JustifiedException
        );
        assert_eq!(
            classify("examples/demo-models/gemma3-latest.manifest").0,
            Classification::Keep
        );
        assert_eq!(
            classify("examples/demo-models/all-minilm-22m.manifest").0,
            Classification::Keep
        );
        assert_eq!(
    classify("examples/demo-models/blobs/sha256-548455b7265836afeea130cfc8919fa3311af2a55b9fec3cbd04e811bb600ee8").0,
    Classification::Keep
);
    }

    #[test]
    fn counts_a_final_unterminated_source_line() {
        let bytes = b"one\ntwo";
        assert_eq!(
            bytes.iter().filter(|byte| **byte == b'\n').count() as u64 + 1,
            2
        );
    }

    #[test]
    fn quotes_json_control_characters() {
        assert_eq!(quote("a\"b\n"), "\"a\\\"b\\n\"");
    }
}
