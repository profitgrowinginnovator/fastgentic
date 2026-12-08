# ADR 0004: Signed generic kernel and sequential milestone continuation

Status: implemented for PR-02. 2026-12-06.

The owner accepted PR-00, then authorised proceeding after PR-01 and continuing
sequentially until the milestones are done. This accepts the initial feasibility
gate and supersedes the per-PR template's routine review stop. Gates must still
pass; blocked/incomplete files stay in prs/. No deployment or merge is authorised.

Add kernel and host crates to the existing Cargo package as workspace members;
preserve the root Hello-world binary and the isolated feasibility spike. Add
only a real signed component fixture for this slice, not empty platform crates.

The versioned WIT package fastgentic:runtime@0.1.0 carries host-issued context,
generic dispatch and four transient step outcomes. It contains no human/business
states. Payloads are bounded JSON bytes. The host preserves bytes and validates
JSON; definition canonicalisation belongs in PR-03. The ABI is provisional until
conformance and later lifecycle evidence justify stabilisation.

Verify Ed25519 signatures over exact detached manifest bytes and SHA-256 over
the final component before compilation. Manifest declares tenant, capability,
contract and maximum grants. Offline roots have expiry/revocation. Revalidate
before invocations, definition exports and dispatch from a caller. No unsafe
serialized-native-code loading. Signed code is trusted to run within limits,
not trusted to mint identities or access OS resources.

Principal is supplied by the trusted embedding after authentication. The local
CLI selects identities from operator-owned deployment configuration. There is
no unauthenticated HTTP adapter or production IdP claim. Guests cannot supply
principal fields to host.dispatch; context comes from store state. Grants
intersect caller scopes and signed application maximums, and dispatch requires
the exact target grant. Tenant and contract are checked on each call.

Each call instantiates a fresh store, with fuel/memory/table/instance limits.
Dispatch copies bytes/context into a separately scheduled child, never holding
a guest lock across await. Depth and concurrency are bounded; children abort on
parent future drop. Deadline/cancellation are transient; durable effect journals
and checkpoints are PR-04. WIT waiting/runnable results do not persist stacks.

Default profile has no filesystem preopens, no socket grants, and rejects all
WASI HTTP requests. HTTP types are present only as the generic P3 host boundary;
there is no vendor client or business/provider logic in native code. Direct
allowlist and exact native dependency closure are checked by the boundary script.

Limitations: component compilation is synchronous for verified trusted artifacts
and bounded by artifact size, not an interruptible compilation deadline. The
local CLI and static deployment identities are not an enterprise authentication
service. Native-process isolation, tenant production policy and durable recovery
remain later gates. Test keys are explicitly public synthetic identities, never
installed as implicit production roots.

Rollback removes newly added members, fixture, WIT and tooling; root program and
existing architecture/user files remain. No data migration or external service.
