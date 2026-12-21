# PC-08 · Rig workers and decisions

## Independent acceptance

Accepted locally on 20 December 2026 on `pc/08-completion` at
`3b1b43287a2a7fcbe65f340b9288863e79193339a11eccb8b78883ef655ff080`. The frozen engine source
is `7db5a192d9289056e4d6a3ad8ce58632476ed96f88f1dead48e9293cc4740c17`.
Independent reviewer pc08_review reran 24 model contract tests, verified
six artifact hashes and checked three completed executions across two
traces with one authorized delivery. The reviewer accepted local CLI
installation, same-host reuse, recovery and documentation. PC-10 may start.

The local installation exercised the Unix adapter. Live Jev, Windows
adapter support and production deployment remain unqualified. Independent reviewer pc08_review verified all twelve native compiler and
host binaries across the six targets, including both Windows overlays.
The approved inventory SHA-256 is
`85c4091bd1cc5d0ea62603dfa9e9ba545c027c38f22542ebcc5bd9ab2f38127d`.
[GitHub qualification](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50681639551)
is tied to the frozen source. No publication is implied.

## Installation and reuse on 20 December 2026

Worker implementation `6087b35`, source for engine qualification `ea86779`,
workflow `d68d0d3` and walkthrough corrections `706a6a2`. This section
supersedes the older invoice build, installation and migration notes.
Local macOS arm64 tests used Rust 1.97.0, the reviewed WASI P3 SDK,
wasm-tools 1.264.0, the local 0.5.0 CLI and the prior qualified compiler.
[Local digest inventory](pc08/worker/run.sha256). No public installation
or cloud deployment is inferred from these local tests.

### Warehouse

Build the [warehouse project](../../examples/workers/README.md), package
the native Rig 0.47.2 adapter and install twice. Both installs returned
the same directory. The adapter digest was
`cd9d9b9a31f792af408d7121f08233c015f29b946eedb0ee26293264a5593cf4`.
Use that executable as the adapter input. Add the stripped worker guest
and its stock extension to the CLI test registry alongside the router.
Keep the configuration, store, compiler, guest and model settings described
under Reproduction. Use the matching record and flow registry and run

```sh
export FASTGENTIC_WORKER_CLI="$FASTGENTIC_TEST_CLI"
export FASTGENTIC_RECORD_PLAN="$PWD/target/debug/examples/record-plan"
export FASTGENTIC_DECISION_REGISTRY="$PWD/target/invreg8"
export FASTGENTIC_RIG_ADAPTER="$PWD/warehouse/releases/66c9588e292824f83ca73d29f921329209013c90696d88238b4705072a832621/rig-adapter"
cargo test --offline --locked -p fastgentic-provider-contracts --test signed_model signed_tools::signed_local_judgments -- --ignored --nocapture
```

Use your installation's manifest directory if the signing key differs.
The test copied the installed adapter into the private test environment.
It created a second CLI project with a fresh signing identity, bound the
test grants, packaged and installed the worker, compared adapter bytes,
then registered the installed WASM and signature in the test kernel.
The run passed in 577.47 s. Its worker digest was
`1eb2a36972c1b6eca93905380d2907a9ba07920cf3a3c7aec25ba21646941157`.
The installation manifest was
`78223c6737d8b88f34d896fa4aef0fe21d301f4cf73d17d9134d8876bc30abe3`.

Local Ollama with Llama 3.2 1B selected two stock arguments. The independent
reviewer principal approved part (more=true) and rejected part2 (more=false).
All three missing-grant cases failed closed. The earlier caller-selected
lookups used 63 input and 2 output tokens each. Both disagreements preserved
the record value. Gemma 3 routed triage to accounts. The stricter decision
waited for review before routing to support. Discretionary abstention
requested approval. Only unavailability permitted fallback. Denial failed
and a lost response stayed unknown. Live Jev was skipped without approved
provider access. Its evidence remains limited to the Rig contract fixture.

### Assessment and recovery

