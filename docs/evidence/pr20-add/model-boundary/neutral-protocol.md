# Model modes and envelope-key contract boundaries

`provider-contracts::model` owns schema-1 chat, discovery and stream request DTOs,
typed profile/authority errors, usage and chat effect outcomes. The separate
`model::protocol` module defines transient stream events, tool proposals and
continuation references without importing Rig types. Rig 0.44.0 remains inside
the isolated native adapter. No dependency version or generic host ABI changes.

Stream requests carry `operation: stream`, so they cannot be silently interpreted
as chat. The current signed route returns a known `unsupported-capability` after
checking its actor/scope/profile/mode authority. It does not call the model,
resolve a credential or downgrade the request. Discovery never advertises this
route as streaming-capable, even when the profile declares streaming.

`StreamGuard` validates schema, stream identity, exact sequence and terminal
state before a consumer forwards an event. It admits at most 4,096 events,
16 KiB per text fragment, 1 MiB of emitted content and 32 unique tool calls.
Arguments must be an object, at most 16 KiB of serialized JSON, depth 16 and
1,024 nodes. Rejected events do not advance state. Completion retains usage and
reason; failure can follow visible text and ends the stream. Transport still
owns deadline, cancellation, buffering and total wire-byte limits. A missing
terminal event means incomplete output. Neither reconnect nor partial failure
authorizes automatic inference replay or claims a refund.

Tool proposals preserve the provider's call ID exactly. Their name/arguments
are untrusted data, not an execution request or approval. A future supported
tool route must resolve the registered tool, validate its argument schema,
reauthorize actor/tenant/grants, enforce approval/quotas and journal the effect
under an execution-owned durable identity before dispatch. Stream-local duplicate
rejection is not durable deduplication. Rig must never execute the proposal
autonomously. Addendum 5 owns that executable workflow.

`ContinuationReference` is an opaque native-store lookup handle, schema version,
full scope, profile and expiry. Its binding validator rejects scope/profile or
expiry mismatches; its debug representation omits the handle. This validator
does **not** authenticate a handle. A supported continuation route must use
unpredictable handles, protected provider-state storage and fresh authorization
on lookup, rotation and deletion. Provider internals never become ordinary
worker JSON. The storage/lifecycle implementation remains addendum 5 work;
continuations are unavailable today. Tool arguments are also redacted in debug.

`value-secrets::key_provider::KeyProvider` is the native
`fastgentic.envelope-key@1` contract: independently authorized wrap, unwrap and
rewrap over zeroizing DEKs and scoped canonical AAD. Vault Transit implements it,
and the existing seal/open/rewrap operations consume that implementation. The
persisted envelope shape and AES-256-GCM algorithm remain compatible. Wrapping
uses an independently controlled, non-exportable encryption key; it is separate
from the unchanged signed Ed25519 `resolve`/`sign` contract. No signing authority
is inferred from encryption or vice versa. The trait is suitable for another
native KMS implementation; none is claimed. Signed key-provider transport,
packaged backend loading and complete database/Vault recovery remain addendum 4
requirements. Raw DEKs are not application-facing wire values.

The real signed worker/carrier/native Rig/HTTP/SQLite slice establishes the
addendum-2 boundary. Native streaming and envelope tests establish their stated
local slices; they do not establish all addendum-5 modes or cloud operation.
The architecture ADR and later addenda retain those operational gates.
