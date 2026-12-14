# Codex orchestration operating plan

Status: real Codex Chat workers, worktree isolation, hosted CI routing and repair,
and controlled recovery of a claimed draft are verified. See the evidence for
review results and outstanding programme admission controls.

## Current repository and authority

The owner requested the RD-0–16 programme and independent architecture/visual
review. Production deployment, protected landing, publishing, paid services,
production credentials and changes to branch protection remain outside the
current scope. Do not import the former 0.3.1 release authority.

The primary folder has an unborn Git HEAD and unrelated local release changes.
It remains untouched. The engineering checkout is
`/Users/maarten/Documents/GitHub/fastgentic-redesign`, on
`feature/rd0-orchestration`, based on fetched protected main
`4a8bbe4154b85b8ac21db18169b78105c679ed65388bfa4fabf81f9208726ef0`.
It was restored from the verified retained Git bundle and reconciled against
GitHub. Owner policy/brief bytes copied into this branch are recorded in
`docs/orchestration/owner-pack.json`; copying is not RD-1 acceptance.

Protected main currently requires Rust and CLI quality, Security audit and SDK
quality, resolved review threads, current-base checks and CodeQL. Preserve these
rules. The connected GitHub app is read-only; authenticated local `gh` is a
separate identity. Do not assume a connector grants branch-write authority.

## Selected-tool evaluation and installation boundary

The owner explicitly approved the Homebrew installation on 2026-12-14.
The official ARM cask `agent-orchestrator` installed 0.16.0. Homebrew linked
`/opt/homebrew/bin/ao`. `ao version` reported build `cee88fa5a95f`, and
macOS accepted the notarized app. The installed Codex is 0.145.0.

```sh
HOMEBREW_NO_AUTO_UPDATE=1 /opt/homebrew/bin/brew install --cask agent-orchestrator
/opt/homebrew/bin/ao version
```

The initial local worker pilot used the signed, project-local Codex 0.146.0
archive, separate from the installed 0.145.0. The existing account supported
GPT-5.6 Luna with High and Extra High reasoning. Two local workers used Chat
and explicit `auto` permissions. See [observed vendor cases](../evidence/PR-RD-0.md).

Official sources:

- https://docs.orchestrator.inc/installation/
- https://docs.orchestrator.inc/cli/
- https://docs.orchestrator.inc/configuration/
- https://github.com/OrchestratorInc/agent-orchestrator/tree/v0.16.0
- https://github.com/openai/symphony

## Compatibility and security checks before starting any Codex agent

Independent source review found these acceptance issues; validate the installed
build rather than assuming these controls work:

1. AO 0.16.0 Chat requires Codex 0.146.0 or later. The verified local pilot
   pinned 0.146.0 in its private target directory. Its launch environment
   selected the project-local binary through `PATH`.
2. AO's default Codex permission mode maps to bypassed approvals/sandboxing.
   Never accept it. Explicit Chat `auto` maps to on-request approval,
   workspace-write sandbox, and automatic approval review. TUI `auto` does not
   itself establish the sandbox: verify/set it explicitly. Review must remain
   read-only in a separate agent. No bypass flags.
3. Worker effort is `high`; architecture reviewer effort is `xhigh` only if the
   selected model supports it. Preserve the chosen model; do not change it merely
   to match an example. Inspect actual effective session settings.
4. Reviewer rules do not inherit worker rules. Supply the owner constitution,
   workflow, brief and approved scope explicitly to both. Trusted-default-branch
   rules may not yet contain this new pack; qualify delivery before review.
5. AO issue intake alone is not the RD dependency/lease tracker. It does not
   expose the complete required durable DAG. Determine whether existing vendor
   features plus a minimal independently reviewed admission adapter can meet the
   policy. Do not build a new agent runtime or count prompt instructions as a
   proven guard. If core admission cannot be enforced, leave RD-0 blocked.
6. Symphony is not a qualified fallback. Current source supports GitHub Issues,
   but its GitHub adapter currently supplies empty `blocked_by` and some task
   state is in memory. Verify durable dependencies/recovery before selection.
