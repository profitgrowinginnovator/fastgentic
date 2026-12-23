# PC-16 qualification of network operations and travel

**Partial · 23 December 2026.** The owner approved the
[desktop and mobile designs](../prototypes/pc16/README.md), implementation,
and an independent read-only review. The scope includes the 21 SQL files
and their callers transferred on 22 December. Acceptance still depends on
the [brief](../../prs/PRs/PC-16-network-travel.md) and its prerequisites.

## What works locally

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

The [manager design](../prototypes/pc16/approvals/README.md) is a
separate synthetic prototype. The passenger branch records that manager
review is needed and does not claim a notification has been delivered.

## Migration evidence and limits

The [file ledger](pc16/legacy.tsv) accounts for every network and travel
SQL file. The [packaging changes](pc16/packaging.json) are checked against
the earlier inventory. The provider test compares the legacy device
projection and rehearses a read-only SQLite snapshot of each synthetic
passenger schema, explicit owner mapping, repeated import into an immutable
archive, reference and ordered history comparison, conflict rejection and
return to the original store. It tests the two seeded happy paths. Archive
fields are bounded to 512 UTF-8 bytes. Larger histories require a lossless
representation and full operator migration rehearsal before retirement.

The PC-16 owners retain the historical SQL, workers and launchers until
each profile has parity, rollback evidence and independent review. Open
items include event ingestion and deduplication, retrieval and real model
evaluation, signed manager decisions across principals, supplier outage
recovery, policy and connector parity, and recovery of pinned sessions.
No live routing, actual purchase, paid inference, production migration or
example publication was performed. No full-workspace or PostgreSQL parity,
representative latency distribution or assistive technology result is claimed.
The PC-15 dependency remains open. No dependent milestone is unlocked.
