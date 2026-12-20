# RD-2 qualification record

## Scope and provenance

- Brief: [PR-RD-2](../../prs/archived/PR-RD-2.md), SHA-256 `02b00032239c52f5ffec95cc959e4e4e3841dcea937d8c32790bb907b16df894`.
- Accepted prerequisite: RD-1 at `a2b92c0155fee65743f868e2457db32b9922588d03255e6b0a6a2cbf61f75cab`.
- RD-2 admission baseline: `10f8147c9905b5f4e00e78106f9c5268d21500187ead07f5df4b5ece2a69d7ce`.
- Authorized changes: `scripts/inventory`, `docs/inventory`, and this record. The migration ledger sets parity and evidence requirements for future changes. RD-2 removed zero product source paths.

The standalone [Rust inventory](../../scripts/inventory/main.rs) resolves a revision once, enumerates its Git tree, and reads the raw blobs from that tree. It never uses the working tree or index as data. The tool writes its report to standard output. The tool has its own locked Cargo manifest outside the product workspace.

The [migration ledger](../inventory/migration-ledger.json) maps proposed retirements to replacement functionality, ownership and exit checks. The [path observations](../inventory/path-observations.json) distinguish source and prepared launch paths, duplicate runners, example-owned SQL, fixed identifiers and listener addresses, protocol adapters, role-specific processes, fixture assumptions, and orphan assets requiring reference tracing. The classification retains the qualified model manifests and their content-addressed assets, including the MiniLM inputs used by House Buying and Travel. The bounded asset trace found references for the three tracked example images and DOCX files, both model manifests, and both model configuration blobs. Wider dynamic asset and release-package tracing remains a retirement gate.

## Reproduce the tracked report

Run from the repository root with Rust/Cargo 1.97.0 and cached crates for the standalone inventory manifest. The explicit revision describes the repository at admission, before the inventory entered the tree.

```sh
mkdir -p target/tmp
rd2_baseline=10f8147c9905b5f4e00e78106f9c5268d21500187ead07f5df4b5ece2a69d7ce
cargo run --locked --offline --manifest-path scripts/inventory/Cargo.toml -- \
  --root . --revision "$rd2_baseline" > target/tmp/rd2-report.json
cmp target/tmp/rd2-report.json docs/inventory/repository.json
shasum -a 256 target/tmp/rd2-report.json
```

The two generated copies matched the tracked [repository report](../inventory/repository.json) byte for byte. Schema v2 contains 2,901 paths, 27,523,707 source bytes, 312,776 text lines, 112 binary files, and 534 example paths across 16 variants. The report is 1,867,533 bytes. Its SHA-256 is `9d150fbdf15045aba68632025351a9b4fd316cf7eeb3d46e75eb8e4ade49caee`.

| Migration purpose | Files | Bytes | Text lines |
| --- | ---: | ---: | ---: |
| Keep | 1,790 | 21,766,107 | 155,069 |
| Genericise | 350 | 2,397,779 | 67,031 |
| Replace with JSON | 103 | 335,271 | 12,813 |
| Test-only | 327 | 1,869,996 | 51,463 |
| Delete after parity | 285 | 972,121 | 22,121 |
| Justified exception | 46 | 182,433 | 4,279 |

There are 349 manifest declarations (318 Cargo, 31 npm). The checkpoint parser's 382 rows included 38 Cargo package self-identities. Comparing the two outputs by normalized manifest/alias recovered three Cargo target declarations in the ingress crate and two npm requirements in the compact Travel MCP manifest.

The report also contains 1,420 resolved package records sourced directly from the six admitted lockfiles. Each Cargo record has its exact locked version and its ordinal in the corresponding file, including workspace packages and multiple versions of one name. Each npm record uses its exact locator in the `packages` map, including one root per lockfile and three SDK workspace links. Links retain the target path and its locked version. The npm lockfiles omit versions for their three root records, which appear as `null`.

| Lockfile | Records |
| --- | ---: |
| `Cargo.lock` | 488 |
| `scripts/orchestration/admission/Cargo.lock` | 35 |
| `spikes/rig-p3/Cargo.lock` | 370 |
| `examples/federation/package-lock.json` | 99 |
| `examples/travel/mcp/package-lock.json` | 96 |
| `sdk/package-lock.json` | 332 |

## Retained behavioral and performance evidence

The generated report indexes 104 visual captures, 30 browser runs, five startup records and one benchmark by original tracked path. The [PR-20 demo record](PR-20.md) and [demo status](../demos/status.md) document existing browser journeys and source/packaging boundaries. The [prepared visitor startup](PR-18.md) records an actual standalone start/stop and six separate credential audiences. The [PR-06A benchmark](PR-06A.md) records p50/p95 invocation and RSS for a different workload. The [PR-13 startup log](pr-13/dec08-startup.log) records socket readiness in its original environment.

The [variant evidence map](../inventory/variant-evidence.json) covers 27 executable and support variants across all 16 inventory prefixes. It ties existing launch paths, test entry points and historical captures to owners and parity, security and recovery gates. Historical preparation, browser and doctor timings retain their recorded stages and platform.

Comparable demo cold start, latency percentiles, process count, peak RSS, and signed artifact size remain unmeasured on a common workload. Historical timings have different workloads, hardware, and dependencies. RD-8, RD-11 and RD-16 own shared-runtime, packaging and full journey qualification. The inventory regenerated historical evidence references from Git. Browser, model and deployment qualification was outside this inventory change.

## Local checks

- macOS 26.1 on arm64, Rust and Cargo 1.97.0. Five standalone inventory tests passed. The tool's Cargo formatting and Clippy checks passed with warnings denied.
- Two independent invocations over the admission commit reproduced the report byte for byte. Generation ran with unrelated tracked working-tree changes present. In a separate fixture, modifying and staging a tracked file and adding a symlink left the pinned report byte-identical. The tool rejected the later commit containing the symlink and a partial repository root, in both cases emitting no JSON. Passing an output destination was rejected, including paths to Git metadata, paths outside the checkout and an existing directory.
- Repository formatting, two contracts tests, contracts Clippy with warnings denied, and the staged Gitleaks 8.30.1 scan passed. SDK/browser suites and hosted qualification were outside local scope.
- Cargo Audit 0.22.2 reported no advisories in the standalone tool lockfile using cached advisory database commit `9af89d8dc6de67777f9d58b78106c8add835ea2b`. The sandbox denied access to the crates.io index lock. The audit used no network.
- Independent architecture/security sign-off and hosted checks remain pending on the candidate head. RD-2 remains in the active briefs pending acceptance.
