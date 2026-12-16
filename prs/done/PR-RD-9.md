# PR-RD-9: Beautiful universal embeddable webchat and React SDK

**Status:** Accepted locally on 16 December 2026. **Dependencies:** RD-7, RD-8.

See the [local qualification evidence](../../docs/evidence/PR-RD-9.md).

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

sdk/packages/react, client, SDK starter, demo website assets, DESIGN.md.

## Implementation

Build one polished reusable chat/workspace shell with conversation history, composer, file attachment, streaming, rich nested JSON-render messages, contextual actions, citations, active tasks, background status, reconnect, accessible error and retry. Embed via React component and generic web embed with safe token callback/host integration; no secrets in markup. Provide full-page and compact widget modes, mobile responsive, light/dark/custom brand tokens, no app-specific routing. A generic workspace tab/sidebar may show backend-defined inbox/dashboard views, not a hard-coded website per domain. Preserve native editor affordances and safe fallback for unsupported document rendering. Keep ordinary page shell separate from business logic. Use visual hierarchy, whitespace, concise microcopy, good chart/table treatment; no raw JSON as main user experience. Test same unchanged JS bundle for multiple apps.

## Mandatory acceptance

One SDK component embedded in unrelated host pages, same asset digest, backend-defined UI and actions, independent role sessions, responsive desktop/mobile, streaming/reconnect/cancel and durable resume. Visual snapshots and manual product/design walkthrough of actual working app, not mockup. Accessibility automated and keyboard checks; no exposed role tokens or CLI commands in end-user flow.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
