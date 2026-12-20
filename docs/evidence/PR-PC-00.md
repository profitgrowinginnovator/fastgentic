# PC-00 · platform baseline and ownership

20 December 2026. The owner approved PC-00 end to end after a non-UI summary.
This inventory establishes a starting point. No deployment, optimisation,
retirement, interface change or production data migration is approved here.

## Admission

| Input | Observed revision or state |
|---|---|
| Reviewed main, 0.4.0 source | `f6a8b2544b6c4115924e12a903306bfb0161dd1a461eec2c8b56d2cec780b714` after #80 |
| PC planning and approval instructions | `d3a77a6822cfd1347085c6423c65ab8601d7d0d0422af6f742a5a1dec826dafa` on pc/00-baseline, unchanged product code |
| [#75](https://github.com/profitgrowinginnovator/fastgentic/pull/75) | Draft `e6fe9f882337b218d923747bdda576a95af38db763f3ac04a6b13bf741092d0f`, benchmark overlay only |
| [#79](https://github.com/profitgrowinginnovator/fastgentic/pull/79) | Draft `12b1cc900ca4fd14037fbb5a0098d504eadb6fad7ed4f8ee501b15550047f962`, excluded. Owns host dispatch, SDK server, intake check and engine pins. No release result inferred. |
| Published | `gh release list --limit 2` showed v0.3.1 latest and v0.4.0-rc.1 draft. Main quality run 50599761556 passed with matching-tree reuse. |
| Checkout | Clean isolated clone at planning head 3696df4 before PC work. Separate source folder had no local commits. Old temporary CI checkout showed 2,073 missing paths and unrelated demo and webchat edits. Neither supplied the source inventory. |

Recheck with `git status -sb`, `git worktree list`, `git rev-parse origin/main`,
`gh pr list` and `gh release list`. Local work uses one writer, one independent
read-only reviewer and one build job, no network models or paid operations.
PC-00 scope is instructions, inventory tooling, qualification records and
the brief. Keep the benchmark overlay out of shipped sources. Budget one
local session, 15 minutes per benchmark batch and 2 GiB build scratch.
No isolated release runner admission under the 10 GiB free-space floor.
Work in separate checkouts for the repair and PC series. Serialize shared
Cargo manifests, WIT, compiler, kernel, host, SDK exports and release assets.

## Inventory and migration controls

The Rust inventory read all 3,144 files at the pinned revision, 31,146,727
bytes, 394,364 text lines and 112 binary files. There are 629 paths in
examples, including 18 application.json definitions. The Hello template
lives in `src/operations.rs` under init. It belongs to PC-15.
[Path ledger](pc00/ledger.tsv) records primary ownership, file mode,
classification, size, replacement, evidence and exit condition. Include
interpreted files, profiles, scripts and assets even when Git records mode
100644. [References](pc00/references.tsv) lists static caller candidates,
including documentation. Verify each hit before relying on it. Unique
basenames can overmatch and dynamic references need runtime tracing.

Use the [migration matrix](../../prs/MIGRATION-MATRIX.md) for per-group tests
and the [backlog map](../../prs/BACKLOG.md) for archived obligations. All
rows retain installed releases, in-flight sessions, signed inputs, prior
digests and rollback support. No deletion commit exists. The owning PC must
record actual callers, package reachability, replacement tests, restore
and rollback rehearsal, and an independent review before deletion. For a
retained exception, record an owner, issue and exit date by that PC's review.
Any unresolved dynamic path blocks removal. Reconcile the complete ledger
at PC-20. Historical RD-2 inventory tests were reproduced, its earlier
review status remains unverified. Neither a prior folder name nor this
inventory authorises removal.

| Example group | Current boundary and required transition | Owner |
|---|---|---|
| demo-models | Keep content-addressed assets and licensing separate from signed definitions | PC-15 |
| embedded-headless, embedded-react, embedded-react-native | Keep thin client examples, reuse SDK and test actual devices through PC-12 | PC-15 |
| explorer | Replace prepared worker launch with authorised shared operations | PC-19 |
| federation | Keep isolated client and delivery tests, qualify real organisational trust | PC-12 |
| house-buying | Portal, prepared worker, portfolio, coordinator, funding, legal, signing, clearance, seller and transport require one clean integrated rehearsal and prior-session recovery | PC-17 |
| infrastructure, parallel, toy | Separate generic provider and child-execution contracts from synthetic fixtures | PC-15 |
| invoice, onboarding | Replace role-specific logic with common tasks, signed tools, records and reusable UI | PC-15 |
| network, travel | Replace launchers with manifests and event subscriptions, preserve independent supplier fixtures | PC-16 |
| scenarios | Keep negative, recovery and replay fixtures as qualification inputs | PC-11 |

CPQ is new work in PC-18. No independent CPQ application exists at this
revision. The four datasets and calculation acceptance cases remain in
[CPQ conformance](../../prs/CPQ-CONFORMANCE.md).

## Contract and work allocation

The [graph](../../prs/dependency-graph.json) defines prerequisites for
each row. The [brief index](../../prs/DEPENDENCIES.md) links the tests.
PC-00 is the sole root. PC-01 needs independent and owner acceptance of
this baseline, then its own start approval. PC-02 comes next. No shared
contract can be implemented twice. Re-evaluate affected dependants on change.

| Scope | Source ownership and unverified gate |
|---|---|
| PC-01 | `wit/{runtime,definition,execution}` at 0.1.0, `crates/{contracts,provider-contracts,kernel}`, components/router. Verify signed P3 imports, provider compatibility, licence gaps and bounded cache fallback before warmup. |
| PC-02–05 | PC-02 measures host/kernel and audit. PC-03 owns JetStream and execution-store delivery. PC-04 owns identity and Vault compatibility. PC-05 owns policy checks at the host and grants boundary. Verify reconnect, revocation, isolation and replay. |
| PC-06–07 | In `components/capabilities/records/src/bin`, PC-06 owns flow-runtime and typed rules. PC-07 owns sor-runtime, validation and SQLite/Postgres schema migration. Verify deterministic replay and transactional effects. |
| PC-08–11 | PC-08 owns AI agent-runtime and model providers. Replace invoice-specific agent@1 assumptions with qualified Rig tools. PC-09 owns human@1, work queues and sign-off. PC-10 owns knowledge-runtime and policy-index. PC-11 owns conformance and evaluation. Test unrelated domains, citations, separation and model failures. |
| PC-12 | `schemas/json-render.schema.json` 1.0, SDK client, React, React Native, MCP tool runtime and ingress. Carry RD-8/10 mobile gaps, REST and MCP/A2A reconnect, independent principals and negotiated rendering. |
| PC-13 | `schemas/application.schema.json` 1.0, compiler, CLI, host registry, distribution and installer. Verify discovery, JSON export round trip, activation, pinning, rollback and compatible upgrades. |
| PC-14 | Kernel and host performance after PC-13. Measure actual browser readiness, JSON edit, flow, persistent cache, saturation and tenant isolation. |
| PC-15–18 | Application owners above inherit PC-11–14 evidence. PC-16 and PC-17 have no dependency on one another. Verify recovery before retiring launchers. |
| PC-19–20 | PC-19 owns Explorer, operator retry and audit views. PC-20 owns final docs, CI, release and cloud multi-principal scheduling, compatibility and architecture challenge. Keep PR-28–30 after acceptance. |

## Reproduction

Use a clean checkout containing this report and the three pinned Git objects.
Install the pinned Rust toolchain, Node 24, jq, tar and cached dependencies.
Run from the repository root. The original PR #75 lock failed against main.
The [qualification-only patch](pc00/pr75.patch) adds the two missing local
dependency edges and saves the raw observations used by the existing stats
function. It changes neither product source nor measured boundaries.

```sh
set -eu
base=f6a8b2544b6c4115924e12a903306bfb0161dd1a461eec2c8b56d2cec780b714
export CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
mkdir -p target/pc00/echo target/pc00/cache
cargo test --locked --offline --manifest-path scripts/inventory/Cargo.toml --target-dir target/inventory
cargo run --locked --offline --manifest-path scripts/inventory/Cargo.toml --target-dir target/inventory -- --revision "$base" >target/pc00/inventory.json
node scripts/inventory/pc00.mjs target/pc00/inventory.json
test ! -e scripts/benchmarks
git archive e6fe9f882337b218d923747bdda576a95af38db763f3ac04a6b13bf741092d0f scripts/benchmarks | tar -xf -
git apply --unidiff-zero docs/evidence/pc00/pr75.patch
cargo test --offline --locked --manifest-path scripts/benchmarks/Cargo.toml --target-dir target/harness
cargo build --offline --locked --manifest-path scripts/benchmarks/Cargo.toml --target-dir target/harness
# PR02 is the retained synthetic fixture directory from the PR-02 signed runtime test.
src="${PR02:?set PR02 to the original signed fixture directory}"
cp "$src/fixture.wasm" target/pc00/echo/application.wasm
cp "$src/fixture.release.json" target/pc00/echo/application.release.json
jq '.trust_roots["synthetic-test-only"]|{key_id:"synthetic-test-only",public_key_hex:.public_key,valid_until_unix_ms,revoked,route:"echo",actor:"alice"}' "$src/deployment.json" >target/pc00/echo/trust-root.json
printf '%s' '{"value":42}' >target/pc00/echo/input.json
cp target/pc00/echo/input.json target/pc00/echo/expected-output.json
XDG_CACHE_HOME="$PWD/target/pc00/cache" target/harness/debug/fastgentic-benchmarks --fixture-dir target/pc00/echo --iterations 30 --warmup 0 --concurrency 1,4,16 --output target/pc00/results.json
```

The execution input is a synthetic echo from the existing signed runtime
test. Supply the original assets separately. No private signing key is
required. Compare the WASM digest before comparing times. No guest rebuild.
The previously reported PR #75 Travel digest was unavailable in the retained
application set. No result is attributed to Travel or to the five-party sale.

## Measurements

Apple M3, 8 logical CPUs, 16 GiB, macOS 26.1 arm64. Rust/Cargo 1.97.0,
Node 24.18.0. Single local benchmark process with no concurrent project
builds during timed loops. Desktop, antivirus and VM background activity
remained. No OS page cache flush or production inference. These debug
measurements establish a development baseline, not a release SLA.

[Raw PR #75 observations](pc00/echo.json) use Wasmtime 51.0.1 and a
112,075,264-byte benchmark binary SHA-256
`a6e0e16dc26c9712594e6c7e05681c08a626d7128f62135f0b108348be04ef87`.
The component is 4,439,728 bytes plus a 517-byte detached envelope.
There were 690 successful invocations and zero incorrect outputs. Each
cold sample creates a new kernel within one process. Warm samples reuse
one registered kernel. Concurrency values measure rounds and include
queueing. Every timed row has 30 observations. Percentiles use the
harness's rounded index on sorted samples.

| Operation | p50 ms | p95 ms |
|---|---:|---:|
| Parse and canonicalise | 0.015 | 0.023 |
| Signature check | 34.93 | 36.28 |
| Engine creation | 0.010 | 0.024 |
| New kernel, registration and first invocation | 6439.15 | 6943.77 |
| Cached registration | 47.03 | 58.28 |
| Warm echo | 40.75 | 91.76 |
| Concurrent round of 1 | 35.53 | 46.72 |
| Concurrent round of 4 | 44.09 | 81.64 |
| Concurrent round of 16 | 130.12 | 151.87 |

[Main host measurements](pc00/host.json) use the actual workspace lock
with Wasmtime 51.0.2. Five separate CLI processes used fresh XDG cache
directories and the same signed fixture. From spawn through correct reply
and exit the p95 was 7,036.61 ms, the maximum of five. The binary was
91,079,968 bytes. Compare only like-for-like samples. The React renderer
source Git tree was `ee44c8fccbad3a0eb6b53870ab17591a309f0f0d76809f35984431690af4a194`
for sdk/packages. Built React entry JS SHA-256
`0d10685e8cb6906793e8652bbfca5b09266b3cb053874cbf45a2c09fd33e3280`
identifies the entry only. No browser bundle was used by the kernel test.

```sh
cargo build --locked --offline -p fastgentic-host --target-dir target/harness
mkdir -p target/pc00/host
cp "$PR02/fixture.wasm" "$PR02/fixture.release.json" "$PR02/deployment.json" target/pc00/host/
node scripts/inventory/host-sample.mjs
```

### Gaps and downstream gates

All 16 unsupported PR #75 rows remain labelled in the raw report.
PC-01 owns repeatable persistent cache testing and exact lock alignment.
PC-02 measures instrumentation overhead. PC-06–11 must supply signed
flow, record, human, retrieval, agent and durable restart workloads.
PC-12 owns actual MCP/A2A, SDK and browser timings. PC-13 owns build,
edit, durable CLI, install and browser-ready profiles. The host measurement
does not isolate readiness. PC-14 must measure p95 admission ≤250 ms,
edit ≤5 s, deterministic flow ≤100 ms and cold usable application ≤30 s
with the additional fivefold improvement where the comparable baseline
is ≥150 s. Do not infer these from echo. Each owner must collect its
missing baseline before tuning. Prior end-to-end claims remain historical.

[Licence inventory](pc00/licenses.tsv) covers 1,561 lock entries across
nine lockfiles. It reads npm declarations and checksum-matched Cargo
archives. Local Rust rows use the repository licence as a starting point.
17 rows marked REVIEW need PC-01 verification, including missing offline
archives, PMD Git packages and absent npm declarations. Recheck local
overrides, notices, maintenance and advisories before adoption. This
snapshot is neither legal clearance nor a full release SBOM.

### Verification

The five inventory and four benchmark tests passed. Raw Rust inventory
SHA-256 `b5c1949fb4c9537c089d9c3382d8dbb5da0e323ac17737e69494f57913797ae4`.
The JS ledger check verifies Git coverage, mapped groups, Hello, graph
closure and brief dependencies. Repository formatting, inventory Clippy,
12 constitution documents, three tracker tests, four security-boundary
tests and 68 SDK tests passed. The native boundary initially lacked its
pinned nightly. After Rustup access the gate verified 170 kernel and 171
host packages and the WIT copies. Run with the environment above.

```sh
cargo fmt --all -- --check
cargo fmt --manifest-path scripts/inventory/Cargo.toml -- --check
cargo clippy --offline --locked --manifest-path scripts/inventory/Cargo.toml --target-dir target/inventory --all-targets -- -D warnings
node scripts/orchestration/check-constitution.mjs
node --test scripts/orchestration/public-tracker.test.mjs
python3 scripts/pr13/test_security_boundaries.py
python3 scripts/check-native-boundary.py
npm ci --offline --prefix sdk --ignore-scripts
npm test --prefix sdk
```

No full workspace Clippy, live providers, hosted checks, device runs,
release signing, cloud changes or full sale rehearsal were performed for
this planning and evidence change. UI and product behaviour are unchanged.

## Acceptance · 20 December 2026

Independent reviewer pc00_review accepted candidate
`a1d8a4d37dca164078f50d7851a16f0781c5296a1caa6e6e3221c4222768b09b`.
The reviewer reproduced the inventory digest, checked 3,144 paths, all
example groups and the graph, recomputed nine timing rows, verified five
host samples and checked the host, WASM and React entry hashes. Inventory,
benchmark, tracker, security, constitution and diff checks passed. The
review did not repeat the full timed batch or access live services.

The owner explicitly accepted this baseline and requested archival. The
16 unsupported cases and 17 licence review entries remain with their named
owners. PC-01 is eligible for a separate start decision.
