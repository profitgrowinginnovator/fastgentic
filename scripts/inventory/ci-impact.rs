//! Read-only PR impact report. No privileges, package scripts or artifact reuse.
#[path = "../distribution/pr_checks.rs"]
mod checks;
mod example_selection;

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

type Set = BTreeSet<String>;

#[derive(Default)]
struct Workspace {
    packages: BTreeMap<String, String>,
    consumers: BTreeMap<String, Set>,
}

impl Workspace {
    fn read(root: &Path) -> Option<Self> {
        let out = checks::capture(
            Command::new("cargo").current_dir(root).args([
                "metadata",
                "--format-version",
                "1",
                "--locked",
                "--no-deps",
                "--offline",
            ]),
            16 * 1024 * 1024,
        )?;
        let json: Value = serde_json::from_str(&out).ok()?;
        if Path::new(json["workspace_root"].as_str()?) != root {
            return None;
        }
        Self::parse(&json)
    }

    fn parse(meta: &Value) -> Option<Self> {
        let root = Path::new(meta["workspace_root"].as_str()?);
        let relative =
            |path: &Path| Some(path.strip_prefix(root).ok()?.to_str()?.replace('\\', "/"));
        let mut graph = Self::default();
        let mut members = Set::new();
        let mut names = Set::new();
        for pkg in meta["packages"].as_array()? {
            let name = pkg["name"].as_str()?;
            let manifest = Path::new(pkg["manifest_path"].as_str()?);
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                || !names.insert(name.to_owned())
                || !members.insert(pkg["id"].as_str()?.to_owned())
                || manifest.file_name()? != "Cargo.toml"
                || graph
                    .packages
                    .insert(relative(manifest.parent()?)?, name.to_owned())
                    .is_some()
            {
                return None;
            }
        }
        let expected: Set = meta["workspace_members"]
            .as_array()?
            .iter()
            .map(|m| m.as_str().map(str::to_owned))
            .collect::<Option<_>>()?;
        if expected.len() != meta["workspace_members"].as_array()?.len()
            || expected != members
            || graph.packages.get("")? != "fastgentic"
        {
            return None;
        }
        // Path, not dependency alias, identifies a workspace dependency.
        // Include optional, dev, build and platform-specific edges.
        for pkg in meta["packages"].as_array()? {
            for dep in pkg["dependencies"].as_array()? {
                if let Some(path) = dep.get("path") {
                    let owner = graph.packages.get(&relative(Path::new(path.as_str()?))?)?;
                    graph
                        .consumers
                        .entry(owner.clone())
                        .or_default()
                        .insert(pkg["name"].as_str()?.to_owned());
                }
            }
        }
        Some(graph)
    }

    fn owner(&self, path: &str) -> Option<&str> {
        Path::new(path)
            .ancestors()
            .skip(1)
            .filter_map(|p| p.to_str())
            .filter(|p| !p.is_empty())
            .find_map(|dir| self.packages.get(dir).map(String::as_str))
    }

    fn affected(&self, direct: &Set) -> Set {
        let mut all = direct.clone();
        let mut pending: Vec<_> = direct.iter().collect();
        while let Some(name) = pending.pop() {
            for consumer in self.consumers.get(name).into_iter().flatten() {
                if all.insert(consumer.clone()) {
                    pending.push(consumer);
                }
            }
        }
        all
    }
}

// Non-Cargo dependencies. These are validation families, never publish authority.
const FAMILIES: &[&str] = &[
    "contracts",
    "security",
    "rust",
    "wasm",
    "sdk",
    "frontend",
    "mobile",
    "demos",
    "models",
    "deployment",
    "installers",
    "windows",
    "ingress",
];

#[derive(Debug, Default)]
struct Impact {
    direct: Set,
    affected: Set,
    reasons: BTreeMap<&'static str, BTreeSet<&'static str>>,
    broad: Option<&'static str>,
}

