# 0077 · File evidence for an exact policy request

Proposed for independent review under PC-17.

## Decision

Use the existing operator-signed policy and kernel Check. A resource may
require a nonempty list of evidence bindings. Each binds the full request
digest to original and extraction SHA-256 values. Require a pinned
application, an input allowlist and a nonempty execution. Limit this mode
to invoke, dispatch and consume. For dispatch the kernel supplies the origin
application digest and hashes the effect, contract, target digest and input
digest together. A directly invoked provider has no such origin. Do not
treat its digest as proof of a calling worker.

The operator supplies an absolute, immutable local evidence directory
outside deployment assets, writable only by the trusted evidence publisher.
Use a subdirectory named by the SHA-256 of the tenant identifier, then a
file named by its content digest. Recheck both regular files on every
otherwise permitted request. Limit each to 8 MiB and refuse empty files,
links, missing objects and changed bytes. Keep the mount private from
guests. Never put paths or contents in policy audit records. This assumes
trusted ancestors and a read-only mount throughout the check. Do not
configure network filesystems or user-writable trees.

Existing profiles retain their behavior. An evidence requirement can only
narrow a Cedar permit. Require the same pair for the human delegator's
separate request. Keep existing expiry, approval and policy revision rules.
No new worker permission, credential or execution is created. An operator
must authenticate the derivation of the extraction before signing. A byte
match alone cannot prove derivation. Model input must use the verified
content digests and remain subject to a separate dispatch check. Durable
reservation and effect replay protection remain mandatory.

The external operator selection also binds the SHA-256 of the configured
evidence root path. Profiles without a root retain the previous selection
format. A changed path requires a new signed revision and explicit operator
selection. This cannot detect a changed mount behind the same path. The
operator controls that mount. Unix also rejects files with multiple hard
links. On other platforms the operator must exclude hard links at provisioning.

## Binding the extraction to a dispatched JSON field

A signed evidence binding may include an additional `dispatch` constraint
only on a dispatch resource. The operator specifies the effect, contract,
target SHA-256, a JSON object of constant fields, one absent top-level
field name and literal prefix and suffix strings. No business content,
paths or credentials belong in the constants. For this mode, accept only
a nonblank UTF-8 extraction up to 32 KiB. Insert it between the two
literals as a single string value. Serialize the complete object in compact
sorted-key order and reconstruct the kernel's dispatch digest. Compare
with the kernel Check before permission, including on journal replay.
The operator must bind the exact request and input as before. No inferred
grants, URI lookup, interpolation language or new ABI is needed.

This constrains an outbound request without disclosing file data to the
guest. It cannot supply the extraction, determine its authenticity or
approve outcomes. Existing resource bindings with no dispatch declaration
only attest the presence of the named files. Require this stronger mode for
automatic evidence-based inference and deny direct model routes separately.

## Resident workspace and event operator selection

Extend the [native policy boundary](0055-authorization.md) to the SDK
workspace host and event batch. Resolve the floor from trusted startup
configuration. No credential, evidence path, policy revision or alternate
principal is selected by the browser. A governed SDK workspace requires
both the deployment flag and an operator-selected floor. Only a signed
profile matching that selection can authorize the host. Reject deployment
or web trees overlapping the operator directory. Preserve the original
registry base for relocated deployment copies. Resolve the host before
issuing launch tickets.

The signed profile and the independent floor serve different purposes.
The signature authenticates the policy. The floor selects the permitted
version and prevents rollback after restart. A batch reads its profile
from the operator configuration and checks the same selection when
configured. Pin it for every service that can process delegated work.
Keep policy rollover outside the application, drain before restart and
restrict profile and deployment writes to the trusted operator.
This does not create a service principal or enable unattended processing.

## Publisher boundary

The offline policy CLI can provision an already authorized pair under
the floor installation lock. The same signed request and tenant binding
govern provisioning and subsequent reads. Both inputs must verify before
the first write. Content-addressed objects are individually exclusive
and immutable. A missing or partial object prevents use of the pair.
Operators provision with consumers stopped and retain exclusive write
access. The SDK and batch operator check for overlapping application
and evidence directories before starting. No guest ABI changes.

Before host registration, the operator inspects all declared route file
grants in the selected deployment, including read-only grants. Resolve
relative paths against the host's deployment copy. Reject canonical paths
equal to, inside or containing the policy floor or evidence directory.
Keep deployment files and their parent directories immutable between
preflight and host startup. This check also applies to evidence directories
on legacy event batches without a floor.
