# Fastgentic engineering orchestration

OpenAI Symphony is the selected scheduler for RD-0. The repository's
[workflow](../../WORKFLOW.md) sets the GitHub filter, workspace hooks and Codex
policy. The [orchestration policy](../../ORCHESTRATION.md) sets programme
dependencies, quality gates and ownership. The real pilot determines which
controls are qualified. See [RD-0 evidence](../evidence/PR-RD-0.md).

## Pin the development tools

The Apple Silicon macOS pilot uses the upstream Symphony nightly built from
`be10a1b79df723d6d7612b5651c8522704dafb2e`. The executable SHA-256 is
`96cea8e769bd5225c2b5a26abca3dd3368bd769d5c045917f4cc078d1f86dc40`.
The nightly URL rolls forward. Require the release metadata to identify the
pinned commit and verify the executable digest before using it. Use the
verified Codex CLI 0.146.0 App Server and the permitted ChatGPT account.
[Upstream source](https://github.com/openai/symphony/tree/be10a1b79df723d6d7612b5651c8522704dafb2e)
and [CLI release](https://github.com/openai/codex/releases/tag/rust-v0.146.0).

```sh
symphony="$PWD/target/rd0-symphony-tools/symphony-nightly-macos_arm64"
codex_bin="$PWD/target/rd0-codex-0.146.0/package/bin/codex"
shasum -a 256 "$symphony"
"$codex_bin" --version
"$codex_bin" app-server generate-json-schema --out "$PWD/target/rd0-symphony-schema"
```

Use dedicated control and workspace roots, both outside the primary checkout.
The controller owns its workflow, bare mirror, admission binary and state. Use
separate task-local build and temporary directories. Keep provider tokens out of
configuration files, prompts and the worker account's file scope. Use a token
restricted to reading issues in the single GitHub repository and strip ambient
GitHub and production credentials before launch. The built-in `github_api`
tool uses the same read-only token and may make requests from Symphony's host.
The controller should verify that mutation requests are rejected before
qualifying live tracking.

Codex 0.146.0 verified `on-request`, workspace-write and a `workspaceWrite`
turn policy that disables tool networking and excludes shared temp paths.
Symphony's `never` policy enables its automatic approval handler. Independent
reviewers use a separate read-only Codex session. The pilot uses no repository
write token. The controller verifies and commits task-owned diffs after a turn
because Codex also protects Git metadata in the workspace sandbox.

Provide an isolated Codex home with no inherited GitHub plugins or MCP servers.
The command explicitly disables apps, plugins, hooks and worker delegation.
The GitHub CLI used by the controller has a separate identity and cannot be a
worker-side alternative to the bounded tracker tool.

## Admission and durable state

Build the Rust pre-launch check separately from the product workspace.

```sh
CARGO_TARGET_DIR="$PWD/target/rd0-symphony-admission" \
  cargo build --offline --locked --manifest-path scripts/orchestration/admission/Cargo.toml
```

Export `FASTGENTIC_SYMPHONY_ADMISSION` as the absolute path to that binary,
`FASTGENTIC_SYMPHONY_CODEX` as the pinned binary path,
`FASTGENTIC_SYMPHONY_CODEX_HOME` as the isolated Codex home,
`FASTGENTIC_SYMPHONY_WORKSPACES` as the dedicated workspace root, and
`FASTGENTIC_SYMPHONY_CONTROL` as the separate controller-owned directory.
Restrict directory and file writes to the controller. Working directories must
be genuine direct children of the workspace root. Keep it free of symlink aliases.
Use a bare mirror with a verified base and transfer accepted Git objects into it
via the trusted controller. GitHub holds the canonical issues and their native
dependency links. The admission manifest is a trusted local gating snapshot.
See the [registered redesign issues](https://github.com/profitgrowinginnovator/fastgentic/issues?q=is%3Aissue+label%3Afastgentic-redesign).

The controller publishes `control.json` with an atomic rename in that directory.
Its fields are `paused`, the absolute `mirror` and `backlog` paths, `base` at a
full commit, `bindings`, and `accepted`. Each issue binding records an integer
`issue`, the canonical `task`, its `approved_base` and a bounded
`attempt_limit` from one to three. The backlog supplies `tasks`, each with
`id`, `brief`, `brief_sha256` and `dependencies`. Base and briefs must be
present in the verified mirror. When an accepted brief moves to `prs/done/`,
update its backlog path and keep its accepted digest. Start in paused mode
with empty bindings and acceptances.

Only the trusted controller records acceptance after verifying the PR, required
checks, independent review, owner approval and integration against GitHub.
Each acceptance carries the `task`, `brief_sha256`, explicitly empty
`blockers`, identical `checked_head`, `review_head` and
`owner_approved_head`, and an `integrated_commit`. The gate requires the
reviewed head to be reachable from integration and integration from the approved
base. Squash or rebase integration needs a separately qualified provenance rule.
An issue closure, label or final reply supplies none of this authority.

`after_create` verifies admission before cloning from the trusted mirror and
creating `symphony/RD-N`. `before_run` checks admission again, verifies the
existing checkout and branch, then consumes a persistent launch attempt for the
same brief and base. Missing or stale decisions, duplicate mappings, dependency
cycles, wrong heads and exhausted attempts fail closed before Codex starts.
The counter bounds launches. It does not fence running processes or track
distinct repair causes.

## Pilot lifecycle

Run a single local scheduler and use a disposable workflow fixture until the
live GitHub and recovery gates pass. Launch with the exact pinned binary,
isolated logs, and a loopback-only status endpoint if enabled. Symphony's
required startup acknowledgement is a CLI prerequisite. Sandbox and approval
modes are set separately by the workflow.

```sh
"$symphony" --i-understand-that-this-will-be-running-without-the-usual-guardrails \
  --logs-root "$pilot_dir/log" --port "$pilot_port" "$pilot_dir/WORKFLOW.md"
curl --fail --silent "http://127.0.0.1:$pilot_port/api/v1/state"
```

Pause by atomically setting `paused` in controller state and removing the
controller's eligibility labels when live tracking is enabled. This stops
new admissions at the hook. For an active pause, stop the owned scheduler and
verify its task-owned worker processes have exited. Preserve workspaces, logs,
the attempt ledger and Git heads. Keep tracked issues open while making pending
or blocked work ineligible, since Symphony can clean terminal workspaces.

Restart in paused mode. Reconcile actual worker processes, workspaces, claimed
issues, branch heads, PR checks and recorded approvals. Enable only reconciled
tasks. Symphony's in-memory claims, blocked approvals and retry status do not
survive restart. The current gate persists counters and verifies prerequisite
state. A durable execution lease, automated CI/review routing, resource
admission, hosted operations and user-level macOS service recovery require
qualification before live programme dispatch. Do not load a persistent service
while RD-0 remains open.

## Historical pilot

Orchestrator.inc 0.16.0 could run isolated workers and route CI repairs but
refused to launch workers from a sandboxed coordinator. Its independently
verified pilot and local commit `40f91bc` are preserved.
