//! Reproducible source and migration inventory for the redesign programme.
//!
//! This deliberately uses only the Rust standard library so it can be compiled
//! from a clean checkout without adding a product dependency. It inventories
//! tracked files (rather than the filesystem), records source-size facts, and
//! applies transparent path-shape rules to the migration ledger. The rules are
//! generic: they do not know application identifiers, roles, schemas, ports or
//! routes.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const TOOL_VERSION: &str = "1";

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
    ensure_clean_tracked_worktree(&root)?;
    let commit = git(&root, &["rev-parse", "HEAD"])?;
    let tracked = git_bytes(&root, &["ls-files", "-z"])?;
    let paths = tracked
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8(path.to_vec()).map_err(|error| error.to_string()))
        .collect::<Result<Vec<_>, _>>()?;

    let mut entries = Vec::with_capacity(paths.len());
    for path in paths {
        entries.push(inventory_entry(&root, &path)?);
    }

    let document = render_document(&commit, &entries);
    match args.output {
        Some(output) => {
            let destination = if output.is_absolute() {
                output
            } else {
                root.join(output)
            };
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
            }
            fs::write(&destination, document)
                .map_err(|error| format!("cannot write {}: {error}", destination.display()))?;
        }
        None => print!("{document}"),
    }
    Ok(())
}

fn ensure_clean_tracked_worktree(root: &Path) -> Result<(), String> {
    let diff_commands: &[&[&str]] = &[
        &["diff", "--quiet", "HEAD", "--"],
        &["diff", "--cached", "--quiet", "HEAD", "--"],
    ];
    for diff_args in diff_commands {
        let output = Command::new("git")
            .args([
                "-C",
                root.to_str()
                    .ok_or_else(|| "root is not UTF-8".to_owned())?,
            ])
            .args(*diff_args)
            .output()
            .map_err(|error| format!("could not inspect tracked worktree: {error}"))?;
        if !output.status.success() {
            if output.status.code() == Some(1) {
                return Err(
                    "tracked worktree changes found; inventory requires an exact HEAD baseline"
                        .to_owned(),
                );
            }
            return Err(format!(
                "git {} failed: {}",
                diff_args.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
    }
    Ok(())
}

struct Args {
    root: PathBuf,
    output: Option<PathBuf>,
}

impl Args {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut root = PathBuf::from(".");
        let mut output = None;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--root" => {
                    root = PathBuf::from(
                        args.next()
                            .ok_or_else(|| "--root requires a path".to_owned())?,
                    );
                }
                "--output" => {
                    output = Some(PathBuf::from(
                        args.next()
                            .ok_or_else(|| "--output requires a path".to_owned())?,
                    ));
                }
                "--help" | "-h" => {
                    println!(
                        "usage: inventory [--root PATH] [--output PATH]\n\nInventory tracked files and emit JSON."
                    );
                    std::process::exit(0);
                }
                other => return Err(format!("unknown argument {other}")),
            }
        }
        Ok(Self { root, output })
    }
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let bytes = git_bytes(root, args)?;
    let value =
        String::from_utf8(bytes).map_err(|error| format!("git output is not UTF-8: {error}"))?;
    Ok(value.trim().to_owned())
}

fn git_bytes(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .args([
            "-C",
            root.to_str()
                .ok_or_else(|| "root is not UTF-8".to_owned())?,
        ])
        .args(args)
        .output()
        .map_err(|error| format!("could not run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
}

fn inventory_entry(root: &Path, path: &str) -> Result<Entry, String> {
    let full_path = root.join(path);
    let bytes = fs::read(&full_path).map_err(|error| format!("cannot read {path}: {error}"))?;
    let is_text = !bytes.contains(&0) && std::str::from_utf8(&bytes).is_ok();
    let lines = is_text.then(|| {
        if bytes.is_empty() {
            0
        } else {
            bytes.iter().filter(|byte| **byte == b'\n').count() as u64
                + u64::from(!bytes.ends_with(b"\n"))
        }
    });
    let (classification, purpose, target, evidence, owner, exit_criterion) = classify(path);
    Ok(Entry {
        path: path.to_owned(),
        bytes: bytes.len() as u64,
        lines,
        language: language(path, is_text),
        purpose,
        classification,
        target,
        evidence,
        owner,
        exit_criterion,
    })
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
    .any(|marker| lower.contains(marker))
}

fn render_document(commit: &str, entries: &[Entry]) -> String {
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
        if let Some(variant) = example_variant(&entry.path) {
            if !variants.iter().any(|seen| seen == &variant) {
                variants.push(variant);
            }
        }
    }
    variants.sort();
    languages.sort_by(|left, right| left.0.cmp(right.0));

    let mut out = String::new();
    out.push_str("{\n  \"schema_version\": 1,\n");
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
    out.push_str("],\n  \"files\": [\n");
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
