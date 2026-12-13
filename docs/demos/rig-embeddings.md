# Named embedding profiles and policy indexes

The model adapter provides a dedicated `embed` operation for Ollama and
OpenAI-compatible embedding endpoints. It uses genuine Rig 0.44 embedding calls.
Enable `embeddings` in both the named profile and deployment grant. Keep the
endpoint in the operator's approved endpoint registry; a worker supplies neither
URLs nor credential values.

A profile's optional `embedding` settings look like this:

```json
{
  "revision": "policies-r1",
  "dimensions": 384,
  "preprocessing": "utf8-l2-v1"
}
```

Set the model and dimensions to values the configured endpoint actually supports.
The configured revision must change when model weights behind an alias change.
It identifies the operator's configuration; it does not prove upstream weights.
Old profiles without these settings retain their existing chat behavior and do
not acquire embedding support.

Requests include `schema_version: 1`, `operation: "embed"`, the profile name,
its full embedding identity and 1–16 input strings. Each input is limited to
8 KiB; the batch is limited to 64 KiB and 32,768 vector elements. Replies contain
normalized finite vectors, full scope, model identity and reported token usage.
A different current identity returns `reindex-required` before credential lookup
or model access. Credential resolution remains scoped, fresh and bounded by the
shared operation deadline. There is no automatic inference retry.

The separate signed `fastgentic-policy-index-provider` implements existing policy
index operations with this route. Its read-only `/binding/config.json` fixes
`schema_version`, `actor`, full `scope`, `profile` and embedding `identity`; its
private writable `/data` is a new mount. It requires `fs:policy-index`, index
read/write grants, document ACL grants and the model route's own embedding/profile
grants. Unauthorized documents are filtered before query inference or disclosure.
Citations keep `id`, `version`, `text` and the embedding identity digest.

An identity change stops queries and writes until an operator explicitly requests:

```json
{"op":"reindex","expected_embedding":"OLD_IDENTITY_DIGEST"}
```

That operation additionally requires `index:reindex` and access to every live
document. It preserves document versions/deletions and replaces the index only
after all new vectors validate. The old Ollama provider and indexes are retained.
See [migration and crash recovery](../adr/0032-versioned-rig-policy-index.md).

This is an explicitly selected provider integration. Stock released demo packages
have not yet migrated to it. Controlled local HTTP protocol fixtures are separate
from live provider or cloud qualification; no paid account is required for tests.

Register `policy-index-runtime.wasm` as route `policy-index`, contract
`local.policy-index@1`, without file grants. Register the index provider as route
`policy-index-store`, contract `local.policy-index-store@1`, with the binding and
data mounts above. Grant `invoke:policy-index-store` to the orchestrator as well
as its model route permissions. The internal prepare/finish protocol rechecks
ACLs and rejects concurrent state changes before committing vectors. It keeps
exclusive filesystem ownership outside nested model dispatch.
