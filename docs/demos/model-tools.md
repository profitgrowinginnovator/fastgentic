# Models that propose tools

Use named model profiles to let an assistant propose an operation while
Fastgentic controls whether it runs. The source-checkout adapter supports actual
Rig 0.44.0 tool conversion for Ollama and OpenAI-compatible protocols. A model's
ability to use tools still depends on that model; capability declarations are
operator settings, not a successful live-model probe.

Build the separate native adapter as described in
[the backend guide](signed-model-backend.md). The native kernel, compiler and
runtime WIT contain no Rig types or new model-specific branches. This operator
path is separate from the existing prepared website demos: their published
Ollama assessment/embedding bindings continue to work unchanged. Installing the
public CLI alone does not install this source adapter.

## Install a profile and tool definitions

Select a scoped profile through `profile_config` for a schema-2 local development
deployment, or the fresh signed SQL configuration binding for schema 3. The
profile and deployment must both grant `tools` and `continuations`. Add
`structured` when a final `schema_binding` is requested. These permissions do
not imply `chat`, secret access or permission to execute a tool.

Add these fields to the private adapter deployment JSON, using an existing
operator-owned directory with mode 0700:

```json
{
  "tool_definitions": {
    "lookup-policy": {
      "description": "Read an authorized policy citation",
      "parameters": {
        "type": "object",
        "properties": {"id": {"type": "string"}},
        "required": ["id"],
        "additionalProperties": false
      }
    }
  },
  "continuation_directory": "/private/operator/model-continuations"
}
```

This is a deployment fragment, not a complete descriptor. Keep the authenticated
gateway token, allowed endpoint bindings, actor, full scope and permitted secret
handles from the backend guide. Only the native resolver receives a freshly
authorized credential. Worker input cannot install tool definitions, endpoints,
credentials or approvals. The signed carrier binding must allow each tool name
and its context must grant `model:tools`, `model:continuations`,
`model:profile:PROFILE`, `model:tool:NAME`, plus the chosen schema grants when used.

A version-1 `tools` request names `profile`, `prompt`, `max_output_tokens` and a
bounded `tools` array. A `proposed` reply returns validated names, arguments,
call IDs, usage and an opaque continuation reference. A later request supplies
that reference and matching `results` entries (`call_id`, `name`, `output`).
Results are untrusted data. They confer no execution or approval authority.
Optional `schema_binding` selects an installed final-output schema; Fastgentic
validates the final JSON locally and reports `invalid-output` with usage on
failure. This does not promise vendor-side schema enforcement.

## Approve and execute through the signed runtime

The separately signed `tool-agent-runtime.wasm` uses `local.tool-agent@1` and
reads `tools.CAPABILITY` through the existing scoped configuration provider.
Its policy binds a profile, optional schema, maximum turns/tools/output tokens,
and a tool map. Each entry fixes its target, contract, effect classification,
exact permitted proposal arguments and constant dispatch input. It is a bounded
integration runtime, not a general tool expression language.

Every proposal requires `tool:execute:NAME`, `tool:approve:NAME` and the target's
`invoke:TARGET` grant. The runtime validates the whole batch and quotas, reserves
a remaining model turn, then returns a durable approval checkpoint before any
tool dispatch. This is **explicit scoped preapproval**, not a human signature or
professional attestation. Human tasks retain their existing assignment and
attestation rules. Restrict the approval grant accordingly.

On resume, actor, tenant, execution, grants and configuration source/version must
still match. Policy removal, replacement or revoked scopes deny execution.
Generic kernel dispatch records intent and receipt under stable effect IDs;
completed executions do not call the model or tool again. If a model or tool
operation becomes uncertain, the execution stops without an automatic retry.
A final model failure after a successful write does not undo that write or
authorize repeating it. Inspect the actual effect record for reconciliation.

## Continuation custody and recovery

