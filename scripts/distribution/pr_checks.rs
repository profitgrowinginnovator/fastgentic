//! Shared merge diff and existing supplemental release checks.
use std::io::Read;
use std::process::{Command, Stdio};

pub const LIMIT: usize = 1_048_576;

pub fn changed(base: &str) -> Option<String> {
    if !matches!(base.len(), 40 | 64) || !base.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    // A 40-hex prefix can resolve uniquely in a SHA-256 repository.
    // Require the canonical commit ID, never an abbreviation or tag.
    let canonical = capture(
        Command::new("git").args([
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{base}^{{commit}}"),
        ]),
        128,
    )?;
    if !canonical.trim_end().eq_ignore_ascii_case(base) {
        return None;
    }
    if !Command::new("git")
        .args(["merge-base", "--is-ancestor", base, "HEAD"])
        .status()
        .ok()?
        .success()
    {
        return None;
    }
    // Include both sides of renames. Stop reading oversized diffs.
    capture(
        Command::new("git").args([
            "diff",
            "--no-ext-diff",
            "--no-renames",
            "--ignore-submodules=none",
            "--name-only",
            "-z",
            base,
            "HEAD",
            "--",
        ]),
        LIMIT,
    )
}

pub fn capture(command: &mut Command, limit: usize) -> Option<String> {
    let mut child = command.stdout(Stdio::piped()).spawn().ok()?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()?
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes);
    let status = child.wait().ok()?;
    if !status.success() || read.is_err() || bytes.len() > limit {
        return None;
    }
    String::from_utf8(bytes).ok()
}

#[derive(Debug, PartialEq)]
pub struct Checks {
    pub windows: bool,
    pub ingress: bool,
}

pub fn plan(diff: Option<&str>) -> Checks {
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
