# RD-6 local qualification

The [RD-6 brief](../../prs/done/PR-RD-6.md) covers application publication
independently of infrastructure deployment. The
[activation decision](../adr/0039-operator-approved-application-activation.md)
records which authority can stage and approve a release.

## Local signed activation

The compiler built two versions of the same fixture from JSON using the
qualified WASI P3 registry. The fixture changed one post-approval result and the
label of its existing shared catalogue component. One resident SDK gateway
started v1 and left it waiting. It admitted v2 without a host or frontend
rebuild, started fresh v2 work, and kept the waiting execution bound to v1.
An independent reviewer submitted the v1 approval from Chromium after the
activation. A subsequent host restart resumed that v1 execution and ran its
v1 sibling child. New executions continued selecting v2 through restart, then
selected v1 after an explicit forward revision of the approval index.

The approval command rejected tampered WASM, a revoked release signer, a
valid signature with expanded grants, and an index requesting an unsupported
execution-store schema. Concurrent approvals on the same expected revision
produced one winner. An authenticated reviewer with only delivery rights could
not fetch the owner's presentation. The approved rollback kept both releases
and did not change execution or business state.

Four Chromium captures covered desktop and mobile in light and dark. The
browser used the existing shared React SDK and keyboard-delivered the old
approval. Both titles came from the recorded signed releases. The same
frontend bundle was served before and after activation. No product component
or stylesheet changed. The synthetic browser shell exists only for
qualification.

## Linux ingress

The Linux amd64 musl gateway ran in local Docker against PostgreSQL 16 over
TLS and SCRAM. Its signed application baseline came from the verified image
inventory. The same container image consumed new approvals on an external
read-only registry mount. v2 completed while v1 waited, and v1 completed with
its original signed child after a full container restart against the retained
PostgreSQL data. Rollback selected v1 for new work. The final rerun also checked that the container mount was read-only and the
Linux gateway returned the distinct execution-pinned presentations. The
unchanged image was
`sha256:90d1974d18ee56875398e8c0482c6fcacb5085ce9d994a9ce832b14cd3ec1224`,
with ingress binary SHA-256
`d9c0fca25e1f8a4227a05a36b682dee240aa3a350d96c9095404f8f6ab90b304`.

The Cloud Run plan uses the same mount contract with a private read-only
Cloud Storage volume. No cloud resources were created or modified during
local qualification.

## Scope and retained complexity

GPU, model and frontend infrastructure remain independent of application
publication. The kernel reuses its existing signature verifier, retained
component map, execution pins and bounded definition export. The gateway
reuses the signed file layout and authentication paths. No legacy release
paths were removed before their replacement was qualified.

The local profile accepts only the current execution schema and the deployed
provider contracts. It requires verified artifacts to remain available
under the original signing metadata. Automatic application-data migration,
runtime pinning of independently released cross-application dependencies,
and retention garbage collection still need qualification. Registry storage
on an actual Cloud Run service remains unverified.

## Exact review and measurements

The independent local review accepted
`d235a9f7458c2498b822b835a635cf090b2f12a9a740b08f7e05e728a3e3deb8`
for bounded activation retries, regular-file registry reads,
execution-pinned presentation authorization, and the planned Cloud Run
read-only mount. It identified live Cloud Storage FUSE and IAM as still
unqualified.

The final signed macOS run selected v2 in 2,087 ms and rolled back in
2,281 ms, including isolated candidate verification. A cold host then
served v2 under its current key after the v1 signer was revoked and denied
the old execution's presentation. The v1 and v2 artifact SHA-256 values
were `02fe68bf297204beedeef4b028cfe83135e49161893e35c9de42f03a45aed412`
and `fb3057aa27e62881dc43113a640df542ee4d742b1b9f90a667367ed8e053dc73`.
The unchanged SDK gateway binary SHA-256 was
`602cc6922e9637167725207eaf84930ec8c5ffac59cbdd5a5ed66f5a15c1d8f2`
and the browser bundle SHA-256 was
`725617d924520ab98b6e744489bd477868b294b7a0418c158d152266ee289cde`.
The four light and dark desktop/mobile captures matched the preceding
run byte-for-byte. Keyboard focus, delivery and viewport reflow checks
passed.

`cargo fmt --all -- --check`, targeted native Clippy, the native
dependency and WIT boundary check and all 47 SDK tests passed.
The offline audit checked 488 workspace dependencies against 1,641 cached
advisories and reported the existing `chrono` maintenance warning
RUSTSEC-2026-0543. The restricted crates.io index cache could not be locked.
There were no new dependency versions and no external deployments.