Provider-native messages and opaque fields stay in private native files; only
random 256-bit references cross the signed application boundary. Each lookup
checks actor, full scope, profile, provider/model, endpoint and exact installed
tool/schema definitions before fresh credential access. Consumption is atomic
and single-use across process restarts. An attempted continuation is never
silently resubmitted after an ambiguous HTTP failure.

The storage format is version 1, bound to `rig-0.44.0@1`. Files are owner-only
0600 beneath an owner-only directory, with no-follow directory-relative access
and fsync. This is OS-protected storage, not encryption at rest. Retain the
private directory across adapter restarts; do not copy it into worker exports,
diagnostics or public artifacts. Store limits are 256 records, 64 KiB per record,
1024 directory entries, and a five-minute tool-turn lifetime. Capacity admission
removes only recognized expired records owned by the same actor/scope/profile;
foreign, unknown or corrupt files are preserved and can cause fail-closed
capacity exhaustion. Never delete a live claim to force a replay.

This storage path is qualified on Unix. Windows fails closed until private-file
ACL custody is implemented and tested. It is not shared distributed storage.
For a Rig/format upgrade, drain active references on the old adapter or let them
expire; keep its private data and executable available until drained. No silent
history migration occurs. A rollback cannot make a consumed reference reusable.

The automated checks use real Rig, signed P3 components, durable SQLite effects,
and a production-style signed PostgreSQL/OIDC/Vault boundary against controlled
model HTTP fixtures. They require no paid model service. Live vendor inference,
Windows custody and deployed-cloud qualification are separate from these tests.

A tool policy can set `model_route` to select a deployment's signed
`local.model@1` carrier by route name. The runtime requires
`invoke:<model_route>` as well as the existing model capability and
profile grants. This allows a flow to use one carrier for Rig embeddings
and a different carrier for Rig tool completion. Existing policies use
the `model` route. Raw URLs and credentials remain in the authorized
provider bindings.

## Typed tools and decision models

The [candidate native adapter](../../spikes/rig-workers/Cargo.toml) uses Rig 0.47.2. See the [rollout limits](../adr/0058-decision-models.md). The original 0.44 service cannot run decision requests.

A tool can bind parameters alongside constant arguments. Every parameter is required. The worker rejects additional arguments, duplicate destinations and collisions with fixed input fields. A read-only record lookup could use this binding in the tools map.

```json
{
  "target": "lookup",
  "contract": "local.lookup@1",
  "effects": "read-only",
  "arguments": {},
  "parameters": {
    "id": {"type":"identifier", "destination":"record"},
    "count": {"type":"integer", "min":1, "max":5, "destination":"limit"}
  },
  "input": {"operation":"search"}
}
```

The provider's installed tool schema must independently describe the proposed arguments. The destination capability still checks access to each record. Other scalar types are boolean, text with max_bytes, and choice with options. Set required_read to the name of a read-only tool to run it before the first model turn. Supply arguments beside the prompt. Set result_field to the validated scalar field whose value must be returned even if the LLM disagrees. This projection and an LLM output schema are mutually exclusive.

A [decision guest](../../components/providers/model-adapter/src/bin/decision-runtime.rs) receives only the state object. For a capability named judgment install the following nonsecret configuration as decision.judgment using the scoped config CLI.

```json
{
  "schema_version": 1,
  "route": "judge-model",
  "profile": "triage",
  "provider": "ollama",
  "model": "gemma3:latest",
  "schema_binding": "route-v1",
  "fields": ["message"],
  "max_output_tokens": 128,
  "question": {
    "id": "route",
    "version": 1,
    "kind": {"choice":["billing","technical"]},
    "instructions": "Choose billing for payments or refunds, technical for software problems."
  }
}
```

A score uses an ordered array of two to ten descriptions. A statement uses the string "statement". Each installed response schema requires id and answer. Jev additionally requires confidence_bps. Select the jev provider with an exact model version, scoped credential reference, a structured-only grant and the operator-approved System One URL. Use separate endpoints, tokens and bindings for chat and decision calls.