impl Impact {
    fn add(&mut self, reason: &'static str, families: &[&'static str]) {
        for &family in families {
            self.reasons.entry(family).or_default().insert(reason);
        }
    }

    fn full(&mut self, reason: &'static str) {
        self.broad.get_or_insert(reason);
        self.add(reason, FAMILIES);
    }

    fn classify(&mut self, graph: &Workspace, path: &str) {
        if path.is_empty()
            || path.starts_with('/')
            || path.contains('\\')
            || path.chars().any(char::is_control)
            || path.split('/').any(|s| matches!(s, "" | "." | ".."))
        {
            return self.full("ambiguous path");
        }
        if (path.ends_with(".md")
            && (!path.contains('/') || path.starts_with("docs/") || path.starts_with("prs/")))
            || (path.starts_with("docs/")
                && [".png", ".webp", ".jpg", ".jpeg"]
                    .iter()
                    .any(|suffix| path.ends_with(suffix)))
        {
            return;
        }
        if path.ends_with("Cargo.toml")
            || path.ends_with("Cargo.lock")
            || path.ends_with("build.rs")
            || path.ends_with("package.json")
            || path.ends_with("package-lock.json")
        {
            return self.full("dependency or build definition");
        }
        if path.starts_with(".github/")
            || path.starts_with("scripts/")
            || path.starts_with("deployment/")
            || path.starts_with("architecture/")
        {
            return self.full("release or infrastructure input");
        }
        if path.starts_with("sdk/packages/client/src/oidc")
            || path.starts_with("sdk/packages/client/src/audit")
            || path.starts_with("sdk/gallery/signing")
        {
            return self.full("SDK security boundary");
        }
        if path.starts_with("sdk/gallery/") {
            self.add("gallery", &["frontend", "sdk"]);
        } else if path.starts_with("sdk/") {
            // Rust embeds presentation.css in the local component. The CLI
            // consumes the packaged SDK, including files copied by distribution.
            // Include the whole non-gallery SDK until these inputs are narrower.
            for dir in ["components/infrastructure/local", "crates/distribution", ""] {
                let Some(owner) = graph.packages.get(dir) else {
                    return self.full("unmapped SDK consumer");
                };
                self.direct.insert(owner.clone());
            }
            self.add(
                "SDK, embedded catalogue and starter consumers",
                &[
                    "sdk",
                    "frontend",
                    "mobile",
                    "demos",
                    "installers",
                    "rust",
                    "wasm",
                    "deployment",
                ],
            );
        } else if path.starts_with("examples/") {
            // Examples feed include_str!, include_bytes!, runtime loaders and
            // separately locked providers outside the main metadata graph.
            self.full("example inputs shared across workspaces");
        } else if path.starts_with("wit/") || path.starts_with("schemas/") {
            self.full("shared ABI or schema");
        } else if path.starts_with("src/") || path.starts_with("tests/") || path.starts_with("cli/")
        {
            self.direct.insert("fastgentic".into());
            self.full("CLI or integration boundary");
        } else if path.starts_with("crates/") || path.starts_with("components/") {
            let Some(owner) = graph.owner(path) else {
                return self.full("unmapped package");
            };
            self.direct.insert(owner.into());
            self.add("workspace source", &["rust"]);
            if path.starts_with("components/") {
                self.add(
                    "signed component",
                    &[
                        "wasm",
                        "demos",
                        "installers",
                        "deployment",
                        "models",
                        "sdk",
                        "frontend",
                        "mobile",
                    ],
                );
            }
            if !path.ends_with(".rs")
                || path.starts_with("components/providers/")
                || [
                    "kernel",
                    "policy",
                    "contracts",
                    "provider-contracts",
                    "oidc",
                    "local-values",
                    "value-secrets",
                    "host",
                    "compiler",
                    "release-installer",
                    "distribution",
                ]
                .iter()
                .any(|dir| path.starts_with(&format!("crates/{dir}/")))
            {
                self.full("security, engine or release boundary");
            }
        } else {
            self.full("unclassified input");
        }
    }

    fn plan(graph: Option<&Workspace>, diff: Option<&str>) -> Self {
        let mut result = Self::default();
        result.add("always required", &["contracts", "security"]);
        let supplemental = checks::plan(diff);
        if supplemental.windows {
            result.add("existing grant check", &["windows"]);
        }
        if supplemental.ingress {
            result.add("existing ingress check", &["ingress"]);
        }
        let Some(graph) = graph else {
            result.full("missing or inconsistent Cargo metadata");
            return result;
        };
        if let Some(paths) = diff.filter(|d| d.ends_with('\0') && d.len() <= checks::LIMIT) {
            for path in paths.split_terminator('\0') {
                result.classify(graph, path);
            }
        } else {
            result.full("missing, empty or incomplete diff");
        }
        result.affected = graph.affected(&result.direct);
        if result.affected.contains("fastgentic") {
            result.add(
                "CLI consumer",
                &[
                    "installers",
                    "demos",
                    "sdk",
                    "frontend",
                    "mobile",
                    "deployment",
                    "models",
                    "wasm",
                ],
            );
        }
        if result.affected.contains("fastgentic-ingress") {
            result.add("ingress consumer", &["deployment", "installers", "ingress"]);
        }
        if result.affected.contains("fastgentic-compiler")
            || result.affected.contains("fastgentic-host")
        {
            result.full("engine consumer");
        }
        if result.broad.is_some() {
            result.affected.extend(graph.packages.values().cloned());
        }
        result
    }

    fn data(&self) -> Value {
        serde_json::json!({
            "schema": 1, "shadow": true, "full": self.broad.is_some(), "fallback": self.broad,
            "direct": self.direct, "affected": self.affected, "include": self.reasons,
            "skip": FAMILIES.iter().filter(|family| !self.reasons.contains_key(**family)).collect::<Vec<_>>(),
        })
    }

    fn report(&self) -> String {
        use std::fmt::Write;
        let names = |set: &Set| {
            if set.is_empty() {
                "none identified".into()
            } else {
                set.iter().cloned().collect::<Vec<_>>().join(", ")
            }
        };
        let mut out = format!(
            "## Change impact (shadow)\n\nDirect packages — {}\n\nWorkspace scope — {}\n\n",
            names(&self.direct),
            names(&self.affected)
        );
        if let Some(reason) = self.broad {
            writeln!(out, "Full validation requested because of {reason}.\n").unwrap();
        }
        out.push_str("Current workflows remain authoritative. This table records proposed scope only.\n\n| Family | Proposed | Reason |\n|---|---|---|\n");
        for &family in FAMILIES {
            if let Some(reasons) = self.reasons.get(family) {
                writeln!(
                    out,
                    "| {family} | Include | {} |",
                    reasons.iter().copied().collect::<Vec<_>>().join(", ")
                )
                .unwrap();
            } else {
                writeln!(
                    out,
                    "| {family} | Skip | No mapped input or dependent package in this diff |"
                )
                .unwrap();
            }
        }
        out
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [flag, base] = args.as_slice()
        && flag == "--examples"
    {
        let result = checks::changed(base)
            .ok_or("incomplete comparison")
            .and_then(|diff| example_selection::affected(&diff));
        match result {
            Ok(ids) => println!("{}", serde_json::to_string(&ids).expect("serialize names")),
            Err(message) => {
                eprintln!("Example selection failed: {message}");
                std::process::exit(1)
            }
        }
        return;
    }
    let (base, json) = match args.as_slice() {
        [base] => (base, false),
        [flag, base] if flag == "--json" => (base, true),
        _ => {
            eprintln!("usage: ci-impact [--json|--examples] BASE_COMMIT_SHA");
            std::process::exit(2);
        }
    };
    // Never combine HEAD's committed diff with a different local graph.
    let clean = checks::capture(
        Command::new("git").args([
            "status",
            "--porcelain=v1",
            "--untracked-files=normal",
            "--ignore-submodules=none",
            "-z",
        ]),
        checks::LIMIT,
    )
    .is_some_and(|status| status.is_empty());
    let diff = checks::changed(base);
    let graph = std::env::current_dir()
        .ok()
        .and_then(|dir| Workspace::read(&dir));
    let mut plan = Impact::plan(graph.as_ref(), diff.as_deref());
    if !clean {
        plan.full("dirty or unreadable worktree");
        if let Some(graph) = &graph {
            plan.affected.extend(graph.packages.values().cloned());
        }
    }
    if json {
        println!("{}", plan.data());
    } else {
        print!("{}", plan.report());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Cargo runs tests at the tool crate root. Read real repository metadata
    // without changing the global working directory of other tests.
    fn workspace() -> Workspace {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        Workspace::read(&root).expect("real workspace metadata")
    }

    fn check_full(plan: &Impact) {
        assert!(plan.broad.is_some());
        assert!(
            FAMILIES
                .iter()
                .all(|&family| plan.reasons.contains_key(family))
        );
        assert!(!plan.report().contains("| Skip |"));
    }

    #[test]
    fn representative_inputs_cover_non_cargo_edges() {
        let graph = workspace();
        for (path, expected) in [
            ("docs/operations/notes.md", &["security", "contracts"][..]),
            ("sdk/gallery/gallery.css", &["frontend", "sdk"]),
            (
                "sdk/packages/client/src/index.ts",
                &["frontend", "sdk", "mobile", "rust", "demos", "installers"],
            ),
            (
                "components/router/src/lib.rs",
                &["rust", "wasm", "demos", "installers", "deployment"],
            ),
            (
                "examples/travel/application.json",
                &["demos", "sdk", "frontend", "wasm", "models", "deployment"],
            ),
            ("deployment/profiles.json", FAMILIES),
            (
                "crates/ingress/src/cloud_job.rs",
                &["rust", "deployment", "ingress", "installers"],
            ),
        ] {
            let plan = Impact::plan(Some(&graph), Some(&format!("{path}\0")));
            for &family in expected {
                assert!(plan.reasons.contains_key(family), "{path}: {family}");
            }
            assert!(plan.reasons.contains_key("security"));
            assert!(plan.reasons.contains_key("contracts"));
            if path.starts_with("docs/") {
                assert_eq!(plan.reasons.len(), 2);
            }
            if path.starts_with("sdk/gallery/") {
                assert!(!plan.reasons.contains_key("rust"));
            }
        }
    }

    #[test]
    fn non_cargo_inputs_reach_embedded_and_fixture_consumers() {
        let graph = workspace();
        for path in [
            "sdk/packages/react/presentation.css",
            "sdk/packages/react/src/presentation.tsx",
            "sdk/packages/react/src/comparison.tsx",
            "sdk/embed/build.mjs",
            "sdk/babel.config.js",
        ] {
            let plan = Impact::plan(Some(&graph), Some(&format!("{path}\0")));
            for name in [
                "fastgentic-local-infrastructure",
                "fastgentic-distribution",
                "fastgentic",
            ] {
                assert!(plan.affected.contains(name), "{name} missing for {path}");
            }
            for family in ["rust", "wasm", "deployment", "installers", "sdk", "demos"] {
                assert!(
                    plan.reasons.contains_key(family),
                    "{family} missing for {path}"
                );
            }
        }
        for (path, owner) in [
            ("examples/invoice/records.json", "fastgentic-compiler"),
            ("examples/network/demo.json", "fastgentic"),
            (
                "examples/workers/application.json",
                "fastgentic-ai-capabilities",
            ),
            (
                "examples/embedded-react/release/seed.sql",
                "fastgentic-compiler",
            ),
        ] {
            let plan = Impact::plan(Some(&graph), Some(&format!("{path}\0")));
            check_full(&plan);
            assert!(plan.affected.contains(owner), "{owner} missing for {path}");
        }
        let mut missing = workspace();
        missing.packages.remove("components/infrastructure/local");
        check_full(&Impact::plan(
            Some(&missing),
            Some("sdk/packages/react/presentation.css\0"),
        ));
    }

    #[test]
    fn real_transitive_dependencies_and_leaf_packages() {
        let graph = workspace();
        let plan = Impact::plan(Some(&graph), Some("crates/ingress/src/cloud_job.rs\0"));
        assert_eq!(plan.direct, Set::from(["fastgentic-ingress".into()]));
        assert_eq!(plan.affected, plan.direct);
        let from = |name: &str| graph.affected(&Set::from([name.into()]));
        let closure = from("fastgentic-contracts");
        for name in [
            "fastgentic-kernel",
            "fastgentic-host",
            "fastgentic-policy",
            "fastgentic-events",
            "fastgentic-ingress",
            "fastgentic",
        ] {
            assert!(closure.contains(name), "{name}");
        }
        let records = from("fastgentic-records");
        for name in [
            "fastgentic-compiler",
            "fastgentic-postgres-provider",
            "fastgentic-sqlite-provider",
            "fastgentic",
        ] {
            assert!(records.contains(name));
        }
    }

    #[test]
    fn union_preserves_both_rename_sides_and_existing_supplemental_checks() {
        let graph = workspace();
        for input in [
            "docs/a.md\0crates/ingress/src/removed.rs\0",
            "sdk/gallery/gallery.tsx\0examples/network/application.json\0",
            "docs/a.md\0scripts/distribution/test-windows-grants.rs\0",
            "crates/events/src/lib.rs\0sdk/packages/client/src/oidc.ts\0",
        ] {
            let plan = Impact::plan(Some(&graph), Some(input));
            for part in input.split_inclusive('\0') {
                let single = Impact::plan(Some(&graph), Some(part));
                assert!(
                    single
                        .reasons
                        .keys()
                        .all(|key| plan.reasons.contains_key(key))
                );
                assert!(single.affected.is_subset(&plan.affected));
            }
            let old = checks::plan(Some(input));
            assert!(!old.windows || plan.reasons.contains_key("windows"));
            assert!(!old.ingress || plan.reasons.contains_key("ingress"));
        }
    }

    #[test]
    fn unknown_or_sensitive_inputs_cannot_reduce_coverage() {
        let graph = workspace();
        for path in [
            "Cargo.lock",
            "crates/events/Cargo.toml",
            "sdk/package-lock.json",
            "components/providers/attestation/src/lib.rs",
            "components/providers/pmd/src/lib.rs",
            "crates/deleted/src/main.rs",
            "crates/host/src/lib.rs",
            "crates/policy/src/lib.rs",
            "crates/kernel/src/lib.rs",
            "crates/oidc/src/lib.rs",
            "scripts/distribution/pr_checks.rs",
            "docs/demos/manifest.template.json",
            "docs/evidence/input.json",
            ".github/workflows/quality-security.yml",
            ".github/release-retry",
            "wit/component.wit",
            "docs/../x.md",
            "docs/line\n## injected.md",
            "docs/./file.md",
            "docs//file.md",
            "/docs/file.md",
            "docs/bad\\name.md",
            "unknown",
        ] {
            let plan = Impact::plan(Some(&graph), Some(&format!("docs/notes.md\0{path}\0")));
            check_full(&plan);
            assert!(!plan.report().contains("injected"));
        }
    }

    #[test]
    fn machine_report_partitions_every_family_and_redacts_paths() {
        let graph = workspace();
        for diff in [
            "docs/private_fixture.md\0",
            "sdk/packages/client/src/oidc.ts\0",
            "crates/ingress/src/lib.rs\0",
        ] {
            let plan = Impact::plan(Some(&graph), Some(diff));
            let value = plan.data();
            assert_eq!(value["shadow"], true);
            assert!(!value.to_string().contains("private_fixture"));
            for &family in FAMILIES {
                let included = value["include"].get(family).is_some();
                let skipped = value["skip"].as_array().unwrap().contains(&json!(family));
                assert_ne!(included, skipped);
            }
        }
    }

    #[test]
    fn malformed_diff_or_absent_graph_is_broad() {
        let graph = workspace();
        let oversized = format!("docs/{}.md\0", "a".repeat(checks::LIMIT));
        for diff in [
            None,
            Some(""),
            Some("\0"),
            Some("docs/a.md\0\0"),
            Some("docs/a.md"),
            Some(oversized.as_str()),
        ] {
            check_full(&Impact::plan(Some(&graph), diff));
        }
        check_full(&Impact::plan(None, Some("docs/a.md\0")));
        for invalid in ["", "--help", "HEAD", "1234", &"z".repeat(40)] {
            assert!(checks::changed(invalid).is_none());
        }
    }

    #[test]
    fn optional_renamed_target_build_and_dev_edges_include_cycles() {
        let mut meta = json!({"workspace_root":"/repo","workspace_members":["root","leaf"],
            "packages":[{"name":"fastgentic","id":"root","manifest_path":"/repo/Cargo.toml",
                "dependencies":[{"path":"/repo/crates/leaf","rename":"alias","optional":true,"kind":"build","target":"cfg(windows)"}]},
              {"name":"leaf","id":"leaf","manifest_path":"/repo/crates/leaf/Cargo.toml",
                "dependencies":[{"path":"/repo","kind":"dev"}]}]});
        let graph = Workspace::parse(&meta).unwrap();
        assert_eq!(
            graph.affected(&Set::from(["leaf".into()])),
            Set::from(["leaf".into(), "fastgentic".into()])
        );
        meta["packages"][0]["dependencies"][0]["path"] = json!("/external");
        assert!(Workspace::parse(&meta).is_none());
        meta["packages"][0]["dependencies"] = json!([]);
        meta["workspace_members"] = json!(["leaf"]);
        assert!(Workspace::parse(&meta).is_none());
        assert!(Workspace::parse(&Value::Null).is_none());
    }
}
