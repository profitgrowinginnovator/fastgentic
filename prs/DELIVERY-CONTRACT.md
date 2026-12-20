# Shared delivery and evidence contract (applies to every PC brief)

## Non-negotiable architecture

- Keep Application, Capability, Execution, Provider, Adapter; no extra framework per domain. Canonical JSON -> validate/lower/resolve/lock -> WAC -> embed definition -> verify -> sign -> activate. Runtime executes the signed WASI P3 component; external model/database or protocol services are infrastructure, not alternative business implementations.
- Preserve host/compiler/renderer digests for changes within the stable ABI; if a genuine new ABI is needed, document it, prove necessity, review separately and test old artifacts. No hidden app IDs, ports, role names, schemas or domain conditions in platform runtime. A reusable extension requires independent second-app evidence.
- Deploy application versions independently of the host, frontend and infrastructure. Immutable application, contract, policy/schema and artifact references as appropriate; current revocation always wins. Keep active old versions and explicit data migrations; no implicit rewriting of history.
- No mandatory Java or Python production process, Python runtime orchestration, broker, vector DB, IdP, cloud account, Kubernetes or external telemetry backend for local dev. Reference profile uses SQLite, local durable events, configured model optional, scoped synthetic dev identities. Optional Rust/Go infrastructure and enterprise services are allowed. Minimise native dependencies in kernel; native adapters isolated and permissioned. Compile P3 where feasible, qualify pinned toolchain and actual signed import/export; do not substitute P2 or claim unsupported targets.
- Never trust model or client data as credentials, policy, principal, current revision or authority. Deny by default; typed and bounded inputs, scoped invocation/delegation, resource quotas, data partitions, positively authorised artifacts and effects; no raw secrets/prompts/private documents in logs, errors or telemetry. Do not reveal protected data to another tenant/actor through search, events, stats, paging, caches, signatures, previews, or diagnostics.
- Human decisions are separately authenticated, revocable when applicable and digest/revision-bound; a caller boolean or agent promise is not an independent signature. Business rules and money are deterministic; an LLM cannot invent values or approve its own action.
- Business events are immutable, typed and source-authenticated; at-least-once delivery is the baseline, use transaction/outbox and durable inbox/dedupe, ordered aggregate revision checking, fencing, and bounded retries only for known-safe operations. Never claim universal exactly-once external effects. Unknown effects stop for reconciliation.
- User-facing UI must be beautiful, responsive, accessible, shared JSON-render catalogue and SDK. No generated arbitrary JS/HTML/CSS, app-specific routing or handoffs. Server authorises every action and data access. Follow DESIGN.md; independent UI review, genuine screens and keyboard/contrast/reflow at 1440,1024,390,320 CSS px, light/dark, accessibility scan (no serious/critical findings), visual regression, error/wait/reconnect/empty states. No mock result represented as live.

## Local batches and hosted checks

Follow the [per-PC approval rule](../AGENTS.md#owner-approval-for-each-pc).
Show a prototype and obtain design approval before frontend implementation.
For other PCs, give a short scope and verification summary and wait for start
approval. Then finish the approved PC end to end, including independent review
and fixes. Ask again only at a required gate or a genuine blocker. Backlog
approval alone cannot start the next PC.

Use one local commit per reviewable change and record the independent reviewer,
exact commit and evidence before counting a prerequisite as accepted. Report a
short outcome for each accepted brief. Move its file to `prs/done/` and update
its graph path and links together. Keep outstanding work open. Submit coherent
groups for hosted checks instead of pushing each edit. Preserve the evidence
for every constituent commit and recheck affected results on the combined tree.

Use [the release retry procedure](https://github.com/profitgrowinginnovator/fastgentic/blob/main/docs/operations/native-engines.md#retrying-a-release-check)
for transient failures on the same commit. Check external effects first.
A code fix requires a new commit. Keep the required PR checks, fresh security
audit and trusted release qualification. Reuse Rust results only when the
workflow verifies the exact tree. Never promote PR binaries into a release.

## Execution and governance

Follow repository AGENTS.md, ORCHESTRATION.md, protected branch/CI/release policy. Start from clean reviewed parent or isolate dirty work (never reset others' changes). Use exact-HEAD evidence and independent reviewers; only trusted controller marks dependency accepted. Group conflicting ownership and lockfile changes serially. New package versions, protected merges/pushes/publishing/production actions/chargeable cloud use require explicit owner authorization and live rules. Do not require Full Access to launch agents. Don't mark blockers as passed. Keep complete historical evidence and old artifacts and users' stores; never alter existing production/demo session data. Migration includes fresh installs, supported prior release compatibility, snapshot/backup, rollback or explicit safe forward migration, waiting executions, state/revision and effects reconciliation; do not copy old private keys into new roles.

## Mandatory evidence for each brief

Create docs/evidence/PR-PC-NN.md (or mapped approved RD path), immutable review/run manifest, and updated ledger. Include:
1. exact base/HEAD, branches, change summary, reuse vs deletion, compatibility/ABI impact and required grants/config.
2. dependency source/package/version/license/audit, lock and signed build inputs; native/P3 build hashes, imports/exports, component counts and resource footprint; actual results vs hypotheses and pinning decisions.
3. exact commands, environment/hardware, exit codes, run artifacts, regressions and skipped/failed scope with owner, reason and concrete exit criteria; do not fabricate CI, release or cloud evidence.
4. Unit, schema/negative, property/replay and integration cases; actual signed app execution, independent observer of durable state/effects, real protocols/models where claimed, crash/restart/resume with no duplicated business writes. Preserve stricter existing gates and test fixtures. Run applicable formatting, strict Clippy, workspace/SDK, dependency/architecture/WIT, security audit, policy, install/bundle and browser tests; report exceptions.
5. Metrics before/after with workload and hardware (p50/p95, counts, memory/size, throughput/error rates, operational steps); model/remote waits separate. Provide UI evidence per DESIGN.md for UI-affecting work. If unmeasurable, say why.
6. Legacy ledger path, classification, parity test, deletion commit, migration/rollback evidence, owner/exit gate for retained paths. No minification or moving dead code into archives to game LOC.
7. Independent reviewer verifies exact HEAD, re-runs targeted tests, checks scope, denial/approval/durability, production vs fixture and residual risks. Record status: accepted, blocked, or partial; only accepted unlocks dependants.
