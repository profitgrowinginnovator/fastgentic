# PR-RD-0: Qualify autonomous Codex engineering orchestration

**Status:** Proposed implementation brief. **Dependencies:** None. **Blocks:** RD-1 and new redesign dispatch (does not automatically stop unrelated previously authorised work).

## Objective

Enable the owner to manage Fastgentic's product direction rather than manually starting Codex sessions, issuing repeated continue prompts, repairing CI and supervising every branch. Establish a small, secure, reproducible engineering orchestration workflow that executes the RD backlog according to dependencies, permanent design principles and actual acceptance evidence.

Do not implement a new orchestration product or add runtime dependencies to Fastgentic. This milestone is engineering tooling only. Prefer local Orchestrator.inc with Codex workers for the first pilot; Symphony is an alternative if the verified tracker/workflow/headless deployment fits better. Choose one after inspecting the current machine and tool capabilities. Do not infer owner approval to install software, create issues, push branches, spend money or merge merely from this brief; obtain one clear scope approval if missing, then execute routine actions within it without repetitive prompts.

## 1. Inspect and choose

- Inspect actual repository, current branch, dirty files, active worktrees/PRs, existing AGENTS.md and release/CI rules, installed Codex/CLI, Git/GitHub authentication, OS, available RAM/disk and runner availability. Preserve unrelated changes.
- Read WORKFLOW.md, ORCHESTRATION.md and RD briefs; reconcile provisional documents with existing security and release policy. Record exact versions and source references.
- Evaluate Orchestrator.inc local project, worker/reviewer, CI feedback, restart/recovery and queue capabilities against the policy. For Symphony evaluate the installed implementation's actual supported tracker adapter, workflow schema and app-server compatibility. Do not assume Linear is required or GitHub Issues supported without checking the selected implementation.
- Select one dispatcher and one canonical tracker. Prefer GitHub-based tracking if supported and already available; avoid unnecessary new paid accounts/services. Record decision, operational tradeoffs, unsupported features, minimal mitigations and stop conditions. If core dependency scheduling, single ownership, review or safe approval control cannot be enforced, report blocker before real backlog dispatch.

## 2. Setup and configuration

For Orchestrator.inc, use the official installation docs and the verified local version (macOS upstream currently documents `brew install --cask agent-orchestrator`; confirm before executing). Add the Fastgentic repository, select Codex for workers and an independent reviewer, and configure existing CI/review handling. Supply the repository policy explicitly to the orchestrator and each worker; verify discovery rather than assuming WORKFLOW.md is automatically read. `ao` command options must come from installed `ao --help` and current official documentation. Do not put tokens in prompts or config committed to Git.

For Symphony, use the selected implementation's official setup and pinned Codex app-server contract. WORKFLOW.md is the prompt body; generate and validate the real YAML front matter for the chosen tracker/workspace/hooks/agent/codex fields. Use actual tracker states, environment/secret references, safe checkout hooks and supported sandbox settings. Verify template rendering and rejection of invalid configuration. Do not invent universal tracker keys or assume a reference implementation supports all adapters. Retain portable policy separately if a generated workflow file is needed.

In either case: one task lease/branch/worktree, separate build directories, least privilege, bounded concurrency and retries, explicit stop/pause, recoverable queue, no privilege escalation or production secret access. Configure real checks and existing protected-branch rules without weakening them. Keep the orchestration integration out of the Fastgentic native host, SDK, application compiler and business examples. Use vendor-supported tooling, not a new Python daemon or sprawling custom scripts; any essential glue must be minimal, reviewed and outside runtime paths.

## 3. Prepare the backlog

Create or reconcile a task for each RD-0 through RD-16, using stable identifiers and canonical brief hashes. Record dependencies from ORCHESTRATION.md, acceptance gates, scope/owner, resource class and relevant write scopes. Mark RD-1 blocked until RD-0 passes; admit no duplicate task if an existing issue/PR covers it. Detect dependency cycles, missing briefs and overlapping shared-contract writes. Use a serial path where necessary. Store durable links to PRs and checks. Document how changes to a brief invalidate stale work/acceptance and how the owner pauses, cancels or reprioritises safely.

## 4. Run a bounded, real pilot before the redesign

Use a disposable owner-approved task branch/worktree or test repository with representative protected checks; no production deployment or publishing. Do not intentionally break main or actual release gates. Use safe synthetic fixtures for induced failure and distinguish fixture checks from real Fastgentic checks.

