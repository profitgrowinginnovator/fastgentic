# 0061 · One owner for direct provider calls

Proposed for release review, 21 December 2026.

The SDK gateway used to load a second deployment for workforce requests.
It removed the execution store but kept all the same directory grants.
The first resident host already owns those directories exclusively. Loading
the second host could fail, leaving valid inbox requests with HTTP 422.

## Decision

Use the workspace host for both durable business operations and the existing
direct provider calls. The operator profile selects the signed provider route,
contract and required scope. The HTTP caller cannot select the dispatch mode.
The host accepts direct calls only for unkeyed run operations on declared
infrastructure outside the configured execution store routes. It checks the
authenticated scope, access policy, tenant binding and grant expiry before
invoking the kernel. The provider still enforces its own revision, assignment
and transaction checks.

The provider returns its existing response directly. No new business execution
is created for this call. Never retry an uncertain write automatically.
Application invocations, bearer dispatch, artifact operations and the WASI
contract retain their existing behavior. Directory locks remain exclusive.

## Verification and rollback

Run the host admission tests and the signed five-role intake journey. Verify
that the buyer firm can list and claim the uploaded declaration and that a
seller cannot enter the funding workspace. A rollback must restore matching
CLI and engine artifacts together. It requires no database migration and
would restore the earlier inbox contention.
