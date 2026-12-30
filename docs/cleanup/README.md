# Cleanup before PC-16 and PC-17

Baseline b83c57a2, 28 December 2026. Local source cleanup only. No release,
environment, session, signature, database or historical baseline was changed.
Reproduce the full path inventory with
`cargo run --locked --manifest-path scripts/inventory/Cargo.toml --bin fastgentic-inventory -- --revision b83c57a2`.
Use the implementation commit for the second run. The baseline enumerated 4,261 paths
including 439 binary files. Its classifications are historical suggestions. The
following ordered dispositions take priority for this cleanup. Use the
[caller ledger](../evidence/pc15/callers.tsv) for individual ownership and
[historical ledger](../evidence/pc07/legacy.tsv) for original fingerprints.

| Decision | Scope | Caller evidence, replacement or exit |
|---|---|---|
| DELETE | src/bin/fastgentic-travel-demo.rs | [Travel review](travel-server.md). CI runs both guards from tests/travel_policy.rs. Keep released service artifacts. |
| DELETE | scripts/distribution/{bootstrap.rs,build.py,check_signing.py,fetch.py,install.py,publish.py,sign.py} | Inactive source bootstrap and installer chain. Rust distribution build, signing, installation_check, source_build and publish own release. Keep scripts/distribution/source.rs and payload checks. |
| DELETE | scripts/demos/{publication.mjs,provenance.mjs,publish.py,wait-codeql.py} | No active publisher consumers. Rust demo_publication, build_provenance, codeql and receipt verification own the path. Preserve historical fingerprint exclusion strings. |
| DELETE | crates/local-values direct hex edge | No use in crate, tests or included source. Preserve other users and locked versions. |
| CONSOLIDATE | .github/workflows/installed-journeys.yml and quality-security.yml | Use existing verified diff and restart input catalogue. One eligible domain selects one browser instead of two. Shared inputs, unknown history and both domains select both. Keep aggregate build policy and independent workflow. Migration gate runs recovery once. Engine acquisition and pinned engine qualification remain separate. |
| KEEP | scripts/demos/webchat.mjs, catalogue, shared SDK, gateway, runtime, P3 providers, Rust distribution and CLI | All six current demos use this path. Keep gateway, service, compiler, provider and isolated inspection binaries with distinct contracts. Shared HTTPS module consumes rustls and httparse. Protocol adapters use the a2a library name. |
| COMPATIBILITY-ONLY | examples/network, travel and house-buying legacy SQL, centre, portal, coordinator, prepared workers and old probes | PC-16 and PC-17 own retirement. Grants, dynamic probes, old exports, scope assignment and signed session recovery block deletion. House legacy/demo.json is still read by distribution qualification. Preserve settlement readers and three detail probes. [SQL review](settlement-review.md). |
| COMPATIBILITY-ONLY | examples/federation historical broker, relay, polling, portal and authority tools, scripts/demos/explorer.mjs and export-factory.mjs | Retain independent handoff, routing and authority-import coverage. PC-17 must prove equivalent transport, duplicate rejection and replay before removal. No catalogue launch route. |
| COMPATIBILITY-ONLY | scripts/reference-examples, scripts/pr13/example-runs.py, scripts/demos/qualify.py, public-smoke.py and native browser probes | Preserve reference preparation, inspection, restart, enquiry receipt and simultaneous House/Travel pin independence until distribution qualification owns those exact cases. |
| KEEP | remaining example descriptors, signed inputs, shared build helpers, embedded clients, fixtures, SDK tests, spikes and historical qualification scripts | Entry points include test globs, relative imports, dynamic profile selection and direct operator invocation. No deletion on absence of a literal basename alone. Preserve distinct failure and recovery checks. |
| KEEP | all remaining inventory rows including evidence, generated schemas, images, locks, vendored contracts, ADRs and workflows | No tracked WASM binaries. Preserve provenance, reference captures, recovery fixtures and pinned package boundaries. No demonstrated equivalent for other removals. |

