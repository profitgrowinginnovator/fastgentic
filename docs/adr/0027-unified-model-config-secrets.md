# ADR 0027: scoped model profiles, configuration and value secrets

Current acceptance: [addendum 4](../evidence/pr20-add/addendum-4-acceptance.md)
and [addendum 5](../evidence/pr20-add/addendum-5-acceptance.md) are complete for
their documented backend/source-adapter scope. See the current
[provider matrix](../configuration-and-secrets.md#model-provider-capabilities)
and [tool-custody ADR](0033-protected-model-tools.md). The incremental records
below retain the decisions and narrower results from each implementation stage.
Public release qualification is separate; existing prepared demo bindings remain
available without a silent model migration.

Status: addendum 2's architecture/contracts and real signed integration slice are
complete; see its [acceptance record](../evidence/pr20-add/addendum-2-completion.md).
Addendum 3's scoped local-development backend and CLI are complete; see
the [acceptance record](../evidence/pr20-add/addendum-3-completion.md). Unix
private-file storage is qualified; Windows remains explicitly unsupported.
Addenda 4 and 5 remain in progress. The Rig
target probe, signed configuration/model routing, native administration, live
named-profile refresh and encrypted SQLite/PostgreSQL/Vault runtime slices are
qualified locally. Two independent runtime processes and the unchanged signed
OIDC/signing providers have actual integration results. Cold SQLite/PostgreSQL
and initialized persistent Vault file-backend restore are now qualified; see the
[recovery record](../evidence/pr20-add/model-boundary/cold-recovery.md).
Production backend selection, automatic identity delivery, signed key-provider
routing, production recovery qualification, remaining model modes and demo
migration remain open.

The native SDK now composes database-selected profiles, signed identity/SQL
callbacks, fresh Vault JWT login and genuine Rig chat under one deadline. Real
Vault credential rotation reaches actual HTTP authorization without restarting
the adapter; this composition test uses isolated SQL/identity callbacks. Separate
real signed SQLite/PostgreSQL tests qualify both profile and secret authorization.
Standalone production backend loading and a single signed-worker test covering
the complete composition remain required. See the [SDK qualification record](../evidence/pr20-add/model-boundary/database-sdk.md).

The database SDK also serves the existing authenticated carrier wire, with
matching deployment grants/ceilings and precise pre-inference rejection versus
attempted-HTTP uncertainty. Real framed TCP/Rig/Vault tests and both existing
signed P3 development-backend regressions pass. Production loading and the whole
signed-worker database-backed integration remain open; see the [carrier record](../evidence/pr20-add/model-boundary/database-carrier.md).

The native `value-secrets::model::resolve` path connects named model profiles to
the schema-2 signed SQL configuration binding. It checks actor, full scope,
profile and operation grants before dispatch, then validates the selected typed
profile and its credential-handle authority. Each call reads the primary and
returns its source/version; removal and outage never restore an older profile.
The caller supplies freshly authenticated identity and bounds the future with
the adapter's shared absolute deadline. This is a reusable runtime lookup, not
completion of the packaged adapter's production backend selection.

Native encrypted reads also support fresh JWT assertion delivery into an explicit
Vault auth mount/role. The real TLS Vault JWT plugin qualifies signature/subject
checks, decrypt-only authority, token revocation, conservative lease expiry and
reauthentication without a session cache. Assertions and tokens remain native;
grant/envelope checks precede assertion lookup. Production issuer delivery and
renewal, signed key-provider routing and packaged backend selection remain open.

The native Rig SDK also validates JSON output against an operator-compiled,
bounded JSON Schema 2020-12 validator. Real OpenAI-compatible/Ollama protocol
fixtures retain valid output/usage and reject malformed or schema-invalid text.
Schema references and regex/format hooks are disabled. This is postvalidation of
ordinary chat, not provider enforcement or a new signed-worker wire operation;
streaming, tools, continuations and embeddings remain separate work.

## Current paths and compatibility

`src/main.rs` exposes `--environment` / `FASTGENTIC_ENV`. Local operations in
`src/operations.rs` choose that explicit value before `fastgentic.json`'s
`environment`, then default to `local`; unsupported local environments fail.
Cloud commands separately read the project's `gcp` settings. Explicit cloud
operator flags also have process-environment defaults. These operator settings
do not change a signed worker's grants.

`components/providers/model/src/main.rs` is a signed application-component using
the existing generic runtime step ABI. It requires capability `model`, scope
`model:assess`, the binding's exact tenant and a pinned model digest. Its current
Ollama `/api/tags` and `/api/generate` calls use the TLS helper in
`components/providers/https-json.rs` and a separately mounted `/binding/token`.
This working pinned assessment path must remain available during migration.

`components/providers/vault/src/main.rs` implements Ed25519 public-key `resolve`
and `sign` using a tenant-bound Transit mapping, `fs:secrets` and `secret:NAME`
scopes. These are signing keys, not arbitrary value secrets or encryption keys.
The existing infrastructure router in `components/infrastructure/local/src/main.rs`
dispatches those operations through signed providers. Its local signing behavior
and enterprise/remote-secrets feature combinations remain compatible.

The generic host receives authenticated context and bounded grants from the
existing signed execution path. New model behavior belongs in providers. No Rig
types or vendor SDK dependencies belong in the kernel, compiler or generic host.
The frozen source/digest gate in `crates/distribution/src/build.rs` remains intact.

The implemented neutral configuration records live in `crates/provider-contracts`,
outside the frozen runtime ABI. `components/providers/config` reads bounded,
read-only deployment bindings and records. Its authenticated context must match
the bound actor and tenant and carry `config:runtime:get`, `fs:config` and the
specific `config:key:NAME` grant; worker JSON cannot select a different scope.
Project/environment/application come from the trusted deployment binding because
the current runtime Context contains tenant/actor, not a separate application ID.
Deployment must isolate bindings by application, rather than treating a caller's
arbitrary application string as authenticated identity.

A real signed P3 worker dispatches to that signed provider through the unchanged
kernel and an actual SQLite-backed execution journal. The integration checks
resolution, actor/key/tenant denial, unsupported operations, injected scope fields
and versioned tombstones. Its initial direct nested call correctly failed the
existing resource/journal guard; the fixture now uses durable execution instead.
The tested source inventory also pins the neutral contract crate's Cargo manifest
and source, retaining every existing component digest check.

The read-only config protocol returns `resolved` or an explicit typed `rejected`
outcome. A rejection carries no value and must never be treated as resolution
success. Known read-only validation/authorization rejections can therefore be
durably receipted without misrepresenting them as uncertain external mutations.
Unexpected WASM/runtime failures still follow the unchanged kernel's uncertain
effect rules. No failed production effect is retried or reclassified by this work.
The first fixture encoded records with the wrong enum layout and failed; the
correct nested wire representation is covered by the passing real-component test.

## Demonstrated Rig boundary

The isolated [probe](../../spikes/rig-p3/README.md) pins stable Rig 0.44.0 and the
actual application world. Both P3 builds failed before link: HTTP/TLS enables
unsupported Tokio wasm features, and transport-neutral rig-http fails a WASI
`Send` bound. Native compilation/execution and a real Rig localhost HTTP protocol
test passed. No browser build, crypto patch or P1 shim was used as P3 proof.

Implement the addendum's permitted native Rust Rig adapter, reached only through a
signed infrastructure provider. Its proposed binding contains a tenant, application,
environment, authenticated caller/service identity, scoped credential handles and
an exact allowed endpoint set. Use authenticated loopback for a supervised local
process, or mTLS for a separately deployed service. Reject tenant/handle/endpoint
mismatches before any credential lookup or model request. The adapter must not
accept arbitrary egress URLs or raw credentials from worker input. Provider errors,
cancellation and partial streams require typed bounded outcomes; never turn an
uncertain tool effect into an automatic retry.

The [signed model slice](../evidence/pr20-add/model-boundary/signed-model.md)
now implements authenticated loopback routing through a real signed P3 carrier
to a separate native Rig process. The actual signed worker and SQLite journal
test passes. This establishes the local trust boundary, not production packaging,
cloud/mTLS deployment, Windows private-file support or a unified secret backend.

The neutral `model` module now defines named deployment-bound profiles, scoped
secret references, explicit capability sets, bounded chat requests and typed
results/errors. Profiles use a named endpoint binding; workers cannot inject a
URL or credential field. Every request checks actor, full scope, profile,
capability and secret-handle authority before resolution or cache access. The
caller must still validate authenticated identity expiry and revocation.
`secret_reference` is metadata and remains valid non-secret configuration; a raw
`api_key` field is rejected. Eight neutral contract tests and the real signed P3
config/SQLite regression pass. The native genuine Rig fixture consumes these
contracts and verifies its authorized `max_tokens` budget on the wire. This is
still a deterministic protocol fixture, not a live external model, streaming,
tools or the unified secret backend. The carrier builds an actor/full-scope
envelope from its verified context/private binding. Native authorization precedes
credential-file resolution; nine service cases reject wrong tokens, profile,
endpoint injection, actor and every scope dimension. Once a model request may
have run, adapter failure becomes a durable unknown effect with no automatic
retry. The executable native process bounds connections and input/output work.
The compiled native development process supplies addendum 2's permitted minimal
adapter; its final neutral multi-mode contracts and current acceptance are
recorded below. Production packaging/deployment and executable advanced modes
remain addenda 4/5 requirements. A blocked native Rig build would leave this
slice incomplete; an ad-hoc vendor replacement would not satisfy the boundary.

## Resolution and separate authorities

### Implemented neutral model and key contracts

The schema-1 signed carrier now serves metadata-only discovery under its own
`model:discover` scope. Available modes intersect the current signed caller's
mode scopes, native deployment ceiling, refreshed profile declarations and route
implementation. Endpoint/credential details are omitted; no model or secret
lookup occurs. A recognized stream request has its own DTO and scope and returns
typed unsupported-capability on this chat-only route, without chat downgrade.
See [discovery](../evidence/pr20-add/model-boundary/discovery.md).

The [neutral protocol](../evidence/pr20-add/model-boundary/neutral-protocol.md)
records executable bounded validators for ordered/terminal streams, preserved
tool-call identity and scoped/expiring opaque continuation references. These
contracts do not claim executable tools, continuation storage or signed streams.
Those modes remain unavailable until addendum 5's operational gates pass.

`crates/value-secrets/src/key_provider.rs` implements the native versioned
`fastgentic.envelope-key@1` interface with a real Vault Transit implementation.
Existing envelope seal/open/rewrap consumers use it with the same persisted
format, AAD and algorithm. It retains independent operation authorization and
zeroizing native DEKs. This is a working interchangeable native boundary, not
a cloud KMS implementation or the signed key-provider route required by
addendum 4. Existing Ed25519 resolve/sign operations are unchanged.

Define versioned provider-neutral records outside the frozen ABI crates. A model
profile identifies provider, model, allowed endpoint, supported settings and a
scoped secret reference. Discover chat, streaming, tool and embedding capabilities;
unsupported requests fail with a typed error. Preserve tool-call IDs and bounded
opaque provider continuation data. Fastgentic retains approval, grants and durable
tool-effect ownership. Raw Rig structures are internal to the adapter.

Resolution precedence will be: explicit operator flags for operator operations;
then application-and-tenant overrides, application defaults, environment defaults
and platform defaults. Project configuration and explicitly enabled process
environment overlays form operator inputs, not implicit worker grants. Preserve
the current explicit-environment/project/default order at that boundary. Never
fall back to another tenant, application or environment. An explicit tombstone
stops fallback; absence may fall back only within authorized layers. Return source
layer/version metadata, never secret material. A stale version cannot satisfy a
write precondition.

Keep configuration admin, configuration runtime, value-secret admin,
value-secret runtime and signing-key operations separately authorized and
namespaced. Admin access does not imply runtime read or signing rights. Runtime
resolution is limited to named allowed handles in the authenticated scope. Lists
return metadata only. Add requires absence, update/remove require an existing
version and atomic compare-and-swap; get must distinguish absent from tombstoned.

`crates/provider-contracts/src/value_secrets.rs` implements separate admin/runtime
grant checks, metadata-only projection, version/tombstone transitions and canonical
per-record authenticated data. The transition must run inside the eventual backend
transaction; it does not establish durable CAS or encrypted storage. Eight contract
tests and the rebuilt actual signed P3 configuration/SQLite regression pass.

Envelope key wrap/unwrap is a separate key-provider capability. Vault Transit
encryption keys wrap per-record data keys; the existing Ed25519 Transit keys keep
their resolve/sign behavior. Canonical scope/schema AAD, authenticated ciphertext,
key versions, retained recovery keys and transactional value versions are required
by addendum 4. Rewrapping a data key is distinct from rotating a secret value.

## Incremental acceptance and migration

1. Addendum 2: implement neutral contracts, authorized routing and a real signed
   worker fixture through the native adapter. Test tenant denial, unsupported
   features and absence of plaintext credentials in exports/WASM/logs. Completed:
   versioned discovery, bounded stream/tool/continuation contracts, generic native
   Vault envelope-key operations and the actual signed P3/Rig/SQLite slice.
2. Addendum 3: integrate Rust config/secret CLI commands, explicit private local
   development backend, atomic/symlink-safe storage and real named-profile usage.
   Reject development plaintext storage for production use. Completed for the
   documented local-development scope, including real process-kill recovery,
   hidden terminal input, legacy-file import and signed model/signing regressions.
3. Addendum 4: qualify Vault Transit envelope encryption, SQLite/PostgreSQL records,
   CAS/audit and two-process invalidation/revocation. Authorization runs on every
   cache hit. Cache TTL and allowed revocation staleness must be explicit, bounded
   and tested against lost/out-of-order events. Actual two-process integrations
   now qualify revision checks on every access, bounded versioned encrypted
   retention and strict fail-closed outages. Cold SQLite/PostgreSQL snapshots
   plus initialized persistent Vault file-backend state now restore into fresh
   namespaces/processes with retained keys, tombstones, revisions, audit,
   privilege separation and revocation. The optional native signed-key loader
   now passes actual P3/Vault wrap/unwrap/rewrap through the unchanged kernel.
   Real SQLite and PostgreSQL flows combine that loader with signed identity,
   fresh projected JWT credentials and separate admin/runtime permissions.
   The owning-checkout isolated guest build reproduced the qualified artifact
   exactly, and the final two-backend issuer-validation matrix passed in 298.35s.
   Addendum 4 is complete for its backend scope; packaged production descriptor/
   CLI loading remains addendum-5 integration work in the same bundle.
4. Addendum 5: qualify real Ollama plus a deterministic external-protocol fixture,
   streaming/cancellation/tools/continuations/usage and explicit embedding/index
   version compatibility. No paid provider is needed for core tests.

Existing demo bindings and token files continue to work. Introduce explicit import
and rotation steps for scoped handles, verify the new path, then let an operator
retire old credentials. Do not automatically delete or silently rewrite them.
Do not archive the addenda or advertise unified production support until their
actual acceptance paths pass. Live vendors and cloud deployments require their
own results; the local Rig protocol fixture establishes neither.

## Explicit endpoint credential bindings

Native Rig deployment descriptor schema 2 introduces endpoint registries with
explicit provider, permitted credential handles and anonymous-access policy.
Runtime profile grants remain necessary; a profile cannot redirect a credential
to another registered provider merely because its handle is globally granted.
Selection denies cross-wiring before key resolution or HTTP. Existing single-
endpoint schema-1 descriptors remain supported. Experimental schema-1 registries
must be explicitly upgraded to schema 2; nothing rewrites private configuration,
existing cases, secrets or production data. Model/worker DTO schema 1 is unchanged.
Actual protocol and signed-worker results are recorded in the endpoint-registry
qualification record. Descriptor schema 3 now adds a separately qualified
signed-database bootstrap: actual scoped SQL/OIDC providers, fresh projected JWT
delivery, signed Vault unwrap and a chat-only native process. The complete
signed-worker/library/process workflow passed in 193.95s; see
[the qualification](../evidence/pr20-add/model-boundary/signed-database-rig.md).
Schema 3 refuses legacy plaintext backends and does not migrate existing data.
Public CLI/package integration, advanced model modes and live production
deployment qualification remain open; this does not establish Windows ACL or
prepared website platform support.

Structured output now has a distinct version-1 neutral operation/capability and
an operator-owned bounded schema registry. The signed carrier requires both the
operation and selected schema grants before accessing its service token. Genuine
Rig completion output is locally validated; invalid output retains usage without
revealing raw text or triggering another inference. The actual signed worker,
native process and journal passed the structured-only permission case. See the
[qualification](../evidence/pr20-add/model-boundary/structured-wire.md). This
increment covers local descriptor schemas 1/2; schema 3 remains explicitly
chat-only until its structured database path is qualified. Addendum 5 stays open.

The next structured slice extends descriptor schema 3 through the same signed
SQL/OIDC/Vault backend as chat. The backend dispatch is typed and capability-
checked before either route consumes credentials; structured calls use installed
schema IDs, fresh configured profiles and the existing bounded inference path.
The real structured-only signed workflow passed in 199.09s, including the actual
standalone native process, profile/value rotation, retained execution output and
revocation before SQL/assertion access. The final shared chat/structured
regression and its limits are recorded with the structured database qualification.
The final [shared database regression](../evidence/pr20-add/model-boundary/structured-database.md)
passed both real chat and structured workflows in 393.56s. This still leaves the
remaining addendum-5 modes and public demo/package integration open.

The next SDK slice implements real Rig text streaming with neutral ordered
fragments, usage/finish metadata, bounded backpressure and cancellation. It shares
chat's fixed endpoint/transport policy. Credential references remain explicitly
unsupported for streaming until incremental reflection handling is qualified;
there is no anonymous downgrade. The signed route is not advertised as streaming
until its separate carrier integration passes. See the
[executed SDK checks](../evidence/pr20-add/model-boundary/streaming-sdk.md).

The next slice carries a bounded, validated stream trace through the unchanged
signed P3 world. Failed domain traces retain partial output and cannot be
relabelled as completion; completed/failed execution IDs reject another drive.
Native caller disconnect cancels upstream work. Anonymous schema-3 streaming
refreshes actual signed SQL/OIDC authority without consuming an unused model
credential. Credentialed streaming and opaque/tool events remain unavailable.
The [real signed qualification](../evidence/pr20-add/model-boundary/streaming-signed.md)
passed the four local workflows and actual PostgreSQL/process stream case.
