# Draft contracts — validate and implement, not frozen ABI

## Canonical application definition (illustrative)
```json
{
  "schema_version": "1.0",
  "application_id": "conveyancing",
  "version": "1.0.0",
  "capabilities": {
    "review": {"kind": "fastgentic.human@1", "config": {}, "input_schema": {"type":"object"}, "output_schema": {"type":"object"}, "effects": "external_work", "permissions": ["case.review"]}
  },
  "exports": {"review": {"protocols": ["mcp", "http"]}},
  "schemas": {}, "ui": {}, "policies": {}, "dependencies": {}, "triggers": {}, "tests": {}
}
```
Use a generic capability map rather than fixed top-level sections for each kind; designer may group by kind. Example schemas above are placeholders only; production capability schemas must constrain actual inputs and outputs. Resolve references and reject ambiguous IDs, unknown fields where appropriate, incompatible contracts and missing mappings. Lockfile records component digest, WIT world, version and dependency graph. No secrets in JSON.

## Infrastructure definition
```json
{
  "schema_version":"1.0", "profile":"local",
  "providers":{"execution-store":"sqlite@1","sql":"sqlite@1","artifacts":"filesystem@1","workforce":"local-workforce@1"},
  "adapters":["http@1","mcp@1","mcp-apps@1"],
  "bindings":{}, "policies":{}, "dependencies":{}
}
```
Names resolve through locked manifests. Environment configuration and secrets injected separately. Provider contract compatibility validated before activation. Use generic dispatch across host boundary; typed WIT interfaces inside composition where possible.

## WIT sketch
This is pseudocode for design discussion, NOT compilable WIT. Generate and test real WIT using pinned P3 tools in PR-01.
```
application.describe() -> manifest
application.step(context, input-or-resume-event, checkpoint?) -> async step-result
application.export-definition() -> bytes
application.resource(resource-id) -> async stream<byte>
provider.invoke(context, contract-id, operation-id, payload) -> async result<payload,error>
adapter.start(config) -> async result
host.dispatch(grant, target, payload, effect-id) -> async result
host.subscribe(grant, event-filter) -> subscription-reference
```
No raw guest pointers, cross-store resource handles or guest-supplied trusted actor identity. Separate streaming interface from durable state. Specify stream backpressure, bounded buffers, cancellation and disconnect semantics. All errors typed: invalid-input, denied, unavailable, conflict, timeout, unknown-effect, incompatible, internal. Retryability explicit; redact details.

## Execution record
Fields: execution_id, tenant_id, parent_id, application_digest, capability_id, actor_ref, policy_ref, state_schema_version, status, revision, checkpoint_ref, event_cursor, lease_fence, deadline, effect_journal_ref, output_ref, trace_id. Status: runnable, running, waiting, completed, failed, cancelled. Human substates live in capability state. Events include event_id, source, tenant, execution, expected revision, type, payload_ref, timestamp and authenticated producer. Store transition + outbox atomically; deduplicate; resume only after authorization. Record effect intent before dispatch, receipt after dispatch; reconcile ambiguous outcomes. Test crash before/after each boundary.

## Artifact reference
Immutable artifact ID/version, content digest, media type, byte length, storage reference, classification, provenance and parent version. Access through scoped provider, never arbitrary filesystem path. Scan uploads, validate media type, enforce size and retention. UI action envelope includes action ID, execution ID, expected revision, artifact version, idempotency key and payload; actor derived server-side.

## Extension manifest
Required: kind ID/version, definition JSON Schema, runtime digest/world, optional lowering digest, provider contract requirements, effects, execution semantics, permissions, conformance suite. Registry discovers manifest; compiler has no kind-specific branches. Adapter and provider manifests declare contract versions and required grants. Test unknown kind and new extension without host or compiler source changes. Generic compiler extension loading may be added once the basic manifest-driven path works; no native build hooks.

### Execution inspection and A2A input binding

The signed SQLite execution-history provider accepts `{"op":"inspect_effects","execution":"…"}` under the existing `local.execution-history@1` contract. The same actor, tenant, read-only mount and observation permissions used by `observe` apply. The response contains the execution revision, up to 32 effect IDs with target and journal state, and a `more` flag. Set `after` to the last effect ID to continue in lexicographic order. Fetch a new complete snapshot after a revision change. A receipt records a returned operation. Business success is established from its authoritative record. This projection omits effect inputs, receipts and credentials. An invoice reviewer can use the same operation for an owned invoice execution.

A signed A2A binding can map a validated message ID to an application input using `message_id_field` alongside `input_field` for the message text. For example, an invoice intake flow can set these to `request_id` and `description`. A2A message IDs are caller-supplied correlation data and convey no authority. Existing profiles retain their text mapping. Task ownership, target grants and actor restrictions continue to apply.

The same observer accepts `{"op":"list_owned"}`. It returns up to 16 execution IDs, routes, revisions and statuses for the current tenant and actor. Supply the final ID as `after` when `more` is true. IDs sort lexicographically. Refetch the first page when discovering new cases. No business payloads, credential fields or delegated scopes are returned.

Signed observer grants may opt into individual result fields. `observe-field:<target>:<JSON pointer>` exposes only the named scalar from a completed receipt. Strings are capped at 256 bytes and at most 16 pointers are evaluated per effect. An independent `observe-input-digest:<target>` grant exposes the journal input digest to the trusted observer. The local console tests candidate synthetic inputs against the digest and sends only a match to the browser. Unscoped observers receive metadata alone. For example, an invoice observer can authorize `observe-field:approval:/decision` without exposing the invoice document.
