# PR-06A — Generic admission and scale qualification

**Passed on 2026-12-06.** Production signed admission enforces the expanded Component Model and core instance budgets. All prior acceptance suites were rerun on the corrected sources.

The trusted deployment may include `resource_policy` and `execution_limits` (fuel, deadline_ms, dispatch_depth). The kernel validates the policy before loading routes. A route's trusted infrastructure designation or execution-store binding selects the protected pool. Signed manifests and authenticated caller grants still control access. Counts of registrations and knowledge of capability kinds play no role in admission.

- [Policy schema](../../architecture/resource-policy.schema.json) and [example](../../examples/infrastructure/resource-policy.json)
- [Kernel admission and metering](../../crates/kernel/src/resources.rs), [host deployment parser](../../crates/host/src/main.rs) and [compiler declaration inspection](../../crates/compiler/src/declarations.rs)
- [Composition decision](../adr/0009-four-kind-resource-profile.md) and [qualification runner](../../scripts/verify-pr06a.py)

A reservation covers one store's worst permitted logical memory and table growth until the call returns, traps or is cancelled. The kernel refuses oversubscribed host, workload or tenant reservations. Admission preflight consumes the same class of reservation and does not execute service imports. A component cannot select a pool, raise a ceiling or replace authenticated grants by supplying its own requirements document. The resource document is an informational build output tied to the final WASM digest.

The synthetic scale fixtures compile independent implementations with distinct responses and component digests. Each scale point invokes the newly added implementation through the signed production CLI. The store benchmark separately measures typed component calls in Wasmtime with the same memory metering. Each sample runs in a fresh native process. Three rounds of simultaneous live stores report cold compilation, instantiation, invocation, throughput and process RSS and VSZ before compilation, during execution and after disposal. RSS may include allocator and engine caches after logical reservations have been released. The shared development machine limits each concurrency experiment to 768 MiB projected initial logical guest memory. The report records skipped cells explicitly.

Reproduce the implemented checks with `python3 scripts/verify-pr06a.py` from this repository using the PR-01 toolchain. Loopback and process-memory observation must be available. The model evaluation runs separately. On rollback retain the old host, compiler, signed applications and execution store. Compare each retained artifact against the target host policy before changing binaries; a component admitted under a larger policy may fail admission on the previous host. The corrective change does not migrate execution data.

Each admitted store holds one top-level Component Model instance. The `instances` field limits Wasmtime's underlying core module instances within that store, including composition adapters. The number of simultaneous top-level instances is bounded by store reservations. For each workload or named tenant the available slot count is the minimum of its store count, its linear-byte budget divided by the maximum store total, and its table-element budget divided by the maximum store total. Unreserved tenants share the remaining workload capacity. A standalone execution may need multiple slots if it dispatches nested operations.

The compiler reads `FASTGENTIC_COMPILER_STORE_POLICY` only from its trusted process environment. `FASTGENTIC_REGISTRY_BYTE_BUDGET` controls the total extension manifest bytes it will parse (default 4 MiB). `application.resources.json` contains static memory/table counts, per-core-module minima and optional maxima, and measured initialization totals. A null maximum indicates no declared maximum. Admission still enforces the configured maximum. The direct native allowlist includes the pinned engine translator. The resolved native package inventory is unchanged. The compiler uses the already-locked wasmparser version to inspect declarations.

The benchmark measures process memory with macOS `ps`. The absolute virtual size includes shared platform mappings. Subtract the pre-compilation baseline when examining virtual growth. Guest logical bytes exclude Wasmtime code caches, thread stacks, external model processes and native allocator overhead. This qualification does not establish a process RSS hard cap.

## Measured scalability

Apple M3, eight logical CPUs, 16 GiB RAM, macOS 26.1 arm64. Each reported latency or throughput is the median across three rounds of the indicated within-round statistic. Live RSS and VSZ are peak observed increases over the post-compilation process baseline. Post-disposal RSS is the increase over that same baseline after the last round. Sampling uses process snapshots.

