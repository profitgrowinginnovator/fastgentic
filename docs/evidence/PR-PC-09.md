# PC-09 · Human work qualification

20 December 2026. Local branch pc/09-human-work. Started at
81444c98e67508928757f617fab13deffacb073a6b7b9633011b8c5545e92f3f.
Integrated the unrelated PC-08 console and model corrections through
8dc33de945fc9c3076d72e1d0f31606a0250747d4393a777434e69ed189bddb5.
The [manifest](pc09/run.json) records exact signed-test and SDK revisions,
artifact hashes, lock inputs, resources and audit observations. The browser
comparison is c15f425e1ee122d43b94739208bb9450a6e39a172c6482eb1e05c45ef0cde578.

The owner approved the prototype before implementation and the working
design after review. The owner scoped local qualification to the reusable
engine and two signed workflows. [PC-17](../../prs/done/PC-17-house-buying.md)
owns full integration, original document signatures and retirement.

## What the tests establish

The same work_item step, SQLite provider, generic screen and reviewer
controls handle two different JSON policies. The [sale](../../crates/compiler/tests/work/sale.json)
requires two property reviewers. The [discount](../../crates/compiler/tests/work/discount.json)
requires a pricing reviewer and captures a reason for rejection. A test
directory supplies people, roles and versioned text. The harness derives
start permissions from each policy and signs local components using test
keys. Worker commands run through the kernel. A test client chooses actions,
never a production auto-approver.

The signed test delivers an early wake, drops the kernel, boots against the
same execution store and submits each claim and decision twice concurrently.
Each race must yield one success and one failure. The test drives the existing
timer scheduler explicitly after 7.1 seconds. The parent waits after the first
sale vote and verifies its pinned component digest on completion. See the
[signed run](pc09/signed.txt) and the independent read of each closed database
in the manifest. Released is a flow output flag. No funds, contracts or
pricing records were changed.

The provider suite also exercises direct assignment, reassign, concurrent
SQLite connections, wrong tenant, requester exclusion, stale reference,
authority revocation, tampered evidence, supersession, cancellation, expiry,
escalation, pre-pagination eligibility, typed forms and receipt mismatch.
The browser and signed execution tests are separate. The browser uses real
React, the shared JSON-render catalogue and SQLite transactions through
a test transport with fixture identity and clock. No installed gateway or
live document-signing service is implied.

[Inbox](pc09/screens/inbox-1440-light.png) ·
[Mobile](pc09/screens/inbox-390-dark.png) ·
[Review](pc09/screens/contract-390-dark.png) ·
[Rejection](pc09/screens/discount-1440-light.png) ·
[History](pc09/screens/history-390-light.png) ·
[Empty](pc09/screens/empty-320-dark.png)

[Browser run](pc09/browser.txt) passed in 9.74 s. Five states at 1440,
1024, 390 and 320 CSS pixels, light and dark. Zero serious or critical axe
findings and no horizontal overflow. Checked loading, offline error and
keyboard reconnect before reading empty history. Initial 320 px captures
showed small paint differences. The test requires consecutive stable frames
and unchanged dimensions with at most 40 changed pixels per reference.
39 images matched exactly. The 320 px light discount view differed by 30
pixels. This is a local reference host comparison, not cross-OS coverage.

## Reproduction

Apple M3, 16 GiB, macOS arm64, Rust 1.97.0, Node 24.18.0, Playwright
1.61.0. Use the existing qualified P3 toolchain, registry, pinned execution
store and a separate output directory. Point CHROMIUM, AXE_CORE and
WORK_SHOTS at the local browser, axe script and a fresh capture directory.
The native compiler fixture reads the qualified router from REGISTRY.
The execution store path and digest are asserted in flow_rules.rs.

