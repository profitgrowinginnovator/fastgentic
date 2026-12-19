# ADR 0039 — Operator-approved application activation

Status: proposed. The local qualification is tracked in
[RD-6](../../prs/done/PR-RD-6.md).

A deployment may provision an application registry directory. Deployment
routes establish the original application contract and maximum grants.
The registry carries versioned pointers to signed WASM and its exact release
envelope. The host checks tenant, capability, contract, ABI, signature,
expiry and grant attenuation. Routes exported from the same baseline artifact
activate as one batch. A candidate cannot change infrastructure bindings or
the execution-store schema version.

The initial index is an operator provisioned `active.json`. The local
`activate-applications` command takes the last approved revision and a
candidate index. It validates in an isolated application-only host without
opening the live execution store. Under the writer lock it durably appends
the next approval. The resident host discovers approvals and atomically
adopts verified route and version maps. Previously approved versions remain
addressable by digest. Rollback is a new approval selecting retained
artifacts and makes no changes to recorded business data.

Only deployment operators should have write access to the registry. Gateway
processes require read access. Application signing keys and approval authority
are separately provisioned by the operator. The approval directory is an
operator-trusted append-only history, with no deletion or rewriting operation
in the CLI. A writer with direct administrative filesystem access can modify
that directory outside this protocol. Production ingress can read a
registry mounted under `/run/fastgentic-applications` through the same
verified host path.

Calls to sibling routes exported from the same artifact use the original
artifact digest. Calls to separate application artifacts and providers retain
their existing contract checks. A deployment must preserve those dependency
bindings while older executions drain. Independently versioned runtime
dependencies and migration of incompatible state are outside this initial
activation contract. The local registry also has a finite retained-artifact
budget. Pruning requires proof that retained executions and actions have
drained or were explicitly migrated.

The registry reader does not compile historical artifacts whose signer is
revoked or whose release has expired. An otherwise valid active release can
still start after a superseded key is revoked. Historical signatures from
known keys authenticate baseline metadata only. They cannot admit an
invocation or presentation.

The authenticated presentation endpoint exports only the signed presentation
associated with the caller's recorded execution digest. It uses the existing
execution owner and invocation-grant checks. An artifact digest supplied by
the client cannot select an execution's UI. Approval writes continue through
the existing revision-checked delivery endpoint.

Cloud Run can provision the same read-only registry with
`gcp.application_registry_bucket` and the deployment's relative
`application_registry` path. The deployment requests the second-generation
environment and a read-only mount. The service identity needs only object
reading and listing. Operators validate and approve each index locally,
publish its immutable objects first, then create the revision's approval object
with a generation-match precondition of zero. Bucket IAM must separate the
artifact publisher, approval writer and service reader.
[Cloud Run volume fields](https://docs.cloud.google.com/run/docs/reference/rest/v2/Volume)
and [Cloud Storage generation preconditions](https://docs.cloud.google.com/storage/docs/request-preconditions)
define the backend behavior.
