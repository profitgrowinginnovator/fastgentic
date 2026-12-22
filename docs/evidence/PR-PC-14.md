# PC-14 performance qualification

On 22 December 2026 the owner approved parallel implementation and
benchmarking on `pc/14-performance`, starting at the provisional PC-13
revision `6edae1bbfb74d7b3c174db7578539801ba7f0ed821569f4aefe00ec08064a329`.
Acceptance requires independent PC-13 acceptance and a rerun on that base.
This scope includes the native benchmark and runtime. It excludes frontend
changes, deployment, merge and publication.

The development harness comes from PR #75 at
`e6fe9f882337b218d923747bdda576a95af38db763f3ac04a6b13bf741092d0f`
with the PC-00 observations patch. Its original lock no longer resolves
with the current kernel. Following PC-01, seed the isolated lock from the
workspace lock, resolve offline and retain the result. This keeps the
product dependency graph separate. The historical baseline in the harness
is retained only for provenance.

## Signed in-process baseline

Apple M3, 16 GiB, macOS arm64, Rust and Cargo 1.97.0, Wasmtime 51.0.2.
Use the pinned WASI P3 setup from PC-02. Run in a quiet checkout. The
fixture is synthetic and uses only the public test signer. The first two
reports below intentionally retain the nonzero correctness exit. Inspect
the report even on failure. Use a fresh output directory for each rerun.

```sh
set -e
python3 scripts/cargo-v4.py build --offline --locked -j 2 --target wasm32-wasip3 -p fastgentic-kernel-fixture
export CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --locked --offline -p fastgentic-kernel --test signed_runtime create_offline_cli_fixture_and_export_definition
src=target/pr-02
dst=target/pc14/echo
mkdir -p "$dst"
cp "$src/fixture.wasm" "$dst/application.wasm"
cp "$src/fixture.release.json" "$dst/application.release.json"
jq '.trust_roots["synthetic-test-only"]|{key_id:"synthetic-test-only",public_key_hex:.public_key,valid_until_unix_ms,revoked,route:"echo",actor:"alice"}' "$src/deployment.json" > "$dst/trust-root.json"
printf '%s' '{"value":42}' > "$dst/input.json"
cp "$dst/input.json" "$dst/expected-output.json"
shasum -a 256 "$dst/application.wasm"
export CARGO_BUILD_JOBS=3 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo build --locked --offline --manifest-path scripts/benchmarks/Cargo.toml --target-dir target/harness
XDG_CACHE_HOME="$PWD/target/pc14/cache-saturation" /usr/bin/time -l target/harness/debug/fastgentic-benchmarks --fixture-dir target/pc14/echo --iterations 30 --cold-iterations 5 --warmup 0 --concurrency 1,10,100 --output target/pc14/saturation.json > /dev/null 2> target/pc14/saturation.time
XDG_CACHE_HOME="$PWD/target/pc14/cache-bounded" /usr/bin/time -l target/harness/debug/fastgentic-benchmarks --fixture-dir target/pc14/echo --iterations 30 --cold-iterations 5 --warmup 0 --concurrency 1,10,100 --max-in-flight 32 --output target/pc14/bounded.json > /dev/null 2> target/pc14/bounded.time
```

Run the two measurements separately so that the expected saturation
failure does not suppress the bounded comparison. No OS page cache eviction
or separate cold process per trial is claimed. Every cold trial starts a
new kernel without prewarming. No model, network or browser is involved.

[Initial report](pc14/before.json) at `aa7e343` used the unrestricted
command above with output stem `before` and harness SHA-256
`fd9ba6bac08d02dba8ee7dda01cf6a8ad2fe4f80cd40ee634312a9aed869430a`.
140 of 3,000 calls failed at concurrency 100. The paired reports at
`0f43d26` used harness SHA-256
`74f1727df99c694a061188ff845cd13a611610fbd3ffde7619acaca5d98bce8c`,
signed WASM `8a661b0f38637ef24a8d775ea77c814f55cafbcedca3e1576ebc04bd37c02553`
and envelope `e3e092487b1ca5497b2ef909022d5463c2e50ffea06028e041d53e1a4df77942`.

