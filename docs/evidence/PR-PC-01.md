# PC-01 · Dependency qualification and prepared interfaces

20 December 2026. The owner approved this non-UI work after accepting
[PC-00](PR-PC-00.md). Local branch `pc/01-qualification` starts at
`a93db1c0b80a0a73a02050379626ed1067b5cf048b48b97160ba0af351cd925c`.
The separate house-buying repair in #79 retains host dispatch and release
pin ownership. No new package enters the product lock. No deployment,
published version, external service, schema migration or grant change.

## Kernel decision

[ADR 0051](../adr/0051-engine-local-preparation.md) describes the scope.
Registration already built and discarded a checked Wasmtime interface.
The kernel now keeps that interface with each version and skips relinking
per call. One engine can share code across verified registrations.
The reusable index holds eight entries and 64 MiB of input bytes at most.
Historical executions keep their own pins. Each call retains a fresh
instance, store, limits, identity and grant checks. The embedding may
prepare a verified component with a positive budget up to 300 seconds.
This never runs the guest or makes it routable. Ordinary registration
works without warmup. The deadline covers waiting and reports synchronous
verification overruns. In-flight blocking compilation can finish while
holding the single permit. No cancelled waiter can publish a route.

No persistent machine code is accepted. Fresh processes always recompile
portable signed bytes. Corrupt portable bytes fail digest validation.
An incompatible ABI or failed admission cannot displace a healthy route.
The index is private and has no untrusted entry format. Disk corruption,
cross-engine compatibility, independent provenance, interrupted writes,
bounded storage and process restart with a populated disk cache remain
PC-14 gates before such a cache may ship. There is no disk reuse number.
Restarting with the previous host discards this memory-only state.
Retain the original signed releases, stores and deployment bindings.

## How to read the experiments

[Upstreams](pc01/upstream.tsv) records source, release date and licence
metadata. Release activity is a maintenance signal, never a support
guarantee. [Licence evidence](pc01/licenses.tsv) resolves the 17 PC-00
unknowns, including private fixtures. The isolated [manifest](../../spikes/pc01/Cargo.toml)
pins each experiment. The [program](../../spikes/pc01/src/main.rs) shows
exactly which operations execute. The feature probes use a shared build
directory per target and one build job. Elapsed milliseconds include
incremental reuse and local contention. They cannot be summed into a
clean build estimate. File lengths are linked debug executables with
debug info disabled. Type-only probes allow dead code elimination and
measure no protocol implementation. Zero bytes means no linked file.
A successful CLI call under Wasmtime proves only the tested operation
on that target. Application admission additionally requires the reviewed
WIT world, grants, signatures and negative tests.

## Signed measurements

Apple M3 arm64, 8 logical CPUs, 16 GiB, macOS 26.1. The #75 harness at
`e6fe9f882337b218d923747bdda576a95af38db763f3ac04a6b13bf741092d0f`
uses the [PC-00 patch](pc00/pr75.patch) with the workspace lock as seed
to match Wasmtime 51.0.2 on both sides. Rust 1.97.0, local debug build,
one job, no incremental or debug info. Both reports record the parent
Git revision. [Before](pc01/before.json) uses the parent runtime.
[After](pc01/after.json) includes the local prepared runtime before the
warmup deadline check was tightened. This workload never calls explicit
warmup. The final [paired test](pc01/paired.json) exercises that path.
The 4,439,728-byte signed PC-00 echo input, release and expected output
are identical in both runs. Each had 690 correct invocations and zero
errors. The table gives milliseconds and completed requests per second.

| Workload | Before p50 / p95 | After p50 / p95 | Rate before → after |
|---|---:|---:|---:|
| New kernel and first call | 6437.78 / 10538.47 | 6781.72 / 10558.49 | 0.145 → 0.141 |
| Cached registration | 46.28 / 47.98 | 47.02 / 51.75 | 21.52 → 20.31 |
| Warm echo | 36.02 / 37.80 | 37.73 / 65.91 | 27.44 → 25.09 |
| Four concurrent | 48.14 / 77.70 | 52.14 / 91.95 | 77.14 → 64.31 |
| Sixteen concurrent | 137.66 / 156.86 | 164.72 / 255.07 | 115.19 → 92.43 |

