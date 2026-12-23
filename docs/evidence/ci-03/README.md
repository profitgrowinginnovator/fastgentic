# PR-03 · Distribution helper compiler cache qualification

The [PR-01 measurements](https://github.com/profitgrowinginnovator/fastgentic/pull/88)
show repeated builds of fastgentic-distribution across release and demo
jobs. This first experiment tests one precondition for cross-job reuse.
Can a compiler cache reproduce a fresh native helper byte for byte, and
how much work remains when Cargo has no prior output?

## Local observation

22 December 2026 on Apple Silicon macOS, source
`6178b99a55e1f5430df5e78795116dffe60e20d6d9e755ebadabc50708a39bc6`.
Cargo and rustc 1.97.0, host aarch64-apple-darwin, sccache 0.22.0.
All builds used three Cargo jobs, dev debug level zero, incremental
compilation disabled and offline locked dependency sources. The daemon
used loopback and an empty private disk cache limited to 1 GiB. No remote
cache backend was configured. The experiment used a fresh home and a
local registry mirror of the existing Cargo source cache.

| Build in order | Fresh target | Wall s | Hits | Misses | Non-cacheable calls |
|---|---|---:|---:|---:|---:|
| Plain Cargo | Yes | 160.77 | — | — | — |
| Plain repeat | No | 11.75 | — | — | — |
| Cold compiler cache | Yes | 222.33 | 0 | 124 | 37 |
| Warm compiler cache | Yes | 78.03 | 124 | 0 | 37 |
| Warm repeat | No | 3.45 | 0 | 0 | 0 |
| Second warm build | Yes | 104.44 | 124 | 0 | 37 |

All six binaries matched SHA-256
`514b591343f04bc5ccee9d893fa7f19c3e28eb9918152ae0bf174c81f67c416d`.
The two clean warm builds each hit 123 Rust compilations and one C/C++
compilation. Cache errors were zero. The cache occupied 65 MiB and the
last target directory occupied 301 MiB. A repeat reusing the target
directory issued no compiler requests. Keep Cargo reuse where valid.

This small, sequential sample includes other activity on the host.
The 61.56s cold penalty and 56.33–82.74s warm savings exclude network
transfer, tool download and server startup. They cannot establish
typical savings for hosted jobs. Keep the existing production path while
measuring actual restore, invalidation and upload overhead.

## Repeat and compare

The [Linux workflow](../../../.github/workflows/compiler-cache.yml)
runs only on edits to its own definition or explicit dispatch. It uses a
read-only hosted Linux job. The standalone tool archive is verified before
extraction. The job prefetches dependencies, measures the first five
phases, compares bytes to the initial plain build and checks for actual
warm hits and zero reported cache errors. The existing distribution
binary suite runs against the resulting build tree. Run summaries contain
timing, digests and counters. No artifact, compiler cache or credential
moves between jobs. The workflow has no publishing or deployment steps.

For a local repeat, use the matching archive from the
[upstream release](https://github.com/mozilla/sccache/releases/tag/v0.22.0).
The GitHub-reported Apple Silicon archive SHA-256 was
`6dc66b4708994e0fae454f290ec010cb54eb3e1d409580c1c4bd5e99aad0d2ab`
and the extracted executable was
`cd6d2c97161b270a3212119d0c86b2d4bd584aa56a1acf2bb1c14dd197a9e8b6`.
The Linux archive digest is pinned in the workflow. The source Cargo.lock
digest was `eb692185a839b62f545d3e2e4566ad3d23775c0f188e5b937b62baf7cd81cb74`.

Use an isolated worktree with a fresh, fixed absolute CARGO_TARGET_DIR
and SCCACHE_DIR. Move the target directory aside between fresh phases.
Set RUSTC_WRAPPER only in the cached phases. Run the following commands
with the same toolchain, profile and target in each phase.

```sh
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
/usr/bin/time -p cargo build --locked --offline -p fastgentic-distribution
shasum -a 256 "$CARGO_TARGET_DIR/debug/fastgentic-distribution"
```

Use `sccache --start-server` before the cold phase, `sccache --zero-stats`
before each cached measurement, `sccache --show-stats` afterwards and
`sccache --stop-server` on exit. Run
`cargo test --offline --locked -p fastgentic-distribution --bin fastgentic-distribution`
after the final build.

## Rollout boundary

Before enabling shared caches, measure on representative hosted jobs and
test architecture, compiler version, feature, profile and lockfile
invalidation. Require separate trust domains for untrusted PRs and
trusted release operations. Verify tooling, native engines, pinned
models, npm and browser inputs independently. Measure common WASM and
catalogue bytes on all six targets before extracting any common build.
A cached compiler result cannot replace native acceptance or a signed
receipt. No compiler cache from this experiment is eligible for promotion.

## Local checks

The distribution binary suite passed 38 tests in 46.89s against the
last warm target with the wrapper unset. Six opt-in tests for prepared
packages, historical signatures, actual services, browser and model tools
and publisher signing were ignored by that suite. No qualification is
claimed for those cases. Actionlint 1.7.7, Bash syntax for both workflow
steps, Rust formatting and the constitution check passed. Both platform
archive checksums and member names were verified before proposing the job.
