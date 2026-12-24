# PC-15.5 local qualification

In progress on `planning/pc-15-5`. The owner authorized implementation and deferred all pushes until completion. No acceptance, signed production release or downstream eligibility is implied. The [brief](../../prs/PRs/PC-15.5-self-describing-applications.md), [capability checks](../../prs/PC-15.5-CAPABILITIES.md) and [operator guide](../operations/self-describing-demos.md) define the boundaries. The two existing PC-15 designs retain their owner approval. Neither design was replaced here.

## Application results

The candidate integrates runtime and packaging work at `dd09dd46` and `57b6b5d5`. The four packages below were built locally for `69c28d76`, with WASI P3, nightly 2026-12-05 and WASI SDK 34. Package version 0.5.4 is separate from CLI candidate 0.5.3. Local fixtures use test signatures, locally built tools and retained test assets. They cannot be distributed. Timings are single development runs including verification.

| Application | Files | Installed bytes | Prepare | Root WASM SHA-256 |
|---|---:|---:|---:|---|
| Review desk | 763 | 17273549 | 29.97 s | `66db46ad7c95bed948c65f586d5b8f53b9ff4d476031aaa0ca4594e4fca180f2` |
| Shared inbox | 761 | 16687412 | 28 s | `9b8006a3c0171bbc8fdebe8f46456a87181213c067901a89f829b2677533c02f` |
| House buying | 1022 | 41059169 | 49.35 s | `3459bdeaa1f86683c9b0ba9783e8d9991befaae6099c76ed41fd6da4dbe0aff4` |
| Assisted house buying | 1050 | 43781300 | 35.96 s | `1aaae4d0738ce7fff7ce36d2670ea15e0f816c48b8d2649b251b75c25d114f86` |

Local host SHA-256 was `808db3cf4673c2ee056578d8e8e868e9424555d75bac1c3a243ef8568088752f` and compiler SHA-256 was `bd70c42f74cb96b70d5d787ef1c47993c1901a6e867ce8809f0d970efd99e047`. Rebuild before qualification after any code change. The public stream inspector passed for each package. Supply FASTGENTIC_PACKAGE as the package files directory and FASTGENTIC_DESCRIPTOR as its source descriptor for the package test. For mirror tests set FASTGENTIC_TEST_REGISTRY to the locally built registry and P3_DEV_ROOT to the qualified tools directory.

```sh
cargo test --locked -p fastgentic --bin fastgentic prepare_built_portable_package -- --ignored --nocapture
cargo test --locked -p fastgentic --bin fastgentic signed_wasm_prepares_from_mirror -- --ignored --nocapture
cargo test --locked -p fastgentic-local-values
cargo test --locked -p fastgentic-events
cargo test --locked -p fastgentic-compiler --test records_catalog postgres -- --ignored --nocapture --test-threads=1
```

The [PostgreSQL fixture instructions](PR-PC-07.md) require a fresh isolated database. Use the test scope only. The local fixture ran PostgreSQL 16.16 over loopback with a disposable CA, TLS, SCRAM and temporary storage. The isolated build reported 19 P3 imports. Provider SHA-256 was `6003d541e1ef5ca66fcb37ad2455c685656d05ac0f9e9d7b70259a53c481bdd2`. The baseline signed catalogue and case tests passed in 92.29 s with page p50 63.78 ms and p95 91.50 ms.

## Browser observations

The rerun with the migration pin at `8cc21e59` passed with one successful
claim and both decisions retained after token renewal. Launching the
gateway again with a deliberately changed pin failed before serving.
The linked captures come from this rerun.

The local browser harness started packaged services directly using synthetic identities. Chromium build 1255 was selected explicitly after the default Playwright executable was missing. The practice desk exercised payment approval, recorded consent and a second isolated sign-in. The shared inbox resumed two pending tasks, signed in five users and allowed one competing reviewer to claim the item. The second reviewer saw the remaining item. Renewal showed both decisions in history. Read-only SQLite inspection found both executions completed at revision 10, with invoice released and onboarding rejected. Both workforce rows were terminal at revision 3. Desktop, claim and mobile views passed the browser journey's accessibility and repeat-capture checks. Mobile here means a Chromium viewport. Native device qualification remains separate.

[Desktop](pc15-5/team-desktop.png) · [Claim](pc15-5/team-detail.png) · [Mobile](pc15-5/team-mobile.png)

## Example migration matrix

