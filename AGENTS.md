# Codex engineering instructions
Read ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md before editing. This pack supersedes earlier architecture proposals, not existing code or user data. Inventory repository, branches, tests and existing design; preserve working functionality and unrelated changes. Do not delete legacy code or migrate production data without approval. If existing implementation conflicts, write migration ADR and propose incremental replacement.

Implement one milestone at a time. Start with PR-00 and PR-01. Do not scaffold the entire platform with empty interfaces. Each milestone must deliver executable vertical slice, tests and evidence. Use real WASM components; mocks permitted for isolated tests but never substitute for required integration tests. No fabricated results, no silent P2 fallback, no fake document redlining, no placeholder provider advertised as production ready. Report blockers precisely. No production credentials or paid services required for core tests. Do not commit secrets. Do not deploy externally or merge without approval.

Keep native kernel dependency allowlist and digest checks. No capability-specific branches in kernel or generic compiler. Prefer simple Rust, typed errors, bounded async operations, cancellation, structured logs. Avoid unsafe Rust unless justified and reviewed. Pin dependencies after compatibility tests. Run formatting, clippy, tests, security checks and relevant integration suites; record commands, versions, exit status and skipped tests. Maintain ADRs for deviations. Do not introduce additional core abstractions without owner approval.

When a PR milestone is done, move its instruction file from `prs/` to `prs/done/`. Leave blocked or incomplete milestones in `prs/`.

## Release versioning

For each deployment of new functionality, increment the last numeric component of the public CLI version in the root `Cargo.toml`: `0.3.0` → `0.3.1` → `0.3.2`, and so on. Update the matching `Cargo.lock` entry and versioned installation metadata, including `docs/demos/native-cli.Cargo.toml`. The executable version, GitHub tag/assets and published crate version must agree. Commits alone do not create a new release version; never reuse or move an already published version for different functionality.

Publish each new functionality release to crates.io through the required release qualification gates so `cargo binstall fastgentic` discovers it. A GitHub-only preview is not a crates.io release. If a gate or credential blocks Cargo publication, report that precisely and do not claim the new version is available through crates.io. Preserve release gates rather than bypassing them.

Finish the current `0.3.0` deployment before implementing PR-20-add-2, then PR-20-add-3, PR-20-add-4 and PR-20-add-5, one milestone at a time. Subsequent functionality deployments increment the patch version according to this policy.
