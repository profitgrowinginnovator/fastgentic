# PC-05 — Cedar policy and delegated capability authorization

**Depends on:** PC-04, PC-02

**Planning status:** Accepted locally on 20 December 2026. [Local evidence](../../docs/evidence/PR-PC-05.md) at `5cbb1b5e2893ae5fb07097fd6242fdcf8d5283e36756f97fc5c7dc2cdefcb401`. Hosted release checks remain separate.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Centralize business-level permission decisions across flows, tools, events, records and humans.

## Inspect and reuse first

Existing capability allowlists, tool scope, review policy and tenant checks; qualify Cedar engine and schema; Rauthy normalized principal.

## Implementation scope

- Define a typed principal/action/resource/context model with tenant, app digest, delegated actor, resource owner, data class and human approval. Keep tenant isolation and capability ceilings enforced independently of policy. Use Cedar as preferred engine when qualified, with versioned policy/schema, simulation/test and signed activation; validate and deny on missing/invalid policy or entity.
- Authorize admission, every privileged tool/effect, event subscription/emit/replay, record read/write, retrieval, human assignment/claim/decision, audit/export and deployment. Apply row/resource constraints before data reaches models. Bind approval to exact proposed effect and policy/context, re-evaluate at execution/resume. Provide scoped service credentials and least privilege, no ambient identity or agent escalation.
- Ensure policy evaluation results carry reason/policy version in audit, with safe error redaction. Immutable execution semantics versus emergency revocation: preserve definition pin but apply current revocation/authorization boundaries.

## Acceptance criteria (all applicable mandatory)

- [x] Policy matrix positive/negative for separate tenants, human roles, service and agent delegated identities; include resource owner, approver separation and stale policy/approval.
- [x] Every privileged surface has enforcement tests at gateway and actual effect boundary, not merely UI hiding. Direct tool invocation and retry/resume cannot bypass policy.
- [x] Policy changed via JSON without rebuild; deny by default, invalid policy activation rejected, rollback evidence and audit reasons present. Performance measured for scoped authorization.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Consolidate domain-specific approval checks in generic policy/capability rules; preserve hard isolation checks and mandatory human decision semantics.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-05.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
