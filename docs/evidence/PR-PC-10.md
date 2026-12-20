# PC-10 · Document retrieval and versioned citations

20 December 2026. Owner approved backend implementation after PC-08 and required live home-buying migration in PC-10 before merge. No frontend change. The [developer example](../../examples/knowledge/README.md) describes both the indexed and immutable source modes.

## Shared collection

The initial parser and index change was `0362e74`. Independent review found that the test used a broader fixture signature. Revision `21657b4` binds the specific test endpoint and tenant before compilation, registers the CLI release envelope unchanged and exercises a separate staff reader without write access. The collection descriptor now classifies writes as checkpointed. Before that correction a denial test returned unknown effect because the guest emitted a failed step. A local authorization refusal now returns an explicit denied receipt before dispatch. Uncertain downstream effects still require reconciliation.

The local provider uses lopdf 0.44 with default features off and strict parsing, input and per-stream output bounds. JSON Pointer and UTF-8 ranges reuse serde_json and Rust string boundaries. The existing private Rig adapter, signed model carrier, index ranking, version checks, scope and embedding identities are retained. No external vector service was selected. The [four labels](../../examples/knowledge/corpus.json) include an embedded instruction, an excluded field and a revised warranty. The fixture service returns identical unit vectors. Scoring and retrieval run in the actual signed components. Results here establish source selection and citation behavior, not live embedding quality.

On macOS arm64 using Rust 1.97.0, P3 nightly 2026-12-05 and wasm-tools 1.264.0, run these commands after preparing the [PC-08 bindings](PR-PC-08.md#warehouse) and building the [collection registry](../../examples/knowledge/README.md).

```sh
cargo test --offline --locked -p fastgentic-policy-index-provider -p fastgentic-ai-capabilities
cargo clippy --offline --locked -p fastgentic-provider-contracts -p fastgentic-policy-index-provider -p fastgentic-ai-capabilities --all-targets -- -D warnings
export FASTGENTIC_COLLECTION_REGISTRY="$PWD/library/registry"
cargo test --offline --locked -p fastgentic-provider-contracts --test signed_model signed_rag:: -- --ignored --nocapture
node examples/house-buying/knowledge/review/check.mjs
python3 scripts/check-native-boundary.py
node scripts/orchestration/check-constitution.mjs
(cd sdk && npm test)
```

The two CLI applications were signed with a fresh key for the synthetic acme tenant. The collection digest was `e083aaa2d2e7377d11f3643c31a14847fa30781ed9d9fc61e04d549bc1a3f5ef`. It varies with the loopback port. The test passed in 149.07 s. Recall at two was 4/4, exact citation and source re-read checks passed 4/4. Ingestion times in milliseconds were 268.379, 366.762, 277.110 and 326.663. Searches took 279.385, 261.748, 257.658 and 278.125. A competing query returned both matching documents in the asserted order. The staff reader returned the handbook entry but could not delete it. A public read could not retrieve that entry. Wrong tenant, removed access, stale version, deleted source and absent evidence checks passed. The signed fixture observed the expected 15 calls. The indexed store format retains optional locators. Preserve earlier signed stores and their binaries for rollback.

## Live review

The [review guide](../../examples/house-buying/knowledge/review/README.md) describes migration, required mounts and rollback. The system of record supplies grants per tenant, actor, case and accepted revision. Snapshots use the same source extraction and hash verification without running an embedding job for an exact lookup. The prior private case profile supplied a synthetic sale, existing portfolio components and the unchanged webchat. A disposable copy used new test identities and a new signing key for the migrated routes, a clean execution store and a dedicated read-only snapshot. No retained sale database was migrated in place.

The initial debug gateway hit the 180-second deadline twice while loading the workspace and produced no execution data. The revised gateway starts loading its single resident workspace independently of HTTP requests, with a bounded startup timeout. It preserves operation deadlines and uses the same initialization cell as an incoming request. The SQL checks, native component boundary, WIT copies, constitution and 70 SDK tests passed.