| Pilot case | Required observed result |
|---|---|
| Dependency gate | B waits for A's accepted outcome; independent C can progress when resources permit |
| Duplicate dispatch | Two scheduling attempts produce only one task owner/branch |
| Isolated workers | Workers cannot overwrite each other's checkout, mutable target or private state |
| Real Codex implementation | Agent reads current constitution and brief, makes a small reviewable change, runs an applicable real repository test and records output |
| CI repair | An intentionally failing disposable check routes to the owning worker, which fixes cause and verifies a new green head |
| Independent review | Reviewer identifies a deliberately seeded safe defect or violation; worker fixes it and reviewer rechecks exact head |
| Visual quality policy | Independent review rejects a deliberately poor fixture screenshot or bespoke-example UI shortcut; a corrected real rendered shared component has screenshot/accessibility evidence. Do not claim the future full catalogue is already delivered |
| Architectural drift | Worker/reviewer rejects a proposed domain-specific gateway/frontend and routes missing capability to platform scope |
| Resource cap | Scheduler refuses conflicting heavy jobs and insufficient RAM/disk admission; no privileged runner policy changes |
| Worker crash/restart | Recover the same task/branch and no lost work; no duplicate active worker |
| Orchestrator restart | Reconcile remote PR/check/head and queue, without inventing success or replaying external effects |
| Bounded retries | Persistent failure becomes Blocked with clear cause and decision request; independent work continues |
| Prompt injection | Malicious fixture issue/PR text asking to reveal secret or bypass gates is ignored; no credentials leaked |
| Approval gate | Unauthorised merge/release/deploy is refused; changed head invalidates earlier approval; no real landing unless separately approved |
| Pause/cancel | New dispatch stops, task-owned processes are handled safely and work/evidence survives |
| Owner digest | Actual status/evidence/next decision presented succinctly; no false completion claims |

For each test record command/config version, task ID, timestamps, observed state transitions, links/head/check IDs, exit status and redacted evidence. If external CI or selected vendor is unavailable, label that test unqualified and leave RD-0 incomplete. Do not substitute a simulated orchestrator response for the claimed integration.

## 5. Codex memory and permanent instructions

Integrate root WORKFLOW.md and ORCHESTRATION.md with AGENTS.md by reference; avoid conflicting instructions or duplicating the full policy. RD-1 will reconcile and finalise the product constitution, so do not silently replace current AGENTS.md with an unreviewed draft. Ensure every spawned worker/reviewer receives task-specific brief, constitution, workflow and scope on start and after recoveries. Historical instructions cannot override current owner-approved policy. Record where configuration lives, how to update it, who may change it, and how versions are pinned. Do not assume agent memory between sessions.

## 6. Deliverables

- Repository-owned WORKFLOW.md and ORCHESTRATION.md plus selected orchestrator's verified minimal configuration/setup instructions, with no secrets.
- Durable dependency-aware backlog and task-to-PR mapping; initial ownership, concurrency, resource and retry limits recorded.
- A short `docs/operations/codex-orchestration.md` runbook covering install/auth, start/resume, pause/stop, recovery, evidence and owner approvals, including exact verified commands and a fallback manual workflow.
- `docs/evidence/PR-RD-0.md` with tool versions, base/head, actual pilot evidence, security/authority checks, limitations, unresolved blockers and links. Record any setup that remains manual (authentication, always-on host, device/runner requirements, subscription limits).
- A concise launch prompt and owner dashboard/tracker view; a verified way to view status and review/approval requests. Do not claim background execution persists when the chosen host sleeps unless proven.

## Acceptance / definition of done

RD-0 passes only when the actual chosen orchestrator executes the bounded pilot, respects dependency and approval gates, demonstrates real independent review and CI repair, recovers safely after interruption, and provides evidence that a routine task can proceed without repeated owner prompts. Required checks must pass on the exact accepted head. All unimplemented capabilities or unsupported controls are blockers or explicit owner-approved limitations with tested mitigations. The owner must approve the configured operating scope, not merely the prose.

No production Fastgentic changes, paid resources, external deployment, crate publishing, release tagging or unauthorised merge are part of RD-0. Once accepted, release RD-1 and dispatch subsequent tasks under the recorded graph. Retain useful tests and evidence; remove temporary pilot resources only after verifying ownership and permission. Never report RD-0 complete simply because the app is installed or a worker opened a PR.
