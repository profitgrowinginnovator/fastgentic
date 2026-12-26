# PC-15.5 qualification

The owner authorized implementation and delivery to main. The final native source was submitted for hosted qualification on `planning/pc-15-5`. No acceptance, signed production release or downstream eligibility is implied. The [brief](../../prs/done/PC-15.5-self-describing-applications.md), [capability checks](../../prs/PC-15.5-CAPABILITIES.md) and [operator guide](../operations/self-describing-demos.md) define the boundaries. The two existing PC-15 designs retain their owner approval. Neither design was replaced here.

## Signed native preview on 25 December 2026

The owner approved stable promotion of 0.5.3 and continuing PC-15.5 qualification. PC-16 and demo publication remain separate decisions.

[Preview run 51673642258](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51673642258) published commit `e5a9781e153ffcff676d132a0c7bcfe1a305ca76deadaa1f4818cc8b127c93bc`. On Apple Silicon macOS, cargo-binstall 1.25.3 rejected the development manifest's duplicate binary paths and could not expand the per-binary URL. A temporary single-binary manifest retained the package version, repository and complete signing metadata from Cargo.toml. Installation with `--only-signed --no-track --strategies crate-meta-data` verified the signature in 2.99 s including download and installation. The executable SHA-256 was `e18c617f11ce3d0370bfb34cdc60a01afced4bbec40916ad4141b957e0ad3602`.

After the sandbox denied writes to the default cache, a fresh temporary HOME and XDG_CACHE_HOME allowed `fastgentic --version` to report 0.5.3. Running `fastgentic demo check-manifest <path>` on all eight tracked example demo.json files returned zero. Both house-buying modes, Review Desk and Shared Inbox requested version 2 inspection. Running `fastgentic demo describe examples/review-desk/demo.json --json` on the unsigned checkout failed with a missing file. Signed demo installation, third-party publishing and stable registry installation remain unverified by this check.

## Main and hosted checks