Use the prior invoice registry inputs with the [worker](pc08/worker/worker.extension.json)
and [knowledge](pc08/worker/knowledge.extension.json) descriptors and their
matching stripped guests instead of the old agent. Build the [incident
assessment](../../examples/workers/README.md#compare-an-incident-assessment)
in a separate registry. Reuse the delegation fixture described below.

```sh
fastgentic-compiler build examples/invoice/application-ai.json target/uni8finalreg target/worker-assessments/invoice
cp target/delegated/wasm32-wasip3/release/kernel-fixture.wasm target/worker-assessments/invoice/review.wasm
cargo test --offline --locked -p fastgentic-kernel --test execution_store operations::configured_assessment -- --ignored --nocapture
```

The invoice-only rehearsal passed in 341.09 s with signed execution, human
event authorization, restart and audit checks. Model and knowledge replies
in this test are synthetic. A mandatory review flag is a recommendation.
A separate flow owns assignment and reviewer authorization.

The combined test passed in 193.42 s. An initial test attempted to start
the incident through a read-only history kernel (Unavailable). Keeping both
bindings open then failed with Resource. The final test runs the invoice and
incident on the same execution host before restart. An outage affecting 11
people returned mandatory review despite the model fixture returning clear.
After restart the invoice accepted one authorized decision. The read-only
history kernel verified three records, two distinct traces and one delivery.
No runtime limit or grant was relaxed. Strict kernel Clippy passed.

### Documentation checks

The extended README quickstart including both exports passed in 212.68 s on the local development
CLI using an isolated Hello registry. The CLI help, local links, five
demo command pairs and six JSON excerpts matched. The rebuilt export and
the first build both hashed to
`88b0cd2753a1830812c5decc7764f4c66ad45999ef78cb47dbede5343a224006`.
The exported JSON matched after rebuilding. Changing only the comparison
to blocked validated and produced
`ae475d3628718cc302997473aa67680ed36fc7b1de6c7423dceab42b007e3393`.
These checks used the source CLI. The website launch pairs target the
v0.3.1 publications. The five browsers were not relaunched in this check.

## Historical qualification notes

The sections below describe earlier revisions. For acceptance, installation
and remaining limits use the independent review above.

## Native engine qualification for draft PR 81

[Run 50663290708](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50663290708)
at workflow revision `3dfd689` built frozen source `f66886b` on both
architectures for Linux, macOS and Windows. All six jobs passed. Downloaded
the six artifact pairs with `gh run download 50663290708 --pattern 'native-engines-*'`
into a clean directory. Used the distribution tool's `propose-engine-pins`
command and verified all twelve file formats, architectures and SHA-256
values independently. See [the inventory](../../scripts/binstall/engine-pins.json).
Independent review approved the extracted binaries and inventory through
`b2ad546`. Archive ZIP digests were not separately rechecked.
This resolves the old engine mismatch recorded below. It does not qualify
the candidate Rig adapter for distribution or authorize publication.

The latest signed crash and cancellation rerun passed in 417.70 s.
The policy fixture initially failed because the temporary directory name
was too short. The revised fixture uses a digest and passed all six active
access tests, with two retained fixture tests skipped. The isolated Rig
candidate suite passed 36 tests with three ignored on the dated nightly.
The candidate now has a separate Linux CI job alongside the compatibility
matrix. The draft remains open pending the other acceptance items.

## Qualification update at 8c1da72

This update supersedes the open local test items below. Distribution and
acceptance are still pending. The tests used the development toolchain
before the 0.5.0 version change. The earlier artifact list is historical.
See [the new run's inputs](pc08/signed-local.sha256).

With the signed model environment described below, run
`cargo test --offline --locked -p fastgentic-provider-contracts --test signed_model signed_tools::signed_local_judgments -- --ignored --nocapture`.
The 274.41 s run used Rig with local Llama 3.2 1B to select the stock
query argument. The signed SQLite list scoped both overlapping searches
to a single supplier. The reviewer approved part and rejected part2.
Their authoritative pagination flags were true and false. A separate
model-selected classification abstained after one call and required
approval. Only explicit unavailability from the primary fixture permitted
local Gemma fallback. Denial failed closed and a lost reply stayed unknown.
The signed approval and durable effect regression passed in 274.12 s.

The earlier crash and cancellation probe passed in 377.35 s. It killed
drivers on either side of journalling, changed the local model via adapter
restart, exercised an outstanding request during cancellation and checked
that a late result could not commit. An uncertain effect waited for
resolution and a recorded decision replayed without the adapter.
No paid Jev call was made. The ordinary installer, supported adapter
platforms and migration parity still need evidence.

## Results

| Path | Observations | Boundary |
|---|---|---|
| Direct decision | Gemma 3 via Rig Ollama classified the duplicate charge as billing in 4,607 ms, 105 input and 13 output tokens. An earlier run took 5,571 ms and produced 11 output tokens. | Real local Gemma, single example, no trusted confidence |
| System One | Rig TypeSafe evaluated a choice using the loopback fixture in 3 ms. Billing had 9,200 basis points and abstained at 9,500. The fixture reported 42 input and 8 output tokens. | Synthetic Jev 1.13.0. No external request or spend. Fixture timing does not predict service latency. |
| Signed triage | Refund routed to accounts. On the same host a scoped configuration update and new plan grant required 9,200 basis points. Missing confidence caused a durable wait. Independent reviewer selected technical and the flow returned support. | Real Gemma. The flow has no chat route grant. The threshold changed, the model profile stayed fixed. |
| Signed worker | Required typed read called Gemma before a Llama 3.2 1B chat turn. The chat turn used 67 input and 2 output tokens on the compiler-signed run. The worker returned billing and recorded model_agreed=false. | The small model previously supplied malformed arguments or contradicted the decision. The JSON policy requires this lookup and binds the authoritative answer. Autonomous tool choice by this LLM remains unproven. |
| Invoice | Signed assessment, human event, restart and diagnostics passed in 173.32 s. JSON now holds the review condition. The evaluator also handles an unrelated outage policy. | Real signed WASM with synthetic model and retrieval. This still uses the existing assessment protocol. |
| Provider compatibility | 33 baseline and 35 candidate tests passed with 2 and 3 ignored respectively. The separate candidate decisions run passed all 4 tests including live Gemma. | Includes streaming, tool calls, continuation protection, actor checks, endpoint denial, uncertain delivery and no automatic retry. The private TLS Vault and pinned standalone daemon tests were skipped. |
| Contract and platform | 30 provider library and 4 AI library tests passed. SDK passed 69 tests. The native boundary, WIT copies, four security tests and constitution checks passed. | No UI changes. Coverage is targeted. |

Single-run timings include local startup where applicable. They cannot establish
production throughput, p95 latency or accuracy. The signed harness uses
application grants plus tenant and actor checks. It does not exercise a fresh
Cedar policy deployment. Scope checks and controls around provider secrets
remain mandatory. The two models were installed locally as gemma3:latest
(a2af6cc3eb7f) and llama3.2:1b (baf6a787fdff). Tags are mutable. The daemon's
operator must verify model weights and prevent cloud forwarding.

## Reproduction

Tested on Apple Silicon macOS, Rust 1.97.0 for the workspace, Rust
1.102.0-nightly (61893d563, dated toolchain 2026-12-05) for Rig 0.47.2,
WASI SDK 34, wac 0.12.0, wasm-tools 1.264.0 and Node 24.
The Rig facade needs Rust 1.97.1 or higher. The candidate is isolated from
the 0.44 build and shares the native provider source. The [artifact list](pc08/artifacts.sha256)
records the binaries used, including the separate execution-history fixture.
The loopback ports change per run. The tests bind those ports and exact plan
digests before signing, so runtime-generated application hashes also change.

Use a clean local qualification tree with the PC-01 P3 toolchain and its
compiler tools. Set SDK_ROOT to the directory containing rustup and the
WASI SDK, and P3_DEV_ROOT to the compiler tools directory. Use a private
test database and an Ollama daemon with the above models.

```sh
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2 RAYON_NUM_THREADS=3
export OPENSSL_NO_PKG_CONFIG=1 PKG_CONFIG=/opt/homebrew/bin/pkg-config
cargo build --locked -p fastgentic -p fastgentic-compiler
cargo test --offline --locked -p fastgentic-provider-contracts -p fastgentic-ai-capabilities --lib
cargo test --offline --locked --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --no-fail-fast
cargo +nightly-2026-12-05 test --offline --locked --manifest-path spikes/rig-workers/Cargo.toml --features http-tls --no-fail-fast
cargo +nightly-2026-12-05 test --offline --locked --manifest-path spikes/rig-workers/Cargo.toml --features http-tls --test decisions -- --include-ignored --nocapture
export FASTGENTIC_MODEL_GUESTS="$PWD/target/build8/wasm32-wasip3/release"
P3_DEV_ROOT="$SDK_ROOT" CARGO_TARGET_DIR="$PWD/target/build8" python3 scripts/cargo-v4.py build --offline --locked --release --target wasm32-wasip3 -p fastgentic-model-adapter-provider --bins -p fastgentic-config-provider -p fastgentic-kernel-fixture -p fastgentic-sqlite-provider -p fastgentic-records --features fastgentic-sqlite-provider/execution-history
export FASTGENTIC_TEST_CLI="$PWD/target/debug/fastgentic"
export FASTGENTIC_COMPILER="$PWD/target/debug/fastgentic-compiler"
export FASTGENTIC_RIG_ADAPTER="$PWD/spikes/rig-workers/target/debug/rig-adapter"
export FASTGENTIC_CONFIG_STORE_WASM="$FASTGENTIC_MODEL_GUESTS/sqlite-provider.wasm"
export FASTGENTIC_DECISION_REGISTRY="$PWD/target/reg8"
```

Prepare target/reg8 with the approved capability-router.wasm and router.json
verified against crates/events/tests/registry.sha256. Strip flow-runtime.wasm
and validate-records.wasm from the P3 build with wasm-tools strip and place
them alongside [the flow descriptor](pc08/decision/flow.extension.json).
The test generates a temporary registry, test key and signed envelope. All
fixtures use disposable local principals. The source-built CLI manages
configuration. The test harness registers the resulting components directly.

```sh
cargo test --offline --locked -p fastgentic-provider-contracts --test signed_model signed_tools:: -- --ignored --nocapture
PC08_CRASH=1 cargo test --offline --locked -p fastgentic-provider-contracts --features fastgentic-kernel/crash-probe --test signed_model signed_tools::signed_local_judgments -- --ignored --nocapture
```

For the additional stock lookup, use the same local toolchain. Include the
stripped sor-runtime.wasm and the sor.extension.json from the invoice
registry in the registry directory. The test binds the generated read
plan before signing. The record-plan executable runs offline.

```sh
cargo build --offline --locked -p fastgentic-compiler --example record-plan
FASTGENTIC_RECORD_PLAN="$PWD/target/debug/examples/record-plan" FASTGENTIC_DECISION_REGISTRY="$PWD/target/invreg8" cargo test --offline --locked -p fastgentic-provider-contracts --test signed_model signed_tools::signed_local_judgments -- --ignored --nocapture
```

For the separate invoice check, copy the router, flow and validator artifacts
into target/invreg8. Use the [invoice descriptors](pc08/invoice) and the
stripped agent, knowledge and sor runtimes there. The guest hashes must
match before compilation. Keep the delegation fixture separate from the
counter test. Retain the PC-02 history guest at the path in the artifact list.

```sh
target/debug/fastgentic-compiler build examples/invoice/application-ai.json target/invreg8 target/inv8
P3_DEV_ROOT="$SDK_ROOT" CARGO_TARGET_DIR="$PWD/target/delegated" python3 scripts/cargo-v4.py build --offline --locked --release --target wasm32-wasip3 -p fastgentic-kernel-fixture --features delegation
cp target/delegated/wasm32-wasip3/release/kernel-fixture.wasm target/inv8/review.wasm
cargo test --offline --locked -p fastgentic-kernel --test execution_store operations::configured_assessment -- --ignored --nocapture
```

## Checks, failures and release boundary

```sh
cargo fmt --all -- --check
cargo fmt --manifest-path spikes/rig-p3/Cargo.toml -- --check
cargo fmt --manifest-path spikes/rig-workers/Cargo.toml -- --check
cargo clippy --offline --locked -p fastgentic-provider-contracts -p fastgentic-ai-capabilities -p fastgentic-model-adapter-provider --all-targets -- -D warnings
cargo +nightly-2026-12-05 clippy --offline --manifest-path spikes/rig-workers/Cargo.toml --locked --features http-tls --all-targets -- -D warnings
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
node scripts/orchestration/check-constitution.mjs
npm ci --offline --prefix sdk --no-audit
npm test --prefix sdk
cargo audit --no-fetch --file Cargo.lock
cargo audit --no-fetch --file spikes/rig-p3/Cargo.lock
cargo audit --no-fetch --file spikes/rig-workers/Cargo.lock
cargo run --offline --locked -p fastgentic-distribution -- check-sources
```

The cached audit used 1,662 advisories. The workspace reported unmaintained
chrono and yanked serde, serde_core and serde_derive. The candidate reported
unmaintained chrono, chrono-tz, humantime, number_prefix, paste and
unsafe-libyaml. No blocking advisory was reported. Review these warnings
before any promotion. SQLite's vendored C sources produced 33 warnings.

**Earlier packaging failure.** The final distribution command rejects changes to
the native inputs since engine revision `63d5d5e`. This includes earlier
work on the compiler, host, kernel and contracts. Requalify on the protected
runner before packaging. No native pin, public tag or release was changed.
The candidate has no approved installer yet. Roll back by keeping Rig 0.44,
its original continuation directory, grants and signed application versions.
Preserve journals for in-flight work and reconcile unknown effects.

## Review questions and remaining acceptance

1. JSON controls the plan, field boundaries, mandatory read, model selection,
   thresholds and routing. New profile deployments still need operator
   configuration and a corresponding grant. No presentation change.
2. The assessment evaluator and decision interface are generic. A new
   combined example must still demonstrate live typed SoR search, retrieval,
   structured output and an independent human decision in one worker.
3. The existing host runs the guests through standard P3 dispatch. Verify
   discovery from the unchanged gateway and fresh CLI installation after
   adding the qualified adapter to distribution.
4. Reusing Rig and PC-06 avoids an additional business engine. Two local
   adapters and separate toolchains add deployment overhead. The candidate
   must close that gap before replacing the default.
5. Contract, failure and signed execution results cover specific cases.
   Outstanding tests include cancellation at the gateway during a decision, explicit
   permitted fallback and audit, model profile change across replay,
   operator policy enforcement and production latency. Live Jev requires
   separate authorized access and spend. Database-backed decision credentials
   remain disabled.
6. The hard-coded invoice condition was removed. Keep the old assessment
   protocol and fixed bindings until replacement parity. See the
   [migration ledger](../../prs/MIGRATION-MATRIX.md).

Independent review of 22668836 withheld acceptance. The test originally
re-signed a flow with excess grants. It now loads the compiler envelope
unchanged and binds the endpoint and plan digests before signing. Added
integer score and boolean projections, moved chat grant checks before the
required read, limited the prompt to one result field and restricted the
chat endpoint. The first crash harness tried to open a journal owned by
another host. The revised driver has exclusive ownership. The approval
flow initially failed validation because the route contained a hyphen.
It now uses the valid worker name. No dependency is unlocked.

## Process recovery

The 323.68 s signed run used compiler definition digest
`1a68c5ea398a423dcef074f041bc730112c737ebdcf91df09bc9b3e42a29e227`.
The harness killed one driver after the inference effect and before its
receipt, and a second driver after journalling the outer decision. A fresh
host acquired the journal. The test changed the threshold, stopped both
adapters and retried with the original caller's grants. The first execution
reported Waiting, unknown-effect, subscription effects. The second returned
Runnable and completed the accounts branch without a reachable model.
This tests policy change and restart. It does not replace the model weights.
The live worker on this run used 67 input and 3 output tokens and again
retained the validated billing answer. The kernel change only filters the
existing crash-probe feature by target at the receipt boundary.

## Signed change review

The 202.07 s run used definition digest
`1bc55a7a5abdd358997457041d57f6049b8d36d928ff92d358537db09936e75f`.
Ten requests went through Rig to the local OpenAI-compatible fixture.
The legacy checkpoint cases covered denial, quotas, policy removal,
revocation, adapter and host restart, structured completion and a lost
continuation response. Two authorized counter writes occurred. The signed
review flow then passed two distinct proposed request IDs through the
same worker. Both executions transitioned through Runnable, Waiting and
Completed. The reviewer approved change-a and rejected change-b. Both
outputs matched the request and plan digest. The counter stayed at two.
This proves proposal handling and review, with no write grant on this
flow. It does not demonstrate a live LLM selecting those parameters.

## Follow-up validation

The independent reviewer verified the partial result at `e18d80b6` and
reran 29 provider tests. The reviewer requested explicit handling of
discretionary decision abstention. The follow-up rejects mixed decision
batches before dispatch and limits a selected decision result to the
answer. An abstention stops the worker for review. A policy containing
a decision cannot authorize a preapproved constant write. The new
contract test covers mixed order, two decisions, missing flags, inconsistent
receipts and false or zero answers. The dedicated cancellation test drops
a dispatched Ollama request against loopback, observes connection closure
and checks for retry. The extended Rig Jev fixture also validates a
fractional score of 0.75 and a false statement, both at 7,500 basis points.
The final direct Gemma check took 972 ms with 105 input and 11 output tokens.

The crash test used worker digest
`2936ddc2652b0b096c06891388edb58646a18b7b9b2624f6cefd3fdde30afbc9`.
Both crash points are on the decision flow. The decision guest and carrier
digests remained unchanged when the worker policy was tightened.

After the worker changes in `3814da0`, both signed worker tests passed
together in 211.91 s. The triage definition digest was
`6a23bde5024f429fb076fdb52d71724180e9b9caee2b139c06a2a498022385a2`
and the change review digest was
`c19185d266c1daf21742be535fcd31d6cc59ff4e389f1f99c2e4ee273423989c`.

## Inventory search

The [stock policy](../../crates/provider-contracts/tests/support/stock_worker.json)
uses the same worker and private chat adapter on the triage host. The
[stock test](../../crates/provider-contracts/tests/support/stock_worker.rs)
uses the PC-07 planner, compiler-signed SoR component and signed SQLite
provider. The seeding principal migrates and inserts two sample records.
The worker grant allows a single search plan. The typed query can vary.
The supplier and offset are fixed. Only the more flag reaches the LLM.

On the first run the broader match returned true. The narrower match
executed once, then the chat response exhausted its 64-token budget.
The worker returned invalid-model-output and the test failed. The revised
JSON requests a one-word answer and permits the existing 256-token limit.

Independent reviewer pc08_review reran all 30 provider tests at
`d69b2e7481e4ef73f14b5446ba61cc3f0c7887a524763dde86171740667d7f92`
and accepted partial local qualification only. No critical regression was
found in the new decision controls. The signed discretionary abstention
path, end-to-end cancellation, autonomous parameter selection and
installation remain open. The reviewer assessed the inventory test code
before the 256-token rerun finished.

The revised run passed in 148.33 s. The inventory definition digest was
`50c01a0ba3d30a7f60ca50cc74857db965dc23dfd329c59b860d3fc9415af59e`.
The caller supplied part and part2. Each request executed one scoped
search and a real Llama turn with 63 input and 2 output tokens. The
authoritative more values were true and false respectively. Neither
chat response exactly matched its boolean label. The worker recorded
model_agreed=false and returned the signed value on both calls.