7. Set `DO_NOT_TRACK=1` and `AO_TELEMETRY_REMOTE=off` in the actual daemon
environment before its first launch; verify the effective opt-out. This applies
to orchestrator, worker and reviewer startup. Keep the daemon loopback-only. Never
   enable remote/mobile access, cloud agents or new paid services for this pilot.
8. The CLI's full JSON configuration path can silently ignore unknown fields.
   Validate effective configuration through the strict supported API; do not
   invent effort, tracker or permissions keys. Never expose credential values.
9. AO 0.16.0 accepted a task for an `auto` Chat coordinator but refused native
   worker spawn through its built-in MCP. The tool requires Full Access on the
   calling coordinator. Keep the verified sandbox and treat autonomous worker
   dispatch as blocked. `ao task status` can report `done` for the coordinator
   turn alone. Verify actual session IDs, parent linkage, worker execution
   results, and prerequisite acceptance before treating a queue as advanced.
   See the [coordinator-only pilot](../evidence/PR-RD-0.md#coordinator-only-queue-pilot).

## Backlog and resource policy

`docs/orchestration/backlog.seed.json` is the canonical preflight seed, not a
second running tracker. It records all 17 canonical brief hashes, dependencies,
write scopes, provisional resources and empty ownership/evidence fields.
Once a vendor-backed tracker is qualified, import idempotently, record its actual
IDs, and make that tracker the only mutable scheduling authority. Do not run two
dispatchers. Changed brief hashes invalidate stale acceptance.

RD-1 depends on RD-0 despite its older brief saying no dependencies: the explicit
ORCHESTRATION graph supplies the gate. No redesign task is currently eligible.

Proposed limits awaiting approval/qualification: two implementation workers and
one lightweight independent reviewer; one heavy job; at most four in-flight
implementation tasks; separate worktrees, Cargo targets, private state and ports;
10 GiB disk reserve; 16 GiB physical RAM for full House Buying. Ordinary workers
never inherit privileged release-runner labels or signing/production credentials.
Use three repairs per distinct failure and two bounded transient launch retries.
These limits are not represented as enabled vendor settings yet.

## Required real pilot

Use the cases and observed-result requirements in `prs/PR-RD-0.md` without
shortcuts. A and dependent B plus independent C must run through the selected
vendor. A native Codex subagent or a fabricated response is not that integration.
Require actual dependency/duplicate-owner refusal, isolated source/build/private
state, implementation plus repository test, induced disposable CI repair,
independent exact-head defect review, real shared-renderer screenshot/a11y
rejection and correction, architecture rejection, resource refusal, worker and
orchestrator recovery, bounded failure, injection resistance, approval/head
invalidation, pause/cancel and owner status reporting.

The existing small `fastgentic-contracts` tests provide a real baseline, not a
vendor pilot pass. Use actual pinned JSON-render for a labelled visual fixture;
this does not qualify the future full RD-8 catalogue. Never intentionally break
main or weaken real release checks to demonstrate repair.

## Start, status, pause and recovery

Local lifecycle commands verified on 0.16.0 were `ao serve --json --timeout
20s`, `ao status --json`, `ao doctor --json` and `ao stop --json`. The smoke
test used separate private `AO_DATA_DIR` and `AO_RUN_FILE` paths, a loopback
port, remote telemetry off and issue intake off. The final state was stopped.

The pilot registered separate local and hosted projects with `ao project add`,
then started workers using explicit `ao spawn --mode chat --permission auto`.
For the hosted fixture, `--claim-pr` and `--no-takeover` preserved a single PR
owner. `ao review trigger` ran native Codex review of the exact remote head.
The local CLI session and SQLite event records describe worker and reviewer
results. `ao report --checkpoint` was denied at loopback when invoked from the
worker sandbox. Keep reporting through observed vendor events while evaluating
a scoped grant path. Continuity through sleep, arbitrary crashes and reboot
remains to be tested.

The safe current workflow is manual preflight in the verified engineering
checkout, read-only independent reviews, and no redesign dispatch. Reconcile
GitHub head, local worktree and any old worker before replacing a lease. Pause
must stop new admissions; cancel only task-owned processes and preserve work.
No operation may infer that pending CI or a stopped worker means success.
