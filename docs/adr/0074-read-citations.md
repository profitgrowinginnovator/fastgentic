# 0074 · Bind review to the retrieved tool result

Reviewed for PC-15.5 at [39db5e23](../evidence/PR-PC-15.5.md#native-candidate).

A signed worker can project a scalar from an authorized read-only tool into
a private approval flow. Two different result sets may have the same scalar.
A plan digest alone cannot distinguish those results. Keep the original
provider result in the protected effect journal. Never insert its rows into
the model prompt or the approval payload.

For a dynamic `review_read`, the extra `tool:cite:<name>` grant enables an
optional `citation` field. Require the existing read, model, plan, route,
proposal and approval checks. This new grant only allows a fingerprint of
the evidence. It conveys no read, approval or write authority. Restrict
it to scopes that can already inspect the bounded projection, since a
digest can disclose equality or permit guesses about low-entropy data.

Use the existing canonical JSON digest on the following ordered array.

```text
["review-read-v1", tenant, actor, plan_digest, tool_name, arguments, result]
```

Tenant and actor come from the runtime. The plan binds the fixed arguments,
limits, target and contract. The result is the exact parsed JSON projection
returned by that call, bounded to 8192 bytes. A changed projection or query
requires fresh review. A citation is no substitute for rechecking permissions
and current revisions at execution. Existing deployments without the new
grant keep the same output. No new WIT functions or journal schema changes.

The [inventory flow](../../crates/provider-contracts/tests/support/stock_review.json)
carries the reference through an independent human choice. The signed
[worker test](../../crates/provider-contracts/tests/support/stock_worker.rs)
checks two distinct queries against the same independently read projection.
It denies missing grants, self-approval and foreign reviewers. The read
contract applies to any scoped scalar tool. Knowledge search also retains
its own document versions and locators.