| Kinds | Stores | JIT s | Instantiate p50 ms | Call p50 / p95 ms | Calls/s incl. teardown | Live RSS Δ MiB | Live VSZ Δ MiB | Disposed RSS Δ MiB |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1 | 3.99 | 0.78 | 0.33 / 0.33 | 1791 | 0.62 | 148 | 0.52 |
| 1 | 10 | 4.15 | 0.47 | 0.24 / 0.40 | 4210 | 1.80 | 1482 | 0.70 |
| 1 | 50 | 3.86 | 0.43 | 0.13 / 0.30 | 18819 | 7.50 | 7410 | 2.03 |
| 2 | 1 | 15.92 | 1.78 | 0.54 / 0.54 | 1032 | 0.75 | 364 | 0.52 |
| 2 | 10 | 16.19 | 1.09 | 0.36 / 0.52 | 7092 | 3.53 | 3642 | 1.19 |
| 2 | 50 | 12.98 | 1.13 | 0.28 / 1.97 | 9559 | 14.89 | 18210 | 3.17 |
| 4 | 1 | 18.52 | 1.64 | 0.45 / 0.45 | 1524 | 1.00 | 796 | 0.53 |
| 4 | 10 | 20.34 | 2.59 | 0.54 / 2.24 | 2674 | 6.20 | 7962 | 1.36 |
| 4 | 50 | 23.51 | 6.73 | 0.62 / 3.70 | 6570 | 29.31 | 39810 | 4.69 |
| 8 | 1 | 40.08 | 6.42 | 0.91 / 0.91 | 425 | 1.59 | 1660 | 0.47 |
| 8 | 10 | 108.47 | 4.94 | 0.76 / 0.87 | 3413 | 12.52 | 16602 | 2.67 |
| 16 | 1 | 66.54 | 11.68 | 1.26 / 1.26 | 500 | 2.81 | 3388 | 0.77 |
| 16 | 10 | 64.59 | 9.97 | 0.92 / 1.37 | 2149 | 23.66 | 33882 | 3.81 |
| 32 | 1 | 106.32 | 14.02 | 1.02 / 1.02 | 571 | 4.92 | 6844 | -1.88 |
| 32 | 10 | 95.87 | 32.38 | 1.13 / 1.88 | 1235 | 34.91 | 68442 | -5.09 |

At 50 stores the 8-, 16- and 32-kind cases exceeded the 768 MiB experimental logical-memory allowance. They were skipped. The largest executed group held 32 kinds in ten stores, initially 708.75 MiB of logical guest memory. All 15 executed cells have three rounds. The raw data includes the baseline, compiled, live and disposed readings and the slower throughput measure that includes instantiation and sampling. [Benchmark samples](pr-06a/benchmark.json)

## Isolation and recovery

The signed runtime admitted 50 simultaneously pending calls and rejected call 51. Cancelling all 50 and completing a fresh call took 23.62 ms before the final translator change and 19.29 ms on the corrected host. [Corrected-host run](pr-06a/production-security.log) The tenant-reservation test held one application call open while a different tenant and a protected infrastructure route completed. The actual Wasm growth probe exercised individual and aggregate bounds across two memories and two tables. Failed signed preflight preserved the working route. The PR-04 harness killed the host at five intent, effect, receipt and checkpoint boundaries and recovered all five. [Concurrent cancellation](pr-06a/fifty.log) · [Admission and growth](pr-06a/security-final.log) · [Crash boundaries](pr-06a/crash-tests.log)

The PR-05 regression also executed authenticated concurrent HTTP dispatch, reopened the local profile, and replaced the provider under the frozen host. [PR-05 commands](pr-06a/pr05-commands.json) · [Provider swap](pr-06a/profile-swap.log)

## Frozen extension qualification

| Kinds | Expanded instances | Core instances | Memories | Tables | Logical MiB | Signed build s |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 5 | 5 | 2 | 2 | 1.125 | 2.90 |
| 2 | 12 | 14 | 5 | 6 | 3.375 | 9.22 |
| 4 | 26 | 32 | 11 | 14 | 7.875 | 13.88 |
| 8 | 54 | 68 | 23 | 30 | 16.875 | 27.38 |
| 16 | 110 | 140 | 47 | 62 | 34.875 | 45.48 |
| 32 | 222 | 284 | 95 | 126 | 70.875 | 83.14 |

Host SHA-256 `9614509a5b58c558db4c803d70c7d88f445762045203c9bbad726e3b7446c9be`. Compiler SHA-256 `8de9435ef067db096658ec8c485e9e968458020f573f7631ba1fbdf7cd628d93`. Each signed artifact invoked its newly registered implementation. All 18 benchmark cells matched the immutable component digests. The latency and process-memory samples were retained from the byte-identical prior builds. [Signed builds](pr-06a/scaling.json) · [Resource declarations](pr-06a/requirements-32.json)

## Expanded component-instance gate

Wasmtime 48.0.11 exposes memory/table requirements through `Component::resources_required()`. Its store limiter enforces core module instance counts. A single top-level instance can contain multiple nested Component Model instances after WAC composition. The two counts differ on the signed two-kind fixture (12 component, 14 core) and the 32-kind fixture (222 component, 284 core). The current host's policy field `instances` controls the core count. Store slots bound the number of simultaneous top-level instances.

An isolated build of the same engine translator reads the actual component bytes and resolves the expanded graph. It counted 5, 12, 26, 54, 110 and 222 component instances across the six signed applications. For each it rejected a maximum one below the measured count and accepted the exact count. Reproduce with `python3 scripts/probe-component-counts.py target/pr-06a-pinned` after building the signed scale fixtures in that directory. [Probe](../../spikes/component-counts/src/main.rs) · [Twelve boundary results](pr-06a/component-counts.json)

The production host independently translates verified bytes on cold registration and cache hits. The compiler includes both expanded counts in its resource output and applies its trusted policy before running a lowering guest. Operators can set `component_instances` separately from the core `instances` field. Policies already in use receive the default of 512. The signed boundary probe copies only the application and release into a clean directory and tests both limits independently. [Automated test](../../scripts/probe-signed-instance-limits.py) · [Two-kind production result](pr-06a/signed-limit-2.json) · [32-kind production result](pr-06a/signed-limit-32.json)

