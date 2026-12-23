# PR-RD-6: Signed application registry, activation and rollback

**Status:** Accepted locally. **Dependencies:** RD-3, RD-4.

Live Cloud Run registry and application-data migration qualification are tracked in [RD-15](../archived/PR-RD-15.md). See the [local acceptance evidence](../../docs/evidence/PR-RD-6.md).

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

CLI deploy/package/site, release-installer, host registry, GCP deployment docs.

## Implementation

Separate infrastructure releases from application releases. Implement a verified content-addressed application registry, versioned release metadata, tenant/environment activation and policy-driven approval. Publish candidate, verify trust/revocation, permissions, compatible ABI, schema migrations and resource limits; test then atomically activate. Host and frontend stay unchanged for compatible app updates; persistent and scale-to-zero instances discover the same active version. Pin old executions to exact artifact/provider compatibility and retain old UI specs/actions for those executions. Drain or explicit tested migration; rollback must not silently undo business data or irreversible effects. Audit activation and registry access; retain artifacts by policy. Local filesystem and production backend provider implementations under same contracts.

## Mandatory acceptance

Publish v2 JSON-only while v1 waits for human decision, then resume v1 and start v2 on the unchanged host/frontend. Verify artifact tampering, unauthorised publish, revoked signer, invalid migration, concurrent activation, restart, rollback and schema compatibility. Record activation duration and host/frontend/container digest equality. No new container build for ordinary compatible publication.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
