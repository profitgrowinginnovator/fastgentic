# 0072 · Stable pages for scoped record plans

Reviewed for PC-15.5 at [39db5e23](../evidence/PR-PC-15.5.md#native-candidate).

Use optimistic validation for a bounded
list or grouped report. A signed operation opts in with `stable`. The
default omits this field from serialization and preserves the previous
grant and wire shape. Existing deployments can keep their current plans.
Deploy compatible validators, runtimes and SQL providers before issuing
the new grants. No new WIT operation, table or persisted cursor is needed.

On every request verify the exact plan, principal and case grants. Apply
the current partition and all predicates before projecting and ordering.
One SQL statement supplies the visible result and the count for each page.
Fetch up to 101 rows or groups, rejecting overflow beyond 100. Provider
resource limits still apply, including PostgreSQL's response byte budget.
Repeat work is bounded at the result boundary. Aggregation or sorting may
still scan more source records.

The continuation is a SHA-256 digest over the authenticated tenant and
actor, plan, arguments except offset and snapshot, and ordered result.
Only projected values or authorized aggregates contribute to that result.
Using a shared write counter would expose changes in unrelated records.
The token grants no rights and provides no historical read. If the result
changes, return a restart instruction without sending any rows. If a change leaves
the ordered projection identical, continuing produces the same export.
Include revision in the projection when revisions matter.

The result schema distinguishes a page from a restart instruction with
reason `conflict` or `limit`. Only a successful SQL read may produce this
instruction. The journal persists it as a completed read so a caller can
start a new traversal. The execution kernel conservatively treats failed
provider calls as unknown effects. Leave that behavior intact on provider
errors. Reject invalid continuations and missing grants before dispatch.

Clients requiring uninterrupted exports during sustained changes must
use an immutable source or coordinate a write freeze. Rollback can resume
the previous signed release with its matching provider and grants. Begin
a new traversal after switching releases.
