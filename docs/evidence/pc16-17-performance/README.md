# Installed workspace measurements · 28 December 2026

These diagnostic runs compare signed demos from b675ba82 with earlier installed
revisions. Both House Buying releases carry version 0.5.4, so compare the
installation digests. The JSONL rows preserve those digests, source commits,
CLI hashes, browser versions and samples. These measurements predate any
layout change. The cleanup removes the old Network, Travel and conveyancing
publishers and their unused inputs. Keep signed releases, live matter readers,
migration tests and SQL used by the current applications.

## Reproduction

Use Node 24 with SDK dependencies installed and the signed Fastgentic 0.5.5
executable on PATH. Prepare the desired signed release in a dedicated home
with demo prepare or stage a previously verified installation there. Include
the corresponding inputs and model dependencies. Set CHROMIUM_PATH to a
local Chromium executable. From the repository root, run the following for
each app and installation prefix using a new output file for each environment.

```sh
node sdk/tests/installed-performance.mjs "$DEMO_HOME" "$APP" "$PIN" "$OUT" 5
node docs/evidence/pc16-17-performance/summary.mjs docs/evidence/pc16-17-performance/*.jsonl
```

Each trial starts a CLI process with a new XDG cache and browser context.
Installation, CLI version inspection and browser launch are outside the timer.
No OS cache flush. Times from spawn include the printed gateway URL,
authenticated task or case overview, then a completed entry read (ready).
First read duration excludes token issuance. Thirty sequential warm reads
per launch use the same synthetic identity and include HTTP and JSON decoding.
Warm throughput is the reciprocal of mean request duration, excluding gaps.
The summary uses nearest ranks and population variance. Peak RSS sums CLI
process tree samples once per second, excluding the browser. Shared pages can
count twice. Cache size uses du -sk. Case data stays in the disposable home.

macOS ARM64 had eight logical CPUs and 16 GiB RAM. Docker Desktop had eight
vCPUs, 11.9 GiB VM memory, a 10 GiB container limit, 1 GiB shared memory and
network disabled. Linux used node:24-trixie-slim with Chromium, procps,
CA certificates and Liberation fonts (local image index
833e75d034a12def4829ea40cf23aef29f0f979023f7f2501e4dbaac98611e6c).
Bookworm lacked glibc 2.39. The Linux ARM64 package lacks PMD and both house
factories stopped on unresolved placeholders. The emulated file uses the
signed x86-64 CLI via Rosetta with amd64 runtime libraries (image index
f566be230a9f5e04a00b0b602ae68be8a0a2a05d39e7f4bf418d5d24aca9767e).
Its arch field describes the ARM64 Node harness. Assisted requires 16 GiB
and was excluded from Docker. One macOS Travel and one House Buying trial
returned 401 during reads. The harness now renews expiring tokens before
timing requests. Incomplete trials have no result row.

## Acceptance limits

Host and container work overlapped, including image builds and preview work.
Load was uneven, so these differences cannot establish a release regression
or speedup. The integrated PC-17 gate remains open. It requires matched
resources, independent reproduction, full five-party scenarios and receiver,
PMD and provider measurements, CPU and separate inference and network costs.
These reads do not isolate admission, cached edits or deterministic execution.
No automation or signing action is exercised by the timing harness.

## Results

Five launches and 150 warm reads per row. Current installations are
48d4780d, b844a82d, 4fedf258 and 237e7000. Each current macOS median exceeds
30 seconds. Linux House Buying uses emulation.

| OS | Demo | Install | Ready p50 s | Ready p95 s | Warm p50 ms | Warm p95 ms |
|---|---|---|---:|---:|---:|---:|
| linux | house-buying | 4fedf258 | 81.33 | 91.81 | 95.2 | 226.0 |
| linux | house-buying | 86e293e6 | 75.39 | 78.72 | 153.3 | 251.7 |
| linux | network | 48d4780d | 100.27 | 137.53 | 251.9 | 711.8 |
| linux | travel | b844a82d | 87.32 | 109.45 | 108.2 | 686.5 |
| linux | network | 6cdffb0a | 26.42 | 28.84 | 77.8 | 145.5 |
| linux | travel | a4b54768 | 26.15 | 27.02 | 88.1 | 147.0 |
| darwin | network | 48d4780d | 86.33 | 122.09 | 130.9 | 405.8 |
| darwin | travel | b844a82d | 89.35 | 128.54 | 180.6 | 968.9 |
| darwin | house-buying-assisted | 237e7000 | 117.58 | 195.47 | 265.3 | 775.3 |
| darwin | network | 6cdffb0a | 29.12 | 31.45 | 109.6 | 263.7 |
| darwin | travel | a4b54768 | 23.71 | 28.11 | 123.1 | 248.3 |
| darwin | house-buying | 86e293e6 | 50.13 | 51.84 | 147.5 | 228.1 |
| darwin | house-buying-assisted | 3207a980 | 81.18 | 81.88 | 143.6 | 230.1 |
| darwin | house-buying | 4fedf258 | 66.00 | 71.41 | 169.3 | 389.9 |
