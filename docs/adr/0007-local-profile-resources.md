# ADR 0007 — Local profile composition and address grants

WAC composes the SQLite component with the local provider and HTTP adapter implementation. All route bindings load the same component digest. Each binding has a signed capability name, contract and maximum grants. The host creates a fresh store per invocation with the intersection of caller and route scopes. An exclusive file binding follows ADR 0006.

TCP is a generic runtime resource. A signed grant and a caller grant must identify the same concrete socket address. Outbound connect grants allow an implicit ephemeral bind. Listening requires a separate loopback address and nonzero port. Incoming connections must originate on loopback. The local HTTP adapter accepts one bounded POST per invocation and checks a bearer digest in the effective scopes. Its operator-supplied binding selects the target and contract. This profile is for local callers. External ingress and enterprise identities require their own bindings.

A nested journaled dispatch inherits the parent's execution and fence. Descendant effect keys include a digest of the dispatch path. Sibling calls may use the same application-local effect name without sharing receipts. The execution store route is reserved for the host.

The SQL provider accepts statement identifiers and positional parameters. The operator installs the statement catalogue in a read-only mount distinct from the writable database. Each statement requires its own grant. The secrets provider returns a public verification key or signs bounded bytes using a named, scoped local key. Secret bytes stay inside its read-only mount and provider instance.
