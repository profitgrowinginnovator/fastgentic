# Bound identity scopes separately from signed guest grants

Proposed for local qualification, 22 December 2026.

An authenticated operator can work in several applications. The identity
provider accepts up to 128 scopes. Rejecting an entire identity at 65
prevented an otherwise authorised operator from entering even a read-only
workspace. Two synthetic principals reproduced the failure at 65 and 73.

Accept up to 128 scopes at invocation. Preserve the route invocation check,
tenant, actor, expiry, revocation and delegated ceilings. The kernel still
intersects the caller's scopes with the verified release before dispatch.
The signed manifest validator rejects more than 64 grants. No guest gains
a scope from another application or from its manifest alone. No ABI, token,
grant name, provider or storage format changes.

This expands admission for previously denied principals. Review the assigned
scopes before enabling it. Test 64, 65, 128 and 129 scopes against signed
WASI P3, include a missing invocation grant, and check both sides of the
64-grant manifest boundary. Rollback to a previous host denies principals
above 64 scopes again. Retain their pinned executions and restore compatible
identity bindings before resuming work.
