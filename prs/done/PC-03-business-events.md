# PC-03 — Durable business events and event-driven subscriptions

**Depends on:** PC-01, PC-02

**Planning status:** Accepted locally on 20 December 2026. [Local evidence](../../docs/evidence/PR-PC-03.md) at `5d198c2b1fe212f14e728dd6556378c07cfb323f2d1f014a6801307c6d8e713e`. Hosted release checks remain separate.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

A business event initiates or resumes a declarative process; infrastructure job queues are not the business event model.

## Inspect and reuse first

Existing JetStream client, execution retries, schedule/timers, SoR transaction boundary, WIT event capability; CloudEvents 1.0, async-nats qualification.

## Implementation scope

- Define versioned CloudEvents-compatible envelopes with event ID, source/type/subject, tenant, schema version, time, correlation and causation; private metadata is validated at host boundary. JSON declares emitters, typed subscriptions, filters, consuming workflow, retry policies, ordering key, dead-letter and schema mapping.
- Use transactional outbox/inbox and persistent local SQLite profile. Provide optional NATS JetStream transport with scoped subject/account configuration, durable consumers, ack/retry and dead-letter handling. At-least-once transport plus idempotent processing/effect receipts; no blanket exactly-once claims. Commit durable disposition before ack; backpressure, replay checkpoints and poison isolation.
- Provide internal event emission after committed business transactions, webhook adapter via existing verified integration, timer events and admin inspection/replay with audit; respect execution digest, subscriber/policy version, and migration compatibility. Do not expose unrestricted raw subjects to app logic.

## Acceptance criteria (all applicable mandatory)

- [x] Real local and disposable JetStream tests: business event creates execution, updates SoR, triggers human task and subsequent event; identical semantics via both profiles.
- [x] Crash before/after outbox send, receipt, processing and ack; redelivery does not duplicate irreversible effect or record change. Event ordering documented and tested per configured key, nonordered concurrency benchmarked.
- [x] Invalid schema/version, malformed envelope, unauthorized tenant, duplicate and poison events fail closed; DLQ inspection/replay requires policy authorization and is audited.
- [x] Demonstrate changed subscription in JSON with new signed digest while already admitted work remains pinned, and measure throughput/queue lag/recovery.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Migrate bounded existing JetStream client only if upstream meets required constraints; retain no second active business event API. Internal execution queues may remain as distinct implementation details.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-03.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
