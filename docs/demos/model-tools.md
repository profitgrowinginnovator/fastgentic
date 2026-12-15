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
