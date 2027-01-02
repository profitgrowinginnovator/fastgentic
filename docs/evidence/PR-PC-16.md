# PC-16 qualification of network operations and travel

## Local acceptance

**Closed · 30 December 2026.** The owner accepted current Network and Travel
performance following [v0.5.6 promotion](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/52753580235).
This completes the reviewed local synthetic scope. The decision adds no new
measurements and leaves PC-17 performance unchanged.

[Travel public verification](https://github.com/profitgrowinginnovator/fastgentic/pull/131)
still needs a successful hosted rerun. The isolated browser verifier lacked
the workspace file. Local acceptance does not certify this delivery or
authorize real customer migration or supplier access. X1 and X2 remain
open before production use. Retain the recovery paths in the caller ledger.

## Qualification history

**Local qualification · 29 December 2026.** See [signed packages](#scoped-discovery-and-simultaneous-delivery--29-december-2026), [authorization](#local-authorization-and-recovery-qualification--29-december-2026) and [retained callers](#pc-16-caller-disposition).

**Original scope · 23 December 2026.** The owner approved the
[desktop and mobile designs](../prototypes/pc16/README.md), implementation,
and an independent read-only review. The scope includes the 21 SQL files
and their callers transferred on 22 December. Acceptance still depends on
the [brief](../../prs/done/PC-16-network-travel.md) and its prerequisites.

## What works locally

See the [inbox qualification](../cleanup/qualification.md#travel-and-network-inbox-reads--28-december-2026) for the later manager sign-in fix and its limits.

The [browser gallery](../demos/network-travel.md) shows the real shared webchat.
Commit `46f1c7f` added the two JSON workspaces and interactive demo setup.
Commit `47cace6` integrated the installed-CLI packaging work.
The signed record changes are at
`bd192e8decedeeebe5a98dc707d6467a89064caaf109ed9b4382c7f45bf977a0`.
The CLI under test was built locally from this branch. The stable 0.5.2
preview was built from a different tree and lacks the startup migration
support. Publication of the new examples requires a compatible released CLI.

The signed primary flows write actor-scoped records for the Leeds optical
incident and FG101 journey. The other queue items use durable flow history.
The same webchat bundle runs both applications. The operator migrates a
separate records database before the browser gets its invitations. The
[transition decision](../adr/0069-guarded-record-transitions.md) explains
the grant, previous-state check, revision, receipt and recovery boundaries.

## Reproduce the local checks

Used Rust 1.97.0, Node 24.18.0, Playwright 1.61.0 and Chrome 159 on Apple
Silicon. The signed test needs the repository's P3 provider build. The
browser tests need a private installed CLI with matching compiler and host,
the distribution helper, a fresh package directory and a local Chromium.
These are contributor checks. Consumer instructions are in the README.

```sh
cargo fmt --all --check
cargo clippy --locked --offline -p fastgentic-records -p fastgentic-sqlite-provider -p fastgentic-compiler -p fastgentic --all-targets -- -D warnings
cargo test --offline --locked -p fastgentic --bin fastgentic operations::
cargo test --offline --locked -p fastgentic-sqlite-provider -p fastgentic-records
cargo test --offline --locked -p fastgentic-compiler --test records_catalog guarded_webchat_transitions -- --ignored --nocapture
node scripts/check-migration-inventory.mjs
node --test scripts/orchestration/*.test.mjs
(cd sdk && npm test)
python3 scripts/check-native-boundary.py
python3 scripts/audit-source.py
for id in network travel
do
  FASTGENTIC_ONLY_DEMO="$id" node scripts/demos/webchat.mjs "$work/build-$id" "$work/packages/$id" "$cli" "examples/$id/demo.json"
  target/debug/fastgentic-distribution qualify-demos "$work/packages" --demo "$id" --cli "$cli"
done
```

- Formatting, targeted Clippy and native boundary checks passed. The CLI
  passed 58 tests. The unrelated signed watch timing test requires a quiet
  machine and its own fixtures and was skipped. The records and SQLite
  suites passed 14 tests, including plan argument matching and isolation.
  The distribution suite passed 48 tests and skipped eight opt-in integration
  tests for native installs, signing and publication. The SDK passed 84 tests and the orchestration suite passed eight.
  All six catalogue manifests passed schema validation. Gitleaks 8.30.1
  reported zero findings in the source scan.
- The ignored P3 test was explicitly run and passed in 255.16 seconds.
  It tested both plans across fresh hosts with the same databases,
  including replay and stale writes. The SQLite provider SHA-256 was
  `bb0a14099292268c67f640c50b916cb4d072bb66bfaa57995c3f3b63ef656985`.
  This is a provider restart test. Full process recovery is a separate gate.
- Initial failures exposed a misread provider receipt, more than eight
  continuation steps before a decision, and a mismatched record argument.
  The corrected flow binds the initial fields together and passes the
  selected value under the plan's declared name. The uncertain write was
  left for inspection. Fresh isolated sessions were used for qualification.

## Qualification after independent review

The independent Codex reviewer flagged incompatible installed clients,
a missing manager handoff, incomplete historical cutover and inability to
recover a missing model key. PC-16 remains open. The CLI now validates a
local manifest without network access. Both migrated manifests explicitly
require record migrations. Only deliveries with requirements or guided
setup need that preflight. The verified 0.5.2 executable rejected all
three probes and the new CLI validated all six manifests. Recovery tests
exercised a corrupt pointer, missing configuration, failed replacement,
two isolated generations and the switch to local. No provider was billed.

The revised browser run opened three authenticated tabs per demo and
started the primary decisions concurrently. After stopping and restarting
the webchat service against its private store, the test compared the three
execution IDs, actors and application digests and checked them again on
completion. This was a controlled service restart, with the session factory
retained. The browser assertions passed for 12 network and nine travel
paths including sign-out and sign-in. A read-only SQLite observer checked
each actor's final status, reference, revision, finalization and receipt
count. Each participant has an independent copy of a fixture.

| Demo | First participant | Second participant | Third participant |
| --- | --- | --- | --- |
| Network | Escalated on edge-a, revision 2 | Recovered on edge-b, revision 4 | Rolled back to edge-a, revision 4 |
| Travel | Manager required, no ticket, revision 2 | Booked DEMO-FG101, revision 3 | Seat released, no reference, revision 3 |

Axe 4.10.3 found no WCAG 2.0/2.1 A or AA violations in the 24 captured
states. The PNG files matched the checked-in desktop and mobile baselines
byte for byte in both themes. The signed webchat package inputs had the
following SHA-256 values.

| Input | SHA-256 |
| --- | --- |
| Both app.js files | `4fb47cde3da3f51e91caecb6429205a4a0bbcd16e034fe18a1204a67b2b05406` |
| Both infrastructure components | `bab5b3bd4895eebb13a0204a7030f2552f8f83087897c8fd2a93911142b635cc` |
| Network decisions | `a83c1dd91e7bcdf662d077da291bcad3022de0b7c8dc6be5fb455f9ad07a40aa` |
| Travel decisions | `283ec4fb520764b374f67e594420d4994eab37e232c631855ca5847cd6768386` |

The initial restart trials passed the browser assertions above, then hit
the 900-second browser deadline during shutdown. Later runs closed the
handoff context explicitly. The qualification client now uses one browser
per phase with separate contexts. A run counts only after the Rust
orchestrator sees a successful exit.

## Independent local fare review

On 23 December the owner approved the [manager design](../prototypes/pc16/approvals/README.md)
and connecting it to passenger decisions. The implementation at
`e105d781cb1a524d8666dead43df6083080abafbc77c650a83d0d697c07844d7`
adds a local queue of signed offers. Four travellers each own a private
copy of FG101. Only Jordan Blake receives `deliver:review_fare`. The
manager submits a revision-bound event. A traveller resumes their own
execution to apply the result. All booking references are simulated.

The first full Travel run confirmed both outcomes after a fresh sign-in.
The next run also kept the approving traveller signed in and attempted
an opposite decision from an already open second manager tab. The gateway
returned HTTP 422 for the stale reference. The provider recorded exactly
one receipt per committed revision.

| Passenger | Outcome | Final revision | Simulated reference |
| --- | --- | ---: | --- |
| Alex Morgan | Flight approved and booked | 4 | DEMO-FG101 |
| Mina Lee | Train booked | 3 | DEMO-FG101 |
| Omar Diaz | Train seat released | 3 | None |
| Zoe Chen | Flight exception declined | 3 | None |

The independent reviewer found that a generic failed wait could be
mislabelled as an approval request, and that a pair of swapped execution
IDs could show an incorrect owner. Revision
`3100eabe483f852d4886a74a55d37e6e3753a5fefe671aa496f49c24659393b6`
requires an exact subscription without failure and compares all four
configured execution IDs to the observed owners at the restart boundary.
The shared directory is limited to public synthetic fixture metadata.
Dynamic, private queue discovery is still required. A missing or denied
offer never gives the manager authority to read another person's output.

The follow-up review identified stale progress after an unknown effect.
Revision `dd2d3cb347d508915fa27b5e19af39a5972a2a2d8ead06b82d26bfd82ccff580`
replaces the obsolete label and retains the new cursor to reject delayed
snapshots. A strict type check caught an optional progress value. The
corrected guard requires a matching progress revision before display.

The targeted records and SQLite tests passed 15 checks. The SDK passed
86 tests, including an unrelated invoice binding, malformed directories,
unknown effects and delayed snapshots. Strict TypeScript checking of the workspace, Rust
formatting and Clippy passed. The two prepared packages contain identical
webchat JavaScript. SHA-256 values for this revision follow.

| Input | SHA-256 |
| --- | --- |
| Both app.js files | `11604676e84f55ebed56f5c0ac537cb0f35841fae2f9868229a4a32c6e9f6600` |
| Network decisions | `a83c1dd91e7bcdf662d077da291bcad3022de0b7c8dc6be5fb455f9ad07a40aa` |
| Travel decisions | `36a65b1fbf0ad2e7df742d4d60cdddf074c03c78809ba6096be00a95f4f53771` |

At `dd2d3cb` the reviewer verified the stale progress correction and
accepted retaining the local fixture subject to browser checks. On the
same implementation the browser verified 12 decisions for each app,
including the second manager tab, both handoff outcomes, restored
execution owners and application digests, final rows and receipt counts.
All 12 Network and 20 Travel PNGs matched byte for byte. Axe reported
no violations of the tested WCAG 2.0 and 2.1 A and AA rules. These are
automated results. Human review of the integrated screens remains open.
Both final Rust orchestrators exited zero with `passed: true`. The
qualification logs span 7 minutes 18 seconds for Network and 12 minutes
21 seconds for Travel, including cold start, restart, decisions and
browser shutdown. These are local qualification times, not user latency.

The local documentation check passed for 449 documents after providing
the GitHub output and summary paths. Eight orchestration tests, migration
inventory, native boundaries and WIT consistency passed. Gitleaks 8.30.1
reported no findings across 4,062 files. On this Mac, detached Chrome
reporter and updater processes inherited the Playwright test streams.
They could delay browser shutdown even after the last assertion. During
diagnosis two isolated reporter processes were stopped after verifying
their socket ownership. No updater was stopped. Use Playwright's bundled
Chromium for routine CI. The local screenshot baseline used Chrome 159.

The isolated MCP supplier reference test passed research, role restrictions,
booking, restart, replay, conflict and independent SQLite inspection.
The first offline install was missing a locked dependency. The rerun used
a disposable copy of the supplier, retained its lockfile and disabled
install scripts. Integration with the webchat booking effect remains open.

```sh
(cd sdk && node_modules/.bin/tsc --noEmit --strict --skipLibCheck --module ESNext --moduleResolution Bundler --target ES2022 --jsx react-jsx embed/workspace.tsx)
mkdir -p "$work/supplier"
cp examples/travel/mcp/*.mjs examples/travel/mcp/package*.json "$work/supplier/"
(cd "$work/supplier" && npm ci --prefer-offline --ignore-scripts --no-audit --no-fund && npm test)
```

## 0.5.3 candidate and separate example checks

The two drafts separate [runtime support](https://github.com/profitgrowinginnovator/fastgentic/pull/100)
from the [example queues](https://github.com/profitgrowinginnovator/fastgentic/pull/101).
The stable 0.5.2 installation cannot load the new startup migrations.
Neither draft publishes a demo. The new Travel and Network configurations
need a released runtime and independently signed snapshots before the
README commands will launch them.

On 23 December, the local ARM64 candidate had SHA-256
`cc70f58ec74b195b7398eb79eedd9ea90276346840acca5e9d4b62db36e5bff9`.
The initial private installation omitted the notices directory. After
restoring the notices, the installed CLI and existing local engine tools
qualified both signed workspaces. The webchat SHA-256 in both packages was
`11604676e84f55ebed56f5c0ac537cb0f35841fae2f9868229a4a32c6e9f6600`.
This does not qualify the release engines or the published installer.

| Local signed exercise | Paths restored | Elapsed including startup and shutdown |
| --- | ---: | ---: |
| Network | 12 | 5 min 23 s |
| Travel with independent manager | 12 | 5 min 21 s |

Chrome for Testing headless shell produced all 32 captures at the expected
dimensions. They differ from the full Chrome baselines. At most 0.053%
of pixels per capture changed by more than 25 levels in any RGB channel.
This comparison describes the differences only. The checked-in full Chrome
baselines remain unchanged and final human review is pending.

Both read-only Linux jobs passed at `0aa2929`. Independent review found
that a preflight-only edit could dispatch every example and that missing
manager decisions, extra SQL permissions and missing startup migrations
could pass. Regression tests now cover these cases. All 14 Rust selector
tests and 10 Node orchestration tests passed locally. Editing only the
preflight selects both PR checks and zero publication jobs.

## Migration evidence and limits

The [file ledger](pc16/legacy.tsv) accounts for every network and travel
SQL file. The [historical packaging changes](pc16/packaging.json) predate the
[current compatibility and packaging inventory](pc15/migration.json), which
now verifies both files. The network test exports the single seeded device
to a read-only snapshot, imports it, reopens the destination and replays
the import. An altered engineer and reads under a different actor or tenant
are rejected. The projection, single outbox event and original lookup are
verified before retiring the temporary test databases.

The Travel provider test rehearses a read-only SQLite snapshot of each synthetic
passenger schema, explicit owner mapping, repeated import into an immutable
archive, reference and ordered history comparison, conflict rejection and
return to the original store. Eleven synthetic histories cover both schema
variants, including rail, manager-approved flights, rejection and booking
failure. The centre variant also covers closing with no offers and switching
to rail after rejection or a failed booking. The test reopens the imported
SQLite database before replay, denies reads by a different tenant or actor,
rejects a conflicting reference and compares the full row and event order
again. The records and SQLite suites passed 16 tests, and strict Clippy
passed for both packages. These are historical data checks. They do not
exercise a live supplier or resume an in-flight legacy execution. Archive
fields are bounded to 512 UTF-8 bytes. Larger histories require a lossless
representation and full operator migration rehearsal before retirement.

The PC-16 owners retain the historical SQL, workers and launchers until
each profile has parity, rollback evidence and independent review. Open
items include event ingestion and deduplication, retrieval and real model
evaluation, dynamic private assignment discovery, supplier outage
recovery, policy and connector parity, and recovery of pinned sessions.
No live routing, actual purchase, paid inference, production migration or
example publication was performed. No full-workspace or PostgreSQL parity,
representative latency distribution or assistive technology result is claimed.
The PC-15 dependency remains open. No dependent milestone is unlocked.

## Integration with the 0.5.3 preview on 25 December 2026

Partial qualification. Local integration commit `2e41a037` combines
`e5a9781e` and the approved PC-16 work at `73d66ca1`. Both demo descriptors
now target version 2 with independent demo version 0.5.4. The CLI remains
0.5.3. The compiler embeds each launch plan and migration history in the
declared root WASM. The runtime serialization test covers the catalogue.

Initial preparation succeeded but both websites failed to initialize.
The shared builder had omitted the SQL release and the private records
directory. Commit `25380545` restored them with separate migration grants.
Independent review also caught an outdated catalogue size, a missing browser
helper and an obsolete operator credential path. The corrected smoke test
compares the complete role sets and rejects shared credentials. The isolated
browser installation also needs axe-core. No public smoke run or production
signature is claimed.

On Apple Silicon macOS with Rust 1.97.0, nightly 2026-12-05, WASI SDK 34,
Node 24.18.0 and Playwright 1.61.0, used the signed CLI and compiler from the
0.5.3 preview, an isolated runtime pin manifest, Chromium build 1255 and
the contributor commands above. Rebuilt the optimized guest components
with `node examples/build.mjs webchat-providers` after the stock catalogue
failed sandbox lowering. Selected each example with FASTGENTIC_ONLY_DEMO.
For each fresh package, ran the following additional tests with
FASTGENTIC_PACKAGE and FASTGENTIC_PUBLIC_PACKAGE pointing to its directory
and FASTGENTIC_DESCRIPTOR pointing to the matching demo.json.

```sh
cargo test --offline --locked -p fastgentic --bin fastgentic prepare_built_portable_package -- --ignored --nocapture
cargo test --offline --locked -p fastgentic-distribution actual_prepared_package_passes_streaming_public_inspection -- --ignored
```

| Demo | Application WASM SHA-256 | Test-signed local preparation | Public byte inspection |
| --- | --- | --- | --- |
| Network | `72a80e62db8a4411a261fbc3396d530a0bc11d6382df9ff3edf522adbbed6ed0` | 1,749 files in 27.70 s | 1.33 s |
| Travel | `de8a2bd40acdeb685771d0744787ba0b2f0ad3e64bcd207fb23e3f4bb0dca3c9` | 1,751 files in 28.00 s | 1.58 s |

Both installed browser journeys passed. Network opened three concurrent
operator decisions. Travel opened four passenger decisions and a separate
manager queue. Unavailable assignments returned 422 during initial manager
sign-in. The later independent approval, rejection and stale-tab checks
passed. Both journeys restored execution IDs and application digests after
website restart and verified record revisions and transaction receipts.
The signed SQLite guard test passed in 191.16 s with provider SHA-256
`7864bd61dffbaeab209e9b91b869c5b63ef45f35375df66573ced895e9649cdf`.

The axe WCAG 2.0/2.1 A and AA scans passed at 1440×960 and 390×844 in light
and dark. All 20 Travel PNGs and eight Network PNGs matched the gallery
byte for byte. Four desktop Network captures (home and review, both themes)
differed by 38 pixels each in the rows-per-page arrow. Baselines were
preserved for human review. No physical device or screen reader was tested.

The CLI demo filter passed 39 tests with three opt-in skips after permitting
loopback. The SDK passed 87 tests, inventory 21 and orchestration 10.
Records and SQLite passed 24 after correcting a fixture which still read
migrations from the old profile. Distribution passed 54 unit tests with
nine ignored and two additional ignored integration tests. The two package
inspection runs above exercised one ignored test. Formatting, targeted
strict Clippy, source pin validation, migration inventory, native boundary
and Gitleaks checks passed. The native check required the pinned P3_DEV_ROOT.

The earlier domain, production and historical recovery limitations still
apply. All 21 SQL files remain in the migration inventory. The current
browser runs use synthetic providers. They do not establish real inference,
live supplier behavior, application-only publication on main, PostgreSQL
parity or owner acceptance.

## Signed ingress and transaction recovery on 2026-12-25

Tested on Apple Silicon with base `8a23c10c`, including main `7ad5b891`,
and the local 0.5.4 candidate. Point the package root at directories
named network and travel containing the freshly built portable files.

```sh
cargo test --locked --offline -p fastgentic-sqlite-provider -p fastgentic-records
FASTGENTIC_TEST_CLI="$cli" FASTGENTIC_WORKSPACE_PACKAGES="$packages" \
  cargo test --locked --offline -p fastgentic-events --test workspace_events -- --ignored --nocapture
```

All 25 provider and record tests passed, including conflicting and
cross-tenant event replay after reopening SQLite and an interrupted
booking transaction followed by a successful retry. The signed event
test passed in 303.38 seconds including factory startup and host load.
From the first worker step through the wait, journal reopen, replay and
database check, Network took 575 ms and Travel took 400 ms in this run. Application SHA-256 values were
`72a80e62db8a4411a261fbc3396d530a0bc11d6382df9ff3edf522adbbed6ed0`
and `de8a2bd40acdeb685771d0744787ba0b2f0ad3e64bcd207fb23e3f4bb0dca3c9`
respectively.

Each signed subscription rejected forged or foreign input, filtered an
unconfirmed event and admitted one valid case. Reopening the journal
before transfer and again at the wait preserved deduplication. Changed
content under the same ID conflicted. The execution database contained
one pending decision on the expected route. Test keys and synthetic webhook payloads exercise the journal and
resident host directly. The first run reused Alex’s actor. The final run used a separate
case_ingress actor with the route’s declared permissions, invocation
of that route and one subscription. The host denied consumption by
Alex, a foreign tenant and the service requesting another subscription.
The persisted execution belonged to case_ingress in both examples.
Live ingress and decisions on these specific
events through the browser remain unverified.

### Upgrade with pending browser decisions

Use two portable builds per example. For the second build, change only
the version of decisions.json from 1.0.0 to 1.0.1 in a temporary source
copy. Use a local Chrome executable with the SDK browser dependencies.

```sh
FASTGENTIC_PACKAGE="$files" FASTGENTIC_NEXT_PACKAGE="$revised" \
  FASTGENTIC_DESCRIPTOR="examples/$demo/demo.json" CHROMIUM_PATH="$chrome" \
  FASTGENTIC_RETAINED_RUNTIME="$cli" cargo test --locked --offline -p fastgentic \
  --bin fastgentic concurrent_portable_upgrade_and_pinned_rollback -- --ignored --nocapture
```

The fixture signs two publication sequences. Three Network operators
and four Travel passengers opened pending decisions before two competing
prepares selected the next version. The original sessions reconnected
with the same execution IDs and signed digests. Record revisions and
receipts matched. Travel separately verified manager approval, rejection
and denial of a conflicting stale tab. Each manager sign-in logged four
HTTP 422 responses for unavailable assignments. Private assignment
discovery still needs work. The browser scanned desktop and mobile in
both themes. No gallery baselines changed.

The second application SHA-256 values were
`ed77510fd774ae2f3febe427742a6ff97325eb5710dd318652a5598cc9e0df3b`
for Network and
`a1e0a3ed27c65bff780cebbf8cecac800eac9f299ef83a6bb30391aac9ecba9f`
for Travel. This checks compatible version changes using a local
candidate runtime. It does not migrate a historical schema or demonstrate
live supplier recovery.

Both tests rejected an older signed publication, restored an explicitly
pinned cache without lowering the sequence and resolved the newer
session against its own digest. Network passed in 160.19 seconds and
Travel in 178.45 seconds. An earlier Network run timed out inspecting
WASM during concurrent compilation. The retry kept the original deadline.

### Local model calibration and signed evidence retrieval

On 25 December 2026 the Apple Silicon checkout at `74b3f711` used the
[stored inputs and reports](pc16/calibration) with the repository's
Rig evaluator. Gemma's local manifest matched SHA-256
`a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a`.
Each example has one accurate answer, one premature completion claim
and one incorrect calculation. These are developer-labelled synthetic
answers. In two trials per answer the local judge agreed with all 12
labels at threshold 0.8. Network used 1,872 tokens in 26.08 seconds.
Travel used 1,626 tokens in 18.69 seconds. No paid endpoint was used.

With the pinned model already available on local Ollama, set `out` to
a fresh directory and use the WASI SDK 34 environment from examples/build.mjs.

```sh
cargo +nightly-2026-12-05 build --locked --offline --manifest-path scripts/evaluation/Cargo.toml --target-dir target/eval11
for demo in network travel; do
  target/eval11/debug/fastgentic-evaluation calibrate "docs/evidence/pc16/calibration/$demo.json" "$out/$demo"
done
export CARGO_TARGET_WASM32_WASIP3_LINKER="$WASI_SDK_PATH/bin/wasm32-wasip3-clang"
export CC_wasm32_wasip3="$CARGO_TARGET_WASM32_WASIP3_LINKER" AR_wasm32_wasip3="$WASI_SDK_PATH/bin/llvm-ar"
RUSTFLAGS=-Clink-self-contained=n cargo +nightly-2026-12-05 build --offline --locked --target wasm32-wasip3 --release -p fastgentic-policy-index-provider --bin fastgentic-policy-index-provider
FASTGENTIC_POLICY_GUEST="$PWD/target/wasm32-wasip3/release/fastgentic-policy-index-provider.wasm" \
  cargo test --locked --offline -p fastgentic-provider-contracts --test signed_model workspace_citations -- --ignored --nocapture
```

The default linker failed and the first test lacked a guest. With the
SDK linker the test passed in 45.58 seconds using a fixture-signed P3
provider with SHA-256
`61aaedab26cf13c5723be57c89b7ce00de95b1857f1e41854710f9f157c0717c`.
The test binds each stored report to its input digest and verifies the
exact citation text, version and source digest. The read-only snapshot
rejected missing content, substitution of the other scenario, version
mismatch, unauthorized actors, absent document grants and tenant mismatch.
These checks cover exact lookup and judge calibration separately. They
leave live retrieval and generated advice inside the signed journeys open.

### Owner visual acceptance on 25 December 2026

The owner accepted the [Network and Travel gallery at 7eafb5f0](https://github.com/profitgrowinginnovator/fastgentic/blob/7eafb5f02d12cc6c34e28d8163ca213d472b91e8bfde9f17eaecb529fa6afd47/docs/demos/network-travel.md)
for desktop and mobile, light and dark. The review included the four
Network desktop captures with 38 differing pixels in the page-size
arrow. Baselines remain unchanged. Acceptance covers the current screens
only. Delivery, service parity and migration gates remain separate.

### Historical profile controls with the 0.5.4 candidate

On 25 December 2026, the local candidate on Apple Silicon had SHA-256
`532a5b700f566526c75533af1ece81e70aa920af26de71ccdd505ae2715ae735`.
Use its bin directory first on PATH and the matched qualified tool
directory, WASI SDK 34 and Node 24.18.0. Use a fresh example assets
directory. Both tests need the same loopback ports, so run serially.

```sh
npm --prefix examples/travel/mcp ci --ignore-scripts --no-audit --no-fund
npm --prefix examples/travel/mcp test
node examples/models.mjs both
node examples/build.mjs network
node examples/build.mjs travel
node examples/network/incident.mjs "$new_project"
node examples/travel/centre/recovery-check.mjs
```

The Network definition compiled to
`a95cd86e345f38b6212561bc153b346715188fb560b6dd92e9c3ef529e4eb08c`.
The first run expected the legacy denial message. The current host
redacts unavailable assignments. The corrected check required exit 1
and the exact redacted error, then delivered as the field engineer at
the original revision and replayed the same receipt. In 67.75 seconds
the signed incident joined the edge-a device lookup, retrieved optical-link,
checked the simulated calendar and reported a down link confirmed by
field-tech. Local Gemma consumed 125 input and 14 output tokens.

The Travel centre definition compiled to
`d7f035c40ee18d9937db13911ef7100f1c7e1a18e3d17bac20dcde05504ef551`.
The MCP test covered role restrictions, research, booking, restart,
replay, conflict and independent database inspection. An initial crash
rehearsal used 0.5.2 on PATH with the candidate host. The first explicit
0.5.4 run failed during the A2A loopback connection with EINVAL. In a
fresh session the 0.5.4 run passed in 596.73 seconds including lease
expiry. The manager wait survived restart. After a simulated supplier
commit and worker termination, reconciliation verified the pending
effects against supplier evidence and completed with one reservation.

Both controls used the pinned MiniLM model and synthetic business data.
They establish historical behavior for comparison. The portable webchat
does not yet perform the same model, connector or reconciliation calls.
Retain the legacy paths until equivalent coverage passes.

### Network inventory replay · 26 December 2026

Run `cargo test --locked -p fastgentic-sqlite-provider --features workforce --bin sqlite-provider device_projection_matches_the_existing_lookup`.
The test adds 32 synthetic devices to the historical seed, discovers all
keys from a read-only snapshot and compares the original lookup with the
shared records projection. It closes the destination after 11 commits,
replays all 33 rows in reverse order, reopens and checks each projection.
Changed retries conflict. A different tenant or owner cannot read the row.
Exactly 33 outbox events remain. The original lookup still returns every
row and the source snapshot is byte-identical. This exercises the local
SQLite transaction adapter with explicit test ownership. It does not prove
a live inventory connector, historical ownership inference or production
cutover. Retain the five caller paths in the ledger.

### Published browser journeys on 26 December 2026

Network and Travel at 6fc6b16e passed the installed browser journeys, including reconnect, transaction receipts and scoped revisions for three operators and four travellers. Travel verified independent approval and refusal and rejected a conflicting stale decision. The first Network harness stopped before testing because the local SDK directory lacked axe-core. The retry used the locally installed pinned 4.10.3 and a fresh session. These are simulated operations.

Use stable Fastgentic 0.5.4 and Chromium 1255. Prepare the descriptor
at the pinned GitHub commit, run with `--no-open` and supply the private
session directory to `scripts/demos/webchat-browser.mjs` with
`FASTGENTIC_BROWSER_DEMO` set to the corresponding ID. The browser
fixture expects a private copy of website.launch.json as website-launch.json.
The local installation digests were

- Network `6cdffb0a7285565ef9e215699d6fa63e4e6019aba56f6d4beb262f4d892e5df0`
- Travel `a4b547680724bf3fd1e55d5553871417fd6c6dcc771ce0598875171aeb3877c5`

The [runtime and upgrade comparison](PR-PC-15.5.md#installed-gateway-comparison-on-26-december-2026)
covers all four installed examples. Live connectors and legacy cutover
remain open.

### Independent publication and migration checks

The [Network](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51811383400)
and [Travel](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51811391450)
jobs each passed at `6fc6b16e`. The shared SDK change selected both.
At `c06f46d2` the following test confirmed that changing only the Network
decision definition selects Network, changing only the Travel descriptor
selects Travel and the combination selects both.

```sh
cargo test --offline --locked --manifest-path scripts/inventory/Cargo.toml --bin ci-impact example_selection
```

The [comparison manifest](pc15-5/install-comparison.json) records matching
webchat and CLI digests. Read-only inspection of each completed session's
records database in all three installation modes found exactly one schema
row, version 1. For each application, serialize its webchat.json migration
history entry as the typed Schema in components/capabilities/records/src/catalog.rs
including entity defaults and sorted fields. SHA-256 matched the stored
digest in all six cases.

| Schema table | Digest |
| --- | --- |
| fg9incidents_schema | `d95091561941ea52fc7b4bdc0a0c548e8c03f1df38a7a806f32f0826d17ba02d` |
| fg8journeys_schema | `6657ccb97b8c86f204cd7eedfa6c5c5d7ea9d8294c1a6b33135c384a71642d76` |

This covers signed startup migrations on the installed runtime. Historical
ownership and live supplier cutover require separate qualification.

### Archive request boundary on 26 December 2026

Run the provider suite with the existing workforce feature.

```sh
cargo test --locked -p fastgentic-sqlite-provider --features workforce --bin sqlite-provider
```

The historical passenger test retains the eleven original cases and repeats
both rail variants with 33 extra synthetic events, including multibyte
text. A first attempt at 4,096 bytes failed. The generic text type accepts
that size, but `Request::authorize` in the records catalogue enforces a
stricter 512-byte maximum on each string argument. Both historical schemas
rejected a 513-byte history with zero SQLite changes and zero outbox events.
The same request ID then imported the exact 512-byte history. Reopening
and replaying preserved the snapshot, event order and single receipt.
The read-only source remained unchanged. The suite passed 30 default tests
in 0.18 seconds, excluding two opt-in browser tests.

For this original plan, keep histories over 512 bytes in the source until a lossless
migration is available. Never truncate a history or split it into
independent writes without a verified ordering and recovery contract.

### Bounded long-history rehearsal on 26 December 2026

Use the [full archive plan](../../examples/travel/history-archive.json)
only with a fresh, isolated destination. Existing imports and the signed
demo continue to use their existing schemas. Keep the original read-only
snapshot and operator-approved mapping of each case to tenant and owner.
Never choose a second destination to retry an uncertain write.

```sh
cargo build --locked --manifest-path scripts/inventory/Cargo.toml --bin archive-text
tool=scripts/inventory/target/debug/archive-text
"$tool" pack history < export.json > packed.json
"$tool" unpack history < packed.json > recovered.json
cargo test --locked --manifest-path scripts/inventory/Cargo.toml
cargo test --locked -p fastgentic-sqlite-provider --features workforce --bin sqlite-provider
```

Use private scratch files and distinct paths. Supply one exported JSON
object of string fields. The selected field must contain the exact ordered
history JSON as a string. Other values remain limited to 512 UTF-8 bytes.
The offline converter checks for duplicate keys and reserves `part_*` and
`text_sha256`. Nine ordered fields accommodate a 4,096-byte string even
when a code point spans the 512-byte boundary. Unpacking checks all nine
fields, the canonical split and the SHA-256 digest. Compare **every**
recovered field to the trusted source. A digest supplied by the writer
cannot prove ownership, provenance or approval. The tool never writes to
a service or grants access. Keep larger inputs in their original store.

The provider rehearsal adds a request ID and supplies the operator-mapped
principal separately. A single finalized transaction binds the itinerary
and all fragments. The historical passenger test retained the original
thirteen cases and added both schema variants at 513 and 4,096 bytes.
It checked exact reconstruction, one receipt after reopening and replay,
tenant and actor isolation, changed fragments with both reused and new
request IDs, and recovery against unchanged source snapshots. These
are synthetic SQLite transactions. No live supplier or signed installer
cutover was performed.

All 23 inventory tests and 31 default provider tests passed. Two opt-in
browser tests were excluded from this backend run. An executable check
round-tripped a 4,096-byte string containing a four-byte character at the
first boundary. A changed fragment, 4,097-byte input and duplicate keys
failed without printing a record.

### Verify ownership before packing an offline snapshot

Use `archive-text batch mapping.ndjson "$APPROVED_MAPPING_SHA256" < rows.ndjson`
in a private scratch directory. Take the SHA-256 of the entire mapping
from an independently approved record. Computing it from the file under
test defeats the approval check. Each mapping line has exactly six string
fields. For Travel set `key` to `case_id` and `field` to `history`.
Set `id`, `tenant` and `owner` from the reviewed assignment and
`sha256` to the digest of the exact corresponding UTF-8 export line
excluding its LF or CRLF terminator. Use one consistent key and field
per snapshot and unique IDs across the batch.

The converter validates the full batch before emitting an array of
tenant, owner and packed record envelopes. Only consume a complete output
after exit zero. Limits are 512 rows, 4 MiB of source and 256 KiB of
mapping. A reordered, missing, extra or changed record fails the batch.
The converter cannot establish who owns a case. It checks an existing
decision and never grants access, writes a database or contacts a supplier.

### Read-only Travel recovery on 26 December 2026

[The recovery flow](../../examples/travel/recovery.json) checks the
case, approved option, success flag and nonempty reference in a supplier
receipt. Keep the approved option and case from the independently verified
execution. This flow cannot authorize a booking or reconcile the journal
by itself. It has no booking or reconciliation scope. The synthetic MCP
peer's recovery role requires a bearer and one case ID and opens the
previous booking database read-only. It only exposes lookup_booking.

Run `npm test` in examples/travel/mcp for the loopback supplier checks.
The two-case restart test denied a different case and denied booking with
the recovery bearer. A separate signed application test used the
[structured request build](pc17/worker-delivery.md#signed-structured-requests-on-26-december-2026)
and the current registry's router. Set the test flow extension permissions
to the exact list in recovery.json and pin the following source builds.

| Component | SHA-256 |
| --- | --- |
| Flow | `0398a8af89790dbba46186a707e8654f98ec8ba50b5f1feb3bcf8218ce4f6e99` |
| Validator | `667531e22de0e2a79619f4e83a7fffeffa6b697eeb5fac560220610308bbafcc` |
| Workforce | `2d402f95681e78a4238a1a478217be734814a5becbe0a3a4fd51f9c4628e2f68` |
| Recovery application | `c022b372e6cbdec492c13d848872e14e66345b6b358aa13e8b323e15f9d1b917` |
| Composed synthetic Travel infrastructure | `92a556ad75f71a89c147c90df4446bc2324e0c876f61743786f49a4d0b3b9dab` |

Use `fastgentic-compiler build examples/travel/recovery.json "$REGISTRY" "$OUT"`.
Use private fixture signing with package-profile. Register confirm under
recovery.confirm@1 and receipt_reader as mcp-client under local.mcp-client@1
with the recovery connection mounted read-only at /peer. Bind the durable
execution store with a separate identity. Direct execution without a journal
returned denied. No change was made to that restriction.

The authenticated synthetic supplier booked C1 once, stopped and restarted
in recovery mode on 127.0.0.1 port 49314. Two separate host runs used
`fastgentic-host run "$DEPLOYMENT" verify confirm recovery.confirm@1 "$INPUT"`
with C1 and either train-1840 or flight-1930 as the approved option.
Both reached revision 2. After stopping the supplier, two fresh
`fastgentic-host resume "$DEPLOYMENT" verify "$EXECUTION"` calls per
execution reached revisions 4 and 6. The train completed with DEMO-C1.
The conflicting flight returned invalid-input without output.
Read-only inspection found two lookup receipts and one reservation.
This is a source-built, operator-invoked check. The installed webchat
and live supplier path still require separate qualification.

## Read-only incident assessment and passenger reservation

The [grounding flow](../../examples/network/grounding.json) reads a node
from topology and checks that the maintenance response identifies the same
node. It looks up one playbook passage and supplies the passage and observed
link state to the assessment provider. An empty passage or a down finding
on an up link fails closed. Neither rerouting nor incident closure is granted.
Register the maintenance MCP client as maintenance. Keep topology, diagnose,
playbooks and model on their existing contracts.

The [reservation flow](../../examples/travel/reservation.json) accepts only
a case ID. The passenger supplies the option through an actor-bound wait.
Air travel requires a separate independent decision. The booking request
retains the passenger's option across this wait. Cancellation and rejection
stop before supplier invocation. Use a private booking peer with case_id
set to the authorised case and a distinct bearer. Bind supplier to that
connection. Omitting case_id preserves the older multi-case test fixture.
Never expose the booking bearer directly to passengers. Use the read-only
recovery connection if the booking outcome is unknown.

Build each definition separately with the flow runtime and validator pinned
above. Set the isolated registry's flow permission ceiling to the corresponding
capability permissions. Use separate network namespaces for these test
profiles because they use overlapping loopback ports.

```sh
fastgentic-compiler build examples/network/grounding.json "$NETWORK_REGISTRY" "$NETWORK_OUT"
fastgentic-compiler build examples/travel/reservation.json "$BOOKING_REGISTRY" "$BOOKING_OUT"
cargo test --locked -p fastgentic-events --test scoped_flows
npm --prefix examples/travel/mcp test
```

Compiled WASM SHA-256 values were
`2405d449f65aed0e855acdc3593be775cbc8ac7367810f01690414e7c3881b5a`
for grounding and
`6786bd8f764bb03db2b096425a4a59187ae5b3b316fe540ba88bc592494ab1bd`
for reservation. The two native rule tests evaluate the actual JSON
definitions. The supplier test exercises loopback HTTP and SQLite. These
checks do not establish signed end-to-end browser dispatch, live inference
or historical migration parity. Neither published launch plan has changed.

## Signed passenger booking across process restarts

A private development publisher signed the reservation WASM above and
the synthetic infrastructure with SHA-256
`92a556ad75f71a89c147c90df4446bc2324e0c876f61743786f49a4d0b3b9dab`.
The passenger had deliver:select_offer and the manager had only
deliver:review_fare. Each host command ran in a new process. Keep the
supplier offline until the independent decision is recorded.

```sh
fastgentic-host run "$DEPLOYMENT" verify reserve reservation.reserve@1 input.json
fastgentic-host deliver "$DEPLOYMENT" verify "$ID" 2 select_offer passenger1 flight.json
fastgentic-host resume "$DEPLOYMENT" verify "$ID"
# Repeat resume only while runnable, until review_fare.
fastgentic-host deliver "$DEPLOYMENT" manager "$ID" 9 review_fare manager1 approve.json
# Start the private booking fixture for C1 on port 49313.
fastgentic-host resume "$DEPLOYMENT" verify "$ID"
# Repeat only while runnable.
```

The input contained case_id C1. The passenger chose flight-1930 and
jordan_blake chose approve_exception. The execution waited at revisions
2 and 9 and accepted those choices at 3 and 10. The supplier database
was absent before approval. The host finished at revision 22 and returned
DEMO-C1 for flight-1930. A separate read-only SQLite connection confirmed
exactly one matching booking. This was a real loopback MCP call to the
synthetic supplier using the offline host. The portable webchat still
uses the simulated record transaction.

## Confirming writes in webchat

The Network and Travel decisions at version 1.0.1 require a positive
commit receipt after every transaction. An unconfirmed write stops the
flow before it can report a successful outcome. Run
`cargo test --locked -p fastgentic-events --test scoped_flows` to verify
the actual JSON graphs including nested branches. The three tests passed
and covered six Network and eight Travel writes.

## Reading back final decisions

The 1.0.2 JSON applications retain schema version one and append version
two. The final transaction creates a private, finalized resolution or
reservation alongside the existing record update. Before reporting success,
the flow checks the commit and compares each stored field with its decision.
Declined and released journeys must have no reservation. Existing version
one records retain their original history. No old receipt is synthesized.
Keep old artifacts for pinned sessions. Preserve both tables on rollback.

Run `cargo test --locked -p fastgentic-events --test scoped_flows` for the
branch checks and substitution cases. The initial browser run timed out on
both applications because the transaction arguments differed from the
flow variables. The corrected mappings use summary and choice. The signed
local Network and Travel candidate application hashes are respectively
`b2a676e1e30e2086766adaf65f886d4f2aeae2148f231588af2f340ff9a848fb`
and `6555af4104857e3cd96b6e198ab0e40d694729b953b16e7db02f27b16a30c233`.
These are simulated local transactions. External integration, legacy
ownership migration and retirement remain separate gates.

### Independent review and supplier confirmation

The standalone Network grounding and Travel reservation flows at 1.0.1
use the existing signed flow contract. Compile with the private registries
described above, updating each permission ceiling from its JSON capability.
Network requires a separate Alex Morgan identity with
`deliver:verify_incident`. Recovery requires a healthy observed link,
no maintenance window, no adverse finding and explicit confirmation.
Every other accepted combination escalates. This assessment cannot itself
change a route. The local WASM SHA-256 was
`98e5620fb6478f8525aa3ba8cdae7bc7f61422e05e29b0a9668e8a505887247c`.

Travel now also needs the case-scoped recovery peer at port 49314.
Mount a separate read-only connection directory for `receipt_reader`.
Grant only the MCP client filesystem, the lookup tool and its loopback
destination to that route. The original booking route retains only its
write tool and endpoint. Start the booking peer after approval and then
the recovery peer against the same synthetic ledger. A different reference,
case or option or an error stops confirmation. Reconcile an uncertain
result with the read-only recovery flow before considering any new booking.
The local reservation WASM SHA-256 was
`8abdc6132aa4ae00d4d083b1bb71f649400a4a23a0a92ec43d338c655fe7b9d0`.

All six scoped-flow tests and the MCP peer test passed. Preserve the old
deployment and its trust bindings for existing sessions. These changes
cover the connector profiles. The portable browser simulations retain
their local durable transactions.

### Case-bound research before booking

The standalone reservation 1.1.0 profile takes both case_id and flight.
Use a separate synthetic research connection at 127.0.0.1 port 49312,
with the same case_id as the booking and recovery peers and the exact
original flight. Assign its own bearer and connection directory. Bind
research to local.mcp-client@1 with only the MCP filesystem, its endpoint,
flight_status and search_alternatives. Keep booking credentials separate.
Legacy unscoped research clients retain the previous response format.
Retain 1.0.1 for existing sessions and callers using the prior input shape.

The flow rejects a mismatched case or flight, an active flight and
unapproved option, GBP price or arrival changes before asking the passenger.
The selected fare and arrival come from the authenticated response.
The deployment uses synthetic fixed quotes. A new fare schedule requires
a reviewed JSON update. Run the scoped flow tests and MCP suite above.
Seven flow tests passed and the peer suite denied a second case and flight.
Compiled local WASM SHA-256 was
`771c24828c86a75b268cfa827f50d3268961fec86dbfef146a03ea70734a7f85`.

### Rechecking external evidence after independent decisions

Network grounding 1.0.2 checks the same node, link, assigned engineer
and maintenance window again before reporting recovery. An inconsistent
response escalates. A decision already requiring escalation skips those
calls. The flow has no device write authority. The compiled WASM SHA-256
was `67f7c602cbdc55d5c86790004b67dbd62adcc9887114a3de542c6550817e4287`.

Travel reservation 1.1.1 checks the cancellation and both authorized offers
again after passenger and manager approval. It rejects changed prices,
currency, times, option IDs, case or flight before calling the supplier.
The synthetic peer checks availability in its booking transaction. Keep the
research connection alive until the booking stage. The signed local run
waited at revisions 14 and 21, completed at revision 54, and returned
DEMO-C1 for flight-1930. Independent SQLite inspection counted one booking.
The compiled WASM SHA-256 was
`ccf90384a28c0364b0788f5dcda15e8f7b093281289aef54e11823b8105ad914`.

All eight tests passed with
`cargo test --locked --offline -p fastgentic-events --test scoped_flows`.
Use the existing separate build and local peer procedures above. Preserve
the old signed releases for pinned executions. The Network result covers
compilation and rule evaluation. The Travel rehearsal used separate
loopback MCP peers and the signed host. The portable browser workflows
still use simulated transactions.

### Network device lookup

Grounding 1.1.0 reads the imported device projection at observation and
again after approval. Both calls require the same plan grant and bind
the event node as the record ID. The standalone build produced SHA-256
`3eb86fececde56e2099f1a93b3206d7837ae3dd79e8f32b4f448b2607988d098`.
All nine scoped_flows tests passed. This build does not replace the
portable incident simulations or retire the other statement consumers.

### Portable case checks after the first decision

Network optical and Travel journey 1.0.3 read the seven fields of the
opening record for the same case and principal after the first choice.
Any difference rejects the action. The subsequent write still requires
the expected revision. These projections cover the local simulation.
External inventory and supplier updates remain separate integrations.

Travel initially failed sandbox lowering. Both booking paths now converge
on one receipt check guarded by the booked flag. The manager decision
remains independent. The compiler limits did not change.

| Local test package | Application WASM SHA-256 | Verified files |
| --- | --- | --- |
| Network | `c514f6599e67d324370b21647aa4b0ada5d909e7a7c6469effff083017a49172` | 1751 |
| Travel | `bedae84b8b8929cc590c6fd20a383e0b3f3a4fc8cd140a23dd8d989bd3626d1f` | 1753 |

Both passed local preparation, loopback distribution and offline reuse
with the package test above after allowing local sockets. The first
restricted attempt failed to bind. Ten scoped flow tests and seven
record transition tests passed, including substitution of each field
and replay after reopening the database.

```sh
cargo test --locked --offline -p fastgentic-events --test scoped_flows
cargo test --locked --offline -p fastgentic-sqlite-provider --features workforce --bin sqlite-provider record_transitions
```

With FASTGENTIC_LOCAL_BROWSER=1, the retained candidate runtime, Chrome
and the pinned axe-core 4.10.3 on NODE_PATH, the installed package tests
passed in 90.81 seconds for Network and 91.88 seconds for Travel.
An initial run lacked axe-core. Two Travel builds then timed out awaiting
manager review. The eight resumes include consuming the passenger event.
The final definition computes fare and option alongside the comparison
and places the two conditional waits together before the rail branch.
The client and resume limit are unchanged.

Chrome verified three operator decisions and four passenger journeys,
including reconnects, record revisions and transaction receipts. Initial
manager sign-in returned four 422 responses before assignments existed.
The manager subsequently approved one exception and declined another.
The conflicting stale-tab action was rejected. The accessibility scans
covered 12 Network and 20 Travel captures. No new visual baseline was set.

### Confirming the approved itinerary at the supplier

Reservation 1.2.0 checks both departure times and transport modes in
addition to fares, currency, arrivals, case and flight. This happens
before passenger selection and again after approval. The scoped synthetic
booking peer now needs the same flight and case_id as the research peer.
It checks the selected terms inside the booking transaction and stores
them alongside the reservation. Replays require an exact match. A legacy
row without terms requires read-only reconciliation. Keep the previous
peer with older pinned flows. The unscoped fixture retains its prior API.

The signed loopback run for C1 and FG101 waited for selection at revision
14, then for the independent manager at 21. The booking peer started
after approval. Readback confirmed DEMO-C1 for flight-1930 at £385.
Execution completed at revision 54 and independent inspection found one
booking. Application WASM SHA-256 was
`b463d13abc6dd20a25f8c37e7cf6c52a2d9c8a8267dde5d14ad51f25bbdc292b`.
The first combined expression exceeded the CEL length limit. Separate
schedule and fare checks fit the existing limit.

Run `node examples/travel/mcp/check.mjs` with loopback permitted and
`cargo test --locked --offline -p fastgentic-events --test scoped_flows`.
Both passed. The fixture verifies changed terms before booking and after
restart, including the stored terms for rail. This qualifies the separate
MCP path. Portable webchat still uses the local simulation.

### 27 December 2026 · Local supervised MCP calendar

The signed [calendar](../../examples/network/calendar.json) and
[tool binding](../../examples/network/calendar-mcp.json) were exercised
with a temporary local signing identity, the P3 host and a bearer-authenticated
loopback client. The first client assumed a JSON response and missed the
event stream. A second attempt exposed a runnable intermediate checkpoint,
which the synchronous tool correctly declined. The final calendar evaluates
the managed node in one step and rejects other nodes. Initialize returned
200, initialized returned 202, tools/call returned 200 with explicit
`isError=false`, `node=edge-a`, `scheduled=false`, and DELETE returned 200.
The host completed at revision 2 with one call. The guest ran with the
3000 ms supervision window. This does not qualify portable webchat routing.

Calendar WASM SHA-256 `e831c2158f03e37f474e6e07554d686027ee143d2fc0d730a2e6e647d588c334`.
Stripped local guest SHA-256 `4d4b973a510f91a08f89db05968bd549f7e43fd2534a93e764abf247c39b9458`.

Review of `161c9b6d` found that 64 connections could end supervision.
With the corrected guest `a7b273dd80fe82b10eae5e74d1ea59e361843d5cb56ac84741ffbf8231a95c2e`,
initialize, initialized and 62 authenticated list requests completed the
window with zero tool calls. A second host execution bound the same address,
served the signed calendar and closed with exactly one call. This test
restarted the host explicitly. The standalone cap still returns Exhausted.
The system wasm-tools rejected P3 encoding. The bundled 1.264.0 validator
passed, as did the local infrastructure protocol-adapters tests and Clippy.

### 27 December 2026 · Single-process MCP recovery and caller

Run `node sdk/tests/network-supervision.cjs CLI CALENDAR ADAPTER STORE HOST LOOKUP`
with the built CLI, compiled calendar, composed calendar MCP adapter,
execution-store guest, P3 host and compiled window flow respectively.
The test generates an ephemeral private workspace, signing material and
loopback credential. No external endpoints are used.

The default debug build missed the 90-second test readiness deadline.
The CLI with development opt-level 2 for cranelift-codegen, wasmparser
and wasmtime-internal-cranelift passed. A single demo-service process
accepted initialize, initialized and 62 discovery requests, then renewed
automatically. A fresh session had a distinct ID. A stale DELETE returned
404 and the new session still completed the calendar call.

The first outbound attempt tried to run a mounted provider directly. The
kernel rejected it as incompatible. The signed [lookup](../../examples/network/window.json)
now invokes the provider from an application execution. The P3 client's
result matched the independent HTTP client on the same running service.
Lookup SHA-256 `b39c4d46646941755ba6471b2b2cf2d002742501c288a6e066f85d1b301bfe5a`.

### 27 December 2026 · Installed Network and Travel peers

Both packages use the shared workspace builder and JSON-render webchat.
Each peer has its own session signer, authenticated loopback endpoint and
execution store. The workspace receives only the specific tool grant and
the connection file. The calendar checks the optical link. Travel verifies
FG101's cancellation through the signed disruption capability before
opening a journey. The manager can still decline an above-policy choice.
Neither peer controls equipment or executes a real booking.

| Package | Application SHA-256 | Files | Browser observations |
| --- | --- | ---: | --- |
| Network | `7cbd508a8d94b55de3cac0b13ec93c0dcaf4c910ef150edfb4c21205b8efd49c` | 1,762 | Three participants, 12 paths, three calendar calls |
| Travel | `016fcc043646bb4eb00d485af264598dab501ef10c28bfcc65580d697e24e34c` | 1,765 | Four passengers, one reviewer, 12 paths, four status calls |

An independent read-only observer counts tool calls in the peer journal
in aggregate. It does not establish per-case attribution. The installed
Chrome checks include four viewport/theme combinations, axe-core 4.10.3,
reconnect, record revisions and outcome receipts. Travel exercised
approval, decline and a stale conflicting decision. Four initial 422s
on the reviewer's empty assignments match the SDK's private pending-task
lookup semantics.

Earlier attempts found a cyclic dependency, use of unrelated assisted
settings, a missing local axe-core package and a changing Cargo test
executable during offline comparison. The signed launch order now has a
negative preflight test. The isolated test executable avoided relinking
during the comparison. The first Travel definition exceeded what the
compiler accepted. Moving the check to a dedicated signed capability
preserved the lowering limits. Earlier gateways reject the new
`requires_supervised_mcp` recipe field. Current gateways match it to the
authenticated receiver declarations.

An invalid node originally reached a nested dispatch and left an unknown
effect for reconciliation. The signed string schema now enforces an exact
constant before dispatch. A separate outbound check once returned waiting
and passed on a fresh run. The cause was not established. The client
handles connection refusal before initialize with at most ten 50 ms waits.
It never resends a request or resumes an unknown effect. No kernel, ABI
or UI changes were required.

Run `node --test scripts/orchestration/demo-inputs.test.mjs`,
`cargo test --locked -p fastgentic-local-infrastructure --features protocol-adapters`
and the installed browser package test above on each freshly built package.
Keep the test executable path stable throughout local and offline checks.
The protocol tests use disposable credentials.

The final installed runs used a dedicated copy of the test executable
with `prepare_built_portable_package --ignored --nocapture`,
`FASTGENTIC_LOCAL_BROWSER=1`, a private package path and the matching
retained CLI. The earlier Travel harness hung in browser cleanup after
its assertions and was stopped. Both fresh runs closed their browsers
and passed the complete local, loopback and offline checks. Total elapsed
time was 162.87 seconds for Network and 169.01 seconds for Travel. These
are rehearsal durations. The original unprivileged calendar check, stale
session rejection, out-of-scope argument rejection and subsequent valid
signed lookup passed together on a clean session.

- Retained CLI SHA-256 `c8f673b2408e3dcc93eaf056c6f2319eda11e97ba475195f10a080ca47b49fe5`
- Local provider SHA-256 `5300dcb80df188784841fc30650b0bf979dd80c0a0391a7873ee074eea4e6bc9`

Review of `17707c88` identified an early return for packages with no
workspace. The authenticated service check now runs before that return.
The nine discovery tests include service-only fixtures with the marker
present and absent. This final validation change received targeted tests
after the browser binaries had been built. The source pin check also
identified a changed argument test file and its digest was refreshed.

These checks do not retire the 21 SQL files, replace the remaining
supplier simulation, prove model parity or establish public distribution.
Keep the previous installed packages and pinned executions for rollback.

### Synthetic supplier response loss on 27 December 2026

`node examples/travel/mcp/check.mjs` passed on loopback. The check
submitted one scoped train reservation for CRASH1. An independent
read-only connection observed the booking and terms in the same commit.
The test terminated its disposable supplier during the delayed response
and verified that the original client received no result. A new recovery
credential read the same reference twice and could neither read C2 nor
book another option. Final inspection found one CRASH1 booking with the
expected fare, flight and times. The test never resubmitted that request.

This qualifies synthetic supplier recovery at the MCP boundary. The
portable webchat simulation and historical application effect reconciliation
remain separate. No external supplier was contacted.

### Complete historical readback on 27 December 2026

After reopening the destination and reading each record under its assigned
tenant and principal, compare the ordered readback to the original export.

```sh
archive-text verify mapping.ndjson "$APPROVED_MAPPING_SHA256" readback.json < rows.ndjson
```

Use the canonical batch envelope format with sorted object keys, compact
UTF-8 JSON and one final LF. Obtain the mapping digest independently. Use
the actual destination projection for the readback. Copying the packer's
output would leave the database untested. This command only verifies the
bytes supplied to it. It prints a row count on success and no records.
The verifier rejects missing, excess, reordered or changed bytes, including
altered assignments, duplicate fields and modified history fragments.

The SQLite provider test reopened both synthetic legacy variants and
checked segmented histories against the same verifier after replay.
`cargo test --locked -p fastgentic-sqlite-provider record_transitions`
passed nine tests. The assignments in the test are synthetic. Historical
ownership still requires a reviewed mapping for the actual source.

### Local synthetic qualification on 27 December

With development CLI SHA-256
`adeb2e07f32df29c75ce8f056cc985ee6e6dbd029f692faa06deae5a42adb6cb`,
the installed Travel and Network rehearsals passed sequentially in
Playwright Chromium. Travel took 253.31 seconds with four aggregate MCP
calls and Network took 215.87 seconds with three. Each verified twelve
isolated paths and restored decisions. Times include installation and
browser checks. An earlier Network attempt timed out on a reroute.
Travel logged a 422 while reading actions before all tabs were ready.
The completed runs show the synthetic journeys work but do not establish
reliability under contention or parity with live connectors.

### CLI 0.5.5 candidate on 27 December 2026

The 0.5.4 strict factory reader at 7ad5b891 lacks the supervised MCP
field. The 0.5.5 candidate at e75943b2 retains strict parsing and checks
the version before qualification. Both 0.5.5 demo descriptors were rebuilt
with their new launch hashes. A stale Travel artifact failed identity
validation before startup, as expected. With fresh packages, the installed
Chromium test verified twelve isolated paths per demo, restored decisions
and matching local, loopback and offline content.

| Demo | Application WASM SHA-256 | MCP calls | Whole run |
| --- | --- | ---: | ---: |
| Travel | `607bd5ca259d84f952f02b5681e11e11d63cef8e9ff7558c8eccbb818b7546c6` | 4 | 256.96 s |
| Network | `84a7060e1b0d3ce976a1c5bd095d83ad78b5b94b5c58617ddcddb3fdd927bd46` | 3 | 152.34 s |

Network first timed out after 60 seconds awaiting the third participant's
reroute control while other sales ran. A fresh isolated run passed.
The cause of that timeout is unresolved. These tests use synthetic peers.

### Installed decision isolation, 28 December 2026

The browser probe reads an assigned offer, attempts both discovery and
submission with another participant's session, expects a redacted 422
for each, then compares the original offer and revision. Only the assigned
browser submits the real decision. The Network package passed all three
cross-participant checks, twelve browser paths and the three-call MCP
ledger in 125.50 seconds including setup. Travel passed the four-call
ledger and twelve paths before this probe was added. Later local attempts
timed out opening the train choice. The PR job runs the installed Travel
journey to check the additional assertion.

The signed 0.5.5 control used Node 24.18.0 and the local WASI SDK 34.
The Travel MCP test passed role restrictions, response loss, restart,
conflict and replay. The standalone Network incident and Travel recovery
controls did not complete. Retain historical profiles, data and signed
artifacts until equivalent integrated connector behavior is verified.

### Recovery rerun on 28 December 2026

The earlier standalone timeouts were resolved in a sequential run on macOS
arm64 with the signed 0.5.5 host, Node 24.18.0 and WASI SDK 34. The controls
ran across the checkout transition from 4dff9b5a to c5efd704. Both trees
have identical example code. With the release library, asset directory and
qualification manifest configured as above, both commands exited 0.

- `node examples/travel/centre/recovery-check.mjs` restored manager approval,
  recovered after a supplier commit and asserted one flight-1930 reservation.
- `node examples/network/incident.mjs "$FASTGENTIC_EXAMPLE_ASSETS/incident-$RANDOM"`
  returned link_down for edge-a, the optical-link playbook and field-tech
  confirmation. Model a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a
  used 125 input and 14 output tokens.

The [installed Travel run](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/52241015375)
and [Network run](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/52241005789)
also passed on 4d4532a4. The standalone connectors and installed browser
simulations are distinct. Retain historical paths pending integrated parity.

### Installed assignment replay · 29 December 2026

Independent review approved the probe and Travel retirement pin at
`e4d15f95`. With the [private runtime and signed packages](../cleanup/qualification.md#travel-and-network-inbox-reads--28-december-2026),
run the locked offline fastgentic binary test
`prepare_built_portable_package --ignored --nocapture` per descriptor with
FASTGENTIC_LOCAL_BROWSER=1, FASTGENTIC_TEST_OFFERS=1 and FASTGENTIC_TEST_REPLAY=1.
Network passed in 137.28 s and Travel in 124.78 s. Both exercised twelve
browser paths and compared local, loopback publication and offline installs.

The independent client resubmitted the original input under each of three
Network and four Travel identities. Every replay returned the original
completed execution ID. Changing the input under the same case returned a
redacted 422. Logical snapshots of all tables in records, execution history
and the supervised MCP peer database matched before and after each pair.
The original MCP call totals were three and four respectively. Travel also
rejected a stale manager decision. Migration inventory and both retirement
tests passed. This covers completed assignments. Concurrent initial delivery,
external notification recovery and historical caller migration remain open.

### Device import and Travel recovery · 29 December 2026

[Signed device readback and historical fixture changes](../cleanup/qualification.md#n2-and-n7--device-inventory-recovery--29-december)
and [reconciled itinerary](../cleanup/qualification.md#n6--reconciled-itinerary-across-a-second-restart)
extend the parity evidence. Retain the old readers until callers and recovery
have been verified on the replacement path.

### Pending Travel cases · 29 December 2026

On top of `9508db68`, the SQLite provider's
`historical_passengers_export_replay_and_rollback` covers 25 synthetic exports.
For both approval and centre, the test resumes a separate writable copy at
each of four stages (awaiting choice, choice recorded, awaiting manager and
approved). It checks that booking succeeds once and the frozen source stays
unchanged. These are historical SQL recovery checks. Signed continuation on
the replacement schema and real ownership assignments remain open.

`cargo test --locked --offline -j3 -p fastgentic-sqlite-provider --features audited-workforce record_transitions`
passed all nine selected tests in 0.55 seconds. The two itinerary decoder
tests passed under Node 24.18. The signed approval harness now checks the
host's redacted delivery error and verifies the pending revision, subscription
and status before submitting the authorised response.

### Scoped discovery and simultaneous delivery · 29 December 2026

Independent review by /root/review found no blockers at
`99c5e618175deb0f38bf22ef1e9b255007718be904332f1af4a0abbed58f4b1c`.
See [ADR 82](../adr/0082-scoped-wait-discovery.md) for deployment order,
queue size, disclosure and rollback. The source CLI and execution store
must be paired. These are private macOS arm64 builds using the 0.5.5
library, Node 24.18.0 and the P3 toolchain in the previous qualification.
The published CLI predates discovery. There was no deployment.

| Local input | SHA-256 |
|---|---|
| CLI | 106936d0ca6b9c046d073dfae945ac942875417f961d19cf6b7cea8701d5e176 |
| SQLite | cec456455924b006a9b055799f29c38ee0ad797af3b367428ecbec3c93727ec7 |
| Travel application.wasm | 586560ca1c58d23f6f5043b818abb3cb602921ee1442babe2337d9a034fab696 |
| Network application.wasm | d4b23466c7225d8488e48b56d40ae11718e75782ebb47fbfaa59900cbc46d1b6 |

With the qualified provider directory, release library and local Chromium
configured as in the preceding installed test, run per app in a fresh path.

```sh
export FASTGENTIC_LOCAL_BROWSER=1 FASTGENTIC_TEST_OFFERS=1
export FASTGENTIC_TEST_REPLAY=1 FASTGENTIC_TEST_RACE=1
export FASTGENTIC_DESCRIPTOR="$PWD/examples/$app/demo.json"
export FASTGENTIC_PACKAGE="$dest/app"
node scripts/demos/webchat.mjs "$dest/build" "$dest/app" "$FASTGENTIC_RETAINED_RUNTIME" "$FASTGENTIC_DESCRIPTOR"
cargo test --locked --offline -p fastgentic --bin fastgentic prepare_built_portable_package -- --ignored --nocapture
```

Travel passed in 183.21 s including install and offline comparison.
The five participant tabs used the existing workspace. Four pairs of
simultaneous submissions yielded four executions and four MCP calls.
Each passenger received one final transition on each read of the previous
cursor and zero after advancing. Cross-participant reads failed. The
manager retrieved actionable waits without embedded execution IDs.
The passenger and wrong-route probes failed closed. Both approval
outcomes passed and all twelve browser paths restored. The advertised
quotes are fixed. An unavailable or changed quote stops before a write.

An earlier Travel replay snapshot differed once. Per-table digests now
identify the affected table on failure. Both the diagnostic rerun and
the final signed package passed without relaxing equality. The initial
difference remains unexplained. Early enlarged flows failed sandbox
lowering. The final packages use separate signed observation and disruption
checks. Returning the synthetic MCP result over multiple steps also timed
out in Travel. Both peers now return all fields in one step.

The native flow-runtime test uses the actual output binder and guards to
reject each missing and individually changed field before effects. It
does not simulate network failure. Cargo tests passed for host (12),
contracts (6), CLI (92, six ignored), SQLite with audited-workforce and
execution-history (46, two ignored), plus the two connector tests.
SDK passed 94 tests and demo input checks passed 13. Formatting, targeted
strict Clippy, the native boundary, both workspace checks and migration
inventory passed. PostgreSQL was linted without a running database.

The initial Network browser run on the reviewed code timed out at the
reroute button. Diagnostics showed a failed execution at revision 2
with unavailable. The signed helper existed but lacked a deployment route.
The corrected binding selects the network component and the helper's
own signed release. Preflight now rejects absent and misdirected internal
routes. The corrected package passed in 179.48 s including matching local, loopback
and offline installs. The browser exercised three operators and twelve
paths. Each racing pair returned one execution, with three aggregate MCP
calls. Receipt revisions, access denial, completion replay and logical
ledger equality passed. The separate Travel policy tests passed (2).
Gitleaks 8.30.1 scanned 4,281 files with zero findings.

These are local signed simulations with authenticated in-app delivery.
The cursor test reads an earlier cursor after completion. It does not
establish external notification or live device delivery. Keep the real
Rig and protected supplier controls separate until an installed run
exercises those adapters and their grant failures. Preserve historical
fixtures and pinned sessions under the owner's synthetic-only decision.
This evidence grants no release or historical data cutover authority.

### Local authorization and recovery qualification · 29 December 2026

Base `1a5e8ca0`, macOS arm64, Node 24.18.0, Cargo 1.97 and the
pinned 0.5.5 source control runtime. The local source Network workload
used application `69d805b8d4a044335a6215da1c303047a2a740c3a992deb862af5b610c701ffe`
and infrastructure `3b8ffa520016645a2faed688aadb69abf0ef92e1edc3ba26d1dcaa6e10ca0466`.
Use the [scoped build](../cleanup/qualification.md#n2--signed-network-incident--29-december)
and an unused disposable project path.

```sh
node examples/network/incident.mjs "$project"
node examples/travel/mcp/check.mjs
cargo test --locked --offline -j2 -p fastgentic-events --test scoped_flows
node --test scripts/orchestration/retirements.test.mjs
node scripts/check-migration-inventory.mjs --statement-callers
```

With identical signed releases, inventory and owner, the host refused each
of three independent deployments missing the playbook, MCP client or
model invocation grant. All returned denied with no output and no wait.
Restoring the grants yielded link_down on edge-a, optical-link v1 and
field-tech confirmation. The visitor could not decide. Repeating the same
authorized event returned the same receipt. The local Gemma model
`a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a`
used 125 input and 14 output tokens. The installed webchat separately uses
deterministic diagnostics and a supervised synthetic peer. No real device
or cloud service took part.

The supplier received four booking POSTs with missing or invalid
authorization. Each returned 403. Independent SQLite snapshots of both
reservations and quoted terms matched with zero bookings and again
with two. The authenticated path passed case and role restrictions,
restart, response loss, reconciliation and duplicate/conflict checks.
The scoped flow suite passed all 11 tests and both retirement tests
passed. The first inventory run rejected the changed supplier probe.
The updated caller digest preserves its prior assertions and adds the
credential checks.

### PC-16 caller disposition

The catalogue selects one JSON workspace for each domain. The existing
renderer and factory consume both definitions. Neither references a
prepared worker, custom frontend or historical SQL. The [21-file ledger](pc16/legacy.tsv)
and [distribution pins](pc16/packaging.json) identify the inputs. PC-16
owns the following retention decisions under N8.

| Caller | Use and removal condition |
|---|---|
| PR-12 device fixture | Preserve its original query and database until the pinned protocol tests no longer need their original format. Explorer, the embedded SDK and incident source use scoped records. |
| PR-13 reference packaging, PR-15 probes and historical SQL | Preserve import comparison, original signatures and rollback. Remove only after historical ownership, grant and recovery parity are independently reviewed under X1. |
| Travel Centre website, approval and A2A source clients | Preserve the original case recovery, policy and supplier interruption checks. Remove the source clients once those retained sessions can be recovered through the shared surface with identical receipts. The native Travel server was [retired](../cleanup/travel-server.md). |
| Native browser and reference preparation probes | Keep as test clients for independent pinned installs, inspection and restart. Retire when their last cross-package checks run in distribution qualification. |
| Network incident guest and local model harness | Keep for signed inventory, playbook, connector and actual inference qualification. Retire when the declarative replacement passes the same grant-removal and field-confirmation cases. |

Restore the original signed components, operator bindings and store as a
unit for rollback. Never run an uncertain supplier effect again on the basis
of a missing response. Preserve the original store and reconcile by case.
Synthetic ownership is valid only in the disposable qualification copies.
No historical data, endpoint registration or performance result is implied.

### Signed ingress on the current installed packages

With the private CLI and both package directories listed in the scoped
discovery section, place the package roots under network and travel
inside a fresh directory. Use the absolute paths below.

```sh
FASTGENTIC_TEST_CLI="$cli" FASTGENTIC_WORKSPACE_PACKAGES="$packages" \
  cargo test --offline --locked -j2 -p fastgentic-events --test workspace_events -- --ignored --nocapture
cargo clippy --offline --locked -j2 -p fastgentic-events --test workspace_events -- -D warnings
```

One test passed in 529.35 s including factory setup and host load.
Both application digests matched the signed browser runs. The fixture
now starts each actual supervised MCP receiver on an allocated loopback
port. The separate case_ingress identity receives only the route grants,
the corresponding endpoint, route invocation and one subscription.
Foreign, forged, filtered, conflicting and duplicate events were exercised.
Reopening the journal before transfer and after reaching the wait left
exactly one decision per case under the original actor. No user approval
was simulated by this test. Browser evidence separately covers the
individual participants and final outcomes.

Formatting, strict targeted Clippy, caller and migration checks passed.
Gitleaks 8.30.1 reported zero findings in 4,281 files. No public releases
were modified. The hosted evidence remains tied to the previously
published digests. The owner has deferred performance.

### Local review decision

Independent reviewer /root/review found no non-performance local blocker
at `8ef39e5d6e51df26bed2463eec568dab64e8c8f53da06458c1f31863bffc13aa`.
The two installed journeys use JSON definitions, shared capabilities,
the same paired host, SDK and renderer, and no prepared worker. The
review confirmed the signed digests, security denials, replay, recovery
and the retention conditions above. The native Travel server was removed.

This closes the local synthetic acceptance work except performance.
The common [PC-15.5 local prerequisite](PR-PC-15.5.md#local-acceptance)
and existing gallery decision stand. X1 and X2 remain recorded under
[external gates](../cleanup/completion.md#performance-and-external-gates).
A real cutover, external operator qualification, publication and a change
of milestone ownership each require their own authority.

### Candidate Travel discovery retest · 30 December 2026

The release branch retains explicit synthetic assignments for the hosted
0.5.5 browser. The follow-up restores scoped discovery after promotion.
With the 0.5.6 candidate, the manager alone had discover:journey:review_fare.
The four JSON inbox entries no longer contained execution IDs.

On macOS arm64, build through scripts/demos/webchat.mjs and run the
installed prepare_built_portable_package test with FASTGENTIC_LOCAL_BROWSER=1.
Application SHA-256 was
`586560ca1c58d23f6f5043b818abb3cb602921ee1442babe2337d9a034fab696`.
The shared app.js SHA-256 was
`bc4580585c632012571a395b354bc1c77a4dd081d7ab0273464416f74a193056`.

One session stopped on “No active actions” after three participants.
Two fresh sessions with read-only response diagnostics passed in 143.27 s
and 183.71 s on the same package. Each verified 12 isolated paths, private
discovery, cross-participant denial, stale-decision rejection, reconnect,
record revisions, receipts, loopback publication and offline cache. The
first failure remains unexplained. No interrupted decision was replayed.
