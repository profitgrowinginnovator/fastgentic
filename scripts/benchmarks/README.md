# Fastgentic performance harness

This is a development and qualification harness, not a production runtime. It
uses the real compiler JSON parser, signed release verifier, Wasmtime kernel,
component registration and invocation APIs when a signed fixture is supplied.
It reports capabilities that are not available in the checkout as
`unsupported`; it never substitutes a mock operation for an unsupported
production path.

## Smoke and baseline commands

Run the parser correctness smoke without starting a guest:

```sh
CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR="$PWD/target" TMPDIR="$PWD/target/tmp" \
  cargo run --manifest-path scripts/benchmarks/Cargo.toml --locked -- \
  --smoke --iterations 1 --warmup 0 \
  --output target/tmp/benchmark-smoke.json
```

Run a new report in a quiet session. The historical schema-1 worker report stays in `baseline.json`. Write a new report to a separate file.

```sh
CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR="$PWD/target" TMPDIR="$PWD/target/tmp" \
  cargo run --manifest-path scripts/benchmarks/Cargo.toml --locked -- \
  --iterations 15 --warmup 3 --concurrency 1,4,16 \
  --output target/tmp/benchmark-report.json
```

Schema 4 adds `--cold-iterations` (defaults to `--iterations`). Each entry in
`cold_trials` records engine creation, signed registration and first invocation
in nanoseconds. Registration includes compilation and linking. The end-to-end
sample includes teardown. A missing interval means the previous phase failed.
Fresh kernels never receive warmup calls. They share a benchmark process and
the OS page cache. Use `--cold-iterations 5 --iterations 30 --warmup 0
--concurrency 1,10,100` with a signed fixture for PC-14.

The harness reports nanoseconds, p50/p95/p99, min/max, sample standard deviation
and the half-width of a 95% normal-approximation confidence interval. A single
sample has no estimated uncertainty and reports both uncertainty fields as
null. The interval is descriptive and assumes independent samples.
Byte counts are reported separately as `value_bytes`; they are never treated as
latencies. A correctness failure makes the command exit non-zero after writing
the report when a report could be built. An invalid fixture is rejected before
measurement. The report records the SHA-256 of the benchmark sources, Cargo
manifest and lockfile. The Git commit identifies the checkout seen at
invocation. Each signed benchmark provides component, release, input and
expected-output digests for later comparison.

`--smoke` labels output as `correctness_smoke`. It parses JSON and verifies
any explicitly supplied signed fixture. It marks guest execution and
composition as `skipped` when their inputs are present. The optional durable
CLI driver still runs when both its arguments are supplied. An ordinary run
labels its output as `timing_observation`. Record quiet-session conditions
separately with the results. The topology is one post-run process-group sample,
and the cold-row RSS fields bracket the last timed call.

## Signed fixture contract

The `--fixture-dir` directory must contain all of the following files:

| File | Meaning |
| --- | --- |
| `application.wasm` | Signed application component bytes |
| `application.release.json` | Detached release envelope signed over its exact manifest bytes |
| `trust-root.json` | Public verification root and optional route/tenant/actor metadata |
| `input.json` | Bounded JSON invocation input |
| `expected-output.json` | Exact JSON output expected from the signed component |

The harness verifies the release signature, expiry, revocation state, ABI,
component digest and JSON fixture inputs before timing. Every successful
direct kernel invocation is compared byte-for-byte with `expected-output.json`. The
`parallel_invocation_1`, `parallel_invocation_4` and `parallel_invocation_16`
rows describe separate concurrency levels. Each reports that level's
round-duration percentiles, successful requests per second and error counts.
All tasks arrive at a start gate before the timer releases them. Round duration
includes release scheduling and runs until every result has been collected.
The kernel can queue or reject requests and the gate does not establish
simultaneous guest execution. The signed payload is shared by all tasks at
each level. The fixture
identity is synthetic unless the caller supplies an approved production
fixture; reports must retain the fixture digest and must not call synthetic
identity evidence production qualification.

Example signed-fixture run:

```sh
CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR="$PWD/target" TMPDIR="$PWD/target/tmp" \
  cargo run --manifest-path scripts/benchmarks/Cargo.toml --locked -- \
  --fixture-dir target/benchmarks/invoice \
  --definition examples/invoice/application.json \
  --registry target/benchmarks/registry \
  --iterations 50 --warmup 10 --concurrency 1,4,16 \
  --output target/benchmarks/invoice/report.json
```

Build fixtures with the repository's pinned signed application workflow and
retain the public WASM, release envelope, trust root, input and expected
output outside the source tree. Use a disposable fixture for business
operations. Keep private signing keys and live data outside this harness.