[Unrestricted](pc14/saturation.json) had 242 capacity refusals at 100,
zero other failures. [Bounded](pc14/bounded.json) queued clients at 32
in flight without retries or kernel changes. All calls completed. This
measures a client strategy only. Times below include scheduling and queue
delay for the whole round. The reports include raw samples, standard
deviations and approximate confidence intervals for the means.

| Bounded case | Trials | p50 ms | p95 ms | p99 ms | Requests/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fresh kernel through first call and teardown | 5 | 5376 | 5520 | 5520 | 0.19 |
| Cached route registration | 30 | 44.7 | 61.2 | 75.1 | 21.4 |
| Warm echo | 30 | 33.8 | 38.2 | 42.7 | 29.1 |
| 1 client | 30 | 33.3 | 34.4 | 41.8 | 29.7 |
| 10 clients | 30 | 95.8 | 126.6 | 146.5 | 99.8 |
| 100 clients | 30 | 918.1 | 1120.6 | 1200.0 | 105.9 |

[Unrestricted process](pc14/saturation.time) peaked at 86,147,072 bytes
RSS in 88.22 s wall time. [Bounded process](pc14/bounded.time) peaked
at 80,658,432 bytes in 89.59 s with 250.79 s user and 1.11 s system CPU.
The echo fixture differs from PC-00. These observations do not establish
a speedup over the historical browser workload or qualify a full flow.

## Isolated signed admission

Tested `26caf700f85a0bacd18133e2f6aac0dcdeedaddfc945f4b026d961cdfa9a8bb7`.
Keep the PC-02 fixture above. Build the test once and time the executable
reported by Cargo on an idle host. The local test binary had SHA-256
`eb8eb1b738df593fff54d2465f96966842a765ff8dea258722d582c69b6d6f03`.

```sh
export CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --offline --locked -p fastgentic --bin fastgentic --no-run
/usr/bin/time -l target/debug/deps/fastgentic-6e37d84d5ef2cf18 signed_watch_admission --ignored --nocapture > target/pc14/admission.log 2> target/pc14/admission.time
sed -n 's/^ADMISSION //p' target/pc14/admission.log | jq . > target/pc14/admission.json
```

The [raw observations](pc14/admission.json) alternate the original echo
component with a signed second digest that removes nested echo permission.
After every approval the first invocation must return the expected principal.
A second probe outside the timer verifies that the active grant changed.
The 18 expected denials in resident metrics are those narrower-grant probes.
Stale revisions and a failed final source check could not move the approval
or restore the wider grant.

| Validator | Trials | Approval p95 | Through first response p50 | p95 | p99 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fresh engine | 5 | 10,981 ms | 10,888 ms | 16,156 ms | 16,156 ms |
| Resident engine | 30 | 63.4 ms | 58.9 ms | 71.2 ms | 85.4 ms |

The first fresh trial also populated the resident cache for the second
digest. The following fresh trials recompiled retained objects in the
validator. The 30 shared trials added 60 hits and zero compilations. The
resident retained two plans representing 8,441,232 source bytes. The
[whole process](pc14/admission.time) peaked at 366,755,840 bytes RSS and
used 64.54 s user and 0.39 s system in 67.88 s elapsed. This comparison
covers staged releases in debug builds. It excludes JSON compilation,
watch debounce and browser readiness. It cannot establish a full cold
startup improvement or bound long-term process memory.

[ADR 0062](../adr/0062-watch-validation.md) describes the cache lifetime,
eviction and rollback. Only the preparation source changes. Standalone
approval keeps the fresh-engine path. Trust, revocation, resource
configuration, registries and execution state are independent.

## Local signed JSON watch comparison

Use the release profile on the same Mac. The runner at `712be32` uses
the PC-13 service check with the optional repeated measurement added
in `e8ff95d`. The candidate CLI and both engines were built together
from `26caf70` in this worktree. The earlier CLI is the installed
Apple Silicon build of `42b5647` from [run 50917985774](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50917985774).
Its application, compiler, kernel and host sources match the provisional
PC-13 base. The package version differs. Compare the two native
installations as a whole. The staged test above isolates the code change.

Verify the seed installer SHA-256
`c1809651d97ded4e175f753cfca59a5579ad93ae2573247db26ac32de2e63dbd`
before extraction. Use a fresh cache. The candidate uses only the unchanged
portable registry, templates, local dependencies and pinned composition
tools from that seed. [All 89 input hashes](pc14/portable-inputs.sha256)
were checked. No host, compiler or CLI from the seed was installed in
the candidate. No release or distribution signature is claimed here.

