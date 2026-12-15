# PR-RD-3: Canonical JSON application contract and compositional compiler

**Status:** Proposed implementation brief. **Dependencies:** RD-1, RD-2.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

crates/compiler/src/build.rs, crates/contracts, registry, WIT, application-authoring docs.

## Implementation

Reuse current schema, lowering registry, WAC and canonical export. Define versioned application envelope for named capabilities, exports, inputs/outputs, flow links, agent instructions and tools, record schemas/queries/commands, RAG config, human tasks, UI resources, actions, tests and declared dependencies. Keep configuration references separate from mutable data/secrets. Support modular includes resolved deterministically with safe paths, validation and migration diagnostics. Use actual supported JSON-render spec schema for signed UI resources and validate references, not an alternate UI language. Test extension registration without kernel/compiler kind branching; use prebuilt components, no Rust recompilation for JSON edits. Review existing definition/component limits (including 64 KiB) and solve with bounded scalable composition, not blanket limits. Implement a thin real vertical slice of flow -> record -> UI output.

## Mandatory acceptance

JSON changes produce signed WASM with canonical export matching resolved definitions; reproducible bytes where inputs/signing policy identical; verify lock and tamper failures. Same native host digest before/after new capability or UI change. Invalid schema, unresolved action, unapproved component, dependency cycle, excessive definition and forbidden path fail early. Existing supported definitions migrate or report precise incompatibility.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
