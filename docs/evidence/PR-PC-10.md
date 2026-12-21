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

### Live workspace qualification

At revision `0792593` the unchanged webchat bundle (app.js SHA-256 `df44a781ebc2a37dc003d44e408f39179f871792ee16d42f014ca3e008f652a8`) used the new signed case_research application (`4b2d8f6c8176f179da5fbc4b92aaa9b3dd2bae05bc5a59c17525d482329cc7e1`). Follow the review guide with an isolated synthetic workspace. Set ROOT to its profile directory and CHROMIUM_PATH to Chrome for Testing. The default Playwright headless shell was absent. Chrome for Testing build 1255 ran both browser roles with Node 24.18.0.

```sh
node sdk/tests/house-research.mjs "$ROOT" "$ROOT/screens"
node sdk/tests/house-research-access.mjs "$ROOT" --revoke-fixture
```

The first read returned 503 after 180047 ms. The second completed at 222620 ms elapsed, without restarting the gateway. Only the read was retried. The buyer firm's signed review and follow-up produced four collection receipts, four store receipts and two model receipts. Local Gemma 3 (`a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a`) returned HTTP 200 in 11.78 and 3.90 seconds. The browser checked both follow-up citations against the original property form and title register hashes and versions, positive model token counts and visible response text. The seller firm had no buyer research action. Private calls, the wrong matter, a stale revision, seller access and grant removal added zero retrieval or model calls. Strict Clippy including the CLI and distribution check-sources passed.

The signed workspace no longer mounts or queries the old legal index for this review. The separately packaged buyerfirmadvice client and previously pinned sessions retain their own compatible bindings. Full sale qualification remains in PC-17. PC-11 owns broader ranking evaluation. The live run used a synthetic matter with approved originals, real SQLite, a local model and no external vector service. No production records or cloud resources changed.

### Resume and disclosure

Independent review of `8206004` identified a stale authorization window. That flow saved the draft before the last authorization decision. Revision `b4f308d` replaces it with one checkpoint before retrieval. The final branch checks the grant again and invokes the resolver, which compares the full authorized source set before and after inference. There is no later checkpoint carrying the draft. Use the same commands above with a fresh disposable profile, two granted originals and the rebuilt application (SHA-256 `aff35fb3bb4659bda294513785eae2a98c1b79e71dd50242f9d9236b70b87a43`).

The debug workspace read returned 503 at 180065 ms, then 200 at 207960 ms elapsed. Both browser roles passed again with the same webchat. Removing the property form after invocation left the title register as the only collection receipt and citation on resume. Revoking the grant at the same pause denied both resume and a fresh invocation without additional reads or model calls. The new journal contains five collection receipts, five store receipts and three model receipts. Local inference took 10.72, 3.67 and 4.16 seconds. The SDK suite passed 70/70. Three of 28 CLI tests initially lacked sandbox permission for loopback sockets. All 28 passed with loopback enabled using `cargo test --offline --locked -p fastgentic --bin fastgentic`. Formatting, source checks, architecture and constitution checks passed. The current review supersedes the first browser run.

## Independent acceptance

Accepted locally on 20 December 2026 at `7993d02b5681da42b3d7539810188db093210fccae7780b86340b62626b43c25`. The independent reviewer verified all five collection and store receipt pairs and three model receipts. They confirmed that the changed grant restricted the response to the remaining source and that revocation blocked new and resumed work before retrieval, inference or output. The prior signature and disclosure findings are closed. PC-11 can proceed after separate start approval. Slow debug startup remains a limitation. The distribution review and GitHub checks are separate from local acceptance.

### Distribution qualification

[Native engine run 50685354392](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50685354392) built the host and compiler for Linux, macOS and Windows on ARM64 and x86-64 from `455876e`. At `162a04d` independent review matched all twelve binaries to their architectures and hashes, both Windows overlays and the pinned source. Inventory SHA-256 is `774153338e7f0e167e1559932e67f1b1cf98ffb864c61d2996f0b92f1ed3d808`.

### Hosted mobile regression

The first iOS run timed out while opening a ticket against a cold gateway. The shared mobile test now waits for read-only discovery before invoking the signed handoff. Only discovery can be retried after HTTP 503. The downloaded application and SQLite fixture passed locally after 89.878 seconds of startup. A simulated HTTP 503 on both discovery and submission verified exactly two discovery attempts and one submission.

The next device run exposed timing failures on secure input and picker dismissal. Revision `8bc46fc` waits for native focus, accepted input and dismissal of the first photo sheet. [Hosted qualification 50693187369](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50693187369) passed preflight, fixtures, iOS (36 min 27 s) and Android (13 min 50 s). This covers the shared native starter. The live conveyancing evidence review above ran in a browser.
