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
