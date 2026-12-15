# ADR 0037 — Keep the signed execution host resident behind ingress

Status: proposed for RD-4 independent review.

The ingress process loads the reusable host once. Ordinary authenticated
invocation and resume use this resident host. The one-shot CLI uses the same
implementation. The kernel remains the owner of signed artifact admission,
generic dispatch and execution-store requests. The host selects the configured
tenant store after authentication and admits each configured store route
through the same infrastructure policy used by the original single store.
A deployment with per-tenant stores denies identities without a store binding.

The host directly uses the already-resolved execution contracts for typed
store operations and the existing SHA-256 and hex packages for bearer digest
comparison and replay-key derivation. No new package or version is added to
the resolved host or kernel inventory. Ingress links the host library.
Credentials remain operator-provisioned and authorization stays server-side.
The SHA-256 bearer digest mechanism is an operator configuration, with OIDC
or an equivalent qualified identity exchange still an RD-4 acceptance item.

The legacy one-shot CLI remains available during qualification. Independent
review must cover tenant isolation, revocation and expiry, recovery, replay,
and resource use before promoting the resident gateway.
