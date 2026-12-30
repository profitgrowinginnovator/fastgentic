# Post-cleanup qualification

Local implementation based on dc0e1afb, Node 24.18.0, Cargo 1.97.0,
Apple Silicon, 28 December 2026. No production, customer or hosted
configuration changed. [Original backlog](completion.md) IDs remain stable.

## S1 · Signed discovery and deployment settings

Passed the local four-package matrix. Extended the existing ignored CLI test
in src/operations/demo/discovery.rs instead of adding the proposed SDK
test. The comparison uses the same authenticated publication on disk and
through the loopback GitHub protocol. It compares the full description,
including schema, discovery scope and components. A newly written template
must exactly match the signed requirements and contain only null secret slots.
A valid unattended settings file passes. An undeclared field must fail with
the expected error. Each validation runs against a nonexistent install root
and must leave it absent. The subsequent real installation, remote copy and
offline cache are independently compared. The application package inputs are
the [four freshly built controls](README.md#installed-synthetic-journeys).

| Installation | Package version | Verified files | Test seconds |
|---|---|---:|---:|
| Network | 0.5.5 | 1,762 | 121.65 |
| Travel | 0.5.5 | 1,765 | 126.13 |
| Manual sale | 0.5.4 | 1,992 | 139.56 |
| Assisted sale | 0.5.9 | 2,030 | 160.06 |

Use a private test directory with the built package and its source descriptor.
For assisted only, set FASTGENTIC_TEST_OBJECTS and FASTGENTIC_TEST_SETTINGS
to the prepared local model objects and private Ollama configuration. Omit
FASTGENTIC_LOCAL_BROWSER for this focused check.

```sh
cargo test --locked --offline -j3 -p fastgentic --bin fastgentic operations::demo::settings
FASTGENTIC_PACKAGE="$PACKAGE" FASTGENTIC_DESCRIPTOR="$PWD/examples/$APP/demo.json" \
  cargo test --locked --offline -j3 -p fastgentic --bin fastgentic prepare_built_portable_package -- --ignored --nocapture
```

The four settings tests passed, including conditional provider inputs.
In a terminal with each disposable installed home and the full installation
pin from [the sample rows](installed.jsonl), the retained 0.5.5 CLI ran
`fastgentic demo prepare "cache:$APP@$PIN" --validate-only` without --yes
or --non-interactive. All four returned valid. Only the assisted case
prompted for inference. Choosing ollama required no hosted credential.
See [shared evidence](../evidence/PR-PC-15.5.md) for the optional hosted
route and the [domain evidence](../evidence/PR-PC-16.md) for published
journeys. Loopback covers transport behavior. It does not establish hosted
availability of a new release. No external inference was requested.

## H1 · Original paths and handoff

[Repair and historical gate cross-check](../evidence/PR-PC-17.md#h1--historical-sale-acceptance-cross-check-28-december-2026).
The inventory and its recovery rehearsal passed. The two retirement
regression tests passed with `node --test scripts/orchestration/retirements.test.mjs`.
This closes the inventory task only. No additional SQL retirement is approved.

## S2, S3 and H8 · SQLite recovery and scope

Extended the existing installed gateway check to use two authenticated
namespaces. The test denies a mismatched migration pin and an operator with
no migration grants. Granting only the first plan leaves its schema committed
at version one and the second schema absent. The gateway creates no invitation
file or token. Restoring the second grant and restarting gives one version-one
entry per namespace, a reader invitation and no operator invitation. Passed
in 72.05 seconds using the existing exact pinned guest
`a8e7f74d599377f00b7a69651d115b0572b0c77991bc18bda2b1fc7381c17189`.
Run the built CLI test binary from the directory containing that historical
fixture with loopback available.

```sh
cargo test --locked --offline -j3 -p fastgentic --bin fastgentic --no-run
"$TEST_BINARY" installed_gateway_withholds_invitations_until_migrations_commit --ignored --nocapture
```

Separately, in the isolated worktree the existing records tests used the
actual webchat SQLite provider
`7864bd61dffbaeab209e9b91b869c5b63ef45f35375df66573ced895e9649cdf`
at their fixture location target/pc155-guests/wasm32-wasip3/release/sqlite-provider.wasm.
Keep the two fixture roots separate. The installed gateway test pins its
own historical digest.

```sh
cargo test --offline --locked -j3 -p fastgentic-compiler --test records_catalog -- --ignored --exact sqlite_migration_recovery case_membership_and_active_uniqueness sqlite_reservation_and_history --nocapture --test-threads=1
```

Three passed in 337.89 seconds. Conflicting partial index creation rolled back,
grant removal denied the retry, dry run preserved old state and replay reached
version three without a second migration. Scoped assignment and reservation
races had one winner. Release allowed a successor. Cross-case reads, revoked
access and stale revisions failed. Reassembly preserved ordered signed history.
The [prior provider results](../evidence/PR-PC-15.5.md) cover PostgreSQL too.
No PostgreSQL run here. These tests do not verify every installed domain
projection, the complete outbox after an interrupted application upgrade or
an old waiting execution through rollback. Keep those checks open.

Formatting, strict Clippy and the CLI suite passed on the test changes.
`cargo fmt --all --check`, `cargo clippy --locked --offline -j3 -p fastgentic --bin fastgentic --tests -- -D warnings`
and `cargo test --locked --offline -j3 -p fastgentic --bin fastgentic`
reported 90 ordinary CLI tests passed, five opt-in cases ignored by default.
The package and gateway cases above ran explicitly.

## S2, S3 and H8 · Independent readback after rejected operations

Follow-up based on f53df4e4. The three SQLite cases above now use sqlite3
3.51.0 in read-only mode to compare logical database dumps before and after
operations that should leave no changes. The dump includes tables, index
definitions, schema history, IDs and the transactional outbox. The tests keep
these bytes in memory without logging the dump. The PostgreSQL cases retain
their existing provider assertions. No new production dependency.

Running the same three explicitly selected records_catalog cases with the
webchat guest passed in 441.98 seconds. The snapshots matched across duplicate
assignment, conflicting assignment, denied reads and writes, revoked case
membership, stale closure, failed partial-index creation and reopen, grant
denial, migration dry run, booking ID collision and confirmation replay.
These comparisons check committed logical state at the boundaries. They
cannot establish the absence of an intermediate external effect.

An additional independent read of the synthetic stores used
`sqlite3 -readonly "$DB" 'SELECT request_id,payload FROM fg8evidence_outbox ORDER BY request_id;'`
for the assignment and the equivalent query against fg5holds_outbox for
reservations. Assignment requests a, b, close and other had one receipt
each. The first active item was closed before its successor was admitted.
The winning confirmation for each reservation had a single receipt
containing both the hold transition from revision one and the new booking.
Neither the colliding request nor the losing expiry emitted a receipt.
`SELECT c_id,c_state,c_revision,c_finalized FROM fg5holds_e_hold ORDER BY c_id;`
returned two booked holds at revision two, both finalized. An earlier
ad hoc query used id instead of c_id and failed before reading rows.
This satisfies the two-model SQLite concurrency check. Keep the sale-specific
audit and installed role checks separate.

## S2 · Pending work on both sides of rollback

Extended concurrent_portable_upgrade_and_pinned_rollback to start distinct
pending sessions on the original and replacement releases. Resume the first
under the new active release. Reject an older signed sequence, then explicitly
select the original cached installation and resume the second session under
that older active release. Check that its completion does not switch the
active pointer. Keep the highest publication sequence at two.

The first Network attempt failed before resuming because the test fixture
allocated new listener ports. The retained workspace authorizes the original
addresses. The production CLI already reclaims the persisted bindings.
The test now saves the service port map in session.json, uses the common
lease directory and requests the original ports on resume. No production
grant, listener, policy, CLI behavior or application definition changed.
A temporary rerun script also failed to set its binary path before any test
started. The corrected invocation used the explicitly built test binary.

Follow [the package race procedure](../evidence/PR-PC-16.md#upgrade-with-pending-browser-decisions)
with a temporary webchat.json pointing the root application at a temporary
decisions.json. Change only that file's application version from 1.0.3 to
1.0.4. Keep the original demo descriptor and launch manifest. Use the
[local candidate and browser](README.md#installed-runtime-sample) and
FASTGENTIC_RETAINED_RUNTIME. Omitting that variable skips the browser proof.

Network passed in 208.32 seconds. Application WASM changed from
`84a7060e1b0d3ce976a1c5bd095d83ad78b5b94b5c58617ddcddb3fdd927bd46`
to `811494b9d081f915d8d3dc9e2a872f87f64b15c4ecbea9dbbba7fe319050b54b`.
Both sessions restored all three execution IDs and original application
digests through completion. Each passed all twelve browser paths, outcome,
revision and receipt checks. The releases used synthetic publisher keys.

Travel passed in 167.20 seconds. Application WASM changed from
`607bd5ca259d84f952f02b5681e11e11d63cef8e9ff7558c8eccbb818b7546c6`
to `476833b5248d35ed124717fcc9e6c67a286a276955c729381a7721db731017e4`.
Each session opened four concurrent waits, preserved execution IDs and
digests through restart, rejected a conflicting stale decision and verified
independent approval and decline. Both passed twelve browser paths and the
four participants' revision and receipt assertions. Across the four starts
there were 16 HTTP 422 presentation-actions responses during manager sign-in.
The fixture still uses a fixed assignment directory. S4 and N3 remain open.

Formatting and both strict Clippy checks passed, including
`cargo clippy --locked --offline -j3 -p fastgentic-compiler --test records_catalog -- -D warnings`.
The CLI suite passed 90 ordinary tests with five opt-in tests ignored
by default. This adds PC-16 pin and outbox evidence. The version-only
upgrade did not exercise a breaking schema change or a real customer
migration. The two house sale policies still require their own pinned
upgrade and rollback proof in H18 and H19.

Independent review of 0918d252 identified that a checkpoint could preserve
an initially incorrect digest. The fixture now compares every execution's
checkpoint against the SHA-256 of the selected installation's authenticated
files/application.wasm at start and resume. The browser separately compares
live waiting and completed executions to that checkpoint. Repeating the same
package races with these assertions passed in 158.40 s for Network and
166.11 s for Travel. All six Network and eight Travel executions matched
their respective original or revised package digests above at both stages.
The 16 Travel sign-in responses persisted. Formatting and strict CLI test
Clippy passed again.

## Travel and Network inbox reads · 28 December 2026

The reviewed local runtime at `4b9dc961` includes the shared inbox change
from `931e7743`. A manager signing in before submissions previously triggered
four failed individual reads per start. The client now requests a bounded
list of offers. Both gateways filter unavailable candidates. The initial
implementation also hid a denied store read. Independent review caught it
and approved the correction after the kernel separated store errors from
candidate filtering. See [ADR 0078](../adr/0078-presentation-offers.md).

The offline release build of fastgentic 0.5.5 for local testing had SHA-256
`80c3e803a79bf9a8675c3a7cfe4f42cfa9afcaa7f41e8294b7cdc7ae4b300414`.
This is a private build. Published binaries were unchanged.
The signed Travel and Network application digests matched the original
packages above. The rebuilt browser client used the shared SDK.

- `cargo test --locked --offline -p fastgentic-kernel --test execution_store denied_store_is_not_an_empty_offer_list`
  passed with the SQLite provider in 85.25 s. Removing invoke:state changed
  the result from missing to denied. PostgreSQL was not rerun here.
- `cargo test --locked --offline -p fastgentic --bin fastgentic` passed
  90 tests with five ignored in 6.38 s. Formatting and strict Clippy for
  the execution store test passed. Gitleaks 8.30.1 found zero issues in
  4,260 files.
- Ran prepare_built_portable_package with --ignored --nocapture,
  FASTGENTIC_LOCAL_BROWSER=1 and FASTGENTIC_TEST_OFFERS=1 against the
  installed private runtime. Travel passed in 158.94 s and Network in
  120.35 s. Each browser run restored 12 paths and logged zero
  sign-in HTTP 422 responses. Travel checked four private offers and
  rejected a stale decision. Network checked three private offers.
  These are functional test durations, outside the performance gate.

S4 and N3 remain open. The synthetic directory still supplies candidate IDs.
Private discovery, concurrent claims and changing eligibility require
separate verification. This run did not qualify the PC-17 sale workflows.

## H2 · Installed sale tab isolation · 29 December 2026

Independent review approved `e32905c0`, including the updated shared browser
test pin for the retired Travel server. No product or UI changes. Used the
private runtime above and these signed application SHA-256 values.

| Mode | Application | Elapsed | Five-tab checks |
| --- | --- | ---: | ---: |
| Manual | `614924615dfda05130bc1dcf44105cc802dcee4c95673f7e327711463f008b8d` | 109.09 s | 1 |
| Assisted | `e38db4e92bb36b84813c5d0a66316da012a25f42abf82c4ed3d3dd8ab1fd82eb` | 133.66 s | 2 |

Run prepare_built_portable_package with --ignored --nocapture,
FASTGENTIC_LOCAL_BROWSER=1, FASTGENTIC_TEST_HANDOFF=1 and
FASTGENTIC_COMPLETE_SALE=0. Assisted preparation initially refused missing
config.inference. Supplying FASTGENTIC_TEST_SETTINGS and FASTGENTIC_TEST_OBJECTS
from the paired local installation resolved it. The migration inventory and
both retirement tests passed.

Each check loaded the five participant pages in one Chromium context.
All 15 spent tickets returned 401 on reuse. After a simulated network outage,
one tab signed out and its old token returned 401. Another tab reloaded to
the invite form without a fragment. A third still signed out successfully.
This tests connectivity recovery and isolation, not offline work submission.
The extended registration journey and performance benchmarks were excluded.
H2 still needs terminal and blocked-opener coverage, redirect refusal and
explicit property identity comparison across restart.

### H2 local proof complete · 29 December 2026

Independent review approved the launcher changes at `9acf5103`. The CLI
now checks the canonical loopback origin before preparing any redirect.
The launcher regression exercises all 16 terminal/output combinations,
no-open, rejected origins, private redirect permissions on Unix and cleanup
after an injected blocked opener. This tests the terminal policy and a
simulated OS refusal. No desktop applications were launched by that test.

The first manual comparison detected a changed CLI digest when a concurrent
Cargo build replaced the test executable. The rerun held the test executable
at SHA-256 `3c18cda18795d18dd0cc4b625fbdd4a1abf52bc4b6e3c40c90754382b4f38568`.
The retained runtime, signed apps and browser flags were as above. Manual
passed in 202.15 s and assisted in 258.25 s. These concurrent runs measure
functional test duration only. Each restarted the gateway, authenticated a
buyer entry before and after restart and verified both buyer and seller
assignments to CASE-01 at 18 Willow Avenue through read-only SQLite joins.
The browser verified five tabs after both restarts and before the assisted
restart. The assignment comparison does not compare screenshots. Assisted
registration was simulated. Extended sale audit remains separate.

The locked offline fastgentic binary suite passed 91 tests with five ignored.
Strict CLI Clippy with tests, Cargo formatting, Prettier for the new probe,
migration inventory and native boundary checks passed. Gitleaks 8.30.1
scanned 4,262 files with zero findings.

## N2 and N7 · Device inventory recovery · 29 December

Independent review approved `6737ec65` for these changes and the H4 test below.
The historical Network and Explorer controls now use the SDK JSON seed.
Explorer copies the pinned query for the delegated Network route. Invoice
validation no longer mounts the device store or receives its read grant.

`cargo test --locked --offline -j3 -p fastgentic-compiler --test records_catalog device_cutover_reopens_and_replays_scoped_records -- --ignored --nocapture`
passed in 132.57 s using the fixture-signed SQLite component
`7864bd61dffbaeab209e9b91b869c5b63ef45f35375df66573ced895e9649cdf`.
After 11 imports the test discarded the kernel, reopened the target and
replayed 33 synthetic devices in reverse order. Every projection matched
the old read. Duplicate imports, changed content, a missing key, a different
tenant and a different principal left the logical target dump unchanged.
The read-only original remained byte-identical. The historical delegated
reader still needs caller cutover.

Using the signed 0.5.5 source-control environment, Node 24.18.0 and WASI
SDK 34, `node examples/network/incident.mjs NEW_PROJECT` returned edge-a,
link_down, optical-link and field-tech. Model
`a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a`
used 125 input and 14 output tokens. The first attempt lacked the MCP SDK.
`npm --prefix examples/travel/mcp ci --offline --no-audit --no-fund` restored
the locked dependencies. After removing a local Rust toolchain override
that lacked the P3 target, `node examples/build.mjs explorer` completed with
vendored SQLite C warnings. Calling prepareInspectionFixture for invoice
and network with execution enabled produced both execution IDs. Only the
network deployment contained the SQL route and directory.

## H4 · Service pickup without participant tabs · 29 December

Run the installed assisted package from H2 with the same settings, model,
retained runtime and object cache. Use the separate ignored test
`installed_service_pickup_without_browser` in the fastgentic binary suite.
The initial probe read the execution store before creation. It now opens
an authenticated buyer entry before inspecting it. The test passed in
137.52 s including the local, loopback and offline installation comparisons.

No browser was started. The SDK used the controller and two submitters.
Four original findings survived a pause and gateway restart. A buyer
submission made while paused produced its finding on resume. A live seller
submission produced the sixth. Each completed service execution matched a
finding receipt for its own actor. Human review rows remained unchanged.
The signed package enrolls specific source digests. This proof does not
extend to arbitrary incoming documents or an unattended end-to-end sale.

The locked CLI, record recovery, Travel policy and scoped flow suites
passed 105 active tests with seven ignored by default. The two opt-in
checks above ran separately. Strict Clippy on the CLI and records catalogue,
formatting, migration inventory and native boundary passed. Gitleaks 8.30.1
found zero issues in 4,264 files. Performance remains parked.

## H4 and S4 · Worker revocation after restart

`cargo test --locked --offline -j3 -p fastgentic-sqlite-provider --features audited-workforce work::tests:: -- --skip browser`
passed 28 tests, with 14 filtered out. Strict Clippy on the provider tests
passed. The added regression exercises both sale and discount policies.
Two enrolled workers observed the same active generation. After a directory
revocation and database reopen the revoked worker could neither observe
nor reserve. The eligible peer reserved once. Its retry returned pending.
This is provider-level revocation evidence. The separate installed service
test above used pause and resume. Neither test proves that the entire
interactive simulation continues after closing the tabs.

## N6 · Reconciled itinerary across a second restart

With the signed 0.5.5 source controls, `node examples/travel/centre/recovery-check.mjs`
passed. The probe restarted at the manager wait, interrupted the synthetic
supplier after commit and waited for the original lease to expire. The
reconciler resolved the unknown effect. The signed itinerary read returned
the original flight FG216, flight-1930, booked and DEMO-CRASHNATIVE.
The ordered history contained exactly case opening, research completion,
manager wait, approval and booking. Reopening the session returned the
same itinerary and completed task with one supplier reservation. This is
the historical centre control. A separate notification receipt and equivalent
recovery on the replacement path remain unproven.

## H8 and S3 · Automated outbox verification · 29 December

On the local branch based on `597013dd`, both signed SQLite tests passed
in 306.92 seconds with guest
`7864bd61dffbaeab209e9b91b869c5b63ef45f35375df66573ced895e9649cdf`.

```sh
cargo test --offline --locked -j2 -p fastgentic-compiler --test records_catalog -- --ignored --exact case_membership_and_active_uniqueness sqlite_reservation_and_history --nocapture --test-threads=1
```

The independent read-only checks now compare every outbox payload after
the races and replays. Each request must have one receipt with the expected
actor, case, schema and ordered changes. The winning assignment closes at
revision one before the successor enters. A successful confirmation must
finalize both the hold and the booking in the same receipt. If expiry wins,
only the hold changes. The assertions allow either winner and reject extra
receipts. This run covers two synthetic records models. Installed sale roles
and the sale-specific audit still require separate evidence.

## PC-16 · Travel approval and interruption recovery · 29 December

Local head `42113a68`, signed CLI 0.5.5, Apple Silicon, Node 24.18.
Travel runtime SHA-256
`6e9c16e89b7bee8b7fff4e4fdc4a33ced559f529578f3ed77f9de65e3fed2667`.
With the prepared Travel assets and pinned embedding model, run
`bash examples/travel/approval/demo.sh test --resume "$SESSION"` with a
private synthetic session directory. Reuse that directory after interruption.

| Case | Final revision | Read-only supplier count | Result |
| --- | ---: | ---: | --- |
| Train within policy | 23 | 1 | Booked |
| Flight approved by manager | 26 | 1 | Booked |
| Flight rejected by manager | 26 | 0 | No booking reference |

The final invocation exited successfully. All five focused tests passed.
The harness checked denied delivery without a change to the pending wait,
duplicate delivery, signed A2A and itinerary results, historical SQL and
the independent supplier database. Separate read-only counts confirmed the
table. Earlier supplier and A2A startup timeouts led to readiness and child
shutdown fixes, independently reviewed at `42113a68`.

This was a recovery run. The train resumed from revision 21 after store
activation failed with 123 MiB free and SQLite quick_check returned ok.
The approval case resumed from revision 15 after a host timeout, before
manager review. The rejection case ran straight through. These results
cover the historical signed Travel workflow. They do not establish a
replacement schema cutover or qualify performance.

## N7 and H9 · Synthetic legacy migration · 29 December

Use only the three synthetic sessions from the signed approval recovery
above. The Rust test pins each SQLite JSON export and maps it to a different
fixture principal before creating the destination. This mapping never
authorizes a customer import. From the repository root with the P3 webchat
SQLite guest available, set `TRAVEL_APPROVAL_FIXTURES` to the absolute
directory containing train, approve and reject.

```sh
cargo test --locked --offline -j3 -p fastgentic-compiler --test records_catalog -- --ignored --exact travel_approval_archive_cutover --nocapture
node scripts/check-portfolio-upgrade.mjs --retain-synthetic
node scripts/check-migration-inventory.mjs
```

The signed provider test passed in 402.74 seconds with guest
`7864bd61dffbaeab209e9b91b869c5b63ef45f35375df66573ced895e9649cdf`.
The provider reopened after one import and again after reverse replay.
Each owner read back the original fields including ordered history.
Changed replays, an unassigned actor and another tenant were rejected.
The three source file hashes stayed unchanged. A separate negative run
changed the research explanation on a scratch copy. The train export pin
rejected it before provider registration.

Read-only SQLite inspection found three finalized records at revision one
with the same DEMO1 key, three receipts and five, five and four history
events for train, approval and rejection respectively. The destination
passed integrity_check. The earlier Network destination still had 33
devices and passed integrity_check.

At `977c16ed` the portfolio check upgraded copies from each of the
three historical detail schemas using the existing SQL migrations.
Every copy started with the same 28 synthetic matters and an outstanding
offer. The new reader preserves the previous detail fields except that
the next step explicitly pauses exchange on the pending revision.
The test checks pagination and role boundaries, revocation, stale decisions,
dual consent and rollback. Voting happens on a disposable branch of the
data. All three retained copies had zero new votes and the same SHA-256
`0fb605e85fbcf232cdd73ac564d8223521034a3d73195ddc7157ade3ec7730ba`.
The regular inventory check runs this exercise without retaining databases.

These are local qualification stores. The Travel archive is immutable.
The portfolio upgrade uses the existing portfolio schema. Neither switches
running applications to replacement records, migrates customer identities
or retires pinned SQL readers. Keep those paths available for rollback.

## N2 · Explorer switched to scoped Network records · 29 December

Independently reviewed local commit `8b4d7193`. The signed Explorer
fixture no longer copies or grants read_node.sql. It uses a JSON flow
and the devices record plan. Setup has a separate signing profile and
the worker can read only the scoped projection. No UI or gateway changes.

The direct comparison with the historical durable route found a mismatch.
A missing device used to end in conflict. The first port waited for
reconciliation because the provider failed inside a journalled dispatch.
[Empty read receipts](../adr/0079-empty-record-reads.md) restored the
terminal conflict. A probe without an execution store denied both lookups,
including the known device, so it was excluded from the parity comparison.
The durable positive control returned edge-a, down and field-tech on both
versions. The worker could read its device directly through the signed
provider. A write attempt was denied and the store stayed byte-identical.

On Apple Silicon with Node 24.18, WASI SDK 34 and Fastgentic 0.5.5, run
these commands in the qualified source environment with fresh output paths.

```sh
node examples/build.mjs explorer
node examples/build.mjs demo-runtime
node examples/explorer/records-check.mjs target/explorer-checked
node examples/explorer/check.mjs target/explorer-final-ui
```

The signed checks passed. The first browser attempt lacked Chromium 1228.
After installing the matching Playwright headless shell in the local
cache, a fresh browser run passed owner, tenant, denial, graph, effect
redaction, download, origin, source switch, search, sign-out and mobile
and desktop checks. The source-built observer component SHA-256 was
`2441b3c0321a20fbb181f5e255ac2c40af1ac25cf8372adb67c155198c2ea610`
and the paired record runtime was
`e4fa39a6d853e38c62b40ae9b787d847618b0821037d6f52524786539b584500`.
The factory export produced 54 templates and 10 signatures. The CLI
materialized a new private workspace and the signed delegated lookup
completed there. No public package was published or tested.

The records library passed 15 tests. SQLite with audited-workforce and
execution-history passed 41 tests, with two unrelated workforce browser
tests ignored. Formatting, strict focused Clippy, inventory, native boundary
and source audit passed. All 166 guest pins matched, including the earlier
worker revocation test. The full distribution check-sources gate still
requires fresh native engine qualification for the Cargo, compiler test,
host and kernel changes predating this migration. Preserve the existing
pins until that qualification runs.

The embedded SDK release still binds the historical topology component
and named query. The incident CLI and historical Python fixture still
install it. Retain the SQL and its parity tests until those callers migrate
and old signed sessions can be restored.

## N2 · Signed Network incident · 29 December

The source incident now shares Explorer's disposable setup profile and
reads the devices projection through a signed topology flow. It no longer
installs the named query. The PR-12 fixture and embedded release remain
pinned to the original interface and database. Keep their restore path.

With CLI 0.5.5 and Node 24.18.0, ran `node examples/build.mjs network`
and `node examples/network/incident.mjs target/scoped-incident-3`.
The application WASM SHA-256 was
`3874b6938f7f0116c881729733943ed58a60af832a9820a5cb05ff38ef96dbdc`.
The first setup assertion assumed ordered scopes. Compare the complete
sorted grant list. In the second project both direct reads worked but
the nested incident stopped with an unknown effect. The two-store
reservation could not admit the third application call. The third
project reserved three stores within the same host budget. Never replay
the uncertain execution as a new incident against live data.

The synthetic edge-a incident completed at revision 5 with eight effect
receipts. The signed SQL provider exposed only the data mount and get
grant. Local inference consumed 125 input and 14 output tokens. The
simulated calendar reported no window. Visitor delivery was denied,
field-tech delivery succeeded and duplicate delivery returned the same
receipt. The shared setup also passed
`node examples/explorer/records-check.mjs target/explorer-shared`,
including delegated lookup and missing-device conflict. Native boundary,
WIT and source audit passed with zero Gitleaks findings.

## N7 · Signed Travel Centre recovery snapshots

Use a fresh private directory for each synthetic recovery probe. With
the signed 0.5.5 source controls and matching SQLite P3 provider, run

```sh
export TRAVEL_CENTRE_SNAPSHOTS="$PWD/target/centre-export-1"
node examples/travel/centre/recovery-check.mjs
cargo test --locked --offline -j3 -p fastgentic-compiler --test records_catalog -- --ignored --exact travel_centre_archive_cutover --nocapture
```

Without the variable the probe still removes its entire session. With it,
only two synthetic business database snapshots survive. The pending copy
was taken after restoring the manager wait at its original revision.
The recovered copy was taken after interrupting the supplier after commit,
reconciling the unknown effects and reopening the completed task. The
signed Centre run verified exactly one flight-1930 booking and five
ordered events. Both SQLite snapshots passed integrity checks.

The archive test pins the two itinerary exports before opening the
destination. Alice and Bob are synthetic owners of independent snapshots
of the same CRASHNATIVE key. The pending copy is read-only historical
evidence. Its manager authority and original execution remain with the
source. Never use these test assignments for a real import. The three
Approval exports passed the shared verifier again in 353.27 seconds.

Centre passed in 183.06 seconds with SQLite provider SHA-256
`7864bd61dffbaeab209e9b91b869c5b63ef45f35375df66573ced895e9649cdf`.
Reopening after the first import, reverse replay, full field readback,
conflicting replay rejection, tenant and actor isolation and exactly two
outbox entries passed. Both source file hashes stayed unchanged. The
archive does not take over active supplier writes or notifications.
Formatting, focused strict Clippy, migration inventory, native boundary
and source audit passed with zero Gitleaks findings.

## PC-16 · Passenger request preservation across upgrade

Travel application 1.0.5 preserves the original flight, preference and
available options on rail hold, flight request and seat release. Release
also preserves the selected option. The record-plan authoring tool rejected
a predicate over 256 bytes. The three final expressions use the existing
bounded grammar. The manager operations retain their existing grants.
The provider test submits five altered payloads per changed operation,
then uses the same request ID and revision for a valid action and replay.
The event count remains unchanged on every denial and replay.

On 29 December, the locked offline SQLite test suite with audited-workforce
and execution-history passed 42 tests with two unrelated tests ignored.
Formatting, strict provider test Clippy, native boundary, inventory, 166
guest source pins and Gitleaks passed. The guest pin change covers a test
file only.

Using the retained local test runtime and browser procedure above,
`prepare_built_portable_package` passed in 186.55 s with the offer checks.
Four passengers, the manager, stale decisions, four tool calls, transaction
receipts, two final bookings and twelve restored paths passed. Local,
loopback and cached installs matched. The earlier fixture application
`607bd5ca259d84f952f02b5681e11e11d63cef8e9ff7558c8eccbb818b7546c6`
and new `e93bc0a44a8895c13a0e9f75f6d72048492eb5978a18fdd9f021e19edcb6210f`
passed `concurrent_portable_upgrade_and_pinned_rollback` in 232.10 s.
Four waiting executions per version preserved their original application
digest on resume. This covers the installed shared record application.
Historical FG216 sessions and named statement stores still need their
original release and bindings.

## N2 · Embedded SDK and direct scoped reads · 29 December

From the repository root with the pinned source controls, Node 24.18.0,
WASI SDK 34 and 0.5.5 library, use a fresh example asset directory
(`target` for the release recipe). Build the SDK packages and onboarding
assets per the public CLI workflow. Run

```sh
node examples/build.mjs embedded
cargo run --locked -p fastgentic-distribution -- sdk-candidate examples/embedded-react/release/bundle.json
cargo run --locked -p fastgentic-distribution -- sdk target/sdk-candidate/bundle.json target/sdk.tar.gz
tar -xzf target/sdk.tar.gz -C target
node sdk/tests/embedded-records.mjs "$CLI" target/fastgentic-sdk
```

Use a CLI built from the current checkout. The original 0.5.5 server
returned HTTP 503 when a separate observer tried to acquire the same
execution directory. The direct host read succeeded after shutdown.
[ADR 0080](../adr/0080-resident-sdk-history.md) records the opt-in
resident read path. Independent review of 9d057e50 identified missing CI
trigger paths. The workflow now covers the builder and SDK server too.

The initial nested flow returned a wait for an absent key. Network and
SDK application 1.2.0 instead use the same get bound to node. The extracted
kit passed direct lookup, terminal absent-key conflict, signed delegation,
replay, stale cancellation denial, streaming through the packed headless
client, restart with pending parent and child, old token denial and cursor
recovery. Its seed contains synthetic scoped records for api and noc.
The setup grants and named statement mount are absent. Archive inspection
passed for SHA-256
`1eb25b44e7cdcf58b7374d509ddf5d1db8a4c3c7c6df32c35f893374b2c90641`.
This local archive was not published. Hosted CI and the frozen mobile
fixtures were not run here.

The 33-device test checked both input names and cross-owner and cross-tenant
denials. Travel's case_id probe returned the same private projection and
rejected both a substituted grant and ambiguous inputs. SQLite passed 42
tests with two ignored. The record library passed 15 tests, SDK server 22
with one ignored, and npm test 93. Formatting, targeted strict Clippy,
archive inspection, 166 guest source pins, inventory, native boundary and
Gitleaks passed. The historical PR-12 consumer still requires read_node.sql.

The source Network incident repeated with application WASM
`69d805b8d4a044335a6215da1c303047a2a740c3a992deb862af5b610c701ffe`.
It completed at revision 5 with seven receipts, the original two-store
reservation, field-tech confirmation, denied visitor delivery and identical
replay. The prior three-store workaround was removed.

### N0 · Standalone Travel · 29 December

Both Rust distribution builders select the standalone signed JSON record
template for fresh projects. Legacy projects retain their original stores.
The PR-13 historical packager still targets its original guests.

On macOS arm64 with Cargo 1.97.0 and nightly-2026-12-05 WASI P3, the
source CLI in a disposable 0.5.5 installation used rebuilt validator, flow,
SOR and SQLite guests. The first signed run exposed an unmatched transition
waiting on unknown-effect. After ADR 0081, running
`python3 scripts/reference-examples/travel/check_case.py <local-cli>`
passed across four service starts. The signed build took 5.823 s. Identical
open and choice replayed, while changed preferences, unknown choices and
replacement choices failed. The first case retained two events, revision 2
and two receipts. A second case took the rail path. This is a local source
qualification, not a newly published executable.

The records library passed 15 tests and SQLite passed 44 with two ignored.
Distribution template packaging, local grant isolation, Clippy with warnings
denied and the migration inventory passed. The unrelated stock intake
uses the same transition operation. The six standalone SQL files remain
needed for historical imports and approval fixtures.

### N4–N5 · Source approval and Centre migration · 29 December

New sessions initialize through a temporary signed setup profile, then
run with seven exact record plan grants. The service has no statement
mount, schema script or migration permission. Existing sessions reopen
their own releases. Historical SQL is still needed by the differential
oracle, archived data readers and frozen compatibility probes.

`node examples/build.mjs travel` used the qualified 0.5.5 compiler and
host, WASI SDK 34 and nightly-2026-12-05 on Apple Silicon. The resulting
SHA-256 values are below.

| Source | Application | Infrastructure |
| --- | --- | --- |
| Approval | e053a4098385c9590fb85b1b99910c64131496224e82ff7252da939f55658783 | e301cd3c888e57a638e8a10042d0f6fa6234f7788f1dafbbc5f8af77da6e2b39 |
| Centre | 1913007e44d46e6bf1fcb816cb7e67f88125749c4c688506f931f219a803e1a2 | 9f13d8281396347a7eb8f661114a6f78c495babe3d178878de4070ff2a6725d3 |

`cargo test --locked --offline -p fastgentic-sqlite-provider --features audited-workforce,execution-history`
passed 46 tests with two ignored. Nineteen historical journeys produced
identical 11-field projections, including exact ordered history, pending
approvals, closures, failed bookings and alternative rail travel. The six
oversized-history variants remain archive and rollback tests. Two SQLite
connections racing opposite decisions produced one changed state, event
and receipt. An unavailable option, stale approval, mismatched supplier
reference or pre-approval booking could not commit.
`node --test examples/travel/approval/itinerary.test.mjs` passed six tests,
including setup separation, route grants and the data-only mount.

### N4–N7 · Signed recovery and approval results at 730307a2

Independent review of 040792f4 and 730307a2 by /root/review reported
no blockers. On 29 December the local signed source checks completed
with the application and infrastructure hashes above. The fixture used
Ollama for policy embeddings and a synthetic loopback MCP supplier.

- `node examples/travel/centre/recovery-check.mjs` restored the manager
  wait, interrupted the host after the supplier commit, waited out the
  execution lease and reconciled the uncertain effect. Exactly one
  flight-1930 booking survived. The signed itinerary after a second
  restart matched the recovered row, reference and five events.
- `cargo test --offline --locked -j2 -p fastgentic-compiler --test records_catalog -- --ignored --exact travel_centre_archive_cutover --nocapture`
  passed in 211.64 seconds. The two independent synthetic exports were
  the previous pending snapshot and a read-only backup of this recovered
  store. Both matched the original pins. The archive provider digest
  remained 7864bd61dffbaeab209e9b91b869c5b63ef45f35375df66573ced895e9649cdf.
  This exercise did not transfer execution authority between stores.
- `bash examples/travel/approval/demo.sh test --resume "$SESSION"`
  passed for three fresh source sessions. Train and approved flight each
  produced five events, five receipts and one booking. Rejection produced
  four events, four receipts, an empty reference and zero bookings.
  All three signed itineraries were checked after reopening. Independent
  read-only exports matched the original train, approve and reject SHA-256
  values in records_catalog.rs. SQLite integrity checks returned ok.
  The unchanged three-case archive write rehearsal was not repeated.
- Formatting, strict targeted Clippy, the migration inventory, native
  dependency checks and source audit passed. Gitleaks reported zero
  findings. No production data, release or hosted service changed.

The 21 retained SQL paths support the PR-12, PR-13 and PR-15 fixtures,
differential testing, historical exports and pinned rollback. New Rust
distribution and source journeys do not load these statements. Retain
real historical sessions in place until reviewed ownership and rollback
evidence exists. These runs do not prove integrated connector operation,
private directory discovery or notification parity in the installed demos.
