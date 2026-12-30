# 0079 · Recording an empty scoped read

The durable engine treats a failed dispatch as an uncertain effect. In the
historical named SQL path the provider returned zero rows successfully and
the application reported a conflict. A missing record in the portable get
path failed inside the provider. The durable execution then waited for
reconciliation even though the read had completed.

The portable provider accepts an optional boolean `missing_as_null` on
the request envelope. Only a get may set it to true. Authorization, schema
checks, tenant and principal filtering and the plan grant remain unchanged.
After a successful query with no visible row, the provider may return JSON
null. A present row always projects to an object. No database error, denied
grant, transaction, list, report or migration receives this treatment.

The `receipt-reads` build of the record runtime requests this behavior.
It translates a completed null receipt into a terminal conflict. The engine
continues to journal failures and uncertain effects under its existing
rules. The public result, plan digest, database schema and WIT remain
unchanged.

Pair this runtime with a supporting provider. Explorer builds both from
the same source tree. A legacy provider rejects the extended request.
Keep the default runtime and its original envelope for existing deployments.
Rollback restores the original signed application and provider together
with their matching store. Preserve existing execution pins.
