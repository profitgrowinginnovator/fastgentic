# Real Rig embeddings and signed RAG qualification

Executed on Apple Silicon macOS, 2026-12-13, Rust 1.97.0, pinned
nightly-2026-12-05/WASI SDK 34.0. Native builds used two jobs, no incremental
compilation and dev/test debug information disabled. Protocol fixtures are
controlled local HTTP services; actual Rig conversion, signed P3, database,
identity, Vault, native process and execution journal are genuine. No paid model
service or production credential was used.

The neutral embedding operation has its own capability and request DTO, never a
chat prompt. Versioned identity binds provider/model/configured revision, width
and normalization. Configured revision is an operator assertion, not proof of
remote model weights. Mismatches request explicit reindex before credentials or
inference. Vectors must be finite, nonzero and correctly sized; results contain
normalized vectors, exact scope/identity and reported usage without raw provider
responses or credentials.

Rig 0.44 drops OpenAI response indices. The adapter checks the retained raw wire
indices/numbers and reorders its actual decoded vectors. Missing/duplicate indices
are rejected. Rig's width/decode failures become known invalid output rather than
success. HTTP ambiguity remains non-retryable unknown effect. Tagged JSON float
round-trips also work with Rig's arbitrary-precision JSON feature enabled.

The signed RAG path preserves `local.policy-index@1` operations/citations with a
stateless orchestrator and separately signed index store. File admission remains
exclusive: prepare/finish release filesystem resources before model dispatch.
Finish repeats authorization, checks current index state and validates all model
results before atomic replacement. Existing Ollama code and indexes are untouched.

Executed checks (all final commands exited 0):

- `cargo test --locked --offline -p fastgentic-provider-contracts --lib`:
  **23 passed**, including legacy profile JSON without embedding settings.
- Native SDK suite with `--features signed-database --lib --test native_protocol
  --test discovery_protocol --test structured_protocol --test stream_protocol
  --test embedding_protocol --test database_protocol --test deployment_cli`:
  **28 passed**. Expanded embedding-index cases subsequently passed separately:
  **2 passed, 0.22s**. Both Ollama `/api/embed` and OpenAI `/v1/embeddings` use
  actual Rig calls; denied actors/tenants/tokens and reindex-before-secret checks
  produce no unauthorized inference.
- Actual signed `signed_rag_uses_real_rig_vectors_and_explicit_authorized_reindex`:
  **1 passed, 88.37s**. Real P3 worker/orchestrator/store/model carrier, native Rig,
  CLI-managed refreshed profile and durable SQLite journal. Checks include stale
  write refusal, corrupt stored vectors, ACL filtering before inference, model
  and dimension change, explicit reindex permission, unchanged document version,
  citation identity, deletion and duplicate completed execution conflict. Four
  actual embedding calls; rejected cases and replay add none.
- Actual signed `actual_signed_embeddings_database_profile_and_credential_rotation`:
  **1 passed, 204.05s**. Real TLS PostgreSQL/OIDC, protected JWT assertion, signed
  Vault envelope-key provider and fresh model credential resolution, through both
  the SDK library and actual schema-3 process. Profile/credential rotation,
  revocation before SQL/assertion, usage and journal/table/WAL/diagnostic plaintext
  scans passed. The profile model changes in lockstep with the expected identity.
- Actual P3 carrier, index store and stateless runtime compile and async component
  validation passed. SHA-256:
  - carrier: `d3e08ecb68166922acc3fbba198bde32fad8f17fe0e13992afe6d926daaf2896`
  - index store: `9dda0fb3f3e9713991b412e60b69ccad7ce1185dbb22cd3a51bfe2fd78184170`
  - orchestrator: `ba6f9cbf04e527a5f0cad5d70bb219d371e6f13557a15a613cb3423e3f046162`
- Root carrier/contracts/index and SDK all-target Clippy `-D warnings`, formatting
  and workflow Actionlint passed. Root/SDK advisory audits passed; root retained
  its four existing allowed warnings. All 453 root and 364 SDK registry
  name/version/checksum tuples are unchanged. New dependency edges use existing
  pinned SHA-256 only. All original 110 guest sources remain unchanged; the source
  inventory now contains 130 entries. Kernel/compiler/host/WIT are unchanged.

Earlier attempts exposed real issues: the initial SDK fixture caught Rig's dropped
indices; the first file-owning RAG provider hit the kernel's intentional nested
call denial; a subsequent run exposed failed nested calls becoming uncertain
journal effects. The final split provider records known domain rejections as
completed transport receipts and retains unknown-effect failures for ambiguous
model/write outcomes. No kernel rule, fixture assertion or retry gate was weakened.

The local index is bounded to 64 documents/1 MiB and does not claim distributed
storage or HA. A crash-retained writer marker requires explicit operator recovery;
see ADR 0032. Live provider/cloud, public CLI/demo migration, credentialed streams,
tools and protected continuations remain separate work. Addendum 5 remains open.
