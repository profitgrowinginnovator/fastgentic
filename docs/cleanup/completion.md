# PC-16 and PC-17 remaining acceptance work

## Local decisions

The owner accepted current performance for PC-16 on 30 December 2026 and
[PC-17](../evidence/PR-PC-17.md#local-acceptance) on 2 January 2027.
The planning rows below are historical. PC-20 retains live customer
and operator verification.

## Previous priority · 29 December 2026

The owner parked benchmarking. P1–P7 and the benchmark environment work in
X3 are on hold. No performance gate has been passed or waived by that
decision. Continue the functional, migration, security and recovery work
independently. See the [current qualification log](qualification.md).

## Two-hour acceptance review · 29 December 2026

Use one evidence pass for both briefs. This is a time budget for a decision
on each gate. The original estimates below overlap and do not predict elapsed
time. Keep the row IDs as an index. Only S1, H1 and H2 have complete local
evidence in the [qualification log](qualification.md) at 430427bd.
Of the other 51 rows, 17 describe code changes, 23 describe proofs, six
cover performance work (including one conditional repair), three depend on
external inputs and two require owner decisions.

| Budget | Work and stopping rule |
| --- | --- |
| 15 min | Compare existing package, CLI, provider and browser digests against the claim being tested. Reuse matching signed installation, rollback, decision, layout and sale evidence. Never rerun a whole journey to recheck documentation. |
| 35 min | PC-16 first. Combine duplicate requests, conflicts, peer call counts, final records and participant isolation in the two installed browser runs. Check the 21 legacy dispositions against actual callers. Preserve the distinction between the installed simulation and standalone connector evidence. |
| 35 min | PC-17. Reuse both five-tab runs and the full sale receipts. Inspect the worker pickup boundary, signing authority and historical callers. Run a targeted test only where the deployed route already exists. A browser-driven simulation cannot prove unattended pickup. |
| 20 min | Cross-check migration and performance evidence once. Compare test scope before calculating a speedup. Skip incompatible benchmark runs and record the exact missing inputs. |
| 15 min | Record pass, failure or missing evidence for each mandatory criterion. Review changes at the exact head. Carry forward only uncovered work, with its existing row ID. |

### Limits on acceptance

- PC-16 still has 21 [retained SQL dispositions](../evidence/pc16/legacy.tsv).
  The scoped Network readers, standalone Travel, approval and Centre use
  shared plans in fresh source builds. The compatibility fixtures remain
  for historical data and rollback. Installed webchat proved private
  assignment discovery, signed diagnostics and in-app recovery. The signed
  Network inference and Travel supplier crash checks use separate source
  fixtures. See the [local controls](../evidence/PR-PC-16.md#local-authorization-and-recovery-qualification--29-december-2026).
- PC-17 has 133 active SQL files after seven retirements. Compare
  callers before counting migrations. [Browserless pickup and revocation](../evidence/PR-PC-17.md#h4--installed-worker-revocation-and-restart) passed for enrolled submissions. The owner accepted the 101 displayed screens. The [package inventory](../evidence/pc17/package-sql.tsv) identifies 47 retained SQL files used by the installed packages.
- [Mac startup results](../evidence/pc16-17-performance/parallel/README.md)
  cover 20 successful starts. The matched full-workflow baseline, container,
  internal phase timings and independent reproduction are still required.
  Docker reported ARM64, eight CPUs and 12,792,967,168 bytes on 29 December.
  The local benchmark directory lacked native Linux PMD. The available
  webchat PMD is a macOS executable.
- The approved PC-20 transfer below is limited to PC-17 real customer and operator verification.

## Original estimates

The original assessment covered two open milestones. It follows [cleanup and controls](README.md)
at 00d54236. This is the original plan. See [qualification progress](qualification.md) for subsequent results.
The estimates are focused engineering time for one bounded change and its
targeted check. Waiting for hardware, review, external services or approvals
is excluded. A failing parity comparison keeps that path supported.

| Workstream | Tasks | Focused minutes |
|---|---:|---:|
| Shared | 10 | 615 |
| PC-16 | 9 | 645 |
| PC-17 sales | 23 | 1620 |
| Performance | 7 | 435 |
| External | 3 | 165 |
| Closeout | 2 | 75 |
| Total | 54 | 3,555 |

The 59 h 15 min estimate includes the conditional 60-minute P6 repair. It is a planning estimate, not an elapsed deadline. Owner and external rows estimate preparation and verification time only. Start with S1 and H1. Reuse proof whenever the exact signed inputs match.

## Evidence and test conventions

- **N** means [PC-16 evidence](../evidence/PR-PC-16.md), especially installed peers, 33-device readback, supplier response loss, independent decisions and the 28 December recovery rerun. [Brief](../../prs/done/PC-16-network-travel.md) lines 22–81. Independent publication and owner gallery approval stand. Reuse the installed runs on 4d4532a4 and the current 12 restored paths per app.
- **H** means [PC-17 evidence](../evidence/PR-PC-17.md), especially installed sale rehearsal, five-role recovery, scoped sale packages and two human participants. [Brief](../../prs/done/PC-17-house-buying.md) lines 12–194. Retain manual, interactive and earlier hands-free results. Simulation confirms fictional receipt paths. It cannot establish that a delegated worker will process new work with its tab closed.
- **S** means the [shared capability matrix](../../prs/PC-15.5-CAPABILITIES.md). A–C and E–J apply to both. D is mandatory for PC-17. For each row compare the full linked assertion, including denial and crash paths, against the actual installed package. Reuse valid passing cases with matching inputs and add only missing assertions. Never infer missing product code solely from missing proof.
- **P** means the [installed measurements](../evidence/pc16-17-performance/parallel/README.md), [older Linux results](../evidence/pc16-17-performance/README.md) and cleanup controls. A different install, workload or cache state cannot establish a speedup.
- **L** means `node scripts/check-migration-inventory.mjs --statement-callers`. **R** means `cargo test --locked -p fastgentic-compiler --test records_catalog`. **F** means `cargo test --locked -p fastgentic-compiler --test flow_rules`. **Q** means `node --test scripts/orchestration/retirements.test.mjs`. **J(app)** means the exact [signed package command](../evidence/pc16-17-performance/parallel/journeys/README.md#reproduction) with that descriptor and fresh synthetic home. Use FASTGENTIC_TEST_INTERACTIVE=1 for assisted unless stated otherwise.
- **T(id)** expands to `node --test --test-name-pattern="^$id$" sdk/tests/acceptance.test.mjs` with the shell variable id set to the exact row ID (for example `id=N1`). This is a **planned** named assertion in the existing SDK test suite, absent today. Add each named case as part of its row, reusing the existing client, fixture and audit helpers. Run against disposable signed installs and an independent observer, never a new product runner. Require one matching pass, fail on zero tests or missing prerequisites. For destructive recovery use copies only. No product flags or alternate business paths. Where the row specifies a second command, both are required.
- Types are **proof** for missing test or reconciliation evidence, **code** for a change to a known remaining path, **perf** for measurement or a threshold miss, **owner** for human decisions and **external** for real data or infrastructure. Each row lists its dependencies. Subject to the [delivery contract](../../prs/DELIVERY-CONTRACT.md), retain base/head, commands, environment, input and output digests, raw results, skips and failure owner in the corresponding evidence record.

## Shared checks

| ID · type · min | Existing evidence and gap → smallest change | Test and measurable exit | Needs |
|---|---|---|---|
| S1 proof 45 | S A, N/H demo.json and CLI discovery. Cross-source matrix incomplete. Add descriptor round trips for local and GitHub sources, interactive and unattended settings, optional providers and empty templates. | T(S1). Four apps, identical declared requirements per source, no stored invites, invalid settings leave zero mutations. | Pinned signed packages and read access |
| S2 proof 60 | S B, startup migrations and tests/signed_activation.rs. Inject interrupted operator upgrade, grant and schema drift, competing stale writers. | T(S2) + R. Restore or resume before invitations, exactly one commit with matching receipt and outbox, old wait resumable. | S1 |
| S3 proof 60 | S C, scoped sale packages and private decisions. Compare server projections on list, get, search, report, export, event, mutation and delegated access. | T(S3). Same revision for entitled readers, zero restricted fields, denied writes leave row and event hashes unchanged. | S1, separate principals |
| S4 proof 75 | S E, inbox and fixed local assignments. Test dynamic discovery without a prepared offer directory, concurrent pages, claims, reassignment, revised evidence, expiry, revocation and reconnect. | T(S4). One claimant, renewed offers only for current eligibility, bounded case timeline restores after restart. | S3 |
| S5 proof 75 | S F, crates/events and record outboxes. Exercise signed ingress, duplicates, ordering, timers, delayed notification, crash between commit and delivery and reconciliation. | T(S5) + F. One correlated effect per tenant key, no lost event, uncertain delivery held for reconciliation. | S2 |
| S6 proof 60 | S G, records and rule tests. Add effective-date, ambiguous lookup, typed joins, stable pagination, totals, rates, rounding and currency boundaries to signed cases. | T(S6) + R. Exact expected totals and pages, ambiguous and overflow cases rejected without mutation. | S3 |
| S7 proof 75 | S H, standalone model and six H findings. Trace signed flow through Rig and bounded tools into pinned citations. Inject stale, hostile, low-confidence, conflicting and timed-out results. | T(S7) + F. Real inference trace per permitted route, no forbidden tool calls, named human escalation and no privileged model approval. | Local model and scoped grants |
| S8 proof 60 | S I, N historical reads and H document receipts. Replay oversized history through protected references with a missing and a corrupt object. | T(S8). Exact bytes, ordering, signatures, owners and release pins survive restore. Corruption fails closed. | S2, synthetic assignments |
| S9 proof 45 | S J, runtime history and process metrics. Query two scopes and compare bounded pages to observed events, queues, SLA, retries, dead letters, worker, evaluation and index health. | T(S9). Totals reconcile, stale and denied queries disclose nothing, per-case attribution excludes process totals. | S4–S5 |
| S10 proof 60 | N/H evidence and scripts/evaluation. Bind each signed workload to its rubric and baseline, separate model wait and protocol traces. | T(S10) + `cargo test --locked --manifest-path scripts/evaluation/Cargo.toml`. Four scorecards, all mandatory rubric gates pass with raw traces and latency. | S7, domain cases below |

## PC-16 domain work

[Local acceptance](../evidence/PR-PC-16.md#local-acceptance) closed on 30 December
2026 with owner acceptance of current performance. The estimates below
are historical. X1 and X2 remain separate production gates.

Use the [21-row ledger](../evidence/pc16/legacy.tsv) and [packaging changes](../evidence/pc16/packaging.json). The Travel server was removed. The centre, approval and embedded callers are separate.

| ID · type · min | Existing evidence and gap → smallest change | Test and measurable exit | Needs |
|---|---|---|---|
| N1 local diagnostics verified | Three operators exercised duplicate alerts, signed MCP inventory, diagnostic bounds, a pinned playbook and in-app completion replay. The signed source incident passed real inference and denied separate playbook, model and connector grant removals. | T(N1) + J(network). Three sessions, one incident, grounded severity, privileged action waits for authority, one resolution or escalation notification after restart, no device changes. | S5, S7 |
| N2 locally verified | [Scoped reads](qualification.md#n2--embedded-sdk-and-direct-scoped-reads--29-december) cover Explorer, the incident and the extracted SDK. Keep read_node.sql for the frozen PR-12 protocol fixture under N8. | T(N2) + L. All 33 device projections and missing-device behavior match. No cross-tenant read. | S3, synthetic map |
| N3 local queue verified | Four passengers and a manager exercised authenticated discovery, advertised alternatives, approvals, denials and isolated completion cursors. The protected synthetic supplier separately rejected missing and invalid credentials without changing either ledger. | T(N3) + J(travel). Four isolated itineraries, one eligible manager queue, no supplier credential for simulation, missing protected grant makes zero bookings. | S4, S6, S7 |
| N0 locally verified | Both Rust distributions package the signed standalone record plans. Four CLI starts passed at 040792f4. Preserve historical deployments. | T(N0) + L. Six mapped files, identical pending case and choice under restart, conflicting choices rejected. | N3, S2 |
| N4 locally verified | Signed approval research, decisions and booking passed all three outcomes. Reopened projections matched the original export hashes. | T(N4) + R. One state, event and receipt under two racing decisions. Denial leaves all three unchanged. | N3, S2 |
| N5 locally verified | The Centre profile and runtime use scoped signed operations. The 19-case comparison includes references, pending approvals and ordered events. Preserve operator-owned historical paths. | T(N5) + L. Complete ordered readback, historical owners and pending approvals match before and after rollback. | N4, S8 |
| N6 local recovery verified | Signed Centre supplier recovery passed after a lost response and two restarts. [Installed Travel](../evidence/PR-PC-16.md#scoped-discovery-and-simultaneous-delivery--29-december-2026) delivered one in-app completion per cursor. External notifications and supplier effects were not exercised together. | T(N6) + `node examples/travel/centre/recovery-check.mjs` before retirement. One flight-1930 reservation despite lost response, visible itinerary and one notification. | N5, S5, configured legacy fixture |
| N7 synthetic recovery verified | See [device and passenger qualification](qualification.md). The 33-node restore and signed Travel archives used synthetic ownership. Original session authority stays with the pinned store. | T(N7). Zero row, reference, event, owner, grant or pin differences. Unknown assignments quarantined. | N0–N6 |
| N8 compatibility retained | See [caller dispositions](../evidence/PR-PC-16.md#pc-16-caller-disposition). Fresh launches use shared webchat. Preserve frozen callers and recovery fixtures until their individual exit conditions hold. | L + Q + J(network) + J(travel). All 21 paths and RD-13 variants have parity or explicit bounded retention. No required prepared launch. | N7, independent review, X1 or approved retention |

## PC-17 domain work

The original 140 SQL files include seven reviewed retirements. The remaining
133 are divided below. These are historical obligations even where the current
signed workflow already works. For H8–H17 compare each old statement with its
current JSON operation first. Where already equivalent, change only tests,
caller references and the ledger. Apply the same scenarios to manual and
digital policies with equivalent starting facts and one unchanged SDK digest.

| ID · type · min | Existing evidence and gap → smallest change | Test and measurable exit | Needs |
|---|---|---|---|
| H1 proof 45 | H, PR #79 and [RD-14](../../prs/archived/PR-RD-14.md). Cross-index previously qualified cases, packages and role sequence. Record each unsupported variant explicitly. | L + `git diff --check`. 140 dispositions, prior release pins and every RD-14 gate linked to evidence or one row below. | Historical manifests |
| H2 proof 60 | H five tabs and sdk/tests/house-disconnect.mjs. Add private TTY invite, no-open, blocked browser, refused, reused and expired handoff, safe redirects, reload, single logout and offline return cases. | T(H2). One sale and gateway, five isolated tabs in one profile per mode, no role switch, worker invite or leaked ticket. Same property after restart. | S1 |
| H3 proof 75 | H offers and house-actions.mjs. Compare counteroffer, simultaneous decisions, stale revision, withdrawal, title mismatch, missing gift, conflicting dates and holds on the same case. | T(H3). One winning revision, receipt before next action, private funds and legal notes absent from seller and agent projections. | H2, S3 |
| H4 code 90 | [Worker delivery](../evidence/pc17/worker-delivery.md) and browser-ordered fictional steps. Connect signed incoming work to existing workforce pickup under separate firm enrolments and one writable queue owner. | T(H4). Close oversight tabs, submit fresh work, each assigned firm advances once without client impersonation. Restart and revoke one worker. Only eligible work resumes. | S4–S5, signed workforce grants |
| H5 proof 75 | H firm review, current intake and independent receiver. Race claims and interrupt review. Replace original bytes, countersign across firms, revoke peer and replay an old approval. | T(H5). DOCX and PMD preview and download match source hashes, one claimant, stale signatures denied, historic approvals verify after rollback. | H4, S8 |
| H6 proof 75 | H house-auto-delivery.mjs, house-supervised-receiver.mjs and journal-revocation.mjs. Crash either side of receipt journalling. Compare independent receiver and original artifacts. | T(H6). Exactly one acknowledged original per version. Unknown outcomes reconcile before retry, revoked credentials fail. | H5 |
| H7 proof 75 | H local findings and gift handoff. Exercise live scoped retrieval, private declaration and changed evidence under each firm's own identity. | T(H7). Exact version and passage cited, superseded findings invalid, uncertain evidence escalates, zero model signatures, exchange authorisations or money movements. | H4, S7 |
| H8 proof 60 | S D and compiler records. Exercise partial uniqueness and atomic status audit with competing assignment and reservation keys. | T(H8) + R. One winner per scope, successor after closure, old rows retained, failed transition changes neither state nor audit. | S2, two unrelated signed consumers |
| H9 code 75 | Portfolio 34, first slice. Redirect membership, workspace, matter detail, pagination and price callers. [Three ungranted readers retired](portfolio-retirement.md). | T(H9) + L. Equal role views, pagination, prices and denials at each revision. | H1, S3, S6 |
| H10 code 75 | Portfolio second slice. Replace document assets, submissions, publication, review and approval paths with reviewed records and artifact references. | T(H10) + L. Each operation and receipt matches the historical projection and H5 hashes. | H5, H9 |
| H11 code 60 | Portfolio last slice. Bind settlement tasks and check, apply and result to current approvals and input digests. | T(H11) + L. One simulated settlement on replay and restart. Changed inputs stop before effects. All 34 remaining paths accounted for. | H8–H10 |
| H12 code 75 | Coordinator 42, first slice. Replace schema, case opening, instruction, proposal, acceptance and supersession callers. | T(H12) + F. One correlated sale, current proposal only, both firm instructions retained. | H3, H8 |
| H13 code 75 | Coordinator second slice. Migrate legal checks, blockers, case status, fraud, escalation, payee, date and withdrawal transitions. | T(H13). No advance through disputed dates, failed checks, withdrawal or fraud hold. Replay preserves the latest valid owner. | H12 |
| H14 code 75 | Coordinator last slice. Bind funds, reconciliation, exchange, completion, registration and keys to signed events. | T(H14) + L. Ordered receipt chain, no duplicate effect, all 42 paths mapped. | H11, H13, S5 |
| H15 code 75 | Buyer funding 17 and knowledge 3. Retire duplicate preparation and review callers after scoped declaration and evidence parity. | T(H15) + L. All 20 mapped, matching minor units, private evidence stays with buyer firm, readiness alone crosses boundary. | H7, S6 |
| H16 code 75 | Seller firm 17 and clearance 5. Replace statement preparation and clearance callers and test cursor restoration. | T(H16) + L. All 22 mapped, equivalent proceeds, clearance and holder grants after replay. | H8, H13 |
| H17 code 75 | Signing 12 and portal 3. Redirect remaining mutable signing and private portal projections to shared queues, attestations and JSON-render. | T(H17) + L. All 15 accounted for, original signatures verify through rollback. No bespoke production portal. | H5–H6, H16 |
| H18 proof 90 | H synthetic recovery and sdk/tests/house-upgrade.mjs. Rehearse export, scoped import, replay and rollback with original documents, histories, waits and bindings from each pinned walkthrough. | T(H18). Identical rows, references, ordered events, buyer and seller histories and pending approvals. No unknown ownership inferred. | H9–H17, S8 |
| H19 proof 75 | H activation fixture. Change checklist, field, policy, task UI and subscription by JSON only. Activate one mode while the other and a pending wait remain pinned. | T(H19). New release handles new case, old release resumes wait, invalid update rolls back. Same host, gateway and frontend hashes. | H18, S2 |
| H20 code 75 | Federation, prepared worker and old task engine callers. Port unique authority, handoff, enquiry and parallel pin assertions. Remove cleared duplicate launchers, relays and screens only after reviewed recovery. | T(H20) + L + Q. No required manual bootstrap, dedicated runtime or parallel writable workforce. Every retained path has owner and exit. | H18, X1 or approved retention |
| H21 proof 75 | H and current 520/593 and 266/343 execution/effect observations. Diff role-by-role outcomes, signed policy pins, blocked actions, grants, tool traces and audit against contextual 208/275. | J(house-buying) + J(house-buying-assisted) + T(H21). Same permitted outcome through registration, explain every count delta. Real model and independent signatures where required. Synthetic funds explicitly labelled. | H3–H7, H19–H20 |
| H22 proof 60 | H activation captures and README. Fill missing real phone buyer/seller, professional, cross-party handoff, error, empty, loading and reconnect states in both themes. Verify docs and remove invite data. | T(H22) + `npm --prefix sdk test`. Both CLI walkthroughs reproducible, unchanged renderer, accessibility and visual budgets pass for both modes. | H21, approved design. Any new UI requires prototype approval first. |
| H23 reviewed | [Owner acceptance](../evidence/PR-PC-17.md#h22h23--owner-review-of-working-screens--30-december-2026) covers 40 homes and 61 sale images. | Preserve exact hashes. Additional states or changed screens require their own review. | Owner |

## Performance and external gates

| ID · type · min | Existing evidence and gap → smallest change | Test and measurable exit | Needs |
|---|---|---|---|
| P1 perf 60 | P lacks comparable full baseline and image. Prepare identical signed installs, five clients, receiver, PMD, providers, cache policy and limits. | T(P1). Two workload manifests per target. Same data and resource limits, verified process, image, CLI and package digests. | X3, baseline artifacts |
| P2 perf 75 | installed-performance.mjs measures end-to-end reads. Add phase stamps, CPU, RSS, cache bytes, external waits and separate admission, execution and edit timings to existing harness. | T(P2). Validated response, independent observer agrees with phase boundaries. No hidden prewarming. | P1, S9 |
| P3 perf 60 | P macOS control. Run empty-cache launches on reference machine for baseline and candidate, each mode separately. | T(P3). At least five per combination, each candidate ≤30 s and ≥5× improvement when comparable baseline ≥150 s. | P2 |
| P4 perf 60 | P Linux earlier misses. Repeat P3 inside matched native container including assisted and receiver. | T(P4). Same sample count and thresholds, all process and image costs reported. No emulation substitution. | P2, X3 |
| P5 perf 75 | P warm read totals cannot establish internal budgets. Measure each case per target and separate external costs. | T(P5). ≥30 samples per metric and case. Admission p95 ≤250 ms, cached edit to healthy response ≤5 s, deterministic execution ≤100 ms. Include raw data, p50/p95/p99, variance and throughput. | P3–P4 |
| P6 perf 60 | Earlier Linux results exceeded target on different workloads. Only if reproduced, isolate the largest measured startup or warm phase, correct that shared path and rerun affected series. | Repeat failed P3, P4 or P5 exactly. No worse security, memory limits or digest isolation. Stop after three failed repairs and report blocker. | Reproducible miss. Further defects cannot be costed until traced. |
| P7 proof 45 | P lacks independent matched reproduction. Independent reviewer reruns matched measurements from retained inputs. | T(P3), T(P4), T(P5) on reviewed pins. Both targets independently pass. | P5 and applicable P6 |
| X1 external 60 | Synthetic assignment approved. Real historical ownership, original operator grants and private backup evidence unavailable. Validate a reviewed mapping on private read-only copies only. | T(X1). All real owners verified or quarantined, zero inferred assignments, reversible export. | Data owner, approved digest and isolated copies |
| X2 external 60 | N/H simulations and local inference do not qualify real operator endpoints. Verify scoped read-only diagnostics, supplier sandbox, protected Rig and independent firm infrastructure without live changes. | T(X2). Authenticated traces, zero real bookings, device changes or transfers. Missing grants fail closed. | Approved endpoints, scoped credentials and independent operators |
| X3 external 45 | Earlier ARM64 Linux lacked PMD and Docker limit was 10 GiB. Obtain a supported native PMD and matched ≥16 GiB target or qualify an equivalent supported native pair. | T(X3). Both sale packages resolve all providers and the independent receiver on each target, no placeholders. | Compatible artifacts and hardware. No spend authorised by this plan. |
| Z1 proof 45 | Dependency acceptance and governance. Reconcile PC-11 through PC-15.5, all S rows, ADRs, licences, WIT, security and current ledgers with exact input hashes per milestone. | L + `cargo fmt --all --check` + `python3 scripts/check-native-boundary.py` + `python3 scripts/audit-source.py` and applicable locked test and Clippy commands from .github/workflows/quality-security.yml. Zero unexplained failures or unowned retained paths. | Applicable domain, performance and external gates |
| Z2 owner 30 | Independent acceptance for each final head remains open. Update both evidence reports and obtain review of all six constitution questions, rollback and remaining risks. | `git diff --check b83c57a2 HEAD` plus independent signed-off evidence review. Both local decisions recorded before any push. | Z1, H23, owner decisions and applicable protected delivery gates |

**PC-17 transfer approved on 30 December 2026.** The owner moved only
the real customer portion of X1 and the real operator endpoint exercise
of X2 for house buying to [PC-20](../../prs/PRs/PC-20-cutover.md).
Keep the last real-data recovery path and original signed installations.
Synthetic recovery, scoped protection, real local inference, test adapters
and signed publication evidence remain in PC-17. Performance benchmarking
remains deferred. PC-16's accepted scope is unchanged.
