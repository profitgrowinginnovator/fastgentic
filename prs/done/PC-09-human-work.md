# PC-09 — First-class generic human workers

**Depends on:** PC-03, PC-05, PC-06, PC-07

**Planning status:** Accepted locally on 20 December 2026 at [e502456](../../docs/evidence/PR-PC-09.md#independent-acceptance). Owner approved the interactive desktop and mobile prototype and implementation on 20 December 2026. The owner approved the working design and assigned live home-buying migration and retirement to [PC-17](../done/PC-17-house-buying.md). Local qualification covers the shared platform and two signed workflows.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Generic work items, queues and decisions independent of conveyancing roles.

## Inspect and reuse first

HUMAN_WORK.md, existing human task, assignment/review/signature, webchat and browser worker implementation.

## Implementation scope

- Define JSON work type, required schema, eligibility/role/skill, assignment strategy, claim/reassign, due date, escalation, SLA, attachments, forms, decision choices, approval quorum/separation and continuation event. Support inbox and work history for human users; state machine durable and auditable. Integrate policy and event timers. Review documents via existing shared capabilities and signatures where defined; no domain assumptions.
- Bind decision to exact versioned task/effect/document digest; verify current actor, authorization and required evidence; stale or changed proposal invalidates prior approval. Handle rejection, cancellation, delegate within scope, timeout, overdue escalation and concurrent claims. Never simulate humans as completed in production.

## Acceptance criteria (all applicable mandatory)

- [x] Assign/claim/complete/reject/reassign two unrelated generic work types; role/skills selection, timers, escalation and queue inbox work via JSON.
- [x] Race claims and decisions, stale tasks, wrong actor/tenant, self-approval prohibitions, stale document evidence in the signed workflow, duplicate decision and restart; state, audit and event exactly-once logical outcome verified.
- [x] Home-buying review and discount approval fixtures share engine and UI; approval resumes pinned flow and no action occurs before lawful approval. SLA/queue metrics visible.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

PC-17 will retire conveyancing-specific task/review engine branches and legacy human screens after parity; preserve valid historic signatures and approvals.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-09.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
