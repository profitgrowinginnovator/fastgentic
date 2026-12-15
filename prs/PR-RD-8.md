# PR-RD-8: First-class Vercel JSON-render catalogue and shared design system

**Status:** In progress. **Dependencies:** RD-7.

See the [local evidence](../docs/evidence/PR-RD-8.md) for the qualified catalogue batch and remaining acceptance gates.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

sdk/packages/react and react-native, existing catalogue.ts, all renderer exports, CATALOGUE.md, DESIGN.md.

## Implementation

Inspect pinned upstream JSON-render APIs, migrate one-off single-node specs and per-component rendering into one supported nested renderer and versioned catalogue. Use upstream primitives and shadcn-compatible styling where supported; extend with reusable business components from CATALOGUE. Centralise schema, props, slots, action contracts, platform parity and fallback. Reuse existing record/table/document/approval/timeline/risk/explorer components after removing domain assumptions. Implement theme tokens, responsive grid, typography, spacing, icons, chart colours, keyboard and mobile interaction; build gallery with fixture specs and real renderer, no example CSS. Include loading/empty/error/permission-denied/long-content variants. Support nested cards with data tables, charts, approvals and signable documents; safe resources and server paging. Make layout deterministic, no arbitrary CSS/HTML/JS. Theme customisation via approved tokens, not application source.

## Mandatory acceptance

Render mixed nested backend JSON on web, patch subtrees without resetting unaffected state. Gallery covers every approved component with screenshots in light/dark and mobile/desktop, accessibility checks and malicious spec rejection. Real action round trips for table, form, task and signing (labelled sandbox if applicable); cross-platform schema tests. Visual design review passes DESIGN.md; no per-demo style files or separate renderer.

## Device qualification

The owner approved running iOS and Android device tests after RD-8 is
finished locally and pushed to GitHub for testing. Shared Native schema
checks remain part of local qualification.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