During regression the old lowering deadline included blocking native JIT work and rejected the unchanged invoice. After isolating guest time, the application again produced its previous digest. A subsequent verification run detected a rebuild of the shared compiler executable during a digest assertion. The release probe now snapshots its two binaries in a private directory before signing and executing. [Intermediate lowering failure](pr-06a/invoice-first-rerun.log) · [Detected digest race](pr-06a/invoice-live-digest-race.log)

The candidate compiler rebuilt the accepted 2,931,141-byte PR-06 invoice application byte-for-byte (WASM SHA-256 `32dd12f35af12ec3d73667d99fd95628722158ebbf16e8daea9f131134fc5860`). The signed release returned `{"approved":true}`. Its durable invoice integration included scope denial, transaction rollback, migration replay and checkpoint recovery. [Signed release](pr-06a/invoice-release.log) · [Invoice integration](pr-06a/invoice.log)

A separate debug process translated the 32-kind component in a median 230.84 ms over three invocations, including process startup. This measures the incremental work of using the candidate count probe as a second pass. It does not measure an in-process accessor on a compiled component. [Timing samples](pr-06a/component-count-cost.json)

## Migration and qualification coverage

| Previous gap | Corrective implementation and evidence |
|---|---|
| Compilation and activation shared a fixed eight-memory/eight-table ceiling | Operator-supplied store and workload policy, actual WASM declaration metadata, independent signed preflight and bounded growth. [Policy schema](../../architecture/resource-policy.schema.json) · [Limiter tests](pr-06a/security-final.log) |
| One concurrency pool let applications compete with infrastructure | Workload reservations and named tenant capacity are charged before activation and dispatch. [Cancellation and recovery](pr-06a/fifty.log) |
| Arbitrary registry count could preclude future implementations | Catalogue allocation uses a trusted byte budget. The exact candidate compiler rejects a 16-byte budget and accepts 65 manifests under 1 MiB. [Registry probe](pr-06a/registry-budget.log) |
| Flat and balanced WAC layouts had only been compared at four kinds | The existing balanced router ran all six sizes and preserved the host and compiler hashes. The flat prototype still needs arity-specific construction. [ADR 0009](../adr/0009-four-kind-resource-profile.md) |
| Capability permission ceilings stopped at the registry entry | Transitive static binding checks, per-entry signing, and host dispatch grants. [Compiler ceiling test](pr-06a/static-grants.log) · [Signed scope-denial test](pr-06a/invoice.log) |
| Store limiter reported core instance admission only | The offline translator resolved component and core counts independently. Production admission checks both counts using the pinned engine translator. [Measured boundaries](pr-06a/component-counts.json) |

The compiler, host and kernel changed for the architectural correction. The synthetic extensions and registry probe subsequently used frozen copies. The cleared and referred decisions in the PR-07 evaluation remain separate from signed runtime qualification. Existing SQLite data requires no migration for this change. The earlier PR-03 ignored routing-capacity diagnostic targets the superseded ceiling and remains explicitly ignored in its normal suite. The measured signed 1–32-kind suite exercises the current admission policy.

## Regression results

All PR-01 through PR-06 acceptance suites completed. PR-06 ran all thirteen stages successfully, including the full PR-03 compiler suite, the SQLite execution-store suite and the concurrent local-profile suite. These runs used the nightly-2026-12-05 P3 development toolchain, WASI SDK 34, Wasmtime 48.0.11, WAC 0.12.0 and wasm-tools 1.264.0. The benchmark results and these regressions were collected in separate runs. The P3 suite's incompatible-WIT case and the signed runtime's forged-identity case required exit 1 and produced it.

| Suite | Evidence |
|---|---|
| PR-01 async WIT, WAC, streaming, cancellation, reentry, filesystem, TCP and TLS | [Command results](pr-06a/pr01.log) · [Runtime assertions](pr-06a/pr01-runtime.log) |
| PR-02 signed host, identity, isolation and audit | [Commands and host digest](pr-06a/pr02-summary.json) |
| PR-03 exact canonical round-trip, registration, sandboxed lowering, freeze and audit | [Commands and frozen digests](pr-06a/pr03-summary.json) |
| PR-04 SQLite, recovery and process kills | [Commands](pr-06a/pr04-commands.json) · [Execution store](pr-06a/pr04-execution.log) · [Crash results](pr-06a/crash-tests.log) |
| PR-05 one signed infrastructure artifact, authenticated dispatch and replacement | [Commands](pr-06a/pr05-commands.json) · [Integration](pr-06a/pr05-integration.log) · [Candidate host swap](pr-06a/profile-swap.log) |
| PR-06 signed invoice, invalid definitions, durable transactions, migrations, prior suites, WIT inspection | [All 13 stages](pr-06a/pr06-commands.json) · [WIT](pr-06a/invoice-wit.log) · [Release](pr-06a/invoice-release.log) |