[PR #103](https://github.com/profitgrowinginnovator/fastgentic/pull/103) merged
independently reviewed head `c9d95425f1c11485285c428ed678ffae76ae4026b99df756e8c1e501a4dfecef`
as `df9c79de464ee584e0802c3383b192d59401e28eda81e5a696d8a89ec7739483`.
Both trees were `23380fe843c913309796cf0f7174f6423782f30e2b20596c84d6674514f9990e`.
Fourteen checks passed, including [iOS and Android](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51658148357),
[Rust, SDK and security](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51658148318)
and CodeQL. GitHub resolved the prompt finding. Three conditional jobs
skipped. [Main dispatch](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51666283430/job/159707684593)
selected the two desks and two house-buying applications. Stable 0.5.2
deferred all four. Live public installs and a live third-party publication
remain unverified. The downstream examples remain gated.

The [macOS quickstart](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51666283399/job/159707434330)
found a stale generated reference. The PR comparison now runs
`python3 scripts/pr13/documentation.py target/debug/fastgentic --check-help`
after building the CLI. It rejected the original reference and accepted
the regenerated one. The installed quickstart still runs the full check.
Locally the full README walkthrough completed in 318.12 s with the debug
CLI, qualified Apple Silicon engines and local P3 fixtures in a test-only
package. Invocation returned the expected message. Export, rebuild and
re-export preserved the canonical JSON. The [initial preview build](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51666283723/job/159710422469)
received no Apple Silicon runner. No 0.5.3 tag or preview existed at retry.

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
| Invoice | [Review flow](../../examples/invoice/review.json) consumed by team review. Invoice intake is a signed compiler fixture. The review desks discover deployment settings. See the inherited [intake checks](pc15/entries.md). |
| Onboarding | [Review flow](../../examples/onboarding/review.json) consumed by team review. The deployment test compiles a [starter](../../examples/onboarding/application.json) with synthetic settings. |
| Property review | [house-buying](../../examples/house-buying/demo.json) uses the shared builder. Older website inputs remain compatibility fixtures. Complete parity belongs to PC-17. |
| Assisted sale | [house-buying-assisted](../../examples/house-buying-assisted/demo.json) uses scoped Rig selection. [Hosted qualification](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51801055371) and [local inference](PR-PC-17.md#published-five-user-checks-on-26-december-2026) passed for on-demand review. |
| Hello and toy | Generated CLI starter and [extension fixture](../../examples/toy/application.json). These are compiler inputs. Empty-setting discovery is exercised on prepared desk releases. |
| Parallel | [Warehouse](../../examples/parallel/application.json) is a signed concurrency fixture. The [retained proof](pc15/entries.md) covers reverse completion, cancellation and input denial. It has no separate demo catalogue entry. |
| Infrastructure | [Profiles](../../examples/infrastructure/README.md) supply provider fixtures. No independent website. The assisted package declares conditional local and remote model settings. Enterprise profiles require their own credentials. |
| Models, workers and knowledge | [Advice](../../examples/demo-models/README.md), [workers](../../examples/workers/README.md) and [knowledge](../../examples/knowledge/README.md) are integration inputs. The signed retrieval tests use synthetic vectors. The local judgment and inventory workflows use real Ollama. |
| Headless, React and React Native | The headless SDK and five browser identities shared one prepared gateway. Both React Native bundles built locally. Hosted device checks are separate. |
| Federation and scenarios | Independent protocol clients passed [signed parity](#signed-protocol-parity). Scenario clients remain separate test harnesses. |
| Network and Travel | Both portable releases passed [three-source qualification](#three-source-comparison-on-26-december-2026). PC-16 owns connector parity and legacy retirement. |
| Explorer | Preserve earlier snapshots and readers outside the portable catalogue. PC-19 owns domain replacement. |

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
and an authorized reindex. The advice run and the later signed judgment run used actual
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
| A | Signed mirror and cached reuse passed at `c81a454d` in 129.23 s. The hosted assisted fixture passed in 48.11 s with a synthetic credential and no external inference. Switching to local weights requires consent. Signed local, simulated GitHub and cached installs agree. Review Desk and House Buying passed concurrent activation and explicit pinned rollback. Review Desk retained a pending invoice across two different application digests and explicit rollback. The initial endpoint was simulated. The [public independent publication](#independent-acceptance-and-writer-retirement--26-december-2026) subsequently passed with a trusted signature and no writer remaining. |
| B | Guarded revisions and signed startup migration plans are present. Both stores passed interrupted upgrades and grant drift at the provider boundary. The installed SQLite gateway withheld invitations until the operator migration committed. PostgreSQL recovery was tested at the provider boundary. |
| C | Signed case grants bind the operation, projection and tenant partition. A read-only principal cannot combine case and operation grants to write or report, and loses access when the case grant is removed. An independent actor exported only the granted history projection and lost access on the next page. Logout closed a live private invoice journal and denied reconnection. Named identity expiry and narrower per-request verifier projections passed host tests. Dynamic verifier responses were synthetic. See [delegation lifetime](../adr/0071-case-records.md#delegation-lifetime). |
| D | Conditional composite keys support one active record per scoped combination. Both stores passed conflict, rollback, replay and outbox checks. A second reservation model passed on both databases. Receipts identify the actor, case, affected IDs, finalization and previous revision. The payload does not copy business field values. |
| E | The shared inbox uses server-side eligibility and durable claims. Two queues passed stale page rejection across connections and reconnect. Provider tests rejected stale decisions after reassignment, clearance revocation and evidence replacement. [Live SDK clients](#authenticated-inbox-transfer) verified reassignment, reconnect and decision replay denial. [Live directory changes](#live-directory-changes) passed with restart. |
| F | Local JetStream redelivery and the current signed timer scenario passed. The original pinned replay kit remains unavailable. The current signed timer also passed an unavailable consumer, authorized recovery and lost acknowledgement at the event journal. |
| G | Signed travel and funding flows passed tier selection, effective dates and ambiguity rejection. Both databases passed expiry versus confirmation and atomic order rollback. A scoped SQLite lookup pinned the rate revision for in-flight quotes. [Stable pages](#stable-pages-and-journal-recovery) passed for filtered lists and currency groups. The signed travel application restarted after an intervening write. The limit is 100 visible rows or groups. Domain CPQ parity stays with the downstream examples. |
| H | The [signed inventory review](#signed-inventory-review) exercised a real local Rig tool, denied grants, bounded retrieval, citations and a private independent decision. Knowledge vector tests remain separate. |
| I | Both databases preserved a 1,830-byte Unicode history and a detached owner signature across paged, scoped reads. A prepared private case survived activation and restart. The shared inbox retained the previous evidence revision, refused stale decisions and rolled back on receipt failure. Imported history and live session recovery were tested separately. |
| J | Local event delivery observations passed isolation, redaction, denied controls, offline paging and bounded backlog summaries. Signed subscriptions with synthetic producer samples passed [health and freshness](../../crates/events/README.md#health-freshness-and-service-levels) projection. Live provider reporting belongs to each integration. |

## Delivery and review

Independent review at `c81a454d6aff4053eaf0be375c27216ace7b5a1c6da34e1c80f8b22a80dfd2b2` confirmed the consent, single-transfer and initial delivery corrections. Local workflow tests substituted a fixture for gh, deferred old and draft releases, rejected malformed pages and selected four journeys after promotion. No hosted dispatch occurred. Keep previous signed versions and historical migration inputs. The original four portable packages replaced catalogue entries while retirement of domain-specific sources requires parity in the owning briefs. See the [previous entry inventory](pc15/entries.md). Earlier infrastructure, embedded and model samples still require prepared-release qualification.

Independent review at `e3d45021` identified broad failure assertions and
a missing authorized price lookup. The original assertions were tightened. See the later pricing checks for the scope of lookup coverage. Review of `eacfd89e` found a case-insensitive file alias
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

At this checkpoint hosted application-only selection, six-platform qualification, stable installation, mobile checks and release approval were outstanding. The subsequent native build supplied the engine pins.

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

The initial comparison against the historical PC-09 baseline failed. Chrome differed on the empty view. Chromium headless shell 1255 matched the empty views and failed on the populated inbox. A separate diagnostic retained a failing exit code while collecting all comparisons. After one unstable 320 px capture, the repeat completed all interaction and accessibility assertions with 32 of 40 comparisons outside tolerance. Substituting only the reference stylesheet from `c15f425e` in the isolated diagnostic passed all 40 in 7.43 s. The shared stylesheet changed during PC-15. This diagnostic left the baseline, product style and threshold unchanged. The owner subsequently approved the new reference as recorded in the [visual review](pc15-5/README.md).

```sh
cargo test --offline --locked -p fastgentic-compiler --test records_catalog -- --ignored migration_recovery
cargo test --offline --locked -p fastgentic-compiler --test records_catalog -- --ignored case_membership
cargo test --offline --locked -p fastgentic --bin fastgentic
cargo test --offline --locked -p fastgentic-sqlite-provider --features audited-workforce,execution-history
cargo test --offline --locked -p fastgentic-sqlite-provider --features audited-workforce,execution-history -- --ignored browser_work --nocapture
```

### Signed data and scheduling checks

The [approved inbox reference](pc15-5/README.md) landed locally at `e0431a26`. It covers five states, four viewport sizes and two themes. The product styles were unchanged. The approved browser test passed twice in 7.71 s and 19.77 s with all 40 comparisons, keyboard interaction, reconnect and accessibility checks. The historical images and original 40-pixel threshold remain in place.

At `19c38fd8` the signed migration fixture exposed a mismatch between the application and deployment schemas. The outer schema rejected all migrations. The compiler now accepts the bounded array and requires its launch flag. All three deployment schema tests passed. The new test exercises both application validation layers.

At `ea119146` signed SQLite and PostgreSQL tests passed in 96.69 s with eight outbox rows per database. Providers were SQLite `3d5ddf09627ced72aa53012d5b7355c32b19320c4701360623c2163c62f6d82a` and PostgreSQL `ab1c3f440307e980d753d1fa3fca3880cc201727b00dd4b3c003dad3d28702ec`. A collision on the second mutation rolled back the first. Confirmation, an immutable order with its original history digest, and a change receipt committed together. The expiry race accepted only one result for the held revision. Neither a denied digest change nor a retried request introduced an extra receipt. The independent reader reconstructed four immutable fragments in order and was denied after revocation. These tests use signed provider releases and synthetic inputs.

The signed rules test passed in 356.70 s on travel `cef48d4a51bc984e25bb9bd50fd872cac9c26586f1c4e0bf9e20231b9c2301c1` and funding `3f5c04fc38e18e6613f921b4c6bc37402a9e2272a4372dadca33828e42327f01`. The existing JSON rules selected exactly one applicable period, a quantity tier and the rounding convention. Invalid dates, overlap, uncovered dates, excessive prices and mismatched currency failed closed. Rates in this test came from typed inputs. The rerun at `1399242b` passed in 263.02 s with an additional case that overflows signed 64-bit minor units using individually valid inputs.

At `96e0c7a9` the [delivery window](../../crates/events/README.md#inspect-local-deliveries) was exercised with two subscriptions, 35 in-scope admissions, two identities without access, and a disconnected restart. Audit entries hash denied replay and schedule-control requests. The additive index on subscription, creation time and receipt is recorded in the SQL inventory. The regular event suite passed 14 tests. Four optional tests were excluded in that run.

JetStream redelivery passed in 1.44 s against loopback NATS 2.11.7. The historical timer run lacked WORK_PROOF and its pinned PC-09 guests. Its pins are unchanged. A separate timer test used the [current registry inputs](../../crates/events/tests/schedules/current.sha256) and the rebuilt SQLite component. It passed in 376.37 s, covering lost scheduling authority, restart, one pending human review, no synthetic approval and explicit worker rejection without a model. The intake, review and analyst application digests were `cb02555d7f151a0c3c9e7fde89dcb4a082ddb2891a7b7ddb113f639a63e9d651`, `a6bf9d17effddc06a31e5d1b5ed841bae39618ddf484c2cf567b159a1e2bf3fc` and `c8e87b50bbd752c82ff2752b3d7ada308e890d82e2738d7b5c0b2c86b6371064`.

```sh
cargo test --offline --locked -p fastgentic-compiler --lib deployment_tests
cargo test --offline --locked -p fastgentic-compiler --test records_catalog -- --ignored reservation_and_history
cargo test --offline --locked -p fastgentic-compiler --test flow_rules -- --ignored signed_line_amounts
cargo test --offline --locked -p fastgentic-events
cargo test --offline --locked -p fastgentic-events --features jetstream --test transport -- --ignored
cargo test --offline --locked -p fastgentic-events --test schedules -- --ignored --exact current_signed_timer
```

### Installed gateway, real inference and revocation

The installed gateway test passed in 251.26 s with the signed SQLite component. A mismatched migration digest or a missing operator plan grant left no usable invitation. After granting the plan, the gateway committed schema version 1 and issued a link only to the reader. The operator received no participant link. An initial fixture read the history as an object and was corrected to read the versioned array.

At `1399242b6a15de2defc684598e201a5c16d5834254c851963f137284551c9012` discovery and startup share a typed recipe parser and the same validity, size and cardinality limits. The four test packages in the first table prepared in 36.50, 35.79, 62.33 and 63.92 s respectively. The assisted package used a synthetic hosted credential without inference or model downloads. The packages themselves were retained from the earlier build. Independent review confirmed the parser and the corrected arithmetic and revocation tests.

The signed Fastgentic Rig judgment run passed in 428.65 s with Ollama 0.40.25, Gemma 3 and Llama 3.2 1B. Triage application SHA-256 was `131d5e764ee31ada7d307b87cdf3765f9bba22ff139e1ecd7503ba1aa7b6235b`. One decision routed to accounts. A stricter policy waited for an independent reviewer before completing in support. The bounded tool ran once and returned billing. The model disagreed, so this is evidence of the tool result and policy, not model accuracy. A discretionary proposal abstained and required approval. Fault injection simulated unavailability, denial and loss of a reply. The lost reply stayed in the unknown-effect wait. No hosted inference or paid operation ran.

The two event operator tests passed in 5.67 s. A signed policy change removed access to both the next page and replay for the same identity. Restoring authority permitted a deliberate replay without changing the execution pin. All 12 event library tests passed in 2.41 s. For 128 synthetic deliveries the measured journal age was 622 ms p50 and 810 ms p95 with one worker, 530 ms p50 and 568 ms p95 with four. This is a development measurement. The SDK passed 85 tests in 13.61 s. Rust and Cargo were 1.97.0 and Node was 24.18.0.

```sh
cargo test --offline --locked -p fastgentic --bin fastgentic -- --ignored installed_gateway_withholds --nocapture
cargo test --offline --locked -p fastgentic-provider-contracts --test signed_model signed_tools::signed_local_judgments -- --ignored --nocapture
cargo test --offline --locked -p fastgentic-events --lib -- --nocapture
cargo test --offline --locked -p fastgentic-events --test operator
npm test --prefix sdk
```

### Portable installation and recovery

The signed onboarding mirror run at `1399242b` passed in 582.48 s using root `0b7c0dc4b49f19d33d57c3934df67473b73efe2e98797c89917b1e0b3ca9ad46` and child `c9c6b0a17425da4baa384ab7cd4ab6f0973910ff15954a134c2f51eebe8b6741`. The root declared a migration. Description and template creation were read-only. An input missing its conditional secret and a substituted profile both failed validation. The loopback GitHub mirror and the local publication produced the same installation identity. After the mirror stopped, pinned cache preparation succeeded. The private input was absent from the installation record.

The [concurrent preparation test](../../src/operations/demo/discovery.rs) stages a second authenticated asset under a new signed publication, starts two prepares behind a barrier, checks the installed tree and CLI digest, rejects a moving-source downgrade and selects a verified older digest explicitly. The sequence remains at 2 and both trees verify. The application WASM is unchanged in this exercise. It tests selection and rollback of installed assets. Schema and live application changes need separate recovery checks.

Review Desk passed in 95.22 s. House Buying failed inspection during offline restoration while other WASM workloads were running. A rerun with a sanitized timeout diagnostic identified the 60-second inspection deadline during the initial prepare. With the same deadline in isolation, House Buying passed in 160.36 s. Both tests ran with isolated test publishers. Neither run changed data in an existing installation.

### Authorization, evidence and pricing

At `668312ae` SQLite and PostgreSQL passed the signed history and reservation tests in 179.07 s. Each database had eight committed outbox entries. The owner used a separate synthetic Ed25519 key. A client verified the detached signature over the exact tenant, case, owner and reconstructed Unicode content. Changing the owner or trimming trailing whitespace invalidated the signature. The provider stores opaque evidence. The client checks the original signature.

The audited SQLite suite passed 15 regular tests in 0.14 s. Two independent connections exercised the sale and discount queues through the shared screen contract. A stale owner could no longer approve after reassignment. A reviewer who lost clearance saw exactly the empty state with no extra actions. A replacement cancelled the original item. The new execution displayed only the revised preview and offered a new action reference. This is a provider test. The separate Chromium exercise above covers the shared browser.

The first signed rate lookup passed in 446.18 s on SQLite `3d5ddf09627ced72aa53012d5b7355c32b19320c4701360623c2163c62f6d82a`. Travel `0c7e7b236e1ecb42c39d09fd3cb08b4fce9726af44f67678d22d2c48817d9348` and funding `a184333096dfbdcb0d88e10f52aebca558205dade80dca86cb49fcd1952f558e` both used the authorized page of size one. A write after the read changed the price while the original quote continued at revision 1. A new quote used revision 2. Missing, ambiguous and expired prices failed. Invoking the lookup without the plan grant was denied. The test exercises a bounded lookup. It does not establish a stable total for an arbitrarily paged catalogue.

At `7579c8c3` two offline operator tests passed in 9.24 s. A single SQLite snapshot counted active, completed and dead deliveries, pending retries and the oldest pending age for one subscription. The window returned all 4,096 admissions and rejected 4,097. The CLI rechecked the inspect grant on restart. Mixed worker states and the high-volume boundary used synthetic journal rows. The aggregate contains no payloads or actor labels.

Set REGISTRY to the fixture matching the [registry pins](pc15-5/registry.sha256) and P3_DEV_ROOT to the matching compiler tool directory. For each package race, set FASTGENTIC_PACKAGE and FASTGENTIC_DESCRIPTOR as described above. From `ad83d891`, also set FASTGENTIC_NEXT_PACKAGE to a second package's files directory with a different application WASM under the same publication-pinned descriptor. For the signed history test use fresh PostgreSQL and SQLite stores.

```sh
cargo test --offline --locked -p fastgentic --bin fastgentic -- --ignored concurrent_portable_upgrade_and_pinned_rollback --nocapture
cargo test --offline --locked -p fastgentic-compiler --test records_catalog signed_rate_lookup -- --ignored --nocapture
cargo test --offline --locked -p fastgentic-compiler --test records_catalog -- --ignored --nocapture --test-threads=1 reservation_and_history
cargo test --offline --locked -p fastgentic-sqlite-provider --features audited-workforce,execution-history
cargo test --offline --locked -p fastgentic-events --test operator
cargo clippy --offline --locked -p fastgentic-events -p fastgentic-compiler --all-targets -- -D warnings
```

### Effective rates and deployment defaults

The expanded [signed rate test](../../crates/compiler/tests/records/lookup.rs) at `d231cf26` passed in 524.92 s. Travel `0edadc391b5f536be9b82d8ab3d0f04a9d1f90e5a673dcf7be698c63bada0b9c` and funding `9ae02b3fc7d6b27bc2874aca72cad3dfcf0ccc252bff7ad0fe9c3d730560790e` each read both periods and a flat quantity tier from a single versioned price sheet. March 31 used the initial period and April 1 used the renewal. Ten units at the bulk rate returned 200 minor units. The read pin, change of revision and denials from the original test still passed. A second sheet for a code is an error even if its dates differ. The test does not support searching an arbitrary set of historical sheets.

At `d52442db`, the generated template kept conditional defaults unset until the operator selected a provider. The selector test changed a default remote provider to local, checked no credential was demanded, then selected remote with explicit false for authentication. The input owner map rejected duplicate and cross-kind declarations. The CLI passed 77 tests with five opt-in checks excluded. Five compiler tests and 14 regular event tests passed. The native allowlist, WIT copies, four security tests, two cache checks, 300 migration ledger rows, five documentation and workflow tests, formatting and local links for 459 documents passed.

Review of `d0c99771` identified a publication claim in the onboarding guide. The guide now distinguishes the local candidate from a published package. Review of `d52442db` found automatic JSON Schema consumers could still populate an inactive default. At `5ca7a3ea59b7fa294151a34154860b8c7ed7c13987a8a764272875a9c5480cdb` the default is inside the applicable conditional branch. The isolated discovery engine also skips optimization of application code that is never run. The normal runtime keeps its original compiler settings. Independent review found no blocking regression. The inspection timeout limits waiting but cannot interrupt an already running blocking compilation. The CLI can therefore take longer to exit than the inspection deadline.

### Crash recovery with local inference

The first parallel run timed out waiting 240 seconds for the initial driver checkpoint. The isolated rerun passed in 479.14 s with the original checkpoint deadlines and signed triage application `4dbee828c94afe39a0b71acefc0aecca1beb5b7493ef47273205bafca01ec517`. The fixture uses the local Rig adapter, Ollama, synthetic inputs and a test-only kernel crash probe. After killing the driver between the model effect and its receipt, recovery waited on `unknown-effect`. After killing the second driver after the judgment receipt, recovery used the journal to complete the accounts route with the adapters stopped. A late driver after cancellation received a conflict. These results establish the two effect journal boundaries for the model test. Supplier delivery and pending imported business cases still need their own proofs.

Use the [signed judgment fixture](../../crates/provider-contracts/tests/support/signed_tools.rs) with the qualified local compiler and registry, audited P3 guest paths, local SQLite configuration store and Rig adapter.

```sh
PC08_CRASH=1 FASTGENTIC_LOCAL_OLLAMA=1 cargo test --features fastgentic-kernel/crash-probe --offline --locked -j2 -p fastgentic-provider-contracts --test signed_model signed_tools::signed_local_judgments -- --ignored --nocapture
```

### Stable pages and journal recovery

At `0dedeb7b`, the P3 provider tests passed in 195.20 s against fresh SQLite
and PostgreSQL 16.16 over TLS. A second actor changed a funding award without
changing the number of awards or currency groups. Both traversals requested a
restart. An excluded award left both pages valid. Revocation blocked the next
read. Each store independently reported five outbox entries. The PostgreSQL
build validated 19 public P3 imports. SHA-256 digests were
`636ef849f576b8b0d21b5055548f8579e142eb08e9739f365e5d04457e2a827b` for PostgreSQL
and `29971e2bbc2f4695b97db8dd4217520a62aac1627747ed8d7607caae0a631356` for SQLite.

The initial travel test used a direct call and correctly failed the journal
requirement for file-backed dispatch. The durable run then revealed a stale
page entered unknown-effect recovery. The signed query now distinguishes a
completed read requiring restart from provider failure. No change to kernel
recovery policy was needed. The [travel test](../../crates/compiler/tests/records/pagination.rs)
compiled application `3d1fece54ec6eced9c71a36b38517f26f7dd3c84e147e871a89c5c95cb1e279e`
and passed in 182.03 s. Read-only execution-store inspection confirmed
four completed executions and four SQL receipts for the initial, subsequent,
stale and restarted reads. See [ADR 0072](../adr/0072-stable-pages.md).

```sh
cargo test --offline --locked -p fastgentic-records --lib
cargo test --offline --locked -p fastgentic-compiler --test records_catalog -- --ignored --nocapture --test-threads=1 stable_pagination
cargo test --offline --locked -p fastgentic-compiler --test records_catalog signed_travel_pages -- --ignored --nocapture
```

### Changed application and session pins

At `ad83d891`, two concurrent local prepares raced to upgrade Review Desk from
`d596819010bef550af6d504f22dde291f245cf6283d327ab6314a8768d3eee74` to
`66db46ad7c95bed948c65f586d5b8f53b9ff4d476031aaa0ca4594e4fca180f2`.
The signed fixture replaced the earlier extra-file test. The runtime's
session selector verified the original installation, commit, application
digest and settings generation with the new version active. A version override
failed. A lower publication sequence was rejected. Explicit cache rollback
retained both session pins and sequence 2. The run took 87.53 s. These are
session metadata checks with fixture trust. The test did not execute or
resume a pending business decision.

#### Browser recovery with a pending invoice

The later test enabled `FASTGENTIC_RETAINED_RUNTIME` with the private
installed development CLI (SHA-256
`f03956605742abd3f2c81fed97db8a364bd67654018d9c3793030b540f3696a0`)
and `CHROMIUM_PATH` with local Chrome. It ran the same upgrade race with
both packages and the fixture publisher. The first user released the
invoice to the payment queue. After shutdown, concurrent activation and
a new session on the second version, the old session reopened against
the original WASM. The browser still offered scheduling. The second
user still saw the initial release action. The test refused an implicit
downgrade and verified both session pins after explicit cache rollback.
Elapsed time was 742.89 seconds including both cold service starts.
The test used local fixture trust without contacting GitHub.

The packaged team test used `node sdk/tests/build-examples.mjs` and
`node sdk/tests/team-headless.mjs "$session" before`. The headless client
discovered two offers through `@authorized`. The installed shared inbox
browser test passed the five independent logins, invalid layout refusal,
claim conflict, renewal, both decisions and desktop, phone and detail
accessibility checks. The same headless check with `after` returned both
decisions. Both native bundles built with `node sdk/tests/bundle-native.cjs`.

### Journal revocation

The first live test stopped delivering data but returned a malformed HTTP
ending after logout. At `a723b902` the rebuilt development CLI
(`f03956605742abd3f2c81fed97db8a364bd67654018d9c3793030b540f3696a0`)
closed the response cleanly. The packaged Review Desk test used the existing
synthetic participants and signed session factory on loopback. It passed
the private tab handoff, invoice and onboarding actions. A second actor
could not read the first actor's waiting execution. The first actor's
observer logged out, received EOF and got HTTP 401 on reconnect and identity
lookup. The peer remained authenticated and a newly authenticated owner
could observe the original execution again.

Independent review found a transport timing ambiguity. At `ea6edf3d` a
deterministic Rust test delivers an authorized frame, queues a second one,
revokes the session and asserts the pending frame is discarded before HTTP
delivery. The separate [live observer](../../sdk/tests/journal-revocation.mjs)
allows for in-transit bytes and requires a clean end before the normal
waiting window. The browser ran against the development build before
extraction of the HTTP body helper. The unit test ran against the extracted
helper. No new frontend or credentials were shipped.

```sh
cargo test --offline --locked -p fastgentic --bin fastgentic logout_discards_queued_journal_frame_and_closes_body
node scripts/demos/webchat-browser.mjs "$REVIEW_SESSION"
```

### Authenticated inbox transfer

At `21aaa905` the [SDK clients](../../sdk/tests/team-reassignment.mjs)
used an isolated copy of the Shared Inbox templates. The [test fixture](../../sdk/tests/team-transfer-fixture.mjs)
grants only Bob the additional permission `workforce:delegate:invoice`
and adds it to the test workforce manifest before the session factory
signs the release. This is an authorization test. Shipped participant roles
and the published package must stay unchanged.

The first test incorrectly expected reassignment to remove read clearance.
With the packaged provider the original reviewer could still read after
reconnecting, with no decision or reassign action. The gateway rejected
his stale approval. It also rejected reusing his transfer reference as
Carol or on an onboarding task. Carol approved the invoice and could
read the decision history. Independent read-only inspection of `work_audit`
found exactly four invoice revisions from Alice starting, Bob claiming and
reassigning, then Carol deciding. Onboarding had only start and claim.

The first passing run used provider
`0170fd7554b2ebad3df24c0de658c2d7cd74dbfb8ceb7495bfd5044aaf757ee6`.
The second used `29971e2bbc2f4695b97db8dd4217520a62aac1627747ed8d7607caae0a631356`
and first requested `@authorized` without naming either queue. It returned
two claim offers. Both runs passed the subsequent explicit queue checks
and had the same six audit entries. Each used the loopback test gateway,
with roughly three minutes of startup in the development build.

Run the SDK build before testing. Stage a fresh fixture from the package
files directory. Start its factory and website through the local test
runtime in a private session. Use the second command for a separate fresh
fixture with the discovery-capable SQLite guest. Supply `--discover` on
the client only for that second run.

```sh
node sdk/tests/team-transfer-fixture.mjs "$SHARED_INBOX_FILES"
node sdk/tests/team-transfer-fixture.mjs "$SHARED_INBOX_FILES" "$SQLITE_GUEST"
node sdk/tests/team-reassignment.mjs "$TEAM_SESSION"
node sdk/tests/team-reassignment.mjs "$DISCOVERY_SESSION" --discover
```

### Live directory changes

The [operator protocol](../adr/0073-work-directory.md) passed 16 SQLite
tests with one opt-in check excluded and Clippy with warnings denied.
The P3 provider built in 9.97 seconds and validated with SHA-256
`a8e7f74d599377f00b7a69651d115b0572b0c77991bc18bda2b1fc7381c17189`.
The vendored C build reported 33 warnings. Use a private temporary
directory and synthetic identities for the following fixture.

```sh
fixture=$(node sdk/tests/team-transfer-fixture.mjs "$assets" "$provider" --changes)
# Run the installed factory and website services against "$fixture/files".
node sdk/tests/team-reassignment.mjs "$session" --discover --changes "$fixture/changes.json"
# Restart the same installed services with the same workspace.
node sdk/tests/team-reassignment.mjs "$session" --resume-changes "$fixture/changes.json"
```

The factory signed the synthetic routes for the local session. Bob lost
clearance on an open claim. His current session could no longer see or
approve it. Carol reclaimed it, then lost the old approval when Fran
replaced the evidence. Mutated and misassigned grants failed. After a
cold restart both actors retained the unrelated invoice decision. A
read-only database check before and after restart and receipt replay
found four invoice revisions, five onboarding revisions, one business
event, two directory receipts and no restored clearance. The SQLite
tests also injected a receipt failure and verified atomic rollback.

### Recovery and inspection follow-up

At `1d89202f` the resident host checked local expiry on named admission
and narrowed the identity lifetime to the earlier verifier deadline.
All 11 host tests and Clippy passed. The verifier projection test supplied
synthetic grant responses to the same principal. The records tests used
signed P3 guests. Independent review of `51d28462` asked about a terminal
decision followed by revocation before collection. At `cadf9e7a` a fresh
parent and independent reviewer recovered after both revocation and
replacement. The old terminal decision stayed unusable. All 17 active
SQLite tests passed. The operator procedure covers parent cancellation
and effect reconciliation. This test exercises the provider boundary.

The installed gateway repeated the migration test with the live directory
provider in 199.68 seconds. The current signed timer passed in 272.16
seconds. Invoice intake exhausted its two-attempt limit while the consumer
was unavailable. Inspection found one dead letter. Replay failed without
authority, succeeded once for the authorized operator and failed on
repetition. The audit distinguished denied and successful replay.
For the sale review a test-only SQLite trigger interrupted journal commit
after the signed host entered a wait. Reopening and expiring the test lease
left exactly one task and one start audit row. No real supplier was contacted.

| Compiled capability | SHA-256 |
|---|---|
| Intake | `cb02555d7f151a0c3c9e7fde89dcb4a082ddb2891a7b7ddb113f639a63e9d651` |
| Review | `a6bf9d17effddc06a31e5d1b5ed841bae39618ddf484c2cf567b159a1e2bf3fc` |
| Analyst | `c8e87b50bbd752c82ff2752b3d7ada308e890d82e2738d7b5c0b2c86b6371064` |

The three event operator tests exercise redaction, signed plan changes,
tenant and subscription denial, stale observations and offline paging.
Producers supplied synthetic samples for release, worker, evaluation,
index and service level results. Independent review of `26aabdb1` identified
a way to emit constant observations on a schedule. Installation now rejects
scheduled observations. The tests cover this rejection.

```sh
cargo test --locked -p fastgentic-host
cargo test --locked -p fastgentic-sqlite-provider --features audited-workforce,execution-history
cargo test --locked -p fastgentic --bin fastgentic installed_gateway_withholds_invitations_until_migrations_commit -- --ignored
cargo test --locked -p fastgentic-events --test schedules -- --ignored --exact current_signed_timer
cargo test --locked -p fastgentic-events --test operator
```

### Signed inventory review

After the first 408.24 second inventory run, the worker gained a separately
granted [read citation](../adr/0074-read-citations.md). Two test runs failed
at the independent comparison. The test invoked an application directly
without the durable journal needed by its nested infrastructure call.
The corrected verifier reads through the signed provider with only the
original scoped list plan and checks those permissions are a subset of
the caller's permissions. No runtime grant was widened.

The full rerun passed in 425.34 seconds with local Fastgentic Rig, Ollama,
Gemma 3 and Llama 3.2 1B. Two real model-selected queries returned different
scalars and matching citations from the signed SQLite projection. The
second supplier was excluded. The analyst failed closed without the model
tool, approval or inventory grant. Without the separate citation scope the
same authorized read still returned its value without a digest. Self and
foreign approval were denied. The independent reviewer approved one
proposal and rejected the other. The test verifies evidence binding at
read time. Execution must recheck current grants and revisions. Stale
decisions were exercised separately in the live inbox.

| Artifact | SHA-256 |
|---|---|
| P3 tool worker | `253754eaa53edf48ffb7981d725d3b22dafd39a035f3e29c3a5856b8de5b9e79` |
| Triage | `3a7f678a4748b854a721fb752a4f631ff5f38d7a88c826821a7e9a2954c43d49` |
| Inventory | `b3e3fb66785c0136b1a87b741104d9310cf12b0cb6e8dc72ce6e5bd8c5ac6497` |
| Private review | `7d94bbb2420de7b126a82eaf74c8c72f966e9d86ea7868bda1b1c3a07be32069` |

Supply the [local model bindings](PR-PC-08.md) with the current signed
guest set and matching compiler registry. The loopback endpoints are
ephemeral, so a rebuilt triage application can have a different digest.

```sh
cargo build --locked -p fastgentic-compiler --example record-plan
FASTGENTIC_RECORD_PLAN="$PWD/target/debug/examples/record-plan" FASTGENTIC_LOCAL_OLLAMA=1 cargo test --locked -p fastgentic-provider-contracts --test signed_model signed_tools::signed_local_judgments -- --ignored --nocapture
```

### Final local checks and remaining gates

At `5ca7a3ea` the signed mirror exercise passed in 307.28 s with the same parent and child digests as before. The description attributed the provider selector to the child and the conditional secret to the parent. This and the earlier 582.48 s measurement used development builds with different concurrent loads. With one package test running at a time, the final concurrent upgrade and pinned rollback checks passed for Review Desk in 64.57 s and House Buying in 112.53 s. With CI=true locally, Shared Inbox verified 761 files in 17.14 s and assisted House Buying verified 1,050 files in 36.09 s. The assisted retest used a synthetic hosted setting file, rejected a switch to Ollama and kept the previous settings generation. No hosted inference ran. The kernel passed four regular tests and the CLI passed 77. Clippy with warnings denied passed for the CLI, kernel, compiler and events. The optional quiet-host kernel and CLI watch benchmarks were skipped. The four other opt-in CLI cases have individual results above. The historical PC-09 event replay kit is still unavailable.

```sh
cargo test --offline --locked -p fastgentic-kernel --lib
cargo test --offline --locked -p fastgentic --bin fastgentic
cargo test --offline --locked -p fastgentic --bin fastgentic -- --ignored signed_wasm_prepares_from_mirror
cargo clippy --offline --locked -p fastgentic -p fastgentic-kernel -p fastgentic-compiler -p fastgentic-events --all-targets -- -D warnings
```

Review at `d7faf90f` identified the legacy list lookahead issue. Review at
`a723b902` confirmed the correction and identified the browser timing issue.
Review at `924b5b12` confirmed the queued-frame test and requested server-side
replay and approval checks. The authenticated clients now exercise both.

The later pass used Cargo 1.97.0 and Node 24.18.0 on macOS arm64. It passed
78 CLI, 14 records, 15 SQLite and 85 SDK tests. The default CLI run skipped
five opt-in tests and SQLite skipped one. See the individual signed checks
above. Formatting, Clippy with warnings denied for the CLI, compiler and
records, native and WIT boundaries, security, cache, migration inventory,
workflow selection and local documentation checks passed.

The signed examples use existing JSON flow, rules, record and provider contracts. No example-specific business code, SQL bootstrap, browser view or new WIT export was added for the rate and history exercises. The preflight path now reuses the typed session recipe parser. The approved visual references replace the old set for current regression tests. Historical screenshots, signed pins and migration fixtures remain available. A clean installed runtime must still discover and run the remaining entries in the [matrix](#example-migration-matrix).

### Native candidate

Independent review of ADRs 0070 through 0074 at `39db5e23` found no
unresolved trust, ABI, permission or compatibility blockers. The WIT
interfaces were unchanged. The host and provider changes use scoped
grants. During candidate preparation, migration inventory detected the
changed workforce eligibility SQL. Review confirmed that only current
evidence can back open tasks and retained the history branch. The
inventory was updated and the check passed.

Local qualification included 78 CLI tests, 85 SDK tests, 14 records
tests and 53 distribution tests. Five CLI and nine distribution unit
tests required opt-in inputs. Source, formatting, Clippy, native and
WIT boundary, security, documentation and workflow selection checks
passed. The hosted builds use the locked Rust toolchain.

The current stable version was 0.5.2 when qualification started. This
branch incorporates the 0.5.3 patch and keeps application versions
independent. Independent review of `6e0b1125` and `39db5e23` confirmed
both checkout references and the unchanged native inputs at
`19fbda7ab40e27cfa0ec7b9d7accafbe498ac59b11adadc7d8dabd1c4eacf13f`.
[Native qualification](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51647841177)
passed on all six targets after retrying the cancelled Apple Silicon job.
The first attempt did not receive a runner. At `455255b8`, independent
review checked the executable format, architecture, archive contents and
SHA-256 pins for all twelve binaries. `propose-engine-pins`, `check-sources`
and `engine-run` verified the inventory and resolved run 51647841177.
Distribution unit tests passed 53 with nine opt-in tests skipped in 17.37 s.
No new publisher identity was added. Stable promotion, external publication and the subsequent
per-demo clean installs require the protected release process.

## Signed protocol parity

The unmodified `node examples/federation/protocol-parity-check.mjs` harness
passed against the qualified Apple Silicon host and compiler from run
51647841177 with the signed application, local infrastructure and SQLite
provider. The independent clients exercised REST, matching results from two
authenticated A2A receivers, tenant and version denial, AG-UI, MCP UI and
structured fallback. Each receiver handled one request. The
application digest was `c6563d402d9a8dee95e26eea600f350d13a4dc3125ef8dd6003ff11d643ceed5`,
host `c473f34a829a08588440d7ab7c2759bcb03ab315d5b7ac111d4afb76228a865e`
and infrastructure `806bea213c489270d1fd3aa79846a1590be04cf3f528015b6769d1c9a442b1e8`.
An earlier invocation misconfigured the WAC path. Concurrent debug hosts
timed out on A2A and a staggered diagnostic run timed out on MCP. The
optimized run retained the original concurrency and deadlines.

## Hosted CLI regression

The [first Linux suite](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51652355081/job/159661528177)
exposed a test-order dependency. Running `cargo test --locked -p fastgentic --bin fastgentic operations::demo::discovery::tests::mirror_profile_requires_exact_authenticated_recipe_and_migrations -- --exact`
in a fresh process reproduced the missing TLS provider on macOS.
Initializing the existing provider before creating the loopback client
fixed the isolated test (0.06 s). The CLI passed 78 tests with five
opt-in skips (0.75 s), the travel binary passed both tests, and formatting
and Clippy passed. The production client already calls the same initializer.

The [CodeQL finding](https://github.com/profitgrowinginnovator/fastgentic/pull/103#discussion_r5049805537)
at `dceeb116` concerned a prompt printed to stderr before reading a value.
Only the requirement name and description were interpolated. Both now go
directly to the controlling terminal after disabling echo. The CLI suite
passed 79 tests with five opt-in skips, including a check that rejects
control characters and oversized prompt descriptions. The two configuration
and four local value integration tests passed, including real terminal
echo restoration, cancellation and redaction. Both travel tests, formatting
and Clippy passed.

## Recovery investigation on 25 December 2026

The owner authorized creation of the public
[qualification repository](https://github.com/profitgrowinginnovator/fastgentic-demo-qualification)
and use of the existing trusted workflow where supported. The repository was
created. The current publisher binds the original repository in
[build provenance](../../crates/distribution/src/build_provenance.rs),
[receipts](../../crates/distribution/src/receipts.rs) and
[publication](../../crates/distribution/src/demo_publication.rs).
[ADR 0075](../adr/0075-independent-demo-origin.md) proposes a separate
reviewed authorization. No external demo was signed or published.

The original production inventory was unavailable. Cached Linux host and
ingress files matched the prior image evidence. The prior GitHub packaging
fixture was no longer available. In an isolated export of `3b4817bb`,
the signed preview compiler reproduced the definition component
`96dce097e812a48ec189d471ca88e61d8d2e5927d97be7168fe365e885dbb133`.
With WASI SDK 34 and Rust nightly 2026-12-05,
`python3 scripts/pr10/build-native-tls.py --postgres` validated 19 P3
imports but returned `c5e538fb6ffb129f88d1092fd68f9c0fd37ed2b1c2dfa0803dff396b5ebe4eca`.
The locked remote-sql build from the [PR-10 procedure](PR-10.md) returned
`f0c1f0e380081350967d5218c741b7b0530b76061bddf93f4d7d690b685c2d10`.
Both differ from the [qualified inputs](pr20-add/release-postgres-requalification.json).
No replacement inventory was issued. Recover the original composed component
matching deployment/profiles.json or follow [ADR 0025](../adr/0025-postgres-release-fixture-requalification.md)
for a newly qualified release. The preview remains unchanged.

### Independent source preflight

The owner approved the public qualification repository and ADR 0075
implementation. The live check-independent-origin command in the
[runbook](../operations/independent-delivery.md) verified all eight JSON
inputs at [224787dd](https://github.com/profitgrowinginnovator/fastgentic-demo-qualification/tree/224787dd4a220b3b9e660aa6308a751d8d09351f),
tree 753e927e2057ca8a6a88d850fc4aa66108d14944. The controller builds
byte-identical reviewed inputs. No external executable content is loaded.
This is source verification only. Protected signing, publication, installed
comparisons, recovery and writer revocation remain open.

### Portable package comparisons on 2026-12-25

Controller base `aa49e3c7` includes main `7ad5b891`. The PC-16 packages
use definitions from `8a23c10c`. On Apple Silicon, use the local 0.5.4
candidate, WASI SDK 34 and the matching qualification manifest. Repeat
for each staged files directory and corresponding source descriptor.

```sh
FASTGENTIC_PACKAGE="$files" FASTGENTIC_DESCRIPTOR="$descriptor" \
  cargo test --locked -p fastgentic --bin fastgentic prepare_built_portable_package -- --ignored --nocapture
```

The test signs a publication with a fixture key, prepares a local mirror
and a separate installation through a loopback GitHub protocol fixture,
then stops the server and selects the verified cache. Before and after
the offline prepare it compares the
envelope, manifest, test executable, application and resolved configuration.
The CLI digest here identifies the Cargo harness via current_exe().
Installed CLI parity requires a separate check. This
does not establish hosted signing, platform parity or key revocation.

| Demo | Files | Seconds | Application SHA-256 |
| --- | ---: | ---: | --- |
| Review Desk | 1746 | 63.73 | `8952f6fabf4dfc96acbaaf60bd1d2edc3fb5c961069f565b2a63597b507f7a28` |
| Shared Inbox | 1744 | 58.36 | `2f252a1897d7f4e83ef94f83ae1bb364442c632f7b701bf025e8cbfa442532d6` |
| Network | 1749 | 85.39 | `72a80e62db8a4411a261fbc3396d530a0bc11d6382df9ff3edf522adbbed6ed0` |
| Travel | 1751 | 89.34 | `de8a2bd40acdeb685771d0744787ba0b2f0ad3e64bcd207fb23e3f4bb0dca3c9` |

Travel initially timed out inspecting WASM during concurrent builds.
It passed after the builds finished with the same timeout. CLI tests
passed 79 with five opt-in skips, distribution passed 56 with 11 skips
and two skipped integration checks, and orchestration passed eight.
Formatting, targeted strict Clippy, native boundaries and Gitleaks passed.

### Independent signed release on 25 December 2026

The release environment was restricted to main. The App selected only
profitgrowinginnovator/fastgentic-demo-qualification. Runs 51792970531
and 51793132005 could not see the environment signer in a reusable job.
After #109 moved the two protected jobs to the dispatch workflow,
ordinary Review Desk (51797104891) and Shared Inbox (51797100464) passed.
The existing signing key was retained.

[Independent run 51797122154](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51797122154)
sealed and published the signed snapshot on its first attempt. Chromium
then failed reading a response body in public acceptance. No publication
was retried. The independent source was 224787dd4a220b3b9e660aa6308a751d8d09351f,
controller 2c746ac87596ecf1305fa7f59f84492a17d26c5e245b81f07d76ab2d2c6477c5
and publication branch commit c560d21ea355621c2901060de3fea86d38e1ad7c.

On macOS arm64, prepare with the authenticated 0.5.4 CLI in a fresh home.

```sh
fastgentic --json demo prepare github:profitgrowinginnovator/fastgentic-demo-qualification@published:examples/review-desk/demo.json --yes --non-interactive
```

Copy the active version's files to a fresh mirror. Write manifest_bytes
verbatim to demo.json and envelope as JSON to demo.json.publication.json.
Prepare the mirror from a second clean home, then prepare
`cache:review-desk@a5a6ebc1255ab1372bc8e5b0e8c42182d8c54641a14ac770de5cc441a110a8d5`
there. Recursive file comparison and sorted installation records excluding
source and requested_ref matched. The release launcher hash differs
from the inner executable recorded by the installation. The latter matched
the unpacked CLI at aff9fa0b01cab2699f6d4a68b235924ff62fe13e950ada734bfffae2498b313c.
Application SHA-256 was 0a28b8cb7f1fc56aac78ae6df57393f8e8a1e10399cc6e2a4ff61c8916273702
and the signed qualification receipt digest was
83cd266efe5c4e5b78eaf75213d22a59e0f1e1d089f4c56ef45b4312540b3a51.

Launch each installation with `fastgentic demo run review-desk --no-open`.
Copy website.launch.json to website-launch.json in its session as the
public harness does. Run `node scripts/demos/webchat-browser.mjs SESSION`
with Chromium 1255. Both journeys passed, including journal isolation,
revocation and reopening. The second run used the revised POST observer.
This local reproduction does not replace the failed hosted browser result
or demonstrate revocation of the publication App.

### Independent acceptance and writer retirement · 26 December 2026

The original release job remains red after publication. The [read-only
hosted check](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51913791702/job/160504894668)
passed public-smoke on Ubuntu with checkout access disabled. This is a
separate consumer result, with no second signing or publication. The
initial read-only run stopped at the aggregate workflow guard. At
413c0424 the acceptance workflow admits tool discovery and isolated smoke
only for the enrolled source. The distribution suite passed 58 tests
with 13 opt-in cases skipped. Strict Clippy passed.

Using the signed 0.5.4 CLI on macOS arm64, prepare the independent mirror
above in a disposable home. Launch Review Desk, wait for readiness, stop
it, and save the session record, active pointer and sequence. Repreparing
the identical release used verified cache. An older signed mirror was
rejected as a rollback. During preparation of the separately signed
Fastgentic Review Desk at 6fc6b16e0dfecd8a0adec8a72e39f77d38cf306b62c33d1d8081e4c0fb0f39e3,
terminate only the test process after files appear in the temporary
version directory. The initial session resumed with HTTP success and all
three saved records matched byte for byte.

After owner approval, verified installation 197327308 of App 6391212
selected only repository 1511176573. Removed that installation. The App
then received HTTP 404 for both the repository installation lookup and
a token request. Removed the qualification key and ID from the controller
release environment. The original signer remained present and the public
branch remained at c560d21ea355621c2901060de3fea86d38e1ad7c.

The same profile then returned verified cache for the exact independent
installation a5a6ebc1255ab1372bc8e5b0e8c42182d8c54641a14ac770de5cc441a110a8d5.
The original session resumed again with HTTP success and byte-identical
session, active pointer and sequence. No editor, reviewer or signing
credential was copied into the external repository.

The [post-removal hosted run](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51914602379/job/160507461582)
also passed public browser acceptance without the App installation or
its release settings.

### Consumer test correction · 26 December 2026

[Combined run 51916552632](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51916552632/job/160513688011)
reproduced Chromium losing the response body at webchat-browser.mjs:521
after a successful POST. The earlier dedicated checks passed. Moving
the DevTools read earlier therefore did not eliminate the race. The
observer now clones the real same-origin invoice response in the owner
page and sends just the execution identifier to the test before releasing
the response to the app. No second invocation occurs. Keeping a promise
on the page for later lookup failed in the first diagnostic.

The corrected observer passed three fresh private homes with the signed
independent mirror, CLI 0.5.4 and Chromium 1255. Each exercised both users,
journal denial, revocation and reopening. The [hosted correction](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51921578942) subsequently passed.

### Selective delivery on main verified 26 December 2026

The [main run for 0a81e321](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51800984661)
dispatched only [house-buying-assisted](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51801055371).
The five changed files were JSON under the firm prototype and assisted
example. Build, qualification, seal and publication passed. The downloaded
qualification record reports a fresh pass for artifact
`800c231c348ad20071506d4279a96ce6afb7cd75d8827007df46d1d0cf834c32`.

Compare the [ordinary house purchase on parent 2c746ac8](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51797096549)
with the assisted delivery. Both use the same shared webchat. The parent
did not publish the assisted variant, so this comparison covers shared
bytes across variants. Each qualified archive contains these SHA-256 values.

| Input | SHA-256 |
| --- | --- |
| Signed CLI installer recorded in demo-cli.sha256 | `cb2885549398a3f8d6b9cfe8570a23747776041e49278c37ae6d756c3ec9d544` |
| services/website.json | `2507aad8f362970e87a3ade2cf0e42dd2554dc004b0013ca0288a440a7753ae6` |
| templates/web/app.js | `416a29b8d5eee5dd7394a8143f9bbc18b691e38333cc75dd8b649244225a656b` |
| templates/web/index.html | `c06d5f2ea24a6efd630ed5f03bef0223fc564b0d25d57d7ce03ba80c44a55f64` |

The installed demo uses the CLI's SDK server in src/operations/demo.rs.
The website hash covers configuration. The archive does not record an
independent hash of the unpacked gateway executable.

At [6fc6b16e](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51811294308)
shared SDK inputs changed. All six publications passed. The
[assisted package](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51811380623)
retained the CLI and website configuration hashes. Its app.js changed to
`81009108b8b4471b2f3640dd25018bfac8024b40b6b567da2be339c97ebfc3a6`.
These successful deliveries do not exercise failure isolation.

Recheck while the workflow artifacts are retained, from an empty directory
with GitHub CLI, tar and shasum.

```sh
set -eu
for id in 51797096549 51801055371 51811380623; do
  gh run download "$id" -R profitgrowinginnovator/fastgentic -n qualified-website-packages -D "$id"
  file="$id/qualified-demo-packages.tar.gz"
  tar -xOzf "$file" demo-cli.sha256
  demo=house-buying-assisted
  if [ "$id" = 51797096549 ]; then demo=house-buying; fi
  for member in services/website.json templates/web/app.js templates/web/index.html; do
    tar -xOzf "$file" "demo-packages/$demo/$member" > "$id/selected"
    test -s "$id/selected"
    shasum -a 256 "$id/selected"
  done
done
```

### Network rollback and failure isolation on 26 December 2026

At `9089851c` the concurrent preparation command above passed for Network
in 116.08 seconds after an earlier inspection timeout. The rerun used the
original deadline and the same two signed fixture packages. The first
application was `72a80e62db8a4411a261fbc3396d530a0bc11d6382df9ff3edf522adbbed6ed0`
and the second was `ed77510fd774ae2f3febe427742a6ff97325eb5710dd318652a5598cc9e0df3b`.
The test verified 1,749 files, concurrent activation, refusal of a moving
source downgrade, explicit cache rollback and both retained session pins.
The optional browser resume was skipped. The separate Review Desk browser
results above cover that path. All four CLI settings tests passed, including
template round trips, duplicate input rejection and conditional secrets.

In a new private home on macOS with stable 0.5.4, prepare the signed
independent Review Desk mirror at commit `224787dd4a220b3b9e660aa6308a751d8d09351f`.
Save its active pointer and sequence. Run the following intentional failure.

```sh
fastgentic --json demo prepare github:profitgrowinginnovator/fastgentic@6fc6b16e0dfecd8a0adec8a72e39f77d38cf306b62c33d1d8081e4c0fb0f39e3:examples/network/demo.json --yes --non-interactive --max-download-bytes 1
```

The CLI reported that component transport exceeded the download budget.
Network had no active pointer. Both saved Review Desk files compared
byte for byte. Launching Review Desk with the same CLI and home passed
the Chromium 1255 two-user journey, private journal isolation, revocation
during delivery and reopening. This covers consumer-side failure isolation.
It does not inject a failure into a protected publication job.

### Installed gateway comparison on 26 December 2026

The [corrected observer](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51921578942)
passed read-only hosted browser qualification on PR #114 at `cca7a064`.
The [stable CLI acceptance](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51916424263)
also passed on the main baseline. These runs predate the optional policy
evidence change.

On Apple Silicon with a new home and cache, use stable 0.5.4 to generate templates, validate and prepare house-buying at 2c746ac8 and house-buying-assisted at 0a81e321 from GitHub. The assisted blank template failed for missing inference as expected. Hosted configuration used model.invalid, explicit authenticated false and no credential. No model call ran. Preparation with cache:ID@DIGEST under network restrictions returned verified for both installations.

| Artifact | Unchanged SHA-256 |
| --- | --- |
| CLI installer | f670fe06da4ebb1cbd16c974caa5b3bd4e5d34916e175dc61dec455f9ce43ea6 |
| Unpacked CLI including SDK gateway | aff9fa0b01cab2699f6d4a68b235924ff62fe13e950ada734bfffae2498b313c |
| Native host | c473f34a829a08588440d7ab7c2759bcb03ab315d5b7ac111d4afb76228a865e |
| Shared app.js | 416a29b8d5eee5dd7394a8143f9bbc18b691e38333cc75dd8b649244225a656b |

The installation digests were 86e293e6e492e2391307af555e6c67268f182d56c5aa1a9f0f5d762d6e806319 and a4b103df13ce572e04c4fefe6aebfb33b0aa17b1a1d3f2cc55d25be46b61f61a respectively.

Both sale upgrades to 6fc6b16e installed the same app.js as Network and Travel, SHA-256 81009108b8b4471b2f3640dd25018bfac8024b40b6b567da2be339c97ebfc3a6. The installer, gateway and host remained unchanged. After upgrading, each prior session resumed on loopback and served HTML identical to its original signed version. The active pointers stayed on the upgrades. SHA-256 checks of each prior session.json, business.sqlite and application.wasm matched both before and after resume. This verifies retained cases, not an in-flight migration to a different schema.

See the [Network and Travel journeys](PR-PC-16.md#published-browser-journeys-on-26-december-2026)
and the [five-user sale checks](PR-PC-17.md#published-five-user-checks-on-26-december-2026).

### Three-source comparison on 26 December 2026

The [run manifest](pc15-5/install-comparison.json) records the exact signed inputs, browser harness, runtime, templates and log digests. Stable CLI 0.5.4 on Apple Silicon prepared Network and Travel from
GitHub at `6fc6b16e`. The [installed journeys](PR-PC-16.md#published-browser-journeys-on-26-december-2026)
record the installation IDs. Repeat with a fresh home and a local mirror
using the exact descriptor bytes, publication envelope and signed files
from each installation. Do not generate a new signature. Generate the
settings template and validate before preparing. Both templates contained
empty config and secrets objects. Neither validation created an active
pointer. Run each journey, move the mirror out of the way and prepare
again using `cache:ID@INSTALLATION_DIGEST` with the same settings.

All three sources resolved the same installation ID per demo. Cache
preparation returned verified. With Chromium 1255 and axe-core 4.10.3,
the two new browser logs for each demo matched the GitHub run byte for
byte. Read-only SQLite comparisons across the six completed sessions used
the fields and entities in [the browser scenarios](../../scripts/demos/webchat-browser.json).
After sorting by principal, the tenant, principal, business fields,
revision, status and finalization all matched. Network receipt counts were 2, 4 and 4.
Travel counts were 4, 3, 3 and 3. These compare committed effects per
participant. Execution IDs are private to each run.

The [Network race](#network-rollback-and-failure-isolation-on-26-december-2026)
and the earlier Review Desk race cover concurrent upgrades and pinned
rollback in unrelated applications. The [independent publication](#independent-acceptance-and-writer-retirement--26-december-2026)
and [installed settings checks](#installed-gateway-comparison-on-26-december-2026)
exercise third-party hosting and conditional configuration separately.

### Documentation review on 26 December 2026

The [root guide](../../README.md), [example index](../../examples/README.md)
and six catalogue READMEs describe signed preparation on stable 0.5.4.
The [authoring guide](../application-authoring.md#make-a-release-discoverable),
[discovery contract](../../CONTRACTS.md#application-deployment-discovery)
and [catalogue](../../CATALOGUE.md#portable-demo-inputs) cover signed inputs.
The [CLI reference](../cli.md#demo-prepare),
[secret handling](../configuration-and-secrets.md),
[CI settings](../operations/self-describing-demos.md#configure-inference),
[recovery instructions](../troubleshooting.md#restoring-a-signed-demo)
and [publication procedure](../operations/independent-delivery.md)
cover deployment. The [migration matrix](../../prs/MIGRATION-MATRIX.md#pc-155-portable-delivery)
keeps PC-16 and PC-17 domain retirement separate. This review adds no UI.
The [approved shared controls](PR-PC-17.md) and
[Network and Travel gallery](../demos/network-travel.md) remain distinct
from acceptance of automated case processing.

## Local acceptance

Accepted for generic discovery, preparation and delivery on 26 December
2026 at `d08578e6dc2804c095b1abe631eb732db982b57620e05cc7a1a081b812af6b16`
on `local/one-click-completion`. The independent reviewer reran
`cargo test --offline --locked -p fastgentic --bin fastgentic operations::demo::settings`
and confirmed four passes. The reviewer also independently compared the
six completed sessions, installation IDs, browser logs, SQLite projections
and receipt totals in the [three-source comparison](#three-source-comparison-on-26-december-2026).
All matched. The [run manifest](pc15-5/install-comparison.json) distinguishes
the installed 0.5.4 binary, browser harness and reviewed tree.

A through J have generic coverage as recorded in the capability ledger.
The historical replay kit was unavailable. Current signed delivery and
JetStream checks provide the event evidence. Failure isolation was
exercised on the consumer. No fault was injected into a protected
publisher. Existing hosted and mobile runs apply to the revisions
identified above. The policy work for PC-17 has separate qualification.
No new ABI, signing authority, release or production deployment is
accepted by this decision. The common prerequisite for PC-16 through
PC-19 is satisfied. Each domain retains its own service, migration,
recovery, performance and visual gates.
