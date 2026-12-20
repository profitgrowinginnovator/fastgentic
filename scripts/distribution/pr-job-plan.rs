//! Scope supplemental PR checks to the tested merge diff. Publication always
//! builds fresh artifacts from its own run, even if the PR checked the same tree.
use std::{env, process::Command};

fn changed() -> Option<String> {
    if env::var("GITHUB_EVENT_NAME").ok()? != "pull_request" {
        return None;
    }
    let base = env::var("PR_BASE").ok()?;
    if !matches!(base.len(), 40 | 64) || !base.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    // checkout uses the GitHub merge ref, so unrelated changes already on base
    // disappear. Include both sides of renames and never split on newlines.
    let output = Command::new("git")
        .args([
            "diff",
            "--no-renames",
            "--name-only",
            "-z",
            &base,
            "HEAD",
            "--",
        ])
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.len() > 1_048_576 {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

#[derive(Debug, PartialEq)]
struct Checks {
    windows: bool,
    ingress: bool,
}

fn plan(diff: Option<&str>) -> Checks {
    let full = Checks {
        windows: true,
        ingress: true,
    };
    let Some(paths) = diff.filter(|s| s.ends_with('\0')) else {
        return full;
    };
    let mut checks = Checks {
        windows: false,
        ingress: false,
    };
    for path in paths.split_terminator('\0') {
        if path.is_empty() {
            return full;
        }
        if path.starts_with("docs/")
            || path.starts_with("prs/")
            || matches!(
                path,
                "README.md"
                    | ".github/release-retry"
                    | "scripts/binstall/engine-pins.json"
                    | "scripts/binstall/engine-source"
            )
        {
            continue;
        }
        if matches!(
            path,
            "scripts/distribution/test-windows-accounts.ps1"
                | "scripts/distribution/test-windows-grants.rs"
                | "scripts/distribution/check-directory-locks.rs"
        ) {
            checks.windows = true;
        } else if path.starts_with("crates/kernel/") {
            return full;
        } else if path.starts_with("crates/") || path.starts_with("deployment/") {
            checks.ingress = true;
        } else if !["src/", "sdk/", "examples/", "cli/"]
            .iter()
            .any(|prefix| path.starts_with(prefix))
        {
            return full;
        }
    }
    checks
}

fn main() {
    let checks = plan(changed().as_deref());
    println!("windows={}", checks.windows);
    println!("ingress={}", checks.ingress);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_inputs_and_release_runs_check_both() {
        for diff in [
            None,
            Some(""),
            Some("truncated"),
            Some("Cargo.lock\0"),
            Some(".github/workflows/publish-main.yml\0"),
            Some("crates/kernel/src/filesystem.rs\0"),
            Some("scripts/distribution/pr-job-plan.rs\0"),
            Some("new-input\0"),
        ] {
            assert_eq!(
                plan(diff),
                Checks {
                    windows: true,
                    ingress: true
                }
            );
        }
    }

    #[test]
    fn retry_pr_and_ui_do_not_rebuild_release_dependencies() {
        assert_eq!(
            plan(Some(
                ".github/release-retry\0docs/notes.md\0sdk/a\nfile\0src/main.rs\0"
            )),
            Checks {
                windows: false,
                ingress: false
            }
        );
    }

    #[test]
    fn platform_checks_follow_their_own_inputs() {
        let windows = "scripts/distribution/test-windows-grants.rs\0";
        let linux = "crates/ingress/src/main.rs\0";
        assert_eq!(
            plan(Some(windows)),
            Checks {
                windows: true,
                ingress: false
            }
        );
        assert_eq!(
            plan(Some(linux)),
            Checks {
                windows: false,
                ingress: true
            }
        );
        assert_eq!(
            plan(Some(&format!("{windows}{linux}"))),
            Checks {
                windows: true,
                ingress: true
            }
        );
    }
}