```sh
gh run download 50917985774 --name binary-aarch64-apple-darwin --dir target/pc14/seed
seed=target/pc14/seed/fastgentic-aarch64-apple-darwin
shasum -a 256 "$seed"
chmod +x "$seed"
XDG_CACHE_HOME="$PWD/target/pc14/seed-cache" "$seed" --help
git diff --exit-code 42b5647 HEAD -- components scripts/binstall/guest-source.json crates/compiler wit
cargo build --offline --locked -j 3 --release -p fastgentic --bin fastgentic -p fastgentic-host --bin fastgentic-host -p fastgentic-compiler --bin fastgentic-compiler
CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo build --locked --offline -j 1 -p fastgentic-distribution
prior=$(dirname "$(dirname "$(echo target/pc14/seed-cache/fastgentic/*/bin/fastgentic)")")
dest="$PWD/target/pc14/dev-install"
mkdir -p "$dest/bin" "$dest/libexec/fastgentic"
inventory="$PWD/docs/evidence/pc14/portable-inputs.sha256"
(cd "$prior/libexec/fastgentic" && cp -R registry tools local.wac local.wasm sqlite.wasm resource-policy.json profiles.json local.json examples "$dest/libexec/fastgentic/")
(cd "$dest/libexec/fastgentic" && shasum -a 256 -c "$inventory")
cp target/release/fastgentic "$dest/bin/"
cp target/release/fastgentic-host target/release/fastgentic-compiler "$dest/libexec/fastgentic/"
/usr/bin/time -l target/debug/fastgentic-distribution check-service "$dest/bin/fastgentic" --watch --watch-pairs 15 > target/pc14/watch-candidate.json 2> target/pc14/watch-candidate.time
/usr/bin/time -l target/debug/fastgentic-distribution check-service "$prior/bin/fastgentic" --watch --watch-pairs 15 > target/pc14/watch-before.json 2> target/pc14/watch-before.time
```

| Executable | SHA-256 |
| --- | --- |
| Distribution test | `022993975672323f1fa217926307c619a0a5e064b417531641b83f2c88eb6b74` |
| Earlier CLI | `e371214da64b5a05531b96202a199d32550566aa2d219b3a2cf65ad482bd0875` |
| Earlier host | `017b37bb33e031f065c5cad3eee084cb9049e5efb878728cec94d7650a364e46` |
| Earlier compiler | `211d0f75005453d480983d790a170090ab95c1ee347ce6b7faff3ae45f344caa` |
| Candidate CLI, 38,475,856 bytes | `b2d2358103c3aa36a2e2cc258ae831ab79f8eba2a00cce16d2c407d9f81692c1` |
| Candidate host, 25,768,432 bytes | `142dc568d4a9151f07a1f19b3084658d00954b9ddaee217e4690942821eaab94` |
| Candidate compiler, 25,790,080 bytes | `789d62dd6e067c6234a2681b37afbfc5fd88ba0be3c918301342b7908f5ccf7c` |

[Earlier](pc14/watch-before.json) and [candidate](pc14/watch-candidate.json)
used separate temporary projects, empty PATH and local SQLite.
Each edit begins before writing the source and includes debounce, build,
approval, polling and a verified response from the local service. The
first edit introduces a new digest. The next 30 alternate between the
same two versions in both runs. Both rejected malformed input, restored
the original response at revision 33 and stopped gracefully.

| Observation | Earlier | Candidate |
| --- | ---: | ---: |
| Service launch to first response, one observation | 6.15 s | 6.37 s |
| First new JSON edit, one observation | 9.86 s | 6.11 s |
| Cached JSON edit p50 / p95 / p99 | 8.27 / 14.80 / 15.18 s | 4.16 / 4.76 / 4.94 s |
| Warm CLI call p50 / p95 / p99 | 160 / 214 / 225 ms | 159 / 166 / 166 ms |

