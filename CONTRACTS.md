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

## PR-20 bounded operator inspection

`local.execution-history@1` adds `inspect_graph`, `inspect_effects`, and `inspect_events` to its existing read projection. Signed profiles require `fs:history` and `execution:observe-own`; graph access additionally requires `execution:inspect-own` or `execution:inspect-tenant`. Tenant inspection is an explicit operator grant. Ordinary observation remains actor-owned. Foreign tenants are always denied. Parent links are returned only when the parent is independently authorised. Graph pages contain at most 16 nodes; effect/event pages at most 32 rows. Cursors are bounded and ordered. No inputs, checkpoint bytes, credentials or complete effect receipts are returned by these operations.

Scalar effect metadata requires an explicit `observe-field:TARGET:JSON_POINTER` grant in both caller and signed profile. At most 16 pointers, strings up to 256 bytes, numbers and booleans are supported. The showcase adapter further allowlists model identity/status, token counts and retrieval reference ID/version/embedding identity. It excludes generated text, source text, prompts and hidden reasoning. Missing timings, model cost and provider versions remain unavailable. A receipt establishes an effect-journal observation, not business success.

`ExecutionGraph@1`, `ExecutionDetail@1`, `TraceTimeline@1`, `ArtifactInspector@1`, `ProtocolInspector@1`, and `MetricsSummary@1` are versioned presentation catalogue components. They validate bounded inputs; execution changes, role/source changes and sign-out clear cached private data. The embedded SDK `/effects` operation remains owner-scoped. The separately authenticated operator adapter runs only fixed signed read queries and cannot invoke arbitrary capabilities. Owned-process restart controls require injected disposable handles and durable operator audit; no PID or shell command is accepted over HTTP.

Scenario manifest schema 1 declares synthetic actors, allowed operations, fixtures, seed, clock profile, prompts, expected terminal states, budgets and session-only reset scope. Scenario execution uses authenticated clients, journals intent before dispatch and receipt afterward, and stops on uncertainty. Recorded replay is read-only and labelled; it cannot be advertised as fresh inference. A new-store bounded workforce SLA profile requires explicit signed opt-in and schema provisioning; ordinary existing stores are not migrated automatically.

## Operator history and metrics

The signed SQLite history provider implements the additive [execution audit contract](docs/adr/0052-execution-audit.md). The existing read-only profile must grant invocation, filesystem history, execution observation, tenant inspection and `audit:read`. The operator can request `inspect_operations` for the latest 32 observed starts or `inspect_audit` for one opaque execution handle with a nullable checksum cursor. A page contains at most 16 entries. A changed or incomplete chain invalidates the current snapshot. `export_audit` additionally requires `audit:export`. Readers can already see individual entries. Export grants authorize the export operation and cannot prevent copying visible evidence.

A custodian can sign the UTF-8 bytes of `fastgentic.audit.v1` followed by one zero byte and the exact downloaded JSON, using a distinct Ed25519 key. Retain a trusted public key, execution handle and expected head independently. The SDK function `verifyAuditCheckpoint` checks this detached signature, expected identifiers and sequence links for up to 256 events and 1 MiB. It fails closed when Web Crypto lacks Ed25519 support.

The resident HTTP service exposes GET /metrics only with FASTGENTIC_PLATFORM_METRICS=1. This process-wide JSON snapshot requires the explicit platform:metrics operator scope and current bearer authorization. Never grant it to tenant observers. Seven scalar counters and gauges cover invocations, failures, cumulative nested invocation microseconds, dropped diagnostics, cache hits, compilations and retained source bytes. No request or tenant labels. Counters reset on restart. FASTGENTIC_DIAGNOSTICS_EVERY=N enables a 128-entry stderr drain with deterministic one-in-N trace sampling. Configure stderr rotation externally. Sink loss, full buffers and shutdown can discard observations. Avoid forwarding unrelated stderr to collectors.

## Business events

The [operator contract](crates/events/README.md) accepts a closed CloudEvents 1.0 structured JSON profile. Required attributes are specversion, id, source, type, subject, tenant, dataschema, time (RFC 3339), correlation and data. Causation is optional. Source and schema use bounded URNs or HTTPS identifiers. Schema ends in a positive integer version after a colon or slash. Event identity combines tenant, subscription, source and ID. A repeated canonical envelope and schedule reuse the first admission. Changed content conflicts.

