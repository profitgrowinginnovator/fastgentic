# Guard record transitions inside the provider transaction

A valid proposed record can still be an invalid change. A seat may already
have been released or a standby path may have lost capacity since approval.
The provider must compare the authorised current state with the proposed
replacement while it can still roll back the whole transaction.

## Decision

Use an optional typed boolean CEL expression on each change in a signed
record plan. The expression is part of the plan digest. Omit the member
when absent to preserve existing canonical grant bytes. Callers cannot
send a guard as an argument. An older provider must reject a plan with
unknown members. Qualify the provider before activating guarded plans.

Look up the current row by tenant, principal, record ID, exact revision and
open status. Expose only that row and the typed proposed fields to the
bounded rule engine. Repeat the same conditions on the mutation. A
concurrent revision change prevents the write even after a successful read.
Rollback covers the batch, the reserved IDs and the outbox receipt.
Idempotent replay returns the original result without re-evaluating a rule
against a later revision. This guarantees a record decision, not delivery
to an external supplier.

## Startup and recovery

A local webchat deployment may bind up to eight schema migrations to its
existing operator. Each uses the signed infrastructure provider, its
dedicated data directory and an exact migration grant. No migration
capability is published to the browser. Existing participant validation
excludes the operator. Startup fails before tab issuance on invalid
operations, missing grants, incompatible history or an unexpected receipt.
Migrations commit independently. After a partial failure, resume with the
same history or restore a verified backup while the workspace is offline.

Retain the preceding signed application, provider, grants and database as
a set. Do not point an older release at a newer schema. A read-only
snapshot and a scoped rehearsal import are prerequisites for replacing
historical stores. Never repeat an unconfirmed external booking or route
change as part of recovery.
