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

## Supervisor delivery and read-only inspection

The operator can opt in to a private request pipe with `sdk serve --parent-stdio`.
Only use it with a trusted supervising process that owns both pipes. The
supervisor already launches the deployment and controls the profile. Never
connect it to a browser, a shell or an untrusted stream. Each profile binding
names one identity, one route and one contract. An incoming line selects a
binding and supplies JSON input. It cannot override the bound identity.
The normal authenticated workspace path applies. The supervisor still
verifies the signed envelope before submission. No HTTP route is added.

The channel handles one bounded request at a time. A repeated instruction
uses the digest of its input. A listener accepting several messages uses a
distinct sequence per receipt and message index. Resume only an explicitly
runnable result at the observed revision. An unresolved enquiry is reported
as unconfirmed and needs reconciliation before another attempt.

The signed read-only inspector runs on a private SQLite backup for each
query. It retains the original identity, component and release. The adapter
removes the temporary directory after the query. Snapshotting adds local
I/O and requires space for a second copy of the execution database.