The [PC-15 inventory](pc15/entries.md) retains the original sources, commands and historical results. For a prepared package below use `fastgentic demo run ID`. Use the package hashes above for these specific local builds. A source test or client has no independent published installation digest.

| Entry | Current input and delivery boundary |
|---|---|
| Practice desk | [review-desk](../../examples/review-desk/demo.json) moved from a launch manifest to a portable root. Browser practice and separate progress passed. |
| Team review | [shared-inbox](../../examples/shared-inbox/demo.json) moved from a source fixture to a separate portable root. Recovery and browser results are above. |
| Invoice | [Review flow](../../examples/invoice/review.json) consumed by team review. Independent starter and advised intake still need full discovery coverage. |
| Onboarding | [Review flow](../../examples/onboarding/review.json) consumed by team review. The deployment test compiles a [starter](../../examples/onboarding/application.json) with synthetic settings. |
| Property review | [house-buying](../../examples/house-buying/demo.json) uses the shared builder. Older website inputs remain compatibility fixtures. Complete parity belongs to PC-17. |
| Assisted sale | [house-buying-assisted](../../examples/house-buying-assisted/demo.json) uses scoped Rig selection. Live hosted qualification is pending. |
| Hello and toy | Generated CLI starter and [extension fixture](../../examples/toy/application.json). Keep compiler paths and prove empty-setting preparation separately. |
| Parallel | [Warehouse](../../examples/parallel/application.json) still needs pinned execution and replay under the prepared release. |
| Infrastructure | [Profiles](../../examples/infrastructure/README.md) supply provider fixtures. No independent website. Prove profile selection through discovery. |
| Models, workers and knowledge | [Advice](../../examples/demo-models/README.md), [workers](../../examples/workers/README.md) and [knowledge](../../examples/knowledge/README.md) are integration inputs. Verify live retrieval separately from the model. |
| Headless, React and React Native | Retain client and device fixtures. Requalify access against one prepared gateway and unchanged renderer. |
| Federation and scenarios | Protocol and scenario clients remain separate test harnesses. Prepared-release parity and replay pending. |
| Travel, network and Explorer | Preserve earlier snapshots and readers. Their legacy native website manifests stay outside the new catalogue. PC-16 and PC-19 own domain replacement. |

## Additional signed checks

At `e3d45021` the rules tests passed 12 cases. The signed line-amount test passed in 280.10 s. Travel returned 101 minor units for three seats at 0.335 using half-away rounding. Funding returned 5062 for five hours at 10.125 using half-even. Both rejected the wrong currency. The signed application digests were `c2ee5c89b0900d644fce32bfef121854f3f5c34d456ae8b10b961896cfe9ecb3` and `ab4b2c017695491d2d5d93f0127409365c6e03f008ff9cd58fbb0015581818e1`. These tests supply scalar prices directly. They do not qualify a price lookup.

The two-store guard and race suite passed four tests in 755.66 s. Reopening the provider preserved committed transitions and rejected stale changes in travel and network. Both outboxes contained three committed case changes after contention and replay. The grouped report suite passed on SQLite `1c725c07fc26efb9ecd9e6b8da615ee2db81ce1ac4c73f47db9b316699af873c` and PostgreSQL `ab1c3f440307e980d753d1fa3fca3880cc201727b00dd4b3c003dad3d28702ec` in 197.58 s. A fourth change introduced EUR. Both stores retained four outbox entries and reported EUR 99 and GBP 202 in minor units on consecutive pages.

