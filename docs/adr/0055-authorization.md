# 0055. Enforce current business authorization at native boundaries

Accepted for the local profile on 20 December 2026.

PC-01 qualified Cedar parsing on native and found a linker conflict on P3.
Use cedar-policy 4.16.0 without default features in the native ingress and
event adapters. The kernel exposes one synchronous predicate over an
[immutable request](../../crates/kernel/src/access.rs). It contains identifiers
and digests. The policy implementation receives no raw record or tool payload.
No WIT changes, guest fallback or additional kernel provider dependencies.
Cedar's parser build requires cpufeatures 0.3.2 through lalrpop, sha3 and
keccak. The two native inventories track that patch. Their package counts
and direct allowlists are unchanged.

## Trust and lifecycle

The operator authenticates the deployment and policy public key together.
Policies and approvals use Ed25519 with separate keys and message domains.
The deployment marks a governed image as requiring authorization. Legacy
deployments retain their existing grant checks. Removing a required profile
causes startup failure. Reject invalid signatures, unknown schema, invalid
references, duplicate identities, templates and policies failing strict
validation. The only authoritative external identity mapping is PC-04.
Roles for Cedar are operator-signed entitlements. The issuer's role and group
prerequisites are an additional login gate. Neither a token's arbitrary claims
nor an application's JSON grants authority.

Existing tenant checks, signed route permissions, storage ownership, capability
ceilings, revision checks and effect fencing remain mandatory. Business policy
can narrow those permissions. The host reserves @registry for deployment.
A service account gets its own actor and explicit route permissions. Agents need
both their own allow and their named human delegator's allow. Their existing
scope ceilings remain in force. Approval requires an independent human key
and covers the signed policy digest and exact request digest.

Check provider access before reading a journal receipt and again after waiting
for provider capacity. Execute Cedar on a Tokio task outside the guest stack.
An evaluation error denies the operation. Preserve existing execution policy
references, application digests and checkpoints through activation. Re-evaluate
current authorization on subsequent calls and resumes. Activation cannot undo
an effect already sent. Reconcile unknown outcomes using the existing journal.

## Limits

This is an opt-in profile for trusted native embeddings. Direct native code
that controls deployment files, policy keys or raw storage is in the trusted
computing base. The engine does not parse SQL, infer row ownership from a
request or inspect guest memory. Use exact input grants and a signed provider
whose operation limits returned rows to the authorized resource. Broad list
or retrieval capabilities must stay disabled until the provider enforces that
constraint. Human task lifecycle and domain checks still run in signed
applications. No automatic account provisioning or rewriting of old approvals.
See the [operations guide](../operations/authorization.md).
