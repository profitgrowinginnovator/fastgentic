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

## Image boundary

A deployment with a nonempty `execution_stores` map can publish explicitly
mapped routes from multiple signed applications in one image. The CLI input
artifact must still identify one public route in that image. The packager
verifies each signed component and excludes infrastructure routes from the
public map. Each store uses the existing qualified PostgreSQL profile pin.
Its configured service identity and verified transport metadata must bind
the same tenant, route and contract. Per-tenant and legacy stores cannot be
combined in one package. A legacy image retains its single-application
route restriction.

Both deployment forms check readiness through the resident host and the
configured signed store providers. This gives each provider one owner of
its exclusive resource handles. Existing production resource limits, external
store requirement, secret projections, pinned Linux executables and base
image checks remain in force.

## Execution receipts

The existing invoke and resume routes can return NDJSON when the caller sends
`Accept: application/x-ndjson`. The first line is the current durable receipt.
Further lines advance runnable checkpoints only, using the prior receipt
revision to avoid advancing a checkpoint another request has already changed.
The response is bounded to 16 receipts and the request execution deadline,
and holds a normal concurrency permit until the body completes or disconnects.
Each continuation rechecks bearer admission and the signed execution grants.
Waiting executions still require their existing wake or resume path. Clients
query `POST /status` with an execution ID after a disconnect or final stream
error. This read uses the same tenant, actor and route checks as resume.

`POST /cancel` takes an execution ID and revision. It delegates to the
existing revision-checked durable cancellation operation and requires its
existing route-specific cancellation scope. Status and cancellation return
JSON receipts.

`GET /capabilities` exposes public aliases filtered by the current
authenticated principal. It uses the same signed application admission
checks as durable invocation, including verified version, tenant, scope
and contract. It returns alias names only and executes no application step.
Authenticated operation receipts and admission failures after bearer
resolution produce structured events on stderr with a digest of the
configured identity name. Credentials, execution payloads and raw provider
errors are excluded. The deployment log sink owns storage and retention.

## OIDC assertion exchange

An identity with `authorization.accept_oidc_assertion` binds a signed
infrastructure verifier and cannot also configure a static bearer digest
or static expiry. Clients send the public binding name as
`Fastgentic-Identity` and their audience-bound assertion as the bearer.
The name selects a verifier configuration and grants no authority.

The gateway sends the assertion only to that signed verifier, using the
existing identity contract with an explicit `exchange` operation. The
Vault verifier uses its protected subject session for TLS introspection,
then checks the issuer, audience, subject, tenant, actor, expiry and grant
ceiling. The returned per-request grant expires at the earlier of the
assertion or the issuer session. A replacement assertion for the same
binding can be exchanged without restarting the gateway or changing any
signed business release. The issuer controls renewal and revocation. The
gateway retains neither assertions nor refresh credentials, and repeats
exchange during each request and streamed continuation.
