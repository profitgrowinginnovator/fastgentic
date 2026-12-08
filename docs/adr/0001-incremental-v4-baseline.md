# ADR 0001: Preserve the baseline; isolate the feasibility spike

Status: accepted for PR-00 by owner (2026-12-06).

The supplied v4 pack is the implementation target. Inventory found an unborn
`master`, no remotes, no tracked files and no earlier implementation beyond
`src/main.rs` printing Hello, world!. All initial files are user-owned untracked
work. There is no legacy runtime or production data to replace.

Preserve the root binary and package. Put PR-01 in the separate Cargo workspace
`spikes/p3`; do not introduce the proposed platform directory tree, registries,
providers or kernel until their milestone. The five core abstractions remain
unchanged. The probe's echo interface is a test contract, not a platform ABI.

Migration is additive: PR-00 inventory -> PR-01 native component async feasibility
-> review -> PR-02 minimal kernel/contracts -> PR-03 compiler/registry -> the
remaining sequence in IMPLEMENTATION.md. Signed loading, digest/dependency
allowlists and denied access tests belong in PR-02, before extension execution.
No host exists whose digest can yet prove the extension invariant.

Rollback: remove only files added for these milestones, retaining the original
pack and root program. No deployment, data migration, commit or merge is needed.
The explicit user instruction authorizes both PR-00 and PR-01 in this session;
review is required before later milestones. This supersedes the per-PR template's
intermediate stop for this pair only.