The cached edit p95 met 5 s in this comparison. The first edit exceeded
5 s. Warm CLI calls missed 100 ms. Both runs include process creation and
50 ms exit polling. [Earlier resource totals](pc14/watch-before.time)
and [candidate totals](pc14/watch-candidate.time) cover the whole test,
including setup and negative checks. Do not infer long-term RSS or
browser startup from these totals.

The [follow-up observation](pc14/watch-precise.json) used runner `f05d2f9`
with SHA-256 `cebc10cfe1c68a33946701be137918b6ac6fd17f2cd1e5801d8ef0137e7ef203`
and the same candidate command, writing to `watch-precise`. Short command
exit polling dropped to 2 ms for the first 500 ms. Warm p95 was 149 ms
and cached edit p95 was 10.72 s. The [run](pc14/watch-precise.time) overlapped
local inventory verification and review checks. It fails the quiet-session
condition. Keep both misses visible and rerun in isolation. Do not attribute
the differences solely to polling.

## Verification and open gates

On the provisional PC-13 base the CLI, host and kernel binary and library
tests passed 55 with two opt-in tests excluded. The staged admission test
above was run separately. All seven signed runtime tests and seven CLI
integration tests passed. Distribution passed 40 with nine opt-in exclusions.
The standalone harness passed seven. Formatting, strict Clippy for all four
packages and the standalone harness, the native dependency and WIT checks,
constitution and four security tests passed. On Node 24.18.0 all 74 SDK
tests, three clean consumers and iOS and Android bundles passed. Metro
warned about inherited terminal color settings.

```sh
cargo fmt --all -- --check
cargo test --locked --offline -p fastgentic -p fastgentic-host -p fastgentic-kernel --lib --bins -- --test-threads=2
cargo test --locked --offline -p fastgentic-kernel --test signed_runtime -- --test-threads=1
cargo test --locked --offline -p fastgentic --test catalogue_cli --test local_values_cli --test local_configuration_cli
cargo test --locked --offline -p fastgentic-distribution
cargo clippy --locked --offline -p fastgentic -p fastgentic-host -p fastgentic-kernel --all-targets -- -D warnings
cargo clippy --locked --offline -p fastgentic-distribution --all-targets -- -D warnings
cargo fmt --manifest-path scripts/benchmarks/Cargo.toml -- --check
cargo test --manifest-path scripts/benchmarks/Cargo.toml --offline --locked --target-dir target/harness
cargo clippy --manifest-path scripts/benchmarks/Cargo.toml --offline --locked --target-dir target/harness --all-targets -- -D warnings
python3 scripts/check-native-boundary.py
node scripts/orchestration/check-constitution.mjs
python3 scripts/pr13/test_security_boundaries.py
export npm_config_cache="$PWD/target/pc14/npm-cache"
(cd sdk && npm ci --ignore-scripts --no-audit --no-fund && npm test && node tests/build-examples.mjs && python3 tests/pack.py && node tests/bundle-native.cjs)
```

PC-14 stays open. The pending PC-13 corrections must be integrated before
acceptance. Repeat on the accepted base with a newly qualified engine
inventory. Full browser and container cold comparisons, mixed tenants and
long waits under load, memory retention, performance misses and independent
exact-revision review remain open. No downstream brief is unlocked.

## Integration of reviewed lifecycle changes

At `3d08e02820a9aea9c692a68e3c15006778036fcdd0fe32508fde1d406d3f05b1`
the branch incorporates the PC-13 changes through `b83f070`. The isolated
validator now receives its preparation source alongside the staging callback.
The callback runs under the activation lock. A rejected edit can leave
prepared code subject to LRU eviction, but it cannot retain the newly staged
files or publish an approval. The installer pins in this worktree describe
PC-13 only. PC-14 requires new native builds before installer packaging.

The optimized CLI had SHA-256
`c3dee2fa34a8b52ab2b87c397387c6c8a76ab775126432f367dddfa6fe69e965`.
The host and compiler reproduced the candidate hashes above. Build and
stage the three native binaries as above, using a new directory named
`fixed-install`. The test below passed both cases in 304.01 s. A pending
timer called a sibling from the original release after activation and
again in the reverse direction after rollback. The separate watcher test
preserved the prior timer and served the new behavior after forced restart.
Eight targeted CLI tests and four-package strict Clippy also passed.