```sh
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
export OPENSSL_NO_PKG_CONFIG=1 PKG_CONFIG=/opt/homebrew/bin/pkg-config
cargo fmt --all --check
cargo clippy --offline --locked -p fastgentic-records -p fastgentic-sqlite-provider --features audited-workforce --all-targets -- -D warnings
cargo clippy --offline --locked -p fastgentic-compiler --test flow_rules -- -D warnings
cargo test --offline --locked -p fastgentic-records
cargo test --offline --locked -p fastgentic-sqlite-provider --features audited-workforce
npm test --prefix sdk
cargo test --offline --locked -p fastgentic-sqlite-provider --features audited-workforce browser_work -- --ignored --nocapture
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
node scripts/orchestration/check-constitution.mjs
P3_DEV_ROOT="$PWD/target/sdk8" CARGO_TARGET_DIR="$PWD/target/build8" python3 scripts/cargo-v4.py build --offline --locked --release --target wasm32-wasip3 -p fastgentic-sqlite-provider -p fastgentic-records --bins --features fastgentic-sqlite-provider/audited-workforce,fastgentic-sqlite-provider/execution-history
mkdir -p target/work9review/wasm32-wasip3/release
cp target/build8/wasm32-wasip3/release/{flow-runtime,validate-records,sqlite-provider}.wasm target/work9review/wasm32-wasip3/release/
REGISTRY=$PWD/target/reg8 P3_DEV_ROOT="$QUALIFIED_TOOLS" WORK_BUILD=target/work9review cargo test --offline --locked -p fastgentic-compiler --test flow_rules work::signed_work -- --ignored --nocapture
```

Records passed 9 tests. SQLite passed 9 with the browser test explicitly
run separately. SDK passed 70. Formatting, scoped strict Clippy, native
and WIT boundaries, four security tests and the constitution check passed.
No new dependency or ABI. The reused component world is
fastgentic:runtime/application@0.1.0. An earlier development run with
changing inputs was discarded. The recorded provider artifacts use a
separate frozen output directory.

[40 cold SQLite test processes](pc09/races.json) ran the provider test
binary with --exact work::tests::restart_races_and_quorum, each including
fixture setup, reopen, races, audit and cleanup. No failures. Median
77.933 ms, nearest-rank p95 113.732 ms, 11.75 scenarios per second,
7,143,424 bytes maximum child RSS. The feature has no earlier comparable
scenario. These measurements include process startup under concurrent
compilation. They cannot predict end-user response time.

## Review questions and release limits

1. Policy, facts, choices, labels, quorum and continuation change in JSON.
   Changing policy requires the corresponding trusted digest grant.
2. Both applications use the same provider and renderer without route
   or domain branches.
3. Existing gateway transport and WIT are retained. The first inbox needs
   the updated SDK and explicit workQueues configuration. Automatic
   discovery on an older client and installed gateway parity remain unproven.
4. One transaction owns audit and terminal delivery. Recovery re-reads
   authoritative state. The operator still provisions workers, grants,
   evidence and a scheduler. See [operations](../../HUMAN_WORK.md#authoring-a-shared-queue).
5. Local boundaries and restart were exercised as above. No release claim.
   The command below exited 1 because the frozen engine tree includes
   flow_rules.rs and the three new files in crates/compiler/tests/work.
   The next grouped packaging run must qualify those sources and run the
   full workspace, audit and installation gates. Preserve existing pins.
6. No legacy code was deleted. See the [migration ledger](../../prs/MIGRATION-MATRIX.md)
   and [rollback](../adr/0059-human-work.md). Old approvals and originals
   must remain accessible until PC-17 proves parity.

```sh
cargo run --offline --locked -p fastgentic-distribution -- check-sources
```

The signed pair passed in 866.44 s including guest compilation and restart.
Read-only SQLite checks after exit confirmed five revisions with two approvals
in the sale and three revisions with rejection in the discount case. Each
had one terminal receipt. The final outputs were approve with released=true
and reject with released=false respectively.

## Independent acceptance

Local engineering acceptance on 20 December 2026 for
`e5024569c90ce26349ee94b96cbfe7f8434679f9144585a952281420e5132f3a`.
Independent reviewer pc09_review confirmed the corrected receipt check and
reran the SQLite suite with nine passes. The ignored browser test ran
separately as recorded above. The reviewer matched eight input hashes, 40
screenshots, nine screen exchanges and both application binaries with their
locks and resource records. Direct inspection of both closed databases
confirmed the votes and one event each. Gitleaks scanned six local commits
with no findings. This acceptance covers the owner-approved scope only.
Native requalification is still required before packaging.
