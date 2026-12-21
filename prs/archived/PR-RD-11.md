# PR-RD-11: Single CLI, dev/watch, publish and operate

**Status:** Proposed implementation brief. **Dependencies:** RD-5, RD-6, RD-9.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

root CLI, distribution, release docs, examples/build.mjs, prepare scripts.

## Implementation

Provide coherent native Rust commands (final syntax documented): init, dev, validate, build, test, publish, status, logs, rollback, demo run and export. Dev starts persistent gateway and generic webchat, validates changes, compiles signed local candidate with debounced watch and atomically activates if valid; retain last good version on error. Separate seed/import and model/profile setup from build; named local/cloud config/secret references. Publish reuses registry and approval policy, no ordinary container rebuild. Generic demo manifest resolves resources, seed, participants, model prerequisites and fixtures without hard-coded paths; one command to run with optional generic persona selection, stop/resume/reset with safeguards. Move production orchestration from JS/Python into reusable Rust tooling; preserve CI test scripts only where justified. No surprise paid service or network/download, consent and clear diagnostics.

## Mandatory acceptance

Clean checkout/install user launches app with one documented command, changes JSON, sees new UI/behaviour without rebuilding host/webchat or restarting per role. Invalid edit keeps previous release and readable diagnostic. Test stop/resume/rollback, signed package export, config precedence, secret redaction, offline/local path and approved cloud staging. Compare commands/operator steps and process count to RD-2 baseline.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
