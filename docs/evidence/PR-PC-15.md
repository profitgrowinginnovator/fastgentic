# PC-15 · Technical examples and shared review desk

The owner included the review desk redesign on 22 December 2026 and requested implementation and completion across PC-13 through PC-15. Live qualification, distribution, deployment and merge are separate gates.

The [review guide](../prototypes/pc15/README.md) links the eight cases, actual browser results and remaining platform requirements. [Qualification](../prototypes/pc15/qualification.md) records signed components, CLI and frontend digests, the review rounds and reproduction steps.
## Local acceptance

PC-15 passed local acceptance on 24 December 2026. Both designs received
final owner approval. The independent reviewer checked the implementation
at `d726513bd5d6654a19356021095acd1214b3be1efe16725f40b39d73a21cc173`
and recommended acceptance after verifying the installed React executions
and the unchanged scenario sources against the historical integration log.
The [entry ledger](pc15/entries.md) records the coverage for each example.
Earlier progress notes below describe the state at each checkpoint.

The [targeted picker rerun](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51576716294/job/159414692646)
passed on `d726513b`. The [Xcode report](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51576716294/artifacts/17768210199)
records one pass, zero failures and zero skips on the iPhone 17 Pro
simulator running iOS 26.5. Android and the other five iOS tests passed
on `f6a0f443`. This closes the picker gap across two revisions without
relying on the earlier waiver.

The shared inbox used synthetic participants from source. Model qualification
used Fastgentic Rig and local Ollama. Hosted Jev, published packages and
production deployment remain separate checks. PC-16 through PC-18 each
require owner approval to start.

## Shared inbox and recovery review, 24 December 2026

The owner approved the [shared inbox prototype](../prototypes/pc15/team.md)
for live invoice and onboarding work alongside the practice desk. This
covers the desktop, mobile and claimed-item layouts. On 24 December 2026 the owner gave final visual approval for both the practice desk and the shared inbox after trying the demos.

The shared inbox renders the signed workforce presentation with
`FastgenticWorkInbox`, `FastgenticSignedPresentation` and the JSON-render
registry. The browser fixture supplies synthetic identities and evidence.
The signed invoice and onboarding flows issue work. Claim, revision and
decision checks run in the workforce provider. The original standalone exercise required a separate resume step for waiting parents.
The packaged practice desk still presents per-person offers.

On base `b06e510c`, the historical SQLite guest
`88bb2dc4ffd7c2c04366238d002694ba9110c6c3c5feecbbd642ba5d450a9b14`
passed all three selected catalog tests in 293.13 seconds with Rust
1.97.0 in debug mode. The invoice test imported twice and preserved the
source digest. The device projection matched the original seed.
The freshly compiled audited workforce guest matched the recorded
[team digest](../prototypes/pc15/team/artifacts.sha256).

The [current inventory](pc15/migration.json) supplements the original
snapshot. The check now verifies 28 changed files against the historical 300.
The builder change since `4f022470` selects the platform for notices,
pins installed tools and smoke-tests the default starter. It adds no
invoice statements. The 12 SQL files outside examples include PostgreSQL
state and audit, SQLite workforce queries, the record benchmark, the event
schema, dispatcher readiness and three SDK test fixtures. The [caller table](pc15/callers.tsv) records 46 probes, five migration paths, two metadata files, three packaging paths and three platform paths. The checker pins each file. Final fixture dispositions require review.

The [recovery test](../../tests/record_recovery.rs) passed on the synthetic
output of the three historical catalog tests. It opened both imported
databases read-only, restored SQLite snapshots into a private temporary
directory, verified foreign keys and compared records, owner, revision,
finalisation and outbox entries. It separately restored the old invoice
database and embedded device seed. The synthetic invoice source remained
byte-identical. This checks snapshot recovery, not a production cutover.

After running the three tests together as below, set `CATALOG_TEST_PID`
to the digits after `namespace=stock` in that run. Keep the same
`LEGACY_INVOICE_TEST_DB` value. Never point the tests at live data.

```sh
cargo test --locked -p fastgentic --test record_recovery -- --ignored --exact recover_signed_imports
node --test sdk/tests/workspace-bindings.test.mjs
```

The binding test compiled the team, inventory and property workspaces
to byte-identical JavaScript and rejected invalid queue names, duplicate
queues, missing entry, schedules and static offers in inbox-only mode.
The local team session used the recorded CLI digest `1227006f` and rebuilt
webchat `4fb47cde3da3f51e91caecb6429205a4a0bbcd16e034fe18a1204a67b2b05406`.
All five distinct identities completed the signed entry.

## Local sign-in and case progression

After approval of the original design, the owner requested code-only local access, automatic terminal display and continued work after a decision. The signed applications now use additional conditional human waits. In the shared webchat, each returned choice is checked against current issued actions, and a reopened inline panel reconciles the current execution with its presentation revision. This is a practice session with static starting offers. The [durable practice profile](../prototypes/pc15/durable.md) restores saved stages and receipts on a new login. The new screens still require owner review.