The aggregate run regressed. Retain the bounded index and single-flight
preparation for predictable ownership and reuse. Claim no overall speedup.
PC-14 must repeat under controlled load including 1/10/100, mixed tenants,
JSON edit-to-healthy and peak memory. RSS was unavailable here. Cold and
single-call p95 and admission met the local thresholds. At 16 concurrent
requests p95 exceeded 100 ms on both revisions. PC-02 should separate
verification, queueing, linking and guest spans before tuning.

In a single kernel 30 alternating pairs rebuilt the interface or reused
it, then performed the same signed call. Each result matched. Preparation
took 6.401 s and admission 14.14 ms. Using sorted positions 16 and 29,
relink p50/p95 was 597/683 µs versus 4.8/7.1 µs for replacement with a
retained reference. Total was 3.09/3.51 ms versus 2.50/2.91 ms. This
diagnostic includes the slot replacement and drop of the previous plan.
The workspace optimises sha2 in dev. The standalone benchmark has its
own profile and spends about 35 ms just verifying the fixture. Compare
within each experiment only.

The [five fresh hosts](pc01/host.json) all returned the expected value,
with p50 6.448 s and maximum 7.819 s versus [PC-00](pc00/host.json)
6.561 s and 7.037 s. Each used a new cache directory. The OS page cache
was uncontrolled. Host size grew from 91,079,968 to 91,109,984 bytes.
The CLI used only the local deployment and signed component. It needed
no broker, collector, vector database, identity service, Java or Python.
Node drove the measurements. Build and test tools are separate from launch.

## Decisions by owner

Join [native](pc01/native.tsv) and [P3](pc01/p3.tsv) to the upstream
table by feature. [Dependency sets](pc01/packages.tsv) identify the
normal dependency closure on each target. The isolated lock contains
the full graph with checksums. Build scripts, macros and shared libraries
mean a package count alone is a poor proxy for executable size.

