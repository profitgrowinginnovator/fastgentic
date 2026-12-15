# PR-RD-5: Generic declarative business capabilities and provider gap closure

**Status:** Accepted locally. **Dependencies:** RD-3, RD-4.

[Acceptance evidence](../../docs/evidence/PR-RD-5.md) records the signed
qualification and remaining capability gaps.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

components/capabilities/{ai,human,records}, providers, examples definitions, HUMAN_WORK.md.

## Implementation

Inspect existing flows, records, agents/RAG, parallel, human tasks and provider contracts. Make standard business behaviours declarative: typed graph, bounded branches/loops/parallel/waits, retries, compensation, record operations with ACLs/transactions and safe migrations, agent model profiles/tools/budgets/structured output, permissioned knowledge with citations and ingestion, assignment, independent approvals, delegation, escalation, document workflow and signed handoffs. Use generic durable events/outbox/inbox and authorised A2A delivery rather than domain relays or SQLite polling. Reuse config/secrets/Rig work and provider references; no passwords or data in app definitions. Documents/signing require exact immutable digest and explicit authenticated intent; mock only labelled test. Add extensions only for genuinely reusable capabilities; prove two domains. Keep LLM outside deterministic authorisation.

## Mandatory acceptance

Two unrelated JSON apps each invoke a composed flow, agent, RAG, records and independent human task where appropriate. Real signed runtime, real model/retrieval when claimed, typed negative cases, stale approvals, concurrency, provider failure, cancellation and crash between effect and receipt. No handwritten example orchestration required. Record capability matrix and blockers rather than fake parity.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
