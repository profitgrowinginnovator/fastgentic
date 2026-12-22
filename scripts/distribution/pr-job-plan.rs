//! Scope supplemental PR checks to the tested merge diff. Publication always
//! builds fresh artifacts from its own run, even if the PR checked the same tree.
#[path = "pr_checks.rs"]
mod checks;

fn main() {
    let base = (std::env::var("GITHUB_EVENT_NAME").as_deref() == Ok("pull_request"))
        .then(|| std::env::var("PR_BASE").ok())
        .flatten();
    let diff = base.as_deref().and_then(checks::changed);
    let checks = checks::plan(diff.as_deref());
    println!("windows={}", checks.windows);
    println!("ingress={}", checks.ingress);
}