The [signed advice procedure](../../examples/demo-models/README.md#signed-rig-evaluation) passed four invoice and onboarding cases in 35.16 s using Fastgentic Rig with local Ollama Qwen2.5 7B. The signed model provider digest was `b112be8c7ce6d67f11f37b32639dbc02417598304fff3789106de99224d09ebb`. Absence of calibrated confidence forced abstention. A separate signed tool test used a synthetic upstream with the real Rig adapter and passed in 383.19 s. The adapter required the qualified nightly toolchain, http-tls feature and working pkg-config binary.

```sh
cargo test --locked -p fastgentic-compiler --test flow_rules signed_line_amounts -- --ignored --nocapture
cargo test --locked -p fastgentic-compiler --test records_catalog case_membership -- --ignored --nocapture --test-threads=1
cargo test --locked -p fastgentic-provider-contracts --test signed_model signed_tools_require_checkpointed_approval -- --ignored --nocapture
```

### Follow-up checks

A second signed onboarding exercise at `e3d45021` moved the selector into
a separate WASM component. The parent SHA-256 was
`87838d083569c789b8751ca80a390d3868d2bbdbce015275f69020aa9ceefed8`,
the child was `c9c6b0a17425da4baa384ab7cd4ab6f0973910ff15954a134c2f51eebe8b6741`.
Local preparation, a loopback server emulating a third-party GitHub origin,
verified offline reuse, conditions across components and secret revocation
passed in 572.67 s. This includes repeated unoptimized compilation.
Inspection bounds the graph to 32 distinct components, eight levels and
128 MiB of WASM. Each component has its own 60 s inspection deadline.
This duration does not establish release-mode performance.

At `eacfd89e` both stores passed the same race and grouped reports with
specific denial and conflict assertions in 153.74 s. The test with CI set
rejected local inference and verified the hosted package with synthetic
settings in 70.39 s. The four package tests passed again with profile
validation in 25.09, 21.25, 37.82 and 44.08 s respectively, using the
original local package inputs listed above. The signed retrieval test
passed in 178.49 s with the real Rig adapter, controlled vector responses
and an authorized reindex. Only the local model advice run used actual
language model inference.

The compiler accepted the four real deployment declarations against the
[offline schema](../demos/deployment.schema.json). It rejected an external
destination default and a dependency escape. The migration inventory caught
an unrecorded change in the historical Travel reader. Inspection confirmed
only runtime platform qualification changed. Added the Linux and Apple
Silicon cases to its record and made unsupported platforms fail closed.
The check passed with all 300 historical ledger rows accounted for.

```sh
cargo test --locked -p fastgentic-provider-contracts --test signed_model signed_rag_uses_real -- --ignored --nocapture
cargo test --locked -p fastgentic-compiler --lib
cargo test --locked -p fastgentic --bin fastgentic
cargo test --locked -p fastgentic-records --lib
cargo test --locked -p fastgentic-distribution
cargo fmt --all -- --check
cargo clippy --locked -p fastgentic -p fastgentic-compiler -p fastgentic-records --all-targets -- -D warnings
python3 scripts/check-native-boundary.py
python3 scripts/binstall/test_cache.py
python3 scripts/pr13/test_security_boundaries.py
node scripts/check-migration-inventory.mjs
node --test scripts/orchestration/documentation.test.mjs scripts/orchestration/demo-inputs.test.mjs
node scripts/orchestration/check-constitution.mjs --documentation
```

## Capability ledger

| ID | Evidence and remaining work |
|---|---|
| A | Signed mirror and cached reuse passed at `c81a454d` in 129.23 s. The hosted assisted fixture passed in 48.11 s with a synthetic credential and no external inference. Switching to local weights requires consent. Verify full selected-provider dependency coverage, simultaneous preparation, third-party publishing and rollback. |
| B | Guarded revisions and signed startup migration plans are present. Both stores passed interrupted upgrades and grant drift at the provider boundary. Full gateway invitation ordering still needs an integration check. |
| C | Signed case grants bind the operation, projection and tenant partition. A read-only principal cannot combine case and operation grants to write or report, and loses access when the case grant is removed. Verify delegated lifecycle, exports and live subscription revocation. |
| D | Conditional composite keys support one active record per scoped combination. Both stores passed conflict, rollback, replay and outbox checks. Verify status audit and a second independent reservation model. |
| E | The shared inbox uses server-side eligibility and durable claims. Two queues passed stale page rejection across connections and reconnect. Combine reassignment and revised evidence with live client delivery checks. |
| F | Event suite passed 13 tests, three ignored. The retained signed replay kit and broker tests need separate qualification. Exercise connector failure and audited recovery across the full signed path. |
| G | Exact line calculations and grouped two-store reports passed. Prove date selection, authorized bounded lookups and atomic expiry against confirmation. |
| H | Real local inference and controlled tool and retrieval tests passed separately. Verify retrieval, tool denial and private escalation in a single signed flow. |
| I | Prove lossless history transfer, evidence replacement, revocation and recovery around journalling. |
| J | Prove bounded tenant-level observations, denied controls, redaction and disconnected operation. |

## Delivery and review

Independent review at `c81a454d6aff4053eaf0be375c27216ace7b5a1c6da34e1c80f8b22a80dfd2b2` confirmed the consent, single-transfer and initial delivery corrections. Local workflow tests substituted a fixture for gh, deferred old and draft releases, rejected malformed pages and selected four journeys after promotion. No hosted dispatch occurred. Keep previous signed versions and historical migration inputs. The four portable packages replace catalogue entries while retirement of domain-specific sources requires parity in the owning briefs. See the [previous entry inventory](pc15/entries.md). Earlier infrastructure, embedded and model samples still require prepared-release qualification.

Independent review at `e3d45021` identified broad failure assertions and
a missing authorized price lookup. The first is fixed and the second
remains open. Review of `eacfd89e` found a case-insensitive file alias
could overwrite an authenticated migration profile. Review at
`8cc21e592d174a196f2be54d33a600a984ceef8ba746507b31a8e9f3af889286`
confirmed exclusive output creation and the migration check before
startup and resume. At this point 73 CLI tests passed and three opt-in
tests were excluded from the default run.

Both `fastgentic-distribution check-sources` and
`fastgentic-distribution engine-run` rejected the prior native source
`59ad9be7aabb4b33088bb80c410a3c48459e81d0c211c9efbaa3b14f4794ddba`.
The compiler and kernel changed. Engine qualification, release fingerprints
and the mobile build cache now track the three embedded demo schemas.
Distribution tests passed 53 cases with nine opt-in tests ignored. The
offline native boundary check, four security boundary tests, two cache
tests and five documentation tests passed. Only a qualified build of the new
source can supply the missing release identities.

Hosted application-only selection, six-platform qualification, stable installation, mobile checks and release approval are outstanding. Do not update engine pins from local fixtures.

### Reviewed implementation head

Independent review of `15feea36dab7a7d317c810f06ab059c21b494f5df5289a123c3164eb06eeaa1b`
found no blocking regressions in the final schema tracking and evidence
changes. Both opt-in Minisign checks passed in 1.46 s using throwaway
keys. The tests rejected tampering and wrong identities and preserved
the legacy signature contract. No remote writes were made.

```sh
cargo test --locked -p fastgentic-distribution -- --ignored real_signatures_reject actual_signed_snapshot
```


### Recovery and inbox navigation

Independent review of `07a70be4e8300feed70cec0931c6cd50cffb8b3ccefccbd96030900eca785f47` found no blocking regression. The follow-up mirror fixture checks all four authenticated workspace inputs, rejects an undeclared migration and detects local profile replacement. The CLI suite passed 74 tests in 0.75 s with three opt-in tests excluded. Clippy passed for CLI, compiler and the audited SQLite provider.

Signed P3 tests used SQLite `1c725c07fc26efb9ecd9e6b8da615ee2db81ce1ac4c73f47db9b316699af873c` and PostgreSQL `ab1c3f440307e980d753d1fa3fca3880cc201727b00dd4b3c003dad3d28702ec` with a throwaway PostgreSQL 16.16 TLS server. The paired recovery tests passed in 127.46 s. After a unique index conflict the first namespace remained committed, the second rolled back its backfill, and reopening the kernel permitted repair and retry. Schema drift, withheld grants and downgrade failed closed. Dry run left no intermediate version. Independent counts found three outbox entries in each store. Membership and active uniqueness passed in 134.94 s with four entries per store. Both runs preceded the navigation rebuild.

The SQLite provider suite passed 14 tests in 0.11 s with the browser test run separately. Two connections exercised insertion ahead of an offered page, stale navigation rejection, reconnect and disjoint pages for both queues. The subsequent P3 SQLite build took 29.88 s and produced `3d5ddf09627ced72aa53012d5b7355c32b19320c4701360623c2163c62f6d82a`. The vendored VFS emitted 33 C warnings.

The PC-09 browser regression gate remains **red**. Chrome differed on the empty view. Chromium headless shell 1255 matched the empty views and failed on the populated inbox. A separate diagnostic retained a failing exit code while collecting all comparisons. After one unstable 320 px capture, the repeat completed all interaction and accessibility assertions with 32 of 40 comparisons outside tolerance. Substituting only the reference stylesheet from `c15f425e` in the isolated diagnostic passed all 40 in 7.43 s. The shared stylesheet changed during PC-15. No baseline, product style or threshold was changed. Review the current visual differences before accepting any new reference images.

```sh
cargo test --offline --locked -p fastgentic-compiler --test records_catalog -- --ignored migration_recovery
cargo test --offline --locked -p fastgentic-compiler --test records_catalog -- --ignored case_membership
cargo test --offline --locked -p fastgentic --bin fastgentic
cargo test --offline --locked -p fastgentic-sqlite-provider --features audited-workforce,execution-history
cargo test --offline --locked -p fastgentic-sqlite-provider --features audited-workforce,execution-history -- --ignored browser_work --nocapture
```
