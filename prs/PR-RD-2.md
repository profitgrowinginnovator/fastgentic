# PR-RD-2: Inventory, simplification baseline and migration map

**Status:** Proposed implementation brief. **Dependencies:** RD-1.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

Entire tree, examples/, sdk/, components/, crates/, src/, scripts/, workflows, docs/demos/status.md.

## Implementation

Enumerate every tracked example, scenario, source file, launch path, runtime service, build tool, native executable, SDK component and dependency with LOC by language and purpose. Categorise keep, genericise, replace with JSON, test-only, delete after parity, or justified exception. Identify actual code paths in prepared native and source demos, duplicate runners, direct database reads, hard-coded identifiers, protocol-specific business routing, per-role processes, hidden fixture assumptions, nested AGENTS and orphan assets. Map functionality and tests to target generic components; capture reference screenshots and test evidence, not just successful builds. Establish current latency, cold start, process count, memory, source LOC, artifact size and operator steps where reproducible. Produce machine-readable inventory and migration ledger, including exceptions and owner/exit condition.

## Mandatory acceptance

Every tracked example path classified with evidence and planned replacement; no undocumented example variants. Baseline counts reproduce via a generic Rust inventory tool or simple repository tooling. Each deletion has parity/security/recovery tests mapped. Report unmeasurable baseline values explicitly. No source deletion until replacement proven.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