```sh
export CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --offline --locked -j 1 -p fastgentic --bin fastgentic operations::local::watch
cargo test --offline --locked -j 1 -p fastgentic --bin fastgentic operations::site::
cargo clippy --locked --offline -j 1 -p fastgentic -p fastgentic-host -p fastgentic-kernel -p fastgentic-distribution --all-targets -- -D warnings
FASTGENTIC_TEST_INSTALLER="$PWD"/target/pc14/fixed-install/bin/fastgentic cargo test --locked --offline -p fastgentic-distribution service_check::lifecycle -- --ignored --nocapture --test-threads=1
```

The timing tables above predate this integration. Acceptance requires the
accepted PC-13 revision, remaining benchmark cases and independent review.

## Five fresh local projects after the lifecycle fixes

Tested `6bbfc710094213b10acd6664860febac6bccb5a069fc48ca88c53bdf6091ff71`
after the local build and other test workloads exited. The distribution
runner SHA-256 is `cebc10cfe1c68a33946701be137918b6ac6fd17f2cd1e5801d8ef0137e7ef203`.
Use the fixed installation above. Every invocation creates a new private
project, cache, signed release and resident service. The OS page cache
persists. The first project includes the 30 warm calls and 30 cached edits.
The remaining projects exercise the normal single-edit service check with
its coarser one-second status polling. The first project's first edit used
50 ms status polling. All five reproduced the same baseline and edited
digests, survived invalid source, rolled back and stopped.

```sh
set -eu
export CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo build --locked --offline -p fastgentic-distribution
dir=target/pc14/post-review-trials
mkdir "$dir"
git rev-parse HEAD > "$dir/revision"
shasum -a 256 target/debug/fastgentic-distribution target/pc14/fixed-install/bin/fastgentic
for trial in 1 2 3 4 5; do
  extra=()
  if [ "$trial" = 1 ]; then extra=(--watch-pairs 15); fi
  /usr/bin/time -l target/debug/fastgentic-distribution check-service target/pc14/fixed-install/bin/fastgentic --watch "${extra[@]}" > "$dir/run-$trial.json" 2> "$dir/run-$trial.time"
  jq -ce '[.passed,.stopped,.timings.ready_ns,.timings.first_response_ns,(.timings.warm_ns|length),(.timings.edits|length)]' "$dir/run-$trial.json"
done
```

[Samples and resource logs](pc14/post-review-trials/) include one report
and one time log per project. The [summary](pc14/post-review-trials/summary.json)
uses the harness percentile rule (round the zero-based fractional index),
sample standard deviation and a descriptive 95% mean half-width of
1.96 times standard deviation divided by the square root of the sample count.
Small samples and successive edits in one process limit inference.

| Stage | Count | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: | ---: |
| Validate and write lock | 5 | 4,226 | 4,431 | 4,431 |
| Locked application build | 5 | 4,145 | 4,613 | 4,613 |
| Service launch to readiness | 5 | 7,535 | 15,391 | 15,391 |
| Service launch through first response | 5 | 7,645 | 15,552 | 15,552 |
| First edit to new digest | 5 | 9,313 | 11,469 | 11,469 |
| Repeated edits to retained digests | 30 | 4,025 | 4,683 | 4,730 |
| Warm CLI to verified result | 30 | 105 | 129 | 132 |

The 5 s cached-edit target was met here. Uncached edits exceed that
threshold. The 100 ms warm target remains unmet through the CLI.
Launch timings begin after the application was built. They cannot be
compared with the historical browser or container baseline. The same
provisional acceptance limits apply.

## Mixed tenants during signed WASI P3 waits

Test code at `096a12008a935db6fc5c102674a85accc0ae9389fe0902197b2b7b85e141ef29`.
One four-store kernel, two independently signed routes for two synthetic
tenants, one prepared plan. Each of five trials holds two 10 s monotonic
clock waits. In the first part of each trial, six rounds send paired
identity requests with unique actors, with a 600 ms pause after each pair.
The test checks each actor and tenant, cancels one outstanding wait and
requires the other to complete naturally. It asserts unchanged plan count,
source bytes and compilation count after each trial. The elapsed time of
a pair includes both response checks. This measures the kernel under
active waits. Suspended durable workflows, network delivery, the authenticated
CLI and business processing have separate costs.