The reviewer requested corrections to interrupted-response handling and operator exclusion at `fd2380e`. The local prototype review passed at `f8d60ce`. The installed-demo path now checks the mapped actor as well as the credential name at `9e7b032`. The [test record](../prototypes/pc15/qualification.md#follow-up-verification) includes the qualified scope and the remaining boundaries.

## Delivery review

1. The four JSON definitions configure the sample behaviours and presentation. The table, webchat, branding and login changes required shared SDK work.
2. The same client passed issuer sign-in and access denial for the practice desk and an unrelated home sales definition. The table tests include inventory. An independent successful business deployment with a second unrelated signed app is outstanding.
3. The prior frontend needs a new build for these controls. Restoration requires the updated shared gateway and a history-enabled store supporting [optional reads](../adr/0064-optional-execution-read.md). Native gateway sign-in still needs a configured provider and an authorised end-to-end business test.
4. Row decisions and retained page positions remove navigation steps. The temporary local profile and fixed task offers still need replacement with standard installation and live team assignment.
5. Browser checks exercise each result, confirmation, reconnect, offline choice loading, identity denial and logout. Revision conflict, cross-tenant queue isolation, assignment, production performance, rollback and pinned migration are still required.
6. No existing example, SQL or launcher was removed. All existing deployments and historical artifacts remain pinned until migration parity, recovery and retirement review.

The [inventory delta](../prototypes/pc15/inventory.json) supplements the PC-07 ledger. Trace the changed and newly discovered callers before classifying or retiring them. The remaining scope includes records, typed rules, configurable agent advice, event continuations, shared approval and evidence revisions, embedded clients and the technical examples in the [accepted brief](../../prs/done/PC-15-small-examples.md). PC-13 and PC-14 acceptance remain dependencies.

## First caller trace

At `5717f816` the standalone ledger groups into five invoice statements, one network read, one embedded seed, 20 travel statements and 140 house-buying statements. None has a retirement decision. The seven small-example files have active consumers beyond their example directories.

| Input | Active path and parity requirement |
| --- | --- |
| `examples/invoice/statements/create_supplier.sql` and `create_invoice.sql` | `crates/kernel/tests/invoice.rs` applies schema migrations and exercises restart and transaction behaviour. `scripts/pr10/postgres-profile.py` loads the same catalogue. Preserve supplier references, uniqueness, migration replay and conflict detection. |
| `examples/invoice/statements/add_supplier.sql` | The same kernel test and PostgreSQL setup initialise supplier data. Import supplier IDs before invoices. Verify ownership mapping separately because the original table records only the ID. |
| `examples/invoice/statements/save_invoice.sql` and `find_invoice.sql` | The save capability in `examples/invoice/application.json` uses these names. `scripts/build-invoice.py` and `crates/distribution/src/source_build.rs` grant their scopes. `src/operations/site.rs` tests object integrity and `scripts/pr10/probe-egress.py` checks scope denial. Preserve all those tests through the change of grant and plan. |
| `examples/network/read_node.sql` | Network application, dispatch and profile bindings use the read permission. `examples/network/incident.mjs`, `scripts/pr12/fixture.py` and `scripts/demos/network.mjs` install the file. Explorer has a separate fixture at `examples/explorer/fixture.mjs`. Keep node, link and engineer projections under the existing principal restrictions. |
| `examples/embedded-react/release/seed.sql` | The embedded release bundle and `scripts/demos/network.mjs` build the device database, distribute the read and package onboarding. Replace the seed and the reader together. Check the same synthetic device after restart through both clients. |

Use [PC-07](PR-PC-07.md#legacy-rehearsals) as the historical rehearsal. Its records tests consume [invoice](../../examples/invoice/records.json) and [device](../../examples/network/records.json) plans. The test-only [intake](../../crates/compiler/tests/records/intake.json) takes an already computed total and an independent reviewer. The shipped intake takes line items and a caller approval flag. Substituting that test alone would lose the line calculation. Preserve the integer sum and limits, add independent assignment, then test rejection without a write and an approved replay with exactly one finalised record. Retain the old database until a scoped read-only comparison and rollback rehearsal both pass.

The browser packaging in `scripts/demos/invoice.mjs` still bundles the boolean-check JSX and HTML. The network packaging builds `examples/onboarding/application.json` and the embedded manifest pins its component. Current onboarding returns a stage based on consent. Preserve both outputs for existing callers while separately proving event delivery, human wait and continuation for new users.

Reproduce the literal reference scan from the repository root. Directory installation, inclusion and generated SQL require further tracing before any removal.

```sh
rg -l 'add_supplier|find_invoice|create_supplier|save_invoice|create_invoice|read_node|seed\.sql' examples scripts crates src
rg -l 'approval-workspace|approval\.jsx|approval\.html|examples/onboarding' examples scripts crates src
```

## Durable assignment and migration checks

The branch includes the [accepted PC-14 local changes](PR-PC-14.md#local-decision).
On 22 December 2026 the owner assigned the 140 home-buying statements and
their callers to PC-17 and the 21 network and travel statements and their
callers to PC-16. Each receiving brief keeps all data, recovery and
retirement checks. The [inventory check](../prototypes/pc15/history/migration-inventory.txt)
covers 300 historical paths, including the 167 standalone statements.
It compares the 24 recorded changes by digest and checks the presence of
59 additional candidates. See the subsequent caller table above for individual traces.

### What was verified

- Independent review of `59a4653` found ambiguous missing records, stale
  matter state and conflicting browser fixtures. The corrected implementation
  passed at `3136652`. The [optional-read decision](../adr/0064-optional-execution-read.md)
  describes deployment order and preserving prior releases.
- The [desk browser exercise](../prototypes/pc15/durable.md) tested a
  sign-out, a server restart, a second participant and a restored database.
  The same actor resumes the existing signed execution. A different actor
  starts with separate offers. This does not allocate a shared team task.
- The signed [invoice](../../examples/invoice/review.json) and
  [onboarding](../../examples/onboarding/review.json) policies use the
  same generic workforce provider. The independent test client in
  `crates/compiler/tests/work/signed.rs` provisions synthetic people,
  scopes and evidence, sends a wake from a non-reviewer, reopens the
  kernel and submits each offered action twice concurrently for one
  actor. Exactly one submission succeeds. It observes invoice release
  and onboarding rejection through the original pinned flow. The [signed results](../prototypes/pc15/history/combined-queues.txt) are
  provider evidence, separate from a live webchat team inbox.
- The [migration runs](../prototypes/pc15/history/imports.txt) exercised
  a read-only legacy export and two imports, the embedded device projection
  and SQLite record operations. The [installed invoice](../prototypes/pc15/history/pinned.txt)
  waited for approval during a schema upgrade and saved exactly 12,345
  minor units under its original application digest. After independent
  review, `4cde08e` checks the guest digest before registering either
  route, shares the verified bytes and gives each registry variant its
  own directory. The earlier SQL registration used a separate read
  before the execution-store pin check. The corrected run passed.
- The [combined checks](../prototypes/pc15/history/combined.txt) cover
  formatting, Clippy, assignment identity and watch regressions. The
  [SDK run](../prototypes/pc15/history/sdk.txt) passed 78 tests.
  Build outputs are recorded separately for [browser checks](../prototypes/pc15/history/updated-artifacts.sha256)
  and [integrated checks](../prototypes/pc15/history/artifacts.sha256).
  The vendor C build still emits 33 compiler warnings.

### Reproduce the provider tests

Use the checkout root, Rust 1.97.0 on Apple arm64, SQLite CLI and the
installed private registry from the [profile instructions](../prototypes/pc15/durable.md).
The first three catalog tests also use the previously built audited PC-07
guest set in `target/build7` (SQLite digest starting `88bb2dc4`, built
before optional reads). Preserve that fixture for the historical checks.
Build the current guests separately. Keep all fixture directories private.

```sh
node scripts/check-migration-inventory.mjs
npm test --prefix sdk
CARGO_TARGET_DIR="$PWD/target/pc15-guests" python3 scripts/cargo-v4.py build --offline --locked --release -j 2 --target wasm32-wasip3 -p fastgentic-sqlite-provider -p fastgentic-records --bins --features fastgentic-sqlite-provider/audited-workforce,fastgentic-sqlite-provider/execution-history
export P3_DEV_ROOT="$PWD/target/history-install/libexec/fastgentic/tools"
export REGISTRY="$PWD/target/history-install/libexec/fastgentic/registry"
export WORK_BUILD=target/pc15-guests
cargo test --release --offline --locked -p fastgentic-compiler --test flow_rules --test records_catalog -- --ignored --exact work::signed_review_queues installed_waiting_invoice --nocapture --test-threads=1
cargo test --release --offline --locked -p fastgentic-compiler --test records_catalog -- --ignored --exact installed_waiting_invoice --nocapture --test-threads=1
mkdir -p target/pc15
export LEGACY_INVOICE_TEST_DB="$PWD/target/pc15/history-fixture.db"
test ! -e "$LEGACY_INVOICE_TEST_DB" || exit 1
sqlite3 "$LEGACY_INVOICE_TEST_DB" "PRAGMA foreign_keys=ON;$(cat examples/invoice/statements/create_supplier.sql);$(cat examples/invoice/statements/create_invoice.sql);INSERT INTO supplier VALUES('synthetic'); INSERT INTO invoice VALUES('inv-1','synthetic',21);"
cargo test --release --offline --locked -p fastgentic-compiler --test records_catalog -- --ignored --exact sqlite imported_device_projection import_previous_invoice --nocapture --test-threads=1
```

### Acceptance stays open

The five invoice statements and embedded React seed remain active. The
source template and starter still install statements. The embedded sample
uses the old device seed. The signed record plan and import demonstrations
establish a migration path for synthetic inputs. PC-15 must verify all
callers, the installed replacement and rollback before deleting these
paths. Keep the historical signed bundles. The local review desk is not
the published invoice launcher.

The shared inbox now presents live revision-bound claims from the synthetic workforce store. Qualification still requires the installed record and agent paths, shared queue paging at scale and independent installation. No proof of installed agent inference, external
SSO business access, mobile device conformance or production migration is
claimed. Neither the full PC-15 milestone nor PC-17 product implementation
is cleared by this evidence.

## Signed migration candidates, 24 December 2026

On the branch based on `42d31ee2`, the [invoice intake](../../examples/invoice/intake-v2.json)
uses the same save configuration as the scoped records plan. On a private
copy of the imported synthetic database, the signed workflow waited after
a self-approval event. Foreign, ungranted and stale deliveries failed.
A separate reviewer declined one invoice and accepted another for exactly
12,345 minor units. The duplicate save returned Conflict with unchanged
invoice and outbox counts. Initial assertions incorrectly expected a
terminal failure on conflict and transport rejection for a scoped sender.
The test now checks the conflict and the workflow's independent decision.
The passing run took 234.52 seconds, with application SHA-256
`8ebc221adbef0d4c06dfc7380ffe8bb206f4d253a33fd52a258e2663c7c4fb8d`.

The [warehouse application](../../examples/parallel/application.json)
replaces the inline generator in `examples/parallel/check.mjs`. The old
test created and discarded its own database. It had no persistent users
or records. The Rust test drives the signed application with a temporary
execution store, without the travel runtime or house-buying deployment.
Missing quantity failed before scheduling children, pack finished before
stock, input 3 returned both totals of 6 and cancellation stopped both
children. The first run took 290.52 seconds, with SHA-256
`1ecdc423ae7cf0af77c42804c19d501fa877ca0e948bfb2b020851bcf1e5e3f2`.

Run the catalog tests above first. Set the two numeric suffixes from the
fresh catalog outputs (2656 and 97478 here). Use the matching audited
provider and installed tools. Both tests use fixture trust and private
registry permissions. They do not grant an installed application access.

```sh
cargo build --locked -j 2 -p fastgentic-compiler
export PC15_REGISTRY="$PWD/target/invoice-plan-true-2656/registry"
export CATALOG_TEST_PID=97478
cargo test --locked -j 2 -p fastgentic --test signed_intake -- --ignored --nocapture
cargo test --locked -j 2 -p fastgentic --test signed_parallel -- --ignored --nocapture
node scripts/check-migration-inventory.mjs
```

The 0.5.1 local CLI passed init, build, export and echo for hello
(`f545f319457e841d226fd3dde5499be0a53e321a24d8e5b8ea3e22236a1bcdeb`).
After `python3 scripts/build-compiler-fixtures.py`, the compiler test
`real_composition_roundtrip_and_reproducible_build` passed in 21.57 seconds.
The protocol parity fixture returned the same result via REST, A2A, AG-UI
and MCP, rejected an unsupported A2A version and exercised MCP fallback.
Application SHA-256 was
`c6563d402d9a8dee95e26eea600f350d13a4dc3125ef8dd6003ff11d643ceed5`.
Repeat with the generated catalogue and protocol adapters enabled.

```sh
node examples/federation/protocol-parity-check.mjs target/pc15/parity/application.wasm target/pc15-guests/wasm32-wasip3/release/local-infrastructure.wasm target/pc15-guests/wasm32-wasip3/release/sqlite-provider.wasm
node sdk/tests/build-examples.mjs
node sdk/tests/bundle-native.cjs
```

Web, headless, Android and iOS bundles built. In Chromium the start stage
of `sdk/tests/durable-workspace.mjs` required a new login on reload, found
empty browser storage and restored both stages without opening new work.
Device operation, installed agent inference and independent installation remain open. See the compiler boundary and two-receiver checks below.
Keep the installed invoice release pinned until seed, setup, agent and
protocol callers can migrate and roll back together. The embedded seed
also feeds the network reader. Neither data path was removed.

### Follow-up to independent review of de26e9c0

The reviewer identified two weak assertions. The tests now compare the
actual child routes with the reverse of the declaration and compare all
invoice and outbox values before and after self-review, rejection and
conflict. The earlier checks only compared the branch count and row counts.

For the compiler boundary test, use the same private registry as
`signed_parallel`. Copy inspection's first branch for each index from
2 through 7, changing only its name to slot plus the index. Running
`target/debug/fastgentic-compiler build target/pc15/eight.json target/pc15/limit target/pc15/eight-out`
produced application SHA-256
`99d6940e99c6c92ac7e81905932e282820587861fd6fce352991c338cf4be8d6`.
Adding slot8 and building again in a fresh output directory failed schema
validation. This checks the compiler limit. Execution used two branches.

`cargo test --locked -j2 -p fastgentic authenticated_model_metadata_and_replaced_shared_objects_repair_stale_hardlinks`
passed. The existing offline harness
`python3 scripts/probe-invoice-model.py --expanded-model gemma3:latest --candidate`
ran Ollama 0.40.25 on loopback with cloud access disabled and verified
the local layers against manifest SHA-256
`a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a`.
All 15 responses matched the schema. Nine true positives, five false
positives and zero false negatives give 64.3% precision and 100% recall.
The harness also rejected four invalid inputs. This replays recorded
retrieval results and does not exercise a deployed agent or live retrieval.

## Resident continuation and local qualification, 24 December 2026

The shared inbox now uses a dedicated execution store for the signed
parents and webchat entry. The trusted profile names the runner, the
execution IDs and the store. The runner must belong to the store tenant
and cannot share its actor with a browser credential, the default operator
or the store service. Its authority includes waking **all due timers in
that store**. Do not opt in on a shared tenant store. Only the named
execution IDs are driven. Each step uses the current authorized revision,
the kernel lease fence, existing effect checks and the saved application
digest. The runner stops when the set settles. An error suspends the
affected continuation for operator investigation. Never replay a live
external operation from a synthetic fixture.

The first integrated run on `71d7e8b6` started two signed waiting parents
in 256.96 seconds. The [Chromium check](../../sdk/tests/team-queue.mjs)
used five identities, refused a repeated ticket, rejected an injected
incompatible layout, allowed one concurrent claimant, and observed both
decisions after renewal. Desktop, phone and claim screenshots matched
successive captures with no overflow or axe WCAG A/AA violations in the
selected rules. A separate process read the completed records in 250.76
seconds without waking or driving them. The saved decisions were approve
and release for invoice, reject and withhold for onboarding.

Independent review led to `75aa33f6`. The recovery test moved outside
the frozen compiler tree, both start grants are pinned, and the operator
must explicitly name the dedicated timer store. The host can reclaim a
running execution after lease expiry. The [fixture procedure](../prototypes/pc15/team.md#reproduce-the-signed-browser-test)
uses the unmodified compiler fixture with a fresh shared test store.
The original two test stores are offline. Both the requester and the
proposal must match to reuse a pending synthetic workforce task.
Local runs used the debug profile with two build jobs. The CLI suite
passed 55 tests. The quiet-host watch benchmark was ignored.

### Additional CLI and protocol checks

- On a private copy of the 0.5.1 hello project, run
  `fastgentic run application.wasm --watch application.json` and
  `fastgentic invoke hello.echo --input input.json` before and after
  truncating the JSON in the copy. The watcher kept its active release.
  Both invocations returned hello at revision 2, with the original
  `f545f319` application digest above. Raw receipt comparison failed
  because the two executions had distinct IDs. All other fields matched.
- The [artifact example](../../examples/README.md#sign-and-run-an-infrastructure-profile)
  used the local infrastructure from the signed hello fixture
  (`82137d6e97e774198fc1b61eed883cb38bbe0513a7ee7a794c95178847bfa314`).
  Init and application build alone did not supply the infrastructure
  release. The test checked the composed digest against the existing
  release manifest before packaging with a fresh development key.
  `fastgentic invoke local.artifacts --input input.json` stored two bytes.
  The returned digest and the independently hashed stored object were
  `03346f0e7990de2423a3bca5335bf92cdc0bd14bef2206b87c63f18a1e996c52`.
- The protocol command above now starts two independently signed A2A
  receivers with distinct keys, tenants and credentials. Both returned
  the same verified result to the independent SDK client. The second
  tenant rejected the first credential with HTTP 403. Wrong-tenant and
  downgrade checks, REST, AG-UI, MCP negotiation and fallback passed.
  The test uses the read-only parity application, with no durable
  cross-firm business handoff.

### Installed migration boundary

`target/debug/fastgentic-compiler build examples/invoice/intake-v2.json "$REGISTRY" target/pc15/install-probe`
against the unmodified installed registry rejected the definition with
`permission exceeds registered ceiling`. The registered record extension
grants the old find and save statements. The signed plan tests use a
private registry. The generic installer still needs a plan-aware
initialization and activation path, qualified registry and provider
permissions, and rollback for existing databases. The device seed also
feeds the PC-16 network reader. Do not remove these paths based on the
synthetic results. No published artifact, installed authority or live
database was changed. Android Debug Bridge and the iOS simulator tool
were unavailable. Native bundle builds do not qualify a device.

### Interrupted worker exercise

On `75aa33f6` the original compiler fixture took 309.67 seconds and the
application recovery setup took 357.62 seconds. The test abandoned one
claimed invoice and confirmed that a competing claim failed without
changing any saved field. The other execution remained runnable. After
lease expiry the resident host recovered both. The five-tab browser check
again passed both accessibility and screenshot stability checks. After
shutdown the stored invoice showed approve with release enabled. Onboarding
showed reject with release disabled. Their application digests matched
the originals. The [headless client](../../examples/embedded-headless/README.md)
saw two claim offers before the browser actions and both history entries
afterward through the same authenticated gateway. It had no access to the
parent identity. The browser service was stopped after the test.

The debug CLI digest was
`1dcadc1da13f9544f9754751ad6208316ce1345acaf9ea1affc5c040335e42aa`.
The headless work bundle digest was
`1a4d74916eec9614e74c74df6898815df67913d25c3a9ef72672473205f28eb0`.
The SDK suite passed 85 tests. The security boundary suite passed four
tests. The distribution source check passed. Formatting, targeted Clippy,
the migration inventory, documentation checks and all 147 prototype
checksums passed. The checksum manifest now reflects the current team
instructions and the previously changed guide, inventory and qualification
notes. Historical browser evidence was preserved.

```sh
cargo fmt --all --check
cargo clippy --locked -j2 -p fastgentic --bin fastgentic --test signed_inbox -- -D warnings
cargo test --locked -j2 -p fastgentic --bin fastgentic
cargo run --locked -j2 -p fastgentic-distribution -- check-sources
npm test --prefix sdk
python3 scripts/pr13/test_security_boundaries.py
node scripts/check-migration-inventory.mjs
node scripts/orchestration/check-constitution.mjs --documentation
node scripts/orchestration/readme.mjs
(cd docs/prototypes/pc15 && shasum -a256 -c checksums.sha256)
```

### Installed record qualification, 24 December 2026

At `06bd8948`, two projects initialized in an isolated copy of the installed
0.5.1 tool layout with the local 0.5.2 development CLI and reviewed JSON
templates. This is a staged installation, not a published distribution.
[Reproduction commands](../../examples/invoice/README.md#local-intake-qualification)
exercise the ordinary CLI.

| Project | Component SHA-256 | First invocation |
| --- | --- | --- |
| devices | `beb936f677a0a764338303811f9b7a2067472ba94b816593ebea55d07687b1ab` | Completed at revision 2 with node edge-a, engineer field-tech and link down |
| invoicev2 | `743589bdcc4fb1027ca7e89c66ab468a9d481050935e6f6073d52edec5c78fcd` | Runnable at revision 2 |

The first attempt failed on both projects because the writable database
mount overlapped its execution store. Moving it to a sibling preserved
exclusive locking. Setup runs under a temporary signed deployment. The
application receives only the runtime plan. No global registry was changed.
The signed intake test using the private test registry passed in 192.52 s
with component `83feaa10ea14b1e00a3811df168f2076ab8655a4fc4254ac7ca1bbe20efe8148`.
The two registries produce different artifacts.

Independent review identified missing recovery checks. At `3ba4d096`,
missing and mismatched contract markers fail closed with existing history.
The marker establishes contract compatibility only. Restore the stores
as a pair. The CLI suite passed 56 tests with one benchmark ignored.
Formatting, CLI and signed intake Clippy, distribution Clippy, qualified
source pins, migration inventory, documentation and README checks passed.
The SDK passed 85 tests and the security suite passed four. The packaging
test passed with `cargo test --locked -j2 -p fastgentic-distribution package_record_templates`.

Existing SQL projects and signed historical releases still need their
original inputs. The local templates cannot be exported as legacy
statement bundles. A verified cutover of all six callers, independent
installation and recovery are required before retiring those inputs.

After stopping the service and restarting with the marker fix, the same
invoice resumed under the installed host. For this isolated qualification
only, the stopped watch deployment was copied alongside the original and
given a synthetic local reviewer with only `deliver:review`. The caller
retained its original scopes. This tests offline principal separation.
The ordinary local service still has no reviewer login.

```sh
fastgentic run application.wasm --watch application.json
# Stop once ready. Use the private offline deployment copy described above.
fastgentic-host resume "$deployment" caller "$execution" # repeat while runnable
fastgentic-host deliver "$deployment" reviewer "$execution" 6 review approval-1 choice.json
fastgentic-host resume "$deployment" caller "$execution" # repeat while runnable
```

The invocation returned execution `resident-69806-1798104739359403000`.
It waited at revision 6. Delivering `{"choice":"approve"}` returned revision
7 and the execution completed at revision 13 with
`{"id":"inv-2","saved":true,"total":12345}`. Revision numbers are from this
run. Always use the current waiting revision and a fresh event identifier.

The installed worker check passed in 863.59 s, one selected test with six
filtered out. With the local P3 fixtures, CLI, Ollama and Rig adapter set up
as in [PC-08](PR-PC-08.md), run

```sh
cargo test --locked -j2 -p fastgentic-provider-contracts --test signed_model signed_tools::signed_local_judgments -- --ignored --nocapture
```

Worker `3ec6c851acf7b22e6ea1239ff6b3c9284c0390853b6db986bd29b4a5ffbee9f3`
used manifest `6c6eccf1eda72219be0373474ff7f4be7f6004c47e2d191be243a9af2a2dc1ad`.
Local Ollama llama3.2:1b ran a stock tool. Both selected cases waited for
review and completed with opposite decisions. Missing inventory permission
was denied. A lost effect stayed waiting with unknown-effect. This covers
the shared worker and synthetic stock application. Invoice-specific
retrieval and agent execution still need qualification.

### Paging, starter packaging and model checks on 24 December

- At `1068d285`, a disposable database copied from the completed synthetic browser fixture contained 1,003 eligible items plus a self-request and a case without clearance. The original 200 million fuel limit handled 131 eligible items and exhausted at 1,003. The test profile assigns 600 million only to workforce. The signed provider traversed all 126 pages and returned to page 124, checking exact titles, totals and navigation each time. The run took 149.61 seconds including preparation. This tests a static queue. Changes during paging and throughput under concurrent load were not measured.
- At `8baaa62a`, both builders stopped packaging create_supplier, create_invoice and add_supplier. The frozen kernel and PostgreSQL compatibility tests still consume the source files. The two legacy reads/writes and embedded seed still require cutover. The distribution process-exit assertion failed once under load, passed alone, then passed in the serial suite with 49 passing and ten ignored across test binaries.
- At `9237224e`, the [Rig evaluation](../../examples/demo-models/README.md#signed-rig-evaluation) uses scoped Fastgentic config and separate credential resolution. The signed CLI profile and secret fixture passed in 97.49 seconds, including denial and uncertain effects. The signed provider was `1dfea21d51c1d7ea3668b20dc2b34939711ac4872e1d225d72ff565ac8344c90`. Initial adapter authority and response format checks failed. Local schema-bound decisions then missed the first bank change. After clarifying the rules, all four unchanged evidence cases passed with Gemma 3 in 19.28 seconds. A fresh run after adding CI guards returned non-retryable UnknownEffect in 262.70 seconds under high host load. No automatic retry or remote call was made. Final qualification remains open. This checks model advice separately from the signed invoice workflow.

```sh
BROWSER_QUEUE_FIXTURE="$PWD/target/pc15-auto" cargo test --locked -j2 -p fastgentic --test signed_inbox signed_queue_pages -- --ignored --nocapture
cargo test --locked -j2 -p fastgentic-distribution -- --test-threads=1
cargo test --locked -j2 -p fastgentic-provider-contracts --test signed_model signed_worker_uses_cli_managed_profile_and_separate_secret_reference -- --ignored --nocapture
```

### Owner decision on iOS, 24 December 2026

The owner accepted proceeding with PC-15 without a completed hosted iOS
check after GitHub could not allocate an Apple Silicon runner. This waives
the iOS result for milestone acceptance only. [Hosted run 51553782917](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51553782917)
passed Android on the published branch. The first iOS job was cancelled
for capacity. [The rerun](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51553782917/job/159375980262)
ran on `f6a0f443` and failed. The [Xcode summaries](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51553782917/artifacts/17763138979)
show five passes on iPhone 17 Pro, iOS 26.5, Xcode 26.6. Authentication,
backend restart, shared catalogue, signed catalogue and onboarding passed.
The picker timed out waiting for Cancel after 30 seconds. The failed run
captured no picker screenshot. Both attempts now wait up to 150 seconds
for an actionable Cancel button after gateway authorization, fail on
visible preview errors and capture failure evidence. Swift syntax passed
locally. The cause is unconfirmed until the `ios-picker` rerun. Release,
distribution and protected-merge gates remain in force.

### Independent starter checks

At `8ee5c626` the author and independent reviewer ran the following
test in 49.84 s and 49.44 s respectively. Set `FASTGENTIC_TEST_CLI` to
the development executable and `FASTGENTIC_TEST_LIB` to an installed
libexec/fastgentic directory. Both used the 0.5.2 debug CLI and the 0.5.1
tool layout. The test stages a fresh template installation, clears the
search path and runs native init and build. It does not install a published
release or exercise production data.

```sh
cargo test --locked -j2 -p fastgentic-distribution clean_starter_builds -- --ignored --nocapture
```

| Starter | Independently matched WASM SHA-256 |
| --- | --- |
| invoice | `13cecac48f39ce1b55ff88faf27800122923ae01be66ca70330bcbc6ff03d887` |
| onboarding | `18d3f15bd560daa0286ff231f4fa5cdbb69555ff23a45cd99f070cde89d21bfe` |
| devices | `beb936f677a0a764338303811f9b7a2067472ba94b816593ebea55d07687b1ab` |
| invoicev2 | `743589bdcc4fb1027ca7e89c66ab468a9d481050935e6f6073d52edec5c78fcd` |

### Local decision model comparison

The signed Rig check used Ollama on loopback. Qwen2.5 1.5B manifest
`f2b0a490f661d58f20c4b98e5797ecf55e6e96293a88b71e96e7cc389f658f7e`
missed the first unverified bank change. Qwen2.5 7B manifest
`156bcbf71df68f7a6581fb4ab306ed921b8114d82b6eaeab5c0442785ea9b4c3`
passed the same four [cases](../../examples/demo-models/advice.json)
in 43.01 s. The confidence gate abstained for all four receipts under
a 9,200 basis point threshold. No confidence was inferred from the local
answers. The four examples are a smoke test only. No Jev endpoint was
called. Separate negative checks rejected a PR context, a local model flag
in CI, and a missing hosted model configuration before model startup.

### Signed invoice decision and review

At `10f97643`, the independently reviewed test passed in 259.12 s with
local Ollama, Qwen2.5 7B and Fastgentic Rig. With the signed fixture and
provider paths configured, the command was
`FASTGENTIC_LOCAL_OLLAMA=1 cargo test --locked -j2 -p fastgentic-provider-contracts --test signed_model signed_tools::advice::signed_advised_intake -- --ignored --nocapture`.
The build emitted digests
`89cbf4c4d1bb12bcaf28447540e318d2a949cf2b17000dc611de43bdc891e43b`
and `5747ac71c41818413f1a65b5abb46cb728a7063cf63db99bbcb2ed31aae1504e`.

The submitter could neither call the five internal capabilities nor
approve their own invoice. An earlier test incorrectly expected a nested
denial to terminate the flow. The corrected test proved direct denial
without the pinned plan grant and verified that the journal held the
nested failure for reconciliation on `effects` with `unknown-effect`.
A duplicate drive with restored permissions returned `Conflict`.
The reviewer rejected the risky invoice (`invalid-input`) and approved
the routine invoice (saved total 12345). The main SQLite file stayed
byte-identical through denial and rejection. This comparison excludes
sidecars. The run did not exercise malformed model output or hosted Jev.

### Invoice compatibility

The CLI now derives both version 1 runtime statements from JSON.
The three setup files and two runtime statements are pinned to the PC-07
hashes in `examples/invoice/statements` for kernel, PostgreSQL and site
compatibility tests. Existing site recipes retain their exact inputs.
`cargo test --locked -j2 -p fastgentic --bin fastgentic -- --test-threads=1`
passed 57 tests with one ignored after allowing local loopback for three
tests. The suite checks byte parity, site recovery and an unrelated stock
schema with bound data, duplicate projections and invalid predicates.
This does not qualify a live PostgreSQL deployment.

### Typed seed migration

The SDK archive and network package use the same Rust seed builder as
the v1 CLI installer. The SDK command accepts a version, entities and
typed rows. It writes a fresh database through a private temporary file.
The installed network reader remains pinned for PC-16. Its named
projection is required because column order can differ. The new table
is strict and requires a non-null key. This creates synthetic samples
only. It never upgrades an existing database in place.

The frozen PR-12 protocol harness uses the original seed under
`examples/embedded-react/release/seed.sql`, as do the historical import and rollback
tests. The harness uses a pinned host and has no dependency on the new
CLI. The inventory check verifies the bytes of all six compatibility
fixtures against PC-07 and the 59 additional caller dispositions.
`cargo test --locked --manifest-path scripts/inventory/Cargo.toml --bin ci-impact`
passed all 12 tests.

### Installation and paired restore

At `818a2ef7`, independent source review verified that all six SQL files
are retained at their original paths for frozen qualification. Moving them
and introducing a new crate had failed the native input check. Sharing
`src/record_seed.rs` between CLI and distribution preserves the qualified
Cargo graph. The unchanged `check-sources` passed. The clean starter command
above reproduced all four application digests in 40.00 s and independently
in 29.61 s. Both runs used current CLI and existing installed tools.

The synthetic invoice restart and transaction test passed in 489.94 s
using the original fixture bytes. The CLI suite passed 59 tests with one
ignored, distribution passed 51 with 11 ignored across all binaries.
The separate seed and recovery checks passed, including duplicate rejection,
orphaned SQLite sidecars, no overwrite, read-only reopen and the PC-16
reader. The installed SDK test uses a minimal archive fixture.

The updated `signed_intake` command above passed in 350.04 s using
`83feaa10ea14b1e00a3811df168f2076ab8655a4fc4254ac7ca1bbe20efe8148`.
The test stopped the kernel at review revision 6, backed up the execution
and business stores, restored the pair to fresh files and reopened the
kernel. The execution record, digest, supplier references, invoices and
outbox matched. A different reviewer completed the original waiting
execution. A duplicate caused no new record or outbox entry. The test
uses a quiescent synthetic profile and never rewinds a live external effect.

### Toy extension

The [setup](../../examples/README.md#use-your-qualified-extension-registry)
built the extension registry in 29.59 s. The local CLI compiled
`a53e52915f3a66685479a9bcc6994d4eb7ef6796ab6da68ec6f107deedcddea6`
and returned `{"text":"Hello Ada"}` at revision 2. Using the roundtrip
test's modified registry instead returned `HELLO ADA` with a different
digest. Both temporary services were stopped.

### Retired browser and retained validator

The review desk and shared inbox have final visual approval. The dedicated
boolean page, its builder and browser driver have been removed. Historical
signed snapshots keep their own assets. The old descriptor remains a
test input for manifest integrity. The signed v1 CLI validator and Explorer
inspection path remain available.

[The independent SDK client](../../sdk/tests/signed-validator.mjs) used a
fresh invoice project and signed infrastructure release built with the
[documented commands](../../examples/README.md#check-invoice-approval-in-the-browser).
A first attempt without the infrastructure build failed before the gateway
started. With the matching release, an invalid bearer received 401.
A false flag failed and a true flag completed at revision 2 on distinct
durable executions. The SDK test replaces the old website check in fresh
review-desk and full demo builds. The existing review-desk browser checks
still run against the signed webchat.

### Combined local review on 24 December

Code revision `04ad2a1b1b0d8108146cee96cf3187b20a2c67f1ec97b4d3401381c191aaf37f`
on `pc/15-small-examples` follows the hosted revision
`f6a0f443e73f16a9b37c1da51d03bfedd0686cc9843ce31227d4b937322e2de4`.
See the [entry table](pc15/entries.md). The standalone boolean browser
was retired in `9e29505a`. There was no change to Cargo dependencies,
the runtime ABI, release keys or native engine pins.

On arm64 macOS 26.1 with Rust 1.97.0 and Node 24.18.0, the CLI tests
passed 59 with the quiet-host benchmark ignored. Distribution passed 51
with 11 ignored across three binaries. The paired restore and record
recovery exercises above ran separately. The 12 impact tests, five SDK
scenario tests, four security boundary tests and the following checks
passed.

```sh
cargo fmt --all --check
cargo clippy --locked -j2 -p fastgentic-distribution -p fastgentic --bins --tests -- -D warnings
cargo test --locked -j2 -p fastgentic-distribution -- --test-threads=1
target/debug/fastgentic-distribution check-sources
node scripts/check-migration-inventory.mjs
node scripts/orchestration/check-constitution.mjs --documentation
node scripts/orchestration/readme.mjs
python3 scripts/pr13/test_security_boundaries.py
bash scripts/pr14/hosted/preflight.sh
```

A local timing comparison alternated 20 fresh `init --example invoice`
runs per mode after one warm-up each, using the same debug CLI, template,
private directories and installed tools. With the original statement
files and no source selector, median / p95 elapsed times were 53.68 /
79.44 ms. With JSON bindings and no source statements they were 52.28 /
71.58 ms. Both modes produced identical runtime statement bytes every
time. These are local process timings on a shared host. They do not
measure live service capacity or include a model request.

Independent review of `04ad2a1b` including `9e29505a` passed for the local
scope. The reviewer repeated the gateway test in a fresh installation
using only three invoice JSON files, the development CLI and installed
0.5.1 tools. The sandbox blocked the first launch. With loopback enabled
the signed validator returned 401 for the wrong credential, then failed
and completed the two respective cases on separate executions at revision 2.
Application SHA-256 was
`13cecac48f39ce1b55ff88faf27800122923ae01be66ca70330bcbc6ff03d887`
and infrastructure SHA-256 was
`82137d6e97e774198fc1b61eed883cb38bbe0513a7ee7a794c95178847bfa314`.
The reviewer inspected the paired rollback test. The author ran it.
The picker was still awaiting verification at this checkpoint.

### Installed React and scenario evidence

At `d726513bd5d6654a19356021095acd1214b3be1efe16725f40b39d73a21cc173`,
a clean temporary directory received the packed 0.1.0 client and React
packages, React and React DOM 19.3.1. The initial offline npm install
lacked React metadata. Installing pinned versions with scripts disabled
succeeded. Only the application and input JSON came from onboarding.
The development CLI built the project and its infrastructure in a private
install layout. The browser used the public SDK gateway, with no intercepted
responses. The unsigned test profile supplied a synthetic principal and
mapped only `onboarding.start` to the signed start route.

| Input | SHA-256 |
| --- | --- |
| Packed client | `2e34958c947c0e66280e78ecacd7a9cd2f9e272e07c29185f6b1e7b0126e55ff` |
| Packed React | `9d67976e79435a87bf864bc10788eb3d31e346897aa47901ba92ece70f2b550f` |
| Embedded browser bundle | `556850690ffbcb6f0b6a7848172aea3447169e39906fd21e8f8f5fd74209d1e0` |
| Onboarding WASM | `18d3f15bd560daa0286ff231f4fa5cdbb69555ff23a45cd99f070cde89d21bfe` |

To reproduce, run `npm pack --ignore-scripts` in each built SDK package
and install both tarballs in a new consumer with the versions above.
Bundle the unchanged embedded React app there with
`esbuild app.jsx --bundle --minify --format=esm --outfile=web/app.js`
and copy its index into web. Use the [gateway fixture](../../sdk/tests/signed-validator.mjs)
with the signed onboarding start route in place of validate, the matching
invoke grant and `--web-assets` pointing at web. In headless Chrome the
wrong bearer returned 401. With the issued local token, selecting
**Record onboarding** before and after **Consent received** made two HTTP
200 calls. A separate read-only inspection of executions.sqlite found
exactly two completed records at revision 2 with the WASM digest above.
The synthetic reference was synthetic-42. The two stages were
`awaiting_consent` and `awaiting_identity_check`. The gateway was stopped.

The [scenario integration log](pr-20/scenario-integration.log) from
`0568cbed` records the shipped invoice and network manifests running
through `node examples/scenarios/check.mjs target/pr-20/scenario-qualification`.
Both used two authenticated calls, four audit records and zero new calls
on recorded replay. The manifests, runner and client scenario module
are unchanged since that commit. This is historical evidence. The separate
five SDK tests on this branch used synthetic unit-test inputs.
