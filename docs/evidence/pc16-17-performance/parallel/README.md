# Parallel compilation and startup · 28 December 2026

On the same eight-core, 16 GiB ARM64 Mac all 20 final installed runtime
launches reached an authenticated screen and completed a validated read
within 30 seconds. The signed applications are from b675ba82. The base CLI
is the inner 0.5.5 release executable. The candidate is a local optimized
build based on 2e167b31 with the changes in this PR. Both report 0.5.5.
Use the recorded executable digests to distinguish them.

| App | Base median s | Final median s | Final max s | Warm p95 base → final ms | Peak tree RSS base → final KiB |
|---|---:|---:|---:|---:|---:|
| Network | 35.10 | 11.01 | 12.20 | 123 → 102 | 558144 → 735952 |
| Travel | 36.53 | 10.69 | 11.31 | 87 → 95 | 517648 → 710208 |
| House Buying | 37.83 | 13.74 | 16.12 | 155 → 232 | 419584 → 668528 |
| Assisted | 60.74 | 23.28 | 29.48 | 142 → 179 | 629504 → 728400 |

Parallel compilation uses more memory. Full request p95 also increased
in three cases. No new persistent code cache, stored grants or changes to
fuel, ABI, signing, readiness or model digest checks. The CLI opts in to
Wasmtime parallel compilation. Portable services use at most six Rayon
workers per process, capped by available parallelism. On a new portable
install with local models and a leading private workspace factory, only
that staging process can run during layer verification. A disposable
copy with corrupt model blobs failed verification. Its only launch file
was for the factory. Resume retains the previous ordering.

## Reproduce

Follow the [harness instructions](../README.md) with the same installation
digests. Use separate dedicated demo homes and an unpacked private copy
of the 0.5.5 runtime. Set FASTGENTIC_BIN to the absolute inner bin/fastgentic
path. For the candidate build with the following command.

```sh
cargo build --release --offline --locked -j4 -p fastgentic -p fastgentic-host
```

In a separate development copy use target/release/fastgentic and
target/release/fastgentic-host in bin and libexec/fastgentic respectively.
Record their checksums and the new Cargo.lock checksum in the local
inventory. Preserve the original compiler and providers. No changes to
the release or its signed source files. Run summary.mjs on each JSONL
file separately. Each row is one fresh session with 30 warm reads.

- base and four contain five alternating rounds with and without four
  compilation workers, before overlapping model verification.
- additional-base and additional-overlap retain two extra paired runs
  from a shell loop that unexpectedly counted down from one to zero.
- overlap contains five assisted trials with four workers and overlapping
  model verification. Two starts exceeded 30 seconds.
- six contains the final five trials per application with up to six workers,
  run sequentially after the other series. No concurrent Docker benchmark.

This tests the installed runtime. It excludes launcher unpacking, which
was included in the earlier cold XDG runs. It does not establish the full
PC-17 gate. Matched container and independent reproduction, full five-party
and external cost breakdowns, CPU, separate admission, edit and execution
timings remain open. The CLI change needs a separately approved release.
