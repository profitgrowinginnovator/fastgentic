# PC-07 — Declarative SoR schema, capabilities and migrations

**Depends on:** PC-03, PC-05, PC-06

**Planning status:** The [reusable platform](../../docs/evidence/PR-PC-07.md) passed local
independent review on 20 December 2026 at `309963b`. Full acceptance
remains open for the [legacy SQL inventory](../../docs/evidence/pc07/legacy.tsv).
Existing house-sale policy, partial uniqueness and audit triggers must
survive conversion. No legacy scope transfer has been approved.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Make system-of-record functionality generated from typed definitions and transactional capabilities.

## Inspect and reuse first

Existing signed records/SQL templates, SQLite/PostgreSQL adapters, SoR schema and migration history; known preinstalled SQL limitation.

## Implementation scope

- Generate versioned schema, CRUD, list/search/filter/sort/pagination, relation constraints, unique keys, indexes, typed projections and transaction capability contracts from JSON. Implement controlled SQL generation/migration planning with bind parameters; reviewed custom SQL allowed only explicit exception. Support compatible additive rollout, migration dry-run, versioned data and documented safe breaking migrations.
- Provide optimistic concurrency, transaction constraints, idempotency, atomic outbox emission, references and policy enforcement. Support SQLite local and PostgreSQL optional profile; parity for declared portable subset. Define records lifecycle, immutable finalized versions and configurable invariants with flow/rule engine. Ensure old execution pins resolve compatible contracts and preserve data across deploy/rollback.
- Provide generic aggregate/reporting primitives, deterministic monetary fields, scoped queries and data import/export with validation; no example SQL in native host.

## Acceptance criteria (all applicable mandatory)

- [x] New entity, list/get/filter, typed mutation, relation, projection and transactional operation implemented using JSON only; generic indexed generated SQL and explicit schema version verified on SQLite and PostgreSQL.
- [x] Concurrent update, uniqueness, capacity-like reservation, idempotent retries, atomic outbox and failed multi-record transaction tests; no cross-tenant read/write.
- [x] Dry-run compatible add/rename/data migration, rejection of destructive migration without approval, interrupted migration resume and documented rollback. Existing waiting digests complete against supported schema.
- [x] Use seeded data volumes to report query latency and plan, no hand-coded host/domain routes or per-example installer needed.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [ ] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Inventory and migrate every preinstalled example-specific SQL statement and schema driver; preserve existing data and only delete superseded runtime paths after migration evidence.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-07.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
