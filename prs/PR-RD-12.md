# PR-RD-12: Hello, invoice, onboarding and technical fixtures

**Status:** Proposed implementation brief. **Dependencies:** RD-5, RD-9, RD-11.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

examples/hello, invoice, onboarding, toy, infrastructure, embedded SDK starter; locate actual paths via RD-2.

## Implementation

Migrate small examples first as teaching progression: hello minimal deterministic JSON; invoice record/validation and rich UI; AI invoice with model, retrieval, independent approver and task; onboarding with durable multi-step human work. Distinguish caller boolean validation fixture from genuine approval; no boolean presented as human sign-off. Reuse universal chat, form, data table, document/evidence, approval and execution cards. Consolidate invoice-MCP and source/native variants into same app with protocol exposure config. Toy/extension/infrastructure/parallel fixtures remain minimal technical tests or examples, no unnecessary UI. Embedded headless/React/native samples are minimal generic integrations, not independent apps. Remove approval.jsx/html, one-off preparation/build and duplicates after real parity, retaining useful test assertions.

## Mandatory acceptance

Public CLI launches each applicable demo with shared webchat asset; all business definitions JSON, seeded records external. Invoice real rejection/approval/restart and onboarding task/role tests pass. MCP calls same signed app; hello/technical fixtures stay small. Visual baseline for invoice and onboarding (desktop/mobile, dark/light). Exact deletion ledger and regression evidence.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
