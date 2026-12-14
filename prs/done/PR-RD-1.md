# PR-RD-1: Product constitution and architecture alignment

**Status:** Proposed implementation brief. **Dependencies:** None.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, IMPLEMENTATION.md, current prs/.

## Implementation

Adopt the proposed VISION, AGENTS and CATALOGUE documents after reconciling current instructions. Move transient CI/runner/release steps to operations docs without weakening gates. Document five abstractions, one logical gateway, declarative application, signed artifact lifecycle, and separation of data, presentation, infrastructure and code. Add ADR for replacing example-specific production code and prioritise product acceptance over historical briefs. Record approved migration/deletion scope; no unrelated changes. Resolve contradictions with active PR-20/model/config/secrets work.

## Mandatory acceptance

Root and nested AGENTS instructions consistent; no obsolete milestone commands masquerading as permanent policy. Reviewer can identify which business-specific code is forbidden, which extensions are allowed and who authorises exceptions. CI checks root constitution and links. Show no existing security or release gate removed.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
