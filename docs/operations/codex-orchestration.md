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
separate task-local build and temporary directories. Keep GitHub and production
credentials out of the service and worker environments.

The public Fastgentic tracker uses the loopback HTTPS helper at
`scripts/orchestration/public-tracker.mjs`. It reads one credential-free
snapshot of the 17 registered GitHub issues at most every two minutes, serves
only scoped list and detail GETs, and rejects mutations locally. The snapshot
expires even when an upstream refresh fails. A local control pause applied
through `publish` takes effect independently of the tracker cache. The stock
Symphony GitHub adapter requires a token-shaped configuration field, so set
`FASTGENTIC_SYMPHONY_TRACKER_PLACEHOLDER` to `public-loopback` for this HTTPS
endpoint.

Run the helper on 127.0.0.1 with a local certificate for that address. Configure
only the Symphony process to trust the issuer using Erlang's
`public_key.cacerts_path`. Keep the key outside the repository.

```sh
node scripts/orchestration/public-tracker.mjs docs/orchestration/backlog.seed.json \
  "$tracker_cert" "$tracker_key" 43189
```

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

Build the Rust admission wrapper separately from the product workspace.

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

Publish controller state using the same lock that protects App Server spawn.

```sh
"$FASTGENTIC_SYMPHONY_ADMISSION" publish "$controller_snapshot"
```

The state records `paused`, absolute `mirror` and `backlog` paths, the
`backlog_sha256`, a full commit `base`, `resources`, `bindings` and
`accepted`. The resource fields are `max_workers` (one or two),
`min_cpu_threads`, `min_ram_bytes` and `min_free_disk_bytes`. The pilot uses
two workers, at least two available CPU threads, 16 GiB of physical RAM and
10 GiB of free workspace disk. These are host admission thresholds.

Each binding records an integer `issue`, canonical `task`, `approved_base`,
`attempt_limit` from one to three, `heavy`, and the worker's declared
repository-relative `write_scopes`. The backlog supplies `id`, `brief`,
`brief_sha256`, `dependencies` and `resource_class` for each task. A task
classified as `browser-or-heavy-build` reserves the single heavy slot.
Base and briefs must be present in the verified mirror. When an accepted
brief moves to `prs/done/`, update its backlog path and keep its accepted
digest. Start in paused mode with empty bindings and acceptances.

Only the trusted controller records acceptance after verifying the PR, required
checks, independent review, owner approval and integration against GitHub.
Each acceptance carries the `task`, `brief_sha256`, explicitly empty
`blockers`, identical `checked_head`, `review_head` and
`owner_approved_head`, and an `integrated_commit`. The gate requires the
reviewed head to be reachable from integration and integration from the approved
base. Squash or rebase integration needs a separately qualified provenance rule.
An issue closure, label or final reply supplies none of this authority.

`after_create` verifies admission before cloning from the trusted mirror and
creating `symphony/RD-N`. Symphony starts the Rust `serve` wrapper as the
Codex command. It checks the workspace, branch, exact brief and current control
snapshot, consumes a persistent launch attempt, and records a per-task lease
before starting Codex in the wrapper's process group. The wrapper clears
ambient credentials before spawning the pinned App Server. A duplicate issue,
task or workspace, overlapping declared scopes, another heavy worker, or a
host below the resource thresholds prevents launch. The controller must still
enforce the declared scopes when it accepts a patch.

Treat `clean_exit` as process state. After a clean App Server exit and the
departure of its group, the next admission can release the reservation.
Keep an abnormal lease until reconciliation. Codex can start tool commands
in separate process groups on macOS. A cleared App Server group does not
establish that the entire task has stopped.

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

Pause by publishing `paused: true` and removing the controller's eligibility
labels when live tracking is enabled. This stops new App Server launches.
For an active pause, stop the owned scheduler and independently verify its
App Servers and detached task processes have exited. Preserve workspaces,
logs, leases, the attempt ledger and Git heads. Keep blocked issues open
because Symphony can clean terminal workspaces.

Restart in paused mode. Reconcile the lease, detached task processes,
workspace, claimed issue, branch head, PR checks and recorded approvals.
Only after confirming the entire task has drained, clear the interrupted
reservation using the controller's `reconcile` command. It verifies the
published pause and the recorded App Server group's departure.

```sh
"$FASTGENTIC_SYMPHONY_ADMISSION" reconcile RD-0
```

Enable only reconciled tasks. Symphony's in-memory state remains separate
from the lease and attempt ledger. On 14 December the owner approved the
verified controller reconciliation path for RD-1 on macOS. Keep interrupted
leases reserved while the controller verifies detached task processes.
An ordinary completed run continues through the existing scheduler flow.

## Historical pilot

Orchestrator.inc 0.16.0 could run isolated workers and route CI repairs but
refused to launch workers from a sandboxed coordinator. Its independently
verified pilot and local commit `40f91bc` are preserved.