Bind decision:plan:DIGEST and tool:plan:DIGEST to their respective plans. DIGEST is lowercase SHA-256 of compact recursively key-sorted JSON encoded as UTF-8. The [signed integration test](../../crates/provider-contracts/tests/support/signed_tools.rs) demonstrates both grants, the private bindings and the [flow definition](../../crates/provider-contracts/tests/support/triage.json). Adding minimum_confidence_bps to the plan routes local results to review because there is no provider confidence. The flow binds choice and abstained together. The choice is empty on abstention and the raw answer is null. Reauthorize the updated plan with its new digest.

### Running the signed examples

For required reads, result_field is mandatory. The worker sends just that
field from the read to the chat model together with the original task.
Both required reads and tools using local.decision@1 require the LocalTools
operation on the chat route. The adapter restricts that operation to a
credential-free Ollama profile on a loopback IP. Keep cloud forwarding
disabled in the operator-managed daemon.

Map a score to score_millis in an integer flow field. A score of 1.25
maps to 1250. Map a statement to statement in a boolean field. Always map
abstained to a boolean and evaluate it first. A false statement and an
abstention need different handling.

The [review flow](../../crates/provider-contracts/tests/support/review.json)
demonstrates a proposal for one change and an independent approve or reject
event. Its output records that human decision, the request ID and policy
digest. It has no permission to perform the write. A subsequent writer
must recheck the proposal identity, current revision and authority.
The test binds the deployment's exact loopback address and policy digest
before signing. See the [local qualification](../evidence/PR-PC-08.md) for
the commands and installation boundary.

A discretionary decision must be the sole proposal in its turn. The worker
rejects a mixed batch before executing any proposal. The validated answer
is the only decision field returned to chat. Abstention stops the worker
and returns approval-required. A policy containing a decision cannot
include a preapproved constant write. A dynamic write remains a proposal
for separate authorization.

### Asking a model to prepare a record lookup for review

Use `review_read` when the caller supplies only a prompt. The worker asks the
local model for the arguments to one named read. For instance, a stock
search can accept a search term while the policy fixes the supplier and
page offset.

```json
{
  "schema_version": 1,
  "profile": "assistant",
  "review_read": "stock",
  "result_field": "more",
  "max_turns": 1,
  "max_tools": 1,
  "max_output_tokens": 256,
  "tools": {
    "stock": {
      "target": "inventory",
      "contract": "local.inventory@1",
      "effects": "read-only",
      "arguments": {},
      "input": {"vendor":"s", "offset":0},
      "parameters": {"query":{"type":"text","max_bytes":32,"destination":"search"}}
    }
  }
}
```

Install the matching stock tool schema in the adapter and grant only
the approved record search plan. The local adapter requests temperature
zero for local-only tool turns. Sampling can still vary. The tool registry
checks the model's arguments and the signed worker projects them into the
fixed operation. An empty response, a second proposal, a write binding
or an incompatible result fails closed.

The worker returns approval-required with the validated arguments, policy
digest, model identity, usage and one selected scalar. The record rows stay
out of the model's context. The [review flow](../../crates/provider-contracts/tests/support/stock_review.json)
maps those values to its checkpoint and waits for a separate principal.
The example records the review outcome only. No inventory mutation is
authorized. The test fills the permission list from the deployment before
signing. The empty list in the template grants no access.

### Optional local decision fallback

Add a local_fallback object to the decision plan. A valid example is

```json
{
  "local_fallback": {
    "route": "localjudge",
    "profile": "offline",
    "model": "gemma3:latest",
    "schema_binding": "route-v1"
  }
}
```

Use a distinct approved route and profile. Authorize the updated plan digest
and the local binding. The alternate model must support the same question
and receive the same state fields. Selecting a local model cannot satisfy
a requirement for provider confidence. On fallback the receipt identifies
the primary in fallback_from and the actual model in model. See the
[failover decision](../adr/0058-decision-models.md#explicit-local-failover)
for the exact failure conditions.
