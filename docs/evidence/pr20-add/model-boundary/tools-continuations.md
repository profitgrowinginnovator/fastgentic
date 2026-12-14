# Rig tool proposals and protected continuations

Qualification host: Apple Silicon macOS, 2026-12-13, Rust 1.97.0;
P3 nightly 2026-12-05 and WASI SDK 34. Builds use two jobs, no incremental
compilation, reduced native dev/test debug information and Homebrew pkg-config.
Actual Rig 0.44.0 converts controlled Ollama/OpenAI-compatible HTTP responses.
The model HTTP peers are protocol fixtures, not live inference. Signed P3
components, kernel, SQLite/PostgreSQL, OIDC, Vault, CLI and native processes are
real. No paid service or production credential is required.

## Executed results

- Native SDK regression: **36 passed**, exit 0. This includes two genuine Rig
  tool tests and three real private-storage tests, alongside chat, discovery,
  streaming, structured output, embeddings, database protocol and deployment
  process regressions. Both provider protocols preserve provider-native opaque
  fields across a reopened private store while public results omit them.
  Unknown tools, invalid arguments, wrong scope/profile/grants, reused/expired
  handles, symlinks, insecure permissions, schema-invalid final JSON and model
  outage fail closed. Same-scope expired-record cleanup preserves foreign data.
- Neutral contracts: **25 passed**, exit 0. New cases reject worker-selected
  endpoint authority, unbound/duplicate tool results, mismatched full scope,
  expired references, unregistered proposals and disagreement between final JSON
  text and its validated value. Debug output redacts private prompts/results.
- Actual signed PostgreSQL/OIDC/Vault tools integration:
  `actual_signed_tools_database_rotation_continuation_and_revocation`,
  **1 passed, 203.72s**, exit 0. Two configured model/credential revisions and a
  continuation require three fresh workload assertions; a separately started
  schema-3 adapter resumes private library history and obtains fresh authority
  for its fourth model request. Completed replay does not infer again. Revocation
  is denied before SQL/assertion access. Public journal, diagnostics, independent
  PostgreSQL tables and a real WAL segment contain no fixture credential.
- The signed durable tool workflow passed in 181.29s, then its final-output
  schema extension passed in 182.61s. The final rebuilt/snapshotted source passed
  in **183.94s**, exit 0. It covers missing approval, batch quota,
  policy tombstone, revoked approval scope, actual write, process/kernel restart,
  and a model outage after the write. No universal exactly-once guarantee is
  inferred. Actual counter writes occur only for the approved and post-write
  outage cases, once each; duplicate execution drives cannot repeat them.
- Root/provider and native SDK all-target Clippy with `-D warnings`, formatting,
  Actionlint and lock-ledger comparison pass. All 453 root and 364 native SDK
  registry name/version/checksum tuples remain unchanged. New native direct
  edges use already pinned getrandom 0.4.4, hex 0.4.3 and Unix rustix 1.1.6.
- Both dependency audits exit 0 against the local 1641-advisory database with
  `--no-fetch --stale`. The sandbox could not lock the external crates.io index;
  no online advisory refresh is claimed. Root retains its existing allowed
  chrono unmaintained warning; SDK reports no vulnerability.
- Actual P3 carrier and tool-runtime builds and `wasm-tools validate --features
  cm-async,cm-async-stackful,cm-more-async-builtins` pass. The source inventory
  has 132 entries, with all original 110 files unchanged. Kernel, compiler,
  generic host and runtime WIT source are unchanged.

The final debug tool runtime is 6,377,255 bytes, SHA-256
`ab798b385b032a5ac780d5174e3b71485f8b80933bed3fe6b1a8fdabd2ec214e`;
carrier 7,096,054 bytes,
`5ce05a9fdfb62e806fc38ed52bfbd85e36a733388a87d819b25c130b6b407fea`.
The separately built native signed-database adapter is 136,779,216 bytes,
`889c6bcab2f64fe718bfd82d9707baa6b6ecf08ffdbf728c475748ad755f8346`.
These are measured development artifacts, not release size/RSS measurements.
They do not add Rig dependencies to the frozen host.

## Commands and prerequisites

```sh
cargo test --locked --manifest-path spikes/rig-p3/Cargo.toml \
  --features signed-database --lib --test native_protocol \
  --test discovery_protocol --test structured_protocol --test stream_protocol \
  --test embedding_protocol --test tool_protocol --test continuation_protocol \
  --test database_protocol --test deployment_cli
cargo test --locked -p fastgentic-provider-contracts --lib
cargo test --locked -p fastgentic-provider-contracts --test signed_model \
  signed_tools_require_checkpointed_approval_and_never_repeat_durable_effects \
  -- --ignored --nocapture --test-threads=1
cargo test --locked --manifest-path spikes/rig-p3/Cargo.toml \
  --features signed-database --test database_vault_protocol \
  actual_signed_tools_database_rotation_continuation_and_revocation \
  -- --ignored --nocapture --test-threads=1
```

The first two commands need no paid provider or signed-infrastructure environment.
The SDK protocol command is selected by the six-platform Native model SDK CI;
Unix custody tests explicitly do not run on Windows. Quality/security also
selects the native HTTP protocol tests. Neither is substituted for ignored real
signed integration qualification.

The signed local test requires `FASTGENTIC_RIG_ADAPTER`, `FASTGENTIC_TEST_CLI`,
`FASTGENTIC_MODEL_GUESTS` (actual tool runtime, carrier, config and kernel fixture),
and `FASTGENTIC_CONFIG_STORE_WASM` (qualified local execution store). The database
test additionally needs real Vault, TLS PostgreSQL and the mandatory signed
SQL/identity/key artifacts listed in the earlier database qualification. Missing
artifacts are failures, not mock fallbacks. Final local commands used the owning
checkout's native binaries and snapshotted its component bytes before restart.

Earlier failures were retained and fixed: the first workflow fixture attempted
Add after a tombstone and correctly failed; it now restores through versioned
Update/CAS. Clippy rejected an oversized result enum; boxing the neutral result
preserved its wire shape. A later rerun omitted the required execution-store
environment variable and stopped at fixture setup; it did not establish a pass.

## Bounds and deployment limits

See [the operator guide](../../../demos/model-tools.md) and
[ADR 0033](../../../adr/0033-protected-model-tools.md). Tool execution uses
explicit scoped preapproval, not human attestation. Native history is owner-only
Unix storage, not encrypted-at-rest or a shared HA store. Claim consumption and
ambiguous HTTP failures never authorize replay. Unknown/foreign records are not
migrated or deleted. Existing prepared demo providers/data remain unchanged;
this is a separately installed source adapter, not a silent model substitution
inside published House Buying/Travel contracts. Live vendor/cloud inference,
Windows private-file ACLs and full website platform qualification are not claimed.
