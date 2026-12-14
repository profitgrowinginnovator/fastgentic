# ADR 0032: versioned Rig embeddings and policy-index migration

Status: implemented and locally qualified through real signed P3 components; see
[the executed qualification](../evidence/pr20-add/model-boundary/embeddings-rag.md).

The existing local policy index pins an Ollama model and 384 dimensions. Its
source and stored indexes remain intact. A separate signed P3 provider implements
`local.policy-index@1` upsert/delete/read/search and an explicitly authorized
`reindex` operation. It uses the unchanged journaled host dispatch to call the
signed model carrier's dedicated embedding operation. Rig remains native.

An operator-owned, read-only binding fixes actor, complete scope, named profile,
and versioned embedding identity. Identity contains provider, model, configured
revision, dimensions, and `utf8-l2-v1` preprocessing. Its digest identifies the
index and every citation. A configured revision is an operator assertion; remote
model weight verification is not implied. Operators must change revision when
changing upstream weights behind a model alias.

The provider uses a separate scope-hashed index file and never opens the legacy
index. Existing consumers retain their JSON operations and citation fields.
Activation requires explicit provider selection, signed grants and a new private
index mount. Populate that mount from authorized source documents. Do not copy
legacy vectors into it. Rollback selects the old provider and its original mount;
new writes are not silently copied back.

Model/revision/dimension/preprocessing changes return `reindex-required` before
query embedding or writes. `reindex` requires `index:write`, `index:reindex`, the
old identity digest and read permission for every live document. All replacement
vectors are computed through durable effects before atomically replacing the
index; document versions and tombstones survive. Partial or uncertain model
results do not change the stored identity. There is no automatic data migration.

The bounded local file backend serializes operations with an exclusive marker
on its private mount. A process crash can retain that marker: operations then
fail closed with conflict. The operator must stop all writers, inspect/reconcile
pending execution effects, and explicitly remove that task-owned marker before
resuming. This backend does not claim distributed leases, multi-host storage or
HA. Share neither its mount nor its binding between independent deployments.
A production SQL/CAS index backend would require its own qualification.

Rig 0.44's OpenAI embedding decoder ignores response indices. The adapter checks
the retained wire response for complete, unique in-range indices and valid numeric
vectors, reorders the genuine Rig results, then normalizes and validates them.
Malformed vectors never become successful RAG output. No vectors pass through a
chat prompt or completion interface.

## Exclusive filesystem admission

The first integration attempt demonstrated the existing kernel's intentional
refusal to nest a dispatch from a provider with filesystem resources. It returned
unknown effect and did not reach inference. The implementation therefore uses two
signed entrypoints: stateless `policy-index-runtime` exposes the existing contract;
`fastgentic-policy-index-provider` owns the new private index and exposes only
`local.policy-index-store@1` prepare/finish. The orchestrator mounts no files.

Prepare reauthorizes the document operation and returns bounded embedding inputs
and a digest of current index state plus target identity. The orchestrator obtains
genuine vectors through journaled model dispatch. Finish independently reloads
and reauthorizes the operation, checks that state/identity digest, validates all
scoped embedding replies and writes atomically. Concurrent change returns conflict;
there is no blind inference retry. The store never suspends while holding its
filesystem resources and never calls a model. Each batch respects the adapter's
vector and byte budgets. This preserves the unchanged kernel admission rule.