Compatibility-only describes the intended support boundary. Some source tools can
still be run manually. Their presence remains a migration cost. Current signed
demonstrations are not evidence of a completed historical cutover.

SQL review binds the original ledger entry, replacement bytes, runner, compatibility
decision and independent report. The scanner rejects direct references and grants.
Dynamic callers still require reviewed traces and real recovery tests. Review
identity is enforced by independent review of changes, not by a hash. New recovery
suites require reviewed code. No command is taken from a disposition file.

## Verification at 00d54236

Independent reviewer /root/review approved implementation
`00d54236f0ffafa3e1e983e73b62070fc8240c5d102895683211796c505bd5ab`
against b83c57a2 after checking the diff, source and replacement pins, routing,
Node migration recovery and seven focused tests. The implementer ran the Rust
and browser checks. No GitHub checks or release qualification ran here.

### Measured footprint

The native inventory reports 4,256 paths at the implementation commit. The
production-source estimate counts physical lines, including inline tests, in
src, crates, components, sdk/{embed,packages}, deployment, cli,
scripts/{demos,distribution} and examples, excluding tests, test, fixtures,
benches, __tests__, test_* and *-check, *.check, *.test path components.
It includes legacy launch and release sources so their removal is visible.
The all-source column includes orchestration, tests, spikes and evidence.
Configuration, Markdown and locks are outside both source counts.

| Language | Production scope before → after | All paths before → after |
|---|---:|---:|
| Rust | 81,803 → 80,884 | 126,783 → 125,924 |
| JS including MJS, CJS and JSX | 26,430 → 26,357 | 55,436 → 55,582 |
| Python | 1,115 → 490 | 16,624 → 15,999 |
| TS including TSX | 12,285 → 12,285 | 12,872 → 12,872 |
| SQL | 2,055 → 2,055 | 2,082 → 2,082 |
| CSS | 2,522 → 2,522 | 2,648 → 2,648 |
| HTML | 245 → 245 | 325 → 325 |
| Shell | 359 → 359 | 773 → 773 |
| PowerShell | 64 → 64 | 64 → 64 |
| WIT | 409 → 409 | 3,149 → 3,149 |

The scoped reduction is 1,617 lines. Across all source paths it is 1,338.
The root Cargo package has zero application-specific binaries, down from one.
The former debug server occupied 17,198,512 bytes outside the release.
Both revisions use one supported demo launcher, one shared package factory and
one Rust publisher package with separate CLI and demo publication operations.
Removed scripts were dormant. Dependency declarations fell from 508 to 507.
Both inventories have 3,356 lock entries and 1,436 distinct manager/name/version
triples. Active migration SQL remains 158 files, plus six compatibility fixtures
and twelve outside examples, 176 total. No evidence supported further SQL deletion.

### Local runs

Apple Silicon, 8 CPUs, 16 GiB, Node 24.18.0, Cargo 1.97.0. Use
`CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0`, locked offline, three jobs.
Both builds recompiled the same eight workspace crates with warm dependencies.
One observation per revision. Filesystem cache and background load vary.

| Command suffix after cargo, with --locked --offline -j3 | Before seconds | After seconds | Result |
|---|---:|---:|---|
| build -p fastgentic --bins | 58.29 | 31.86 | CLI retained |
| test -p fastgentic --bins, then --bin fastgentic --test travel_policy | 31.15 | 21.38 | 92 passed, 5 ignored both times |
| test -p fastgentic-distribution, unit harness only | 18.06 | 41.87 | 60 passed, 13 ignored across all harnesses. After run overlapped browser work. |

