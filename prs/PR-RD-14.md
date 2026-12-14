# PR-RD-14: House buying declarative flagship and independent organisations

**Status:** Proposed implementation brief. **Dependencies:** RD-5, RD-9, RD-10, RD-11, RD-13.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

examples/house-buying incl portal, coordinator, legal, knowledge, funding, seller, federation, native conveyancing worker.

## Implementation

Model reusable JSON capabilities and role/resource policies for buyer, seller, buyer/seller conveyancers and estate agent; independent organisations have scoped records, signatures and delegated A2A handoffs. Use a single logical gateway and one universal webchat, role-based synthetic sign-in for demo only, independent browser contexts. Preserve accepted offer, renegotiation, funding/gift, DOCX tracked revisions, permissioned legal RAG, independent review and countersignature, missing evidence enquiries, conflicting dates, fraud hold, exchange authority, completion, keys and simulated registration. Use generic document editor/comparison, signing review, offer table, finance chart, timeline, evidence/citations, approval inbox, notifications. Cross-firm messaging via durable generic events/outbox and A2A, not polling business/execution SQLite. Convert generated definitions/SQL glue to declarative records/migrations; keep true domain SQL only if supported declarative record extension is documented and reusable. Preserve actual inference and explicit synthetic boundaries; no money or real title transfer. Reuse human-work engine and versioned artifact refs. Remove bespoke `portal/app.jsx`, role-specific JSX/CSS, handoff scripts, native domain website, per-role commands/gateway launchers after equivalent tests. Keep browser scenario tests under test tooling, not app runtime.

## Mandatory acceptance

Fresh launch one command, same webchat bundle as network/travel, five independently authenticated perspectives and all listed legal/funding/completion gates. Real signed DOCX review, digest-bound signatures, independent approval, real local inference/RAG where claimed, signed A2A delivery, stale approval invalidation, restart during waiting task, replay and fraud hold. Full transaction not falsely called a short tour. Demonstrate JSON-only adding approval and UI component with v1 waiting and v2 running. Visual review of buyer, conveyancer, seller, estate agent and mobile; no raw token copying, domain JSX/JS runtime or per-role process requirements. Delete redundant paths only after tests.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
