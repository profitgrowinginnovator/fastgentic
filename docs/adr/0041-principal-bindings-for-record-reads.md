# 0041. Principal bindings for record reads

Status: Proposed

Authenticated portfolios need row-level membership checks even when callers
can invoke the same signed capability. A route grant determines which
statement may run. It cannot substitute for the statement's membership
predicate.

Reserve `$tenant` and `$actor` as text parameter sources for signed SoR
read statements. The runtime resolves them from the existing kernel
invocation context. They are absent from the request input contract.
Writes and non-text columns reject these bindings at definition validation.
The dispatcher ABI, provider grants and artifact signature format are
unchanged. Existing definitions keep their current input binding semantics.

For keyset queries, apply the membership predicates before the cursor and
limit. Protect direct detail reads with the same membership predicate.
Revoking an assignment takes effect on the next database read. Already
returned execution output follows the existing execution retention and
access rules.

Raise the bounded record page maximum from 16 to 25 in the capability and
SDK. Older signed definitions retain their configured page sizes. The
SQLite provider's independent row and byte ceilings still apply.