Additional checks passed with `cargo fmt --all --check`,
`cargo clippy --locked --offline -j3 -p fastgentic --bin fastgentic --test travel_policy -- -D warnings`,
`cargo test --locked --offline -j3 -p fastgentic-local-values` (8 passed,
1 ignored subprocess), `cargo test --locked --offline -j3 --manifest-path scripts/inventory/Cargo.toml --test isolated` (2),
`npm --prefix sdk test` (92), `node --test scripts/orchestration/*.test.mjs`
(23, including seven routing and retirement cases rerun at the reviewed head),
`node scripts/check-migration-inventory.mjs --statement-callers`,
`python3 scripts/check-native-boundary.py` and `python3 scripts/audit-source.py`
(Gitleaks 8.30.1, zero findings). Ignored tests include external publisher
tools, native fixtures and protected environments. No claim of hosted verification.

### Installed synthetic journeys

[Previous runs, hashes and reproduction](../evidence/pc16-17-performance/parallel/journeys/README.md).
Used the same retained candidate, private test publisher, signed WASM and
browser fixture with FASTGENTIC_COMPLETE_SALE=1 and FASTGENTIC_TEST_INTERACTIVE=1
for assisted. Rebuilt each app from this worktree after server retirement.
The test driver was built before the dependency-only manifest cleanup.
All four top-level application hashes matched that table. All four passed
local, loopback and offline checks. The unchanged private distribution was
311,595,929 bytes including a 48,512,656-byte CLI. No new release archive.
The assisted model is a separate 3,338,802,660-byte prerequisite.

| Journey | Artifact bytes before and after | Wall s before → after | Checked outcomes |
|---|---:|---:|---|
| Network | 38,888,012 | 80.82 → 53.38 | 3 tabs, 12 restored paths, private decisions and transaction receipts |
| Travel | 38,889,006 | 82.65 → 63.77 | 5 tabs, 12 restored paths, stale refusal, independent approval and decline |
| Manual sale | 45,975,405 | 160.74 → 129.42 | 5 tabs, 520 completed executions and 593 effect receipts |
| Assisted sale | 53,819,322 | 139.73 → 169.18 | 5 tabs twice, assigned human actions, local Gemma 3, registration, 266 completed executions and 343 effect receipts |

Elapsed times include the harness, audit and cache checks. Single samples
include two slower results above. This run establishes functional continuity.

### Installed runtime sample

Compared [earlier runs](../evidence/pc16-17-performance/parallel/six.jsonl)
with [current samples](installed.jsonl). Each series contains five launches
and 150 warm reads per app. Checked identical CLI, browser, app commit and
installation digests across series. Candidate CLI 0.5.5 SHA-256
`5d0432e67b5944b3f4ef8340b2a1fb15e79ec3e1c4e0e18cf72e156a2412772f`,
Chromium 159.0.8154.6. Each elapsed start ends after first authenticated
screen and validated read. This is a control for continuity using the same
installed binary. Differences cannot be attributed to cleanup.

| App and installation prefix | Median start s before → after | Max after s | Warm read p95 ms before → after |
|---|---:|---:|---:|
| network 48d4780d | 11.014 → 9.627 | 11.656 | 101.874 → 84.446 |
| travel b844a82d | 10.689 → 9.937 | 11.252 | 95.393 → 75.849 |
| house-buying 4fedf258 | 13.735 → 10.780 | 11.467 | 232.255 → 117.074 |
| house-buying-assisted 237e7000 | 23.279 → 18.824 | 23.809 | 179.443 → 174.206 |

With FASTGENTIC_BIN and CHROMIUM_PATH set, use a disposable prepared home
per installation. Run `node sdk/tests/installed-performance.mjs "$HOME_TEST" "$APP" "$PIN" target/sample.jsonl 5`
once per table row with a fresh output series. Summarize each series separately
using `node docs/evidence/pc16-17-performance/summary.mjs docs/cleanup/installed.jsonl`.
The summary includes variance, percentiles and throughput. These runs do
not isolate engine execution or reproduce the integrated container test.

[Remaining acceptance work](completion.md) is separate from this cleanup.
