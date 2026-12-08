# Transport authority for an external provider

Implemented for qualification during PR-10 following the instruction to continue with the proposed correction. The PR-09 release remains available for rollback.

The compiler signs the permissions in the canonical business capability definition as that route's maximum grants. The host intersects the authenticated caller's grants with each signed maximum. It passes that reduced set to the next component and derives the WASI socket address check from it. The PR-06 invoice declares the SQL operations and local SQL filesystem scope. Its signed save route has no database endpoint grant.

The signed P3 transport probe reached PostgreSQL 17.12 directly and received its SSLRequest response. Routing the same principal to the same provider through the retained invoice artifact reached invocation depth one and returned denied. The operator and the provider both had the endpoint grant. [Executable comparison](../evidence/pr-10/egress.log)

Preserve the business grant intersection. The correction allows trusted deployment policy to bind an exact transport endpoint to a particular signed provider digest, tenant, route and contract. Only the store for the pinned invocation receives the corresponding WASI socket access. Keep these resource bindings separate from guest-visible delegable business authority. Deny application stores, other providers, other tenants, child executions and onward dispatch access to that transport authority. Require revocation on new invocations, bounded operation deadlines and absence of ambient credentials. The PostgreSQL and Transit guests run on the same corrected host binary.

The narrower alternative is an invoice release that declares the database endpoint. It can be used on both profiles but grants the business component direct socket access and changes the previously qualified application digest. Re-signing the existing WASM with a wider manifest would contradict the compiler's canonical permission ceiling. A database sidecar connected by an ad hoc filesystem RPC would add a new runtime boundary. Neither change has been made.

A host correction requires a separate ABI/security qualification and a new host digest. Test allowed and denied resource use at the actual socket, provider signature/digest replacement, credential scope and revocation, reentrancy, cancellation, and prior local and invoice regressions before freezing a new binary. Integrating external services and qualifying their protocol and authentication remain PR-10 work.


## Qualification

The candidate host SHA-256 is `bcd479d5cadd0743f98c3ee14b94a8d13bace325ad66352e2bad628d465f2bb3`. The trusted deployment supplies a literal address and port. Registration checks the signed maximum and pins the route, digest, capability, contract and tenant. Invocation checks the required logical scopes after the caller's permissions have been intersected with the signed maximum. The supplemental grant is installed in the WASI socket filter only. The native allowlist, compiler and WIT are unchanged. Bound releases are excluded from the durable application index. An existing invocation ends on its own deadline or cancellation. Removing the binding denies a new invocation. [Host and scope checks](../evidence/pr-10/binding.log) · [Native allowlist](../evidence/pr-10/binding-boundary.log)

The trust unit is the signed infrastructure artifact instantiated for that route. Its linked code shares its invocation's preopens. Isolation between registered routes comes from fresh stores and route-specific mount lists. Database password and CA material are supplied through a read-only mount. A test uses a synthetic marker to observe credential visibility without returning the marker. [Isolation probe](../../scripts/pr10/probe-egress.py)

The three execution-store regressions, invoice restart regression and four signed-runtime regressions passed. They cover checkpoint recovery, delegated child reauthorization, cancellation, bounded reentrant dispatch and signature failures. The original host and the transport-corrected host remain separate artifacts. The additional execution-store health compatibility proposal is tracked independently. [Regression results](../evidence/pr-10/binding-regressions.log) · [Health contract decision](0014-execution-store-health.md)
