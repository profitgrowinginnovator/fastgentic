# PR-RD-16: Final JSON-only challenge, cleanup and release

**Status:** Proposed implementation brief. **Dependencies:** RD-12, RD-13, RD-14, RD-15.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

entire repo, active prs, docs, releases, example inventory.

## Implementation

Run all migrated applications using public CLI and generic webchat. While running modify application JSON only: add approval, agent, record field with migration, RAG config, chart, signing step, change workflow, expose new capability. Compile/sign/publish and rollback; no source, SDK, host, container or per-role service changes. Verify old waiting executions pinned, business data intact, access checks across interfaces. Prove portability to unrelated app by reusing catalogue and runtime. Reconcile RD-2 ledger, delete superseded code, scripts, dependencies, build recipes, docs and stale variants after passing parity; retain historical evidence and released artifacts, avoid archive dumping. CI guards examples against new app-specific code (explicit reviewed test/fixture/extensions allowlist) and tracks LOC, dependencies, process counts and visual snapshots. Update README to one-command demo and JSON edit path, document limitations and current platform support. Respect release versioning, protected CI and explicit publish/merge authorisation.

## Mandatory acceptance

All flagship demos pass same unchanged frontend hash and host digest challenge; signed version activation/rollback and old execution recovery; tests for permissions, signing and effect idempotency. Quantified deleted LOC by category and unresolved exceptions with exit criteria; no arbitrary LOC quota that incentivises minification. Final screenshot gallery for every app including mobile/dark/light and design sign-off; no fake data presented as live. Release gates and exact blockers documented, no release claim without actual publication.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
