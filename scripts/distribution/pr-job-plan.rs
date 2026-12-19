//! Select PR checks only. Main, manual publication and unknown history always run in full.
use std::{env, process::Command};

const TARGETS: [(&str, &str); 6] = [
    ("macos-15-intel", "x86_64-apple-darwin"),
    ("macos-15", "aarch64-apple-darwin"),
    ("windows-2025", "x86_64-pc-windows-msvc"),
    ("windows-11-arm", "aarch64-pc-windows-msvc"),
    ("ubuntu-24.04", "x86_64-unknown-linux-gnu"),
    ("ubuntu-24.04-arm", "aarch64-unknown-linux-gnu"),
];

fn sha(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let result = Command::new(program).args(args).output().ok()?;
    if !result.status.success() || result.stdout.len() > 1_048_576 {
        return None;
    }
    String::from_utf8(result.stdout).ok()
}

#[derive(Default)]
struct Previous {
    run: u64,
    passed: Vec<String>,
    ingress_available: bool,
    changes: Vec<String>,
}

fn previous() -> Option<Previous> {
    let var = |name| env::var(name).ok();
    let repo = var("GITHUB_REPOSITORY")?;
    if var("GITHUB_EVENT_NAME")? != "pull_request"
        || var("PR_ACTION")? != "synchronize"
        || var("PR_REPO")? != repo
    {
        return None;
    }
    let number = var("PR_NUMBER")?.parse::<u64>().ok()?;
    let before = var("PR_BEFORE")?;
    let head = var("PR_HEAD")?;
    let base = var("PR_BASE")?;
    if ![&before, &head, &base].iter().all(|s| sha(s)) {
        return None;
    }
    let changed = output(
        "git",
        &[
            "diff",
            "--no-renames",
            "--name-only",
            "-z",
            &before,
            &head,
            "--",
        ],
    )?;
    let changes = changed.split_terminator('\0').map(String::from).collect();
    let api = |path: &str, filter: &str| {
        output(
            "gh",
            &[
                "api",
                &format!("repos/{repo}/actions/{path}"),
                "--jq",
                filter,
            ],
        )
    };
    let runs = api(
        &format!("workflows/publish-main.yml/runs?event=pull_request&head_sha={before}"),
        &format!(
            r#".workflow_runs[] | select(.status=="completed" and .head_sha=="{before}" and .head_repository.id==.repository.id and any(.pull_requests[]; .number=={number} and .base.sha=="{base}")) | .id"#
        ),
    )?;
    let run = runs.lines().next()?.parse::<u64>().ok()?;
    let jobs = api(
        &format!("runs/{run}/jobs?per_page=100"),
        r#".jobs[] | select(.conclusion=="success") | .name"#,
    )?;
    let available = api(
        &format!("runs/{run}/artifacts?per_page=100"),
        r#".artifacts[] | select(.expired==false and .name=="cloud-ingress-amd64") | .id"#,
    )?;
    Some(Previous {
        run,
        passed: jobs.lines().map(String::from).collect(),
        ingress_available: available.trim().parse::<u64>().is_ok(),
        changes,
    })
}

impl Previous {
    fn passed(&self, job: &str) -> bool {
        self.run != 0 && self.passed.iter().any(|name| name == job)
    }
    fn grants(&self, runner: &str) -> bool {
        self.passed(&format!("windows-grants ({runner})"))
            && self.changes.iter().all(|p| {
                !p.starts_with(".github/")
                    && !p.starts_with("scripts/distribution/")
                    && !p.starts_with("crates/kernel/")
                    && !p.starts_with("rust-toolchain")
            })
    }
    fn ingress(&self) -> bool {
        self.ingress_available
            && self.passed("linux-ingress")
            && self.changes.iter().all(|p| {
                docs(p)
                    || p.starts_with("sdk/")
                    || p.starts_with("src/")
                    || p.starts_with("examples/")
                    || p == "scripts/binstall/engine-pins.json"
            })
    }
    fn build(&self, runner: &str, target: &str) -> bool {
        self.passed(&format!("build ({runner}, {target})"))
            && self.changes.iter().all(|p| {
                docs(p)
                    || matches!(
                        p.as_str(),
                        "scripts/distribution/test-windows-grants.rs"
                            | "scripts/distribution/test-windows-accounts.ps1"
                            | "scripts/distribution/check-directory-locks.rs"
                    )
            })
    }
}

fn docs(path: &str) -> bool {
    path.starts_with("docs/") || path.starts_with("prs/") || path == "README.md"
}

fn main() {
    let prior = previous().unwrap_or_default();
    let windows = ["windows-2025", "windows-11-arm"]
        .into_iter()
        .filter(|r| !prior.grants(r))
        .map(|r| format!(r#""{r}""#))
        .collect::<Vec<_>>();
    let builds = TARGETS
        .into_iter()
        .filter(|(r, t)| !prior.build(r, t))
        .map(|(r, t)| format!(r#"{{"runner":"{r}","target":"{t}"}}"#))
        .collect::<Vec<_>>();
    println!("windows=[{}]", windows.join(","));
    println!("builds=[{}]", builds.join(","));
    println!(
        "ingress_run={}",
        if prior.ingress() {
            prior.run.to_string()
        } else {
            String::new()
        }
    );
    if prior.run != 0 {
        eprintln!(
            "Compared run {}. Reusing {} Windows checks and {} package checks. Ingress reused: {}",
            prior.run,
            2 - windows.len(),
            6 - builds.len(),
            prior.ingress()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rerun_only_failed_or_affected_jobs() {
        let mut p = Previous {
            run: 7,
            passed: vec![
                "linux-ingress".into(),
                "windows-grants (windows-2025)".into(),
                "build (macos-15, aarch64-apple-darwin)".into(),
            ],
            ingress_available: true,
            changes: vec!["docs/notes.md".into()],
        };
        assert!(
            p.ingress() && p.grants("windows-2025") && p.build("macos-15", "aarch64-apple-darwin")
        );
        assert!(!p.grants("windows-11-arm") && !p.build("windows-2025", "x86_64-pc-windows-msvc"));
        p.changes.push("src/main.rs".into());
        assert!(p.ingress() && !p.build("macos-15", "aarch64-apple-darwin"));
        p.ingress_available = false;
        assert!(!p.ingress());
        p.ingress_available = true;
        p.changes.push(".github/workflows/publish-main.yml".into());
        assert!(!p.ingress() && !p.grants("windows-2025"));
    }
}
