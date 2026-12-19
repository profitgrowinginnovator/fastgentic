# PR-RD-7: Canonical conversation, state, streaming and action contract

**Status:** Accepted locally. **Dependencies:** RD-3, RD-4.

See the [local acceptance evidence](../../docs/evidence/PR-RD-7.md) and [execution observation ADR](../../docs/adr/0040-versioned-execution-observation.md).

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

sdk/packages/client/src/index.ts, hooks, AG-UI adapter, contracts.

## Implementation

Define durable conversation/thread and message references using existing execution/record abstractions, not a sixth core subsystem. Establish ordered versioned event envelope for text deltas, UI tree snapshots/patches, authorised state, tool activity (redacted), citations, human tasks, execution status, notifications and action results. Map to actual AG-UI standard events or documented extensions; do not invent standard names. Support reconnect from cursor, dedupe, snapshot resync, cancellation, bounded stream, multi-tab ordering, version pin, action revision and idempotency. Backend selects deterministic views or validates constrained agent proposals against catalogue; UI never grants permissions. Generic action dispatch maps opaque reference to authorised capability input and resource/version; reject arbitrary execution, stale or replayed mutations. Plain structured/text fallback.

## Mandatory acceptance

Real signed app streams text plus nested UI, updates a card after action, reconnects without duplicate effect, pauses for human work, resumes after restart. Fuzz malformed patches/events, oversized data, wrong tenant, unsupported catalogue version, action replay, stale revision, cancellation and missing cursor. SDK preserves compatibility or explicitly migrates; no domain route names in event implementation.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