```sh
export RUSTUP_TOOLCHAIN=1.97.0-aarch64-apple-darwin
export CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
L="$PWD/target/pc14/fixed-install/libexec/fastgentic"; mkdir -p target/pr-06; P3_DEV_ROOT="$L/tools" "$L/fastgentic-compiler" build "$PWD/examples/invoice/application.json" "$L/registry" "$PWD/target/pr-06/application"
cargo fmt --all -- --check
cargo clippy --offline --locked -p fastgentic-kernel --test resource_admission -- -D warnings
cargo test --locked --offline -p fastgentic-kernel --test resource_admission --test signed_runtime -- --test-threads=1
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
node scripts/orchestration/check-constitution.mjs
cargo test --offline --locked -p fastgentic-kernel --test resource_admission --no-run
# Use the test executable printed by Cargo for this build.
set -eu
d=target/pc14/mixed/isolated
mkdir -p "$d"
bin=target/debug/deps/resource_admission-a922066677553de1
shasum -a 256 "$bin" target/wasm32-wasip3/debug/kernel-fixture.wasm
/usr/bin/time -l "$bin" mixed_tenants_during_signed_waits --ignored --exact --nocapture --test-threads=1 > "$d/report.txt" 2>"$d/resources.txt" &
runner=$!
printf 'elapsed rss_kib\n' > "$d/retention.txt"
while kill -0 "$runner" 2>/dev/null; do
  ps -axo ppid,etime,rss,comm | awk -v runner="$runner" '$1==runner && /resource_admission/ {print $2,$3}' >> "$d/retention.txt"
  sleep 2
done
wait "$runner"
tail -5 "$d/report.txt"; head -4 "$d/resources.txt"; tail -5 "$d/retention.txt"
```

The first preflight regression run lacked the PR-06 multi-table invoice
fixture. A compiler invocation without P3_DEV_ROOT then failed to locate
WAC. Using the installed compiler, registry and matching tools rebuilt
the example as `13cecac48f39ce1b55ff88faf27800122923ae01be66ca70330bcbc6ff03d887`.
The subsequent [checks](pc14/mixed/verified.txt) passed formatting,
strict Clippy for the changed test, three regular resource tests, seven
signed runtime tests, native and WIT boundaries, four security tests
and constitution checks. The opt-in test ran separately. There are no
product code changes in this follow-up.

Fixture SHA-256 `8a661b0f38637ef24a8d775ea77c814f55cafbcedca3e1576ebc04bd37c02553`.
Test binary SHA-256 `1fa156f60aa037a7b3667528accfeb5312bf2502bd7b493c73aebca241c91722`.
The [first test](pc14/mixed/first.txt) passed. Its [time wrapper](pc14/mixed/initial-time.txt)
exited with a blocked macOS sysctl. The [second run](pc14/mixed/overlap/report.txt)
overlapped launching the browser review, so its results are retained
separately. The final run followed the recovery suite and browser startup.
The local demo remained available. The OS page cache was retained.

[Final samples](pc14/mixed/isolated/report.txt) ·
[CPU and peak memory](pc14/mixed/isolated/resources.txt) ·
[Process samples](pc14/mixed/isolated/retention.txt).

| Observation | Count | p50 µs | p95 µs | p99 µs | Mean µs | Sample SD µs | Approx. 95% mean half-width µs |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Concurrent pair with both waits active | 30 | 7,405 | 12,940 | 13,393 | 7,804 | 2,238 | 801 |
| Cancellation to cancelled result | 5 | 189 | 208 | 208 | 172 | 40 | 35 |

The summary uses the percentile rule and descriptive interval above.
All 60 replies matched the principal. The five cancellations returned
the expected error and all five other waits completed. The prepared
cache held one plan for 4,220,614 bytes of source. A 59.61 s trial used
8.92 s user and 0.11 s system time. Peak RSS was 69,681,152 bytes.
The last sample was 67,552 KiB. This short observation cannot establish
a long-term bound. The initial saturation and cached edit results above
stand. The full warm CLI result still misses 100 ms p95.

The PC-13 installer rehearsal now passes on six targets. PC-13 live
qualification and acceptance, comparable browser and container runs,
a longer retention study, the warm CLI target, the accepted-base rerun
and independent review remain outstanding. No product gate is relaxed.