To recheck an existing prepared Travel project, copy its public fixture
files into a separate directory and select its recorded public trust root.
This signature smoke works independently of the project's running service.
The Travel checkpoint/resume scenario uses the CLI driver below.

```sh
mkdir -p target/benchmarks target/tmp
signed_fixture="$(mktemp -d "$PWD/target/benchmarks/travel-signed.XXXXXXXX")"
cp "$benchmark_project/application.wasm" "$benchmark_project/application.release.json" \
  "$benchmark_project/input.json" "$benchmark_project/expected-output.json" "$signed_fixture/"
jq -en --slurpfile envelope "$signed_fixture/application.release.json" \
  --slurpfile trust "$benchmark_project/.fastgentic/trust.json" \
  '$envelope[0].key_id as $id | $trust[0][$id] | select(.public_key | type == "string")
   | {key_id: $id, public_key_hex: .public_key, valid_until_unix_ms, revoked}' \
  > "$signed_fixture/trust-root.json"
CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR="$PWD/target" TMPDIR="$PWD/target/tmp" \
  cargo run --manifest-path scripts/benchmarks/Cargo.toml --locked --offline -- \
  --smoke --fixture-dir "$signed_fixture" --iterations 1 --warmup 0 \
  --output target/tmp/benchmark-travel-signature.json
```

## Durable local CLI benchmark

The driver accepts a disposable, prepared, signed project with a running local
service. It verifies the configured CLI version, checks that the CLI verifies
the signed application and records hashes for the CLI, local profile, signed
artifacts, input and expected output. It checks that a public invocation
returns a runnable execution and that the public resume completes the same
execution with the expected JSON. Each CLI command has a 45-second timeout.
The driver stops the run on a failed command or unexpected receipt. It leaves
service startup and shutdown to the operator.

For the Travel fixture, use an installed Fastgentic 0.3.0 release with its
bundled assets and a new project directory. In the first terminal:

```sh
benchmark_cli="$(command -v fastgentic)"
"$benchmark_cli" --version
mkdir -p target/benchmarks
benchmark_project="$(mktemp -d "$PWD/target/benchmarks/travel.XXXXXXXX")/project"
"$benchmark_cli" init "$benchmark_project" --example travel
(
  cd "$benchmark_project"
  "$benchmark_cli" build application.json -o application.wasm
  "$benchmark_cli" build infrastructure.json -o infrastructure.wasm
  printf '%s\n' '{"cli_version":"0.3.0","capability":"travel.assess"}' > durable-benchmark.json
  jq -e '.tests["train-1840"].expected' application.json > expected-output.json
  printf 'Use this project in the second terminal: %s\n' "$PWD"
  "$benchmark_cli" run application.wasm --profile local
)
```

In the repository root in the second terminal, set `benchmark_project` to the
printed absolute path and use the same executable.

```sh
benchmark_cli="$(command -v fastgentic)"
mkdir -p target/tmp
CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR="$PWD/target" TMPDIR="$PWD/target/tmp" \
  cargo run --manifest-path scripts/benchmarks/Cargo.toml --locked --offline -- \
  --smoke --durable-cli "$benchmark_cli" --durable-project "$benchmark_project" \
  --iterations 1 --warmup 0 --output target/tmp/benchmark-travel-smoke.json
```

The `durable_checkpoint_via_cli` and `durable_resume_via_cli` rows include CLI
process startup, local socket transport and the signed execution work. Stop the
local service with Ctrl-C once the run finishes. Use a quiet host and record
larger samples for performance comparisons.

## Mode boundaries

The modes record whether the relevant operation ran:

- `clean_disk_cache_process_cold` remains unsupported because this process
  cannot evict or verify the OS page cache.
- `new_process_verified_compatible_persistent_cache` remains unsupported until
  the runtime exposes a verified compatible persistent cache.
- `already_running_host_empty_component_state` measures a fresh in-process
  `Kernel` only; it is not a gateway process-start measurement.
- `warmed_running_host` reuses one registered kernel and signed route.
- `durable_resume_running_service` reports checkpoint and resume through the same local service.
- `restart_resume` remains unsupported until a controlled benchmark restarts the service at the checkpoint.

Never label a fresh process or an in-process restart as disk-cold. Run quiet
qualification sessions separately and preserve the exact commit, workload,
fixture digest, cache state, hardware and toolchain in each report.

### Saturation and queueing

Run once with the default unrestricted client and again with
`--max-in-flight 32`. The latter releases all tasks at the same barrier
and includes time waiting for a client permit in each round. It leaves
kernel limits unchanged. It does not retry any invocation. The report
keeps resource exhaustion and other failed requests in the error total,
and exits unsuccessfully when either occurred. Compare the two workloads
separately. A successful queued workload does not establish that 100
guests can execute at the same time.
