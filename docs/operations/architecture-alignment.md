# Architecture-alignment operating record

This record contains the changeable operational side of the RD-1 constitution.
See the [constitution](../../AGENTS.md), [architecture](../../ARCHITECTURE.md),
[contracts](../../CONTRACTS.md) and [implementation roadmap](../../IMPLEMENTATION.md)
for the permanent rules.

## RD-1 checks

Run from the trusted checkout with build output and temporary files contained in
the checkout. The exact base/head and tool versions belong in the task handoff.

```sh
git status --short --branch
git diff --check
node scripts/orchestration/check-constitution.mjs
git diff -- AGENTS.md VISION.md ARCHITECTURE.md CONTRACTS.md HUMAN_WORK.md CATALOGUE.md DESIGN.md SECURITY.md IMPLEMENTATION.md
cargo fmt --all --check
```

The Quality and security workflow runs the constitution check on pull requests.
The check covers required root documents and constitution links, local Markdown
link destinations and section links, and the root reference in any tracked
nested constitution. Independent review verifies that instructions agree in
meaning and that exceptions preserve owner authority.

For a code-bearing follow-up, also run the applicable locked Rust tests, Clippy,
native-boundary, signed-guest, SDK, security and release checks from
`CONTRIBUTING.md` and the active milestone brief. Do not claim a skipped check
passed. Use the repository's pinned assets and, for Rust tests, set
`TMPDIR="$PWD/target/tmp"` and `CARGO_TARGET_DIR="$PWD/target"`.

## Evidence and authority

Checks are evidence for the exact Git head only. A new head invalidates earlier
checks and review. The implementer cannot accept its own change; an independent
reviewer must inspect architecture, security, compatibility, simplicity and
product quality. Protected merge, release publication, deployment and secret
access remain separate owner-authorized operations.

See the [orchestration runbook](codex-orchestration.md) for scheduler and runner
commands, resource limits and trust boundaries.
