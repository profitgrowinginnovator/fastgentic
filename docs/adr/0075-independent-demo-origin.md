# 0075 · Qualify a demo from an independent GitHub repository

Owner approved implementation for qualification only. Publication still requires separate approval.

The [discovery contract](0070-application-discovery.md) requires a trusted
publisher. The CLI authenticates the repository and commit in each
publication. The distribution tool binds the build stamp, qualification
receipt, signed envelope and publication destination to the Fastgentic
repository. Copying an existing package and signature to another repository
would fail origin verification.

## Decision

Keep the production signer and all release credentials in the existing
protected environment. For the qualification exercise, allow only
`profitgrowinginnovator/fastgentic-demo-qualification` as an additional
source and target after owner review. Require GitHub repository ID
`1511176573`, owner ID `135007742` and the expected full name together.
Reject transfers, renames and name reuse. Use a protected workflow from a
reviewed Fastgentic main commit. Resolve the approved external commit
independently and record both commits in provenance. Bind the repository,
descriptor path, source tree digest, platform, artifact inventory and
controller run and attempt throughout build, qualification, signing and publication.
Assign the numeric sequence when signing the publication snapshot.
Reject any disagreement before requesting signing authority.

Treat the external checkout as untrusted data. Accept only reviewed JSON
inputs and referenced assets within the pinned tree. Never execute scripts,
workflows or build hooks from it. Run compilation and browser qualification
with no signing or publication access. Use a separate short-lived writer
restricted to the destination repository. Keep enrollment outside the demo
descriptor and preserve the installed CLI trust root.

## Acceptance and recovery

Prove that the original workflow still targets only Fastgentic by default.
Reject origin substitution, fork and branch changes, symlinks, replay,
changed credentials and artifacts from a different build. Exercise local
mirror, GitHub and offline cache preparation with the same released CLI.
Compare WASM digests, normalized inputs and receipts. Interrupt an update
and resume a pinned session on the prior installation. Remove the additional
destination grant after the exercise and verify that publication fails
closed while existing pinned installations remain usable.
