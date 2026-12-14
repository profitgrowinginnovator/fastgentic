# PR 36 test-fixture JSON validation

Reviewed 2026-12-14 at source head 54b8106. Six CodeQL review threads flag
`rust/unsafe-deserialization` at local test-client response decoders. Each path
already bounds the length prefix before allocation, reads exactly that bounded
buffer and connects only to its own loopback fixture. Serde JSON retains its
recursion limit; no polymorphic/trait-object deserialization is used. These are
test-only sites, not unauthenticated production endpoints.

| Alert | Site | Existing bound | Action |
| --- | --- | --- | --- |
| 16 | `database_protocol.rs`, rejected operation reply | <1 KiB | Add direct received-byte length check before parsing |
| 17 | `database_protocol.rs`, typed chat reply | ≤1 MiB | Same |
| 18 | `database_vault_protocol.rs`, typed chat reply | ≤1 MiB | Same |
| 19 | `embedding_protocol.rs`, embedding reply | <8 KiB | Same |
| 20 | `structured_protocol.rs`, structured reply | <64 KiB | Same |
| 21 | `stream_protocol.rs`, stream trace | ≤1 MiB | Same |

Verdict: existing framed allocation is bounded; make validation of the actual
input slice explicit at every reported decoder rather than relying on static
analysis to infer its relation to the prefix. No parser suppression, alert
dismissal, capability permission or production limit is added or weakened.

Actual targeted Rust tests pass: 14 protocol cases, 7 prerequisite-dependent
Vault/signed-service cases explicitly ignored in this default run. The real
signed tools/service cases have their separate completed results in the tool
qualification record. Native all-target Clippy with signed-database and
`-D warnings`, formatting and staged secret scanning pass. This test-only patch
does not alter qualified native adapter/WASM bytes or guest source pins. The
new CodeQL upload still has to confirm its own result; resolving a review thread
is not a successful scan.