Version 1 signed subscriptions declare exact scalar fields (text, integer, boolean), equality filters, target-to-source mappings, optional ordering key, workflow and policy pins, retries, dead letter and optional successful output projection. Limit plans to 16,384 bytes, events and mapped inputs to 12,000 bytes, maps to 32 declared fields, text values to 2,048 bytes and attempts to 1–10. Reject unknown attributes, invalid grants or incompatible versions. Internal sources under urn:fastgentic: require a committed emission. See [delivery semantics](docs/adr/0053-business-events.md).

The [local delivery inspector](crates/events/README.md#inspect-local-deliveries) checks the tenant and subscription grant for each page. A request covers up to fourteen days and returns at most 32 delivery receipts with subscription pins, timestamps, state and retry counts. The cursor is the last receipt. A delivery summary uses the same grant and time window to count pending, completed, retried pending and dead deliveries and measure oldest pending age in one snapshot. Windows above 4,096 admissions fail instead of returning incomplete counts. The operator can inspect a disconnected journal without exposing event payloads or granting replay.

## Federated gateway authentication

A gateway can opt into [external identity](docs/operations/oidc.md) at deployment.
The HTTP bearer interface stays unchanged. Verified issuer, client and subject map to
one deployment identity. Tenant, required membership, current grants and expiration
remain mandatory. Only humans can use interactive turn, presentation and delivery
operations under this profile. Scope claims never add host permissions.

## Presentation offer lookup

An authenticated POST to `/presentation-actions` accepts either the original
single `execution` or a single `executions` array of 1–24 distinct execution
IDs. The plural response contains an `offers` array of execution, revision
and signed action references. It omits unknown, unavailable and unauthorized
candidates without per-ID errors. The single form retains its redacted
denial. A failed store read must never become an empty successful result.
Results are independently authorized reads, not a cross-execution snapshot.
Submitting an action always rechecks the principal, grants, pinned definition
and current revision. See [the decision](docs/adr/0078-presentation-offers.md).

## Scoped authorization

The [signed authorization profile](docs/operations/authorization.md) narrows
authenticated grants through a native [decision interface](crates/kernel/src/access.rs).
Policy schema 1 binds the tenant, actor, operation, target, component digest,
execution and input digest. Verified approvals cover this request and a single
policy digest. Current authorization is applied before effect replay and execution.
The [trust decision](docs/adr/0055-authorization.md) describes compatibility.

## Structured requests in fastgentic.flow@1

The source-tree flow validator and runtime support an optional `request`
object on a `call`. Keep `input` empty when supplying a request. With no
request, flat mappings keep their original encoding. Use a matching validator
and runtime when signing a new definition. Existing installed artifacts
retain their pinned component versions.

The signed object fixes all member names, arrays and literals. A leaf such
as `{"$field":"case_id"}` copies the typed value of a known flow field.
The leaf has no siblings. Text is never parsed as JSON or a second template.
Object keys must be identifiers. Literal numbers must fit signed 64-bit
integers. Limit each literal string to 4096 bytes, the tree to 128 nodes
and eight edges in depth, and the compact template and expanded request
to 8192 bytes each. Sort object keys before dispatch. A failed substitution
cannot issue an effect. The same rules apply to child calls. Runtime
permissions and provider checks remain mandatory.

See the [read-only receipt flow](examples/travel/recovery.json). No
credential or connection address is taken from its caller.

## Deterministic rules in fastgentic.flow@1

A `rules` step declares `version: 1` and a `bindings` object with one to
eight output field names. Each binding reads only fields definitely
assigned on entry, including declared inputs. Siblings read the same
snapshot. All results become visible together at the next action. Use
consecutive steps for dependencies. The compiler rejects undeclared
fields, unknown rule kinds, mismatched types and unsupported versions.

| Kind | Contract |
|---|---|
| `cel` | `source` accepts signed integer, boolean and text scalars. Use checked integer +, -, *, /, %, integer ordering, same-type equality and inequality, boolean operators and same-type conditional arms. No member access, collection expressions, external functions or floating point. Limit source to 256 UTF-8 bytes, parser depth to 16, AST depth to 12 edges and nodes to 48. |
| `decide` | One to eight ordered rows with boolean CEL `when` and literal `value`. First match wins. A typed literal `fallback` is required. |
| `line_amount` | Multiply whole integer `quantity` by the exact decimal major-unit text field `unit_price` (same bounds as `rate`). The text field `price_currency` must equal the signed `currency`. Round once at line level using the declared scale and rounding mode, returning checked i64 minor units. Bind both price fields to an authorized lookup. Three units at 0.335 give 101 minor units with scale 2 and `half_away`, or 100 with `half_even`. |
| `money` | `amount` names an i64 field in minor units. Declare a three-letter uppercase `currency`, `scale` from 0 to 4 and a nonnegative decimal string `rate` with at most nine digits. Multiply once, round to the declared scale with `half_even` or `half_away`, then return checked i64 minor units of the same currency. Application authors maintain consistent denominations. No currency conversion is implied. |
| `days` | `start` and `end` name Gregorian YYYY-MM-DD text fields. Result is signed calendar days from start to end. |

Each top-level action has a 256-unit execution budget. Each visited action,
binding and tested decision row costs one unit. Loops require a declared
limit from 1 to 128. Fuel, memory, definition and 8192-byte checkpoint
bounds apply independently. Use `branch` with `reject` for constraints.
The guest returns invalid input for calculation failures, exhausted for
budget failures and incompatible for invalid persisted contracts. Use the
library's RuleError for typed authoring diagnostics.

A top-level `timer` names a nonnegative epoch-millisecond integer field
in `until`. An elapsed deadline proceeds immediately. Future deadlines
use the execution store's reserved timer channel. Existing `human_choice`
waits bind a producer, subscription, allowed answers and timeout.

A top-level `attempt` declares `target`, `contract`, projected `input`,
`attempts` (2 to 5 total), `delay_ms` (1 to 86400000) and boolean `into`.
Grant invoke permission for the named target. Map `idempotency_key` to
a text field with a stable unique value of 1 to 80 ASCII letters, digits
or underscores. The target must complete with exactly one field,
`disposition`, set to `applied` or `not_applied`. Only the latter permits
a retry. Exhaustion stores false so a subsequent branch can compensate.
Use a distinct effect path per attempt and the same projected input across
attempts. Unknown effects block for reconciliation.

See the signed [discount and tax](crates/compiler/tests/rules/pricing.json)
and [calendar and reservation](crates/compiler/tests/rules/schedule.json)
examples. The [storage fixture](crates/compiler/tests/rules/save.json)
simulates provider responses for qualification only.

## Portable records with fastgentic.sor@1

A record plan contains a namespace, an ordered history of one to eight
schema snapshots (versions start at 1), and one operation. Each snapshot
defines up to 12 entities with up to 20 typed fields each. Names use 1–20
lowercase ASCII letters, digits or underscores. Every entity provides a
text id, integer revision and boolean finalized flag. Use text, boolean
and signed 64-bit integer data. Portable text inputs are limited to 512
UTF-8 bytes without NUL. Keep monetary values in integer minor units of
one denomination per field. Apply explicit PC-06 rounding before storage.

Each entity can define unique and indexed fields, foreign references to
other entity IDs, and a bounded boolean CEL invariant. Relationships must
be acyclic. References and uniqueness include tenant and actor by default. For explicitly
shared namespaces, [case grants](docs/adr/0071-case-records.md) bind each
operation to a specific case within the tenant. A new
snapshot can add fields, entities and indexes. Optional backfill maps
entity names to new-field → prior-field mappings of the same type.

| Operation | Input and output |
|---|---|
| migrate | No input. Return version and pending count. Set dry_run to true for rollback. |
| transaction | Bind request_id and the arguments named by 1–16 changes. Omitted revision creates, a revision binding requires a matching current version. Write all declared fields. Set finalize for immutable data or delete with a revision and no values. Deleted IDs cannot be reused. Success returns committed=true. |
| get | Supply id. Return exactly one row with the declared alias-to-column projection. |
| list | Supply offset (0–1000000), equality filter arguments and optional literal search text. Sort by a declared field and break ties by ID. Return up to 25 projected rows and a more flag. Freeze writes during export or opt into stable pages. |
| report | Filter as for list and select one integer amount field. Return count and total with checked database range. |

A missing scoped get can return a completed null receipt internally when
the paired runtime and provider opt in to [empty read receipts](docs/adr/0079-empty-record-reads.md).
The application reports a conflict. Legacy provider requests omit the flag.

For mixed denominations use a grouped report. For example,
`"group":{"unit":"currency","by":"category","size":8}` selects two distinct
text fields and a page size of 1–8. Supply an offset as for list. Each row
contains unit, group, count, total in that unit and the total number of groups
in the filtered snapshot. The response includes rows and more. Results sort
by unit and then group. Freeze writes across pages or opt into stable pages. A report
without group must only aggregate one denomination.

For a list or grouped report, set `"stable":true` on the signed operation to
detect changes across pages. Start with `{"offset":0,"snapshot":""}` plus
the declared filters, search and case. Keep the returned `snapshot` and
repeat the same query with the next offset while `more` is true. Each
page includes `rows`, `more`, `offset`, `limit`, `snapshot` and `total`.
The outer total counts matching rows or groups, even past the last page.
A group's inner total remains its amount. Check for a restart instruction
before reading rows. On `{"restart":"conflict"}`, discard all pages and
restart at zero. On `{"restart":"limit"}`, narrow the query to at most
100 rows or groups. Both outcomes have no rows and can be journalled.
An invalid token format or a missing continuation is invalid input. Provider
byte limits still apply. See [stable pages](docs/adr/0072-stable-pages.md).

A transaction change may include a boolean CEL `when` expression in its
signed plan. It can read `record_id`, `before_<field>` on update or delete,
and `after_<field>` on create or update. An unknown field or non-boolean
expression invalidates the plan. A false guard conflicts and rolls back the
entire transaction including its receipt. See the
[transition decision](docs/adr/0069-guarded-record-transitions.md).

Use list/get as typed export and transaction as validated import. Review
the proposal from the following authoring command before adding the plan
grant to the extension, application call chain, identity and provider.
Supply a dedicated PostgreSQL schema named fastgentic_records owned by the
record service. No per-application SQL files are needed for this shape.

```sh
cargo run --locked -p fastgentic-compiler --example record-plan -- examples/invoice/records.json
```

See the [invoice write](examples/invoice/records.json), [related stock
import](crates/compiler/tests/records/stock.json) and [trust and migration
decision](docs/adr/0057-record-plans.md).

## Decision operations and tool proposals

The candidate [decision contract](crates/provider-contracts/src/model/decision.rs)
is a signed external call to `local.decision@1`. The operation accepts exactly
the policy's scalar inputs. A scoped configuration read selects the versioned
question and model. The plan grant binds canonical JSON. The reply identifies
the provider, model, profile, question ID, question version, plan digest,
input digest and available usage. The enclosing execution journal binds the
step and stores the reply before any downstream rule runs.

A flow must inspect `abstained` before consuming `choice`, `score_millis`
or `statement`. These projections keep their types on abstention. Their
placeholder values are empty text, -1 and false respectively. Only `answer`
preserves the original precision. On abstention it is null. A missing
confidence value never meets an explicit threshold. Unknown outcomes require
reconciliation. Malformed data cannot approve a request.

An authorized dynamic read can return a [citation](docs/adr/0074-read-citations.md)
with the approved scalar. The citation binds the retrieved projection to
the caller and tool plan. Only a separate reviewer can decide the request.

A worker with a required read projects a single approved scalar into a
local-only chat turn. A proposed dynamic write must return to an independently
authorized flow for approval. The proposal grants no execution authority.
See [model tools](docs/demos/model-tools.md) and the
[decision ADR](docs/adr/0058-decision-models.md) for scope and limitations.

### Signed schedules and the SDK

The [version 1 schedule schema](schemas/schedule.schema.json) is embedded in a signed event subscription. See the [operator contract](crates/events/README.md) for the four target declarations, calendar rules, release pin and service permissions. The submitting identity must still have authority when queued work starts. Resuming an existing execution preserves its pin. A business event uses a flow consumer. An agentic worker needs an explicit completed outcome before the event journal can publish a success follow-up.

The shared SDK accepts authenticated list and control requests at `POST /schedules`. The inspector sees a bounded projection of authorised schedules. A control includes the ID, signed revision and observed generation. A stale request requires a fresh read. A connection failure after submission is an unknown outcome. Read back the journal before considering another change. The operator signs plan changes outside the browser.

## Application deployment discovery

A signed version 2 descriptor binds an installed-runtime launch plan and the exact root component through its authenticated publication. Discovery reads only bounded WASI P3 exports. If both exports declare deployment metadata they must agree. Scoped input requirements cannot grant access. See [ADR 0070](docs/adr/0070-application-discovery.md).

### Discovering assigned presentation actions

POST to the existing presentation-actions endpoint with
`{"executions":{"route":"orders","subscription":"review"}}`.
Each name uses 1–64 ASCII letters, digits, underscores or hyphens.
The current tenant and principal come from authentication. Require
`discover:orders:review` and `deliver:review` plus authorization for each
returned action. The response contains an offers array with execution,
revision, actions and submitter. More than 24 waiting candidates fails
the query. An error never means an empty queue. Explicit ID requests
retain their prior response shape. See [ADR 82](docs/adr/0082-scoped-wait-discovery.md).