| Component | Decision and exit condition |
|---|---|
| Wasmtime 51.0.2, Apache-2.0 WITH LLVM-exception | Keep the existing [engine](https://github.com/bytecodealliance/wasmtime) and InstancePre. PC-14 must qualify any pooling and persistent storage separately. |
| tracing | Keep transitive 0.1.44. The 0.1.45 probe emits an event on both targets. PC-02 must check redaction and cost before adding direct instrumentation. |
| tracing-subscriber | Registry construction works on P3. Prefer a single host registry in PC-02 for filtering and correlation across stores. |
| tracing-appender | Optional native file rotation only. The symlink dependency lacks remove_symlink_file on P3. Default to structured streams. |
| tracing-opentelemetry | The public SetParentError type compiles on P3. A private OtelData probe was invalid and replaced. Keep the optional exporter on the host to control sampling and egress. |
| opentelemetry | Retain the trace API as a candidate. P3 can link the API alone. No collector required. |
| opentelemetry_sdk | Reject this guest configuration. getrandom 0.3.4 rejects P3. PC-02 must exercise bounded queue overflow and shutdown on native. |
| opentelemetry-otlp | HTTP protobuf trace subset encounters the same guest failure. Require authenticated export and outage handling before enabling. |
| audit-trail | Timestamp type only. Keep the durable execution journal as authority. PC-02 must test scoped export, retention and independent anchors. |
| async-nats | Prefer an optional native JetStream adapter in PC-03. After supplying SDK clang for ring, Tokio rejected the requested wasm features. Keep local durable delivery and require replay, backpressure and deduplication tests before remote use. |
| cloudevents-sdk | A v1.0 event builds on P3. The published crate supplies an Apache-2.0 LICENSE file. PC-03 should validate envelope and revision rules, and review upstream activity before adopting a release from 2025. |
| Cedar | Policy parsing works on native. P3 linking fails on a globals versus cooperative-threading conflict in wasm32.o. PC-05 must test a narrow, fail-closed decision boundary. Existing grants continue to apply. |
| CEL | Simple expression succeeds in P3 but links over 10 MB. PC-06 must budget cost and restrict functions, input depth and time before selecting it. Keep deterministic existing flow operations. |
| rust_decimal | Checked multiplication succeeds on P3. PC-06 should test checked overflow, rounding and currency units. Preserve current minor-unit representations. |
| pgvector | Vector conversion works on P3 without a database client. Keep the local bounded index. PC-10 owns live PostgreSQL extension version, ACL and revision/dimension checks. No second vector service. |
| docling-core | Document type only. Keep PMD and existing document tools. PC-10 must isolate extraction and test hostile inputs and provenance. No Python or OCR service added. |
| rig-core | 0.47.2 creates a message on P3. Separate application-world result below. PC-08 must prove model transport and cancellation through existing contracts. |
| rig-agent | AgentRunStep type links in P3. PC-08 must test actual tools, durable continuation and grant enforcement before adoption. |
| rig-evals | Community package. The P3 cause accessor requires Send and Sync but returns a plain error trait object. PC-11 owns fixture reproducibility and independent scoring. No production evaluator. |
| rig-otel | Community package with a separate OTel 0.32 family. P3 fails through getrandom even without defaults. PC-02 and PC-08 should avoid duplicate subscribers and prove safe content suppression. |
| rmcp | Official server model type links on P3. PC-12 owns negotiated tools, streaming, cancellation, authentication and conformance via the existing transport. |
| a2a-lf | Official Rust AgentCard type links on P3. PC-12 must test remote delegation and expiry against an independent peer. Keep existing contracts until then. |

### Identity and inventory

[Rauthy](https://sebadob.github.io/rauthy/getting_started/main.html)
is an optional external OIDC issuer. The [v0.38.4 release](https://github.com/sebadob/rauthy/releases/tag/v0.38.4)
was observed on 15 December 2026, Apache-2.0. No embedded library,
guest build or bundled server. Docker Hub tag lookup returned 404 and
the GHCR manifest request was denied. Service bytes, service launch and
live OIDC remain unqualified. PC-04 must verify a pinned image and issuer,
discovery, claims, key rotation, failure and local login compatibility.
Do not introduce a custom verifier.

Rejected [openidconnect](https://github.com/ramosbugs/openidconnect-rs) 4.1.0 (MIT) before compiling. Its trial graph
`18ab0f1323aadb1c06f12bbd88aabb5706d74225613c43547159fc178d33f8f9`
selected rsa 0.9.10 with RUSTSEC-2023-0071. PC-04 must resolve the
advisory before admitting a client. Also excluded unrelated a2a-sdk
and docling_rs packages. The inventory gate rejects these and all
experimental libraries in the product lock except the existing exact
tracing entry. No production allowlist expansion requested. CI audits
the experimental lock separately. Local advisory snapshot 5b2b7853
(19 December) found zero reported vulnerabilities in the final product,
Rig and candidate locks. Unmaintained chrono (RUSTSEC-2026-0543)
and chrono-tz (RUSTSEC-2026-0555) require follow-up before upgrades.
Recheck on each hosted branch. No advisory was suppressed.

## Signed bridge and optional profiles

[World inspection](pc01/interfaces.txt) lists component hashes, imports
and exports. [Fixture hashes](pc01/fixtures.sha256) identify the signed
inputs. wasm-tools validation succeeded for the four direct builds.
Each exports fastgentic:runtime/application@0.1.0. The 784,230-byte
kernel fixture also imports the host contract. The delegation build
took 37.96 s. The ordinary fixture, 550,472-byte lowering fixture and
4,029,154-byte SQLite provider built together in 25.12 s with vendor
C warnings. SQLite remains the local durable provider.

* The real signed execution-store suite passed all three cases in
  260.58 s. It tested exclusive leases, fencing, duplicate resume,
  reauthorising delegated children after restart and driving the pinned
  checkpoint in a reopened store. The second kernel reads durable state.
  This is local restart evidence. No remote provider or power-loss claim.
* Three resource tests passed in 53.00 s, including rejection of an
  oversized profile without replacing the route and cancellation and reuse
  of 50 concurrent stores. Five signed runtime tests passed in 35.94 s.
  The new case checked two speculative callers, no early routing, one
  compilation, three hits, concurrent acme/alice and other/bob calls,
  cross-tenant denial, corrupt bytes and revocation. After adding a one
  nanosecond deadline case, rerunning that test passed in 7.58 s. The
  unit eviction test passed and the ignored measurement ran separately.
* PostgreSQL remains optional. The ordinary 5,583,871-byte debug build
  took 68 s and is **rejected**. Its imports include four WASI 0.2.12
  interfaces. The [existing isolated build](../../scripts/pr10/build-native-tls.py)
  uses the separately pinned entropy backend from PR-10. It produced a
  2,138,086-byte release in 79 s with all 19 WASI imports at 0.3.
  PC-07 must repeat live database, TLS, rollback and migration checks
  before enabling that profile. No live PostgreSQL binding was supplied.
* The [existing SDK](../../sdk/package-lock.json) retains Apache-2.0
  @json-render/core, react and react-native 0.23.2. Installed disk use
  was 1,228, 592 and 752 KiB respectively. The TypeScript build and
  68 tests passed. No UI changes, mobile runtime or browser claims.
  PC-12 owns client negotiation and device qualification.

### Rig comparison

Rust 1.97.0 rejected the 0.47.2 agent graph because core, HTTP, agent
and memory require 1.97.1. The candidate builds use the isolated
1.102.0 nightly. The [second manifest](../../spikes/pc01-rig/Cargo.toml)
reuses the original application-world probe and export script unchanged.
Neutral 0.47.2 compiled the actual completion request serializer and
async step in 100 s. A locked incremental repeat took 2.30 s and produced
the identical validated 937,804-byte component. All WASI imports are 0.3.
The component requires runtime types and exports the application world.
No network provider was linked. The signed bridge test used the kernel
fixture, not this build. There is no model inference claim.

The existing isolated MIT 0.44.0 adapter failed P3 again. Neutral
rig-http requires Send on its error stream (E0277) and http-tls enables
unsupported Tokio features. Both builds exited 101. Retain the native
adapter as a separate transport experiment. No provider duplication or
product Rust upgrade. PC-08 must compare the same authenticated requests
and cancellation over the approved bridge before changing the default.

## Reproduction

Use the PC-00 synthetic fixture and trusted PR-06 input identified above,
the SDK and binaries from spikes/p3/toolchain/artifacts.json and a clean
local scratch directory. Restore the PC-00 echo directory under
target/pc01/echo. For the CLI sample link target/pc00/echo to that
directory, place the original PR-02 fixture, release and deployment in
target/pc00/host and link target/harness/debug to target/debug. Set
P3_DEV_ROOT to the pinned SDK, Rustup and wasm-tools parent. Use the
environment from [the original probe](../../spikes/rig-p3/README.md)
for component builds. Clear its RUSTFLAGS and linker override for the
standalone CLI feature probes. Keep the SDK CC and AR for native C code.
Fetch the locked dependencies before going offline.

```sh
export CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
git archive e6fe9f882337b218d923747bdda576a95af38db763f3ac04a6b13bf741092d0f scripts/benchmarks | tar -xf -
git apply --unidiff-zero docs/evidence/pc00/pr75.patch
cp Cargo.lock scripts/benchmarks/Cargo.lock
cargo build --offline --manifest-path scripts/benchmarks/Cargo.toml --target-dir target
XDG_CACHE_HOME="$PWD/target/pc01/cache-$name" target/debug/fastgentic-benchmarks --fixture-dir target/pc01/echo --iterations 30 --warmup 0 --concurrency 1,4,16 --output "target/pc01/$name.json"
```

Run the overlay once on each revision in isolation with name set to
before or after. Keep the overlay out of the product. Binary sizes were
112,140,800 and 112,192,144 bytes with SHA-256 respectively
`529e835deac42de3e37758a0b1771ec457c6faa64f4768eaa8cec3425e23bd57`
and `b50b10cd345af4c158a0604799aed427cec940760bab550ccfc2ed6033fe2a3a`.
The resolved harness lock digest is in each report.

```sh
python3 scripts/cargo-v4.py build --offline --locked --target wasm32-wasip3 -p fastgentic-kernel-fixture --features delegation
mkdir -p target/pr-09
cp target/wasm32-wasip3/debug/kernel-fixture.wasm target/pr-09/child-fixture.wasm
python3 scripts/cargo-v4.py build --offline --locked --target wasm32-wasip3 -p fastgentic-kernel-fixture -p fastgentic-lowering-fixture -p fastgentic-sqlite-provider
python3 scripts/cargo-v4.py build --offline --locked --target wasm32-wasip3 -p fastgentic-postgres-provider
python3 scripts/pr10/build-native-tls.py --postgres
python3 scripts/cargo-v4.py build --offline --locked --manifest-path spikes/pc01-rig/Cargo.toml --target wasm32-wasip3 --target-dir target/rig-current-build
wasm-tools validate --features all "$component"
wasm-tools component wit "$component"
unset FASTGENTIC_TEST_PG_BINDINGS
cargo test --offline --locked -p fastgentic-kernel --lib --test signed_runtime --test resource_admission --test execution_store -- --test-threads=1 --nocapture
cargo test --offline --locked -p fastgentic-kernel --test signed_runtime prepared_code -- --nocapture
cargo test --locked --offline -p fastgentic-kernel --lib paired_signed_calls -- --ignored --nocapture --test-threads=1
cargo build --offline --locked -p fastgentic-host
target/debug/fastgentic-host run target/pr-02/deployment.json local-test echo example.echo@1 target/pr-02/input.json
node scripts/inventory/host-sample.mjs
cargo check --locked --offline --manifest-path spikes/pc01/Cargo.toml --features rig-agent
rustc --edition 2024 -D warnings spikes/pc01/measure.rs -o target/pc01/measure
export WASMTIME="$P3_DEV_ROOT/wasmtime-v51.0.1-aarch64-macos/wasmtime"
RUSTUP_TOOLCHAIN=nightly-2026-12-05-aarch64-apple-darwin target/pc01/measure wasm32-wasip3
RUSTUP_TOOLCHAIN=nightly-2026-12-05-aarch64-apple-darwin target/pc01/measure aarch64-apple-darwin
python3 scripts/cargo-v4.py build --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --target wasm32-wasip3 --target-dir target/rig
python3 scripts/cargo-v4.py build --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --target wasm32-wasip3 --target-dir target/rig --features http-tls
cargo test --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --target-dir target/rig --features http-tls --test native_protocol --test embedding_protocol
```

The stable check deliberately reproduced the MSRV rejection (101).
The driver completed 21 native and 21 guest trials. 21 native and 14
guest programs ran. Failures have no executable size. After the first
system clang failure and a private tracing type error, the two affected
P3 rows were replaced from a retry using SDK CC and AR and
`PROBE_ONLY=async-nats,tracing-opentelemetry`. The rmcp probe now
spells InitializeResult directly. Both initial builds used its deprecated
ServerInfo alias. Rechecking native gave the same 438,144 bytes. The
P3 alias spelling was measured only once. Unfiltered offline metadata
lacked Android dependencies. The two measured platforms have complete
filtered metadata for all 265 normal packages.

The native 0.44 adapter compiled in 253 s. The sandbox initially denied
the local fixture sockets. Repeating with loopback access passed two
embedding tests and four native protocol tests in 0.26 and 0.66 seconds.
The adapter was 49,539,424 bytes, SHA-256
`de608aacb624b6b50721a05bbdf31a100f0001fc558357ad7b540befc1c4c702`.
These are deterministic local OpenAI and Ollama protocol fixtures.
No vendor endpoint, live model or external credential was used.

### Additional checks

The following checks exited zero. Inventory had seven passes, security
four. Native allowlists matched 170 kernel and 171 host packages and
vendored WIT matched. SDK used Node 24.18.0.

```sh
cargo fmt --all -- --check
cargo fmt --manifest-path scripts/inventory/Cargo.toml -- --check
cargo fmt --manifest-path spikes/pc01/Cargo.toml -- --check
rustfmt --edition 2024 --check spikes/pc01/measure.rs
clippy-driver --edition 2024 -D warnings spikes/pc01/measure.rs -o target/pc01/clippy
cargo clippy --locked --offline -p fastgentic-kernel -p fastgentic-host --all-targets -- -D warnings
cargo test --offline --locked --manifest-path scripts/inventory/Cargo.toml --target-dir target/inventory
cargo clippy --offline --locked --manifest-path scripts/inventory/Cargo.toml --target-dir target/inventory --all-targets -- -D warnings
for lock in Cargo.lock spikes/{rig-p3,pc01,pc01-rig}/Cargo.lock; do
  CARGO_NET_OFFLINE=true cargo audit --no-fetch --file "$lock" --json
done
npm ci --offline --prefix sdk --ignore-scripts
npm test --prefix sdk
python3 scripts/pr13/test_security_boundaries.py
python3 scripts/check-native-boundary.py
actionlint .github/workflows/quality-security.yml
node scripts/orchestration/check-constitution.mjs
```

### Review and follow-up

This runtime change is transparent to JSON-defined behaviour, presentation
and the existing frontend and gateway. It is shared by signed applications
and providers. There is no new public route, catalogue item or discovery
requirement. Explicit warmup belongs to the embedding. No new launch step
is required. The [migration ledger](../../prs/MIGRATION-MATRIX.md)
records the retired lookup and retained paths. Durable state and trust
checks remain mandatory. Only the scoped checks above ran. Full workspace,
release packaging, six native engine pins and hosted checks require a
combined branch and qualified runner with adequate disk. Requalify the
changed kernel before deployment. No device, cloud or release result
is implied. PC-02 requires independent acceptance here and separate
owner approval to start.

## Independent review correction

The first independent review of
`0e1c9659cf27b0c0dc71d3fd7d6558500221d59ab5fe503c16c19c35560efaa5`
found a registration race. Invocation already denied a revoked signer,
but a replacement signed before revocation could displace a working
route after an asynchronous wait. Registration now retains the verified
signer ID and checks the fixed trust map, revocation and both expiries
after its final wait. It publishes the retained version and route while
holding the same locks as activation. The new test parks registration
after cold compilation is submitted, revokes the second signer, expects
a signature error and invokes the original route successfully.

The earlier performance tables and five fresh process samples describe
the pre-correction build. The full #75 timing batch was not repeated.
After the fix the signed host returned alice in acme and measured
91,112,704 bytes with SHA-256
`aa8ee914eacf88d8cb4130c6cfbead6ef8bc7fb4fd0632917a2ea71ed75e2a18`.
The [repeat diagnostic](pc01/paired-final.json) matched all 60 outputs.
With other local qualification running, preparation took 8.50 s and
admission 30.46 ms. Relink p50/p95 was 5.44/9.88 ms including the call
and reuse was 3.67/6.30 ms. Treat these as correctness samples under
load. They cannot establish a general performance improvement.
The [run manifest](pc01.sha256) binds runtime, fixtures, reports and
locks to their file contents.

The post-review rerun split the same kernel test command into
`--lib --test signed_runtime --test resource_admission` and
`--test execution_store`. The unit, six signed runtime and three
resource tests passed. The separately invoked paired test also passed.
Kernel all-target Clippy with warnings denied, formatting, security,
native boundaries, WIT and constitution checks passed. The execution
store uses the same hash-checked kernel, lowering and SQLite components.

## Acceptance · 20 December 2026

Independent reviewer pc01_review accepted
`b99614c2c42b5a6d0b4e755a49a17307fcf180a195bb316760d85b3120b6e790` for local qualification.
The reviewer independently reran the revocation regression in 21.07 s,
verified all 24 manifest hashes, recomputed the paired measurements
and checked the clean diff. The post-fix execution-store run passed all
three cases in 290.48 s, including delegated restart and the reopened
pinned checkpoint. The controller verified this result before archival.
PC-02 is eligible for separate owner approval. Performance and hosted
release gates remain with their named owners.
