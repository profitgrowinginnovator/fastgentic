# PC-20 — Final deletion, migration, deployment and release challenges

**Depends on:** PC-15, PC-16, PC-17, PC-18, PC-19

**Planning status:** Approved scope. Acceptance pending.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Complete v4 simplification and independently prove an installable generic platform across all examples.

## Inspect and reuse first

Full PC-00 inventory and migration matrix, existing RD-15/16 and new gates, dependency decisions, source and capability graph, CI/release workflow and every evidence report.

## Implementation scope

- Check every carried gate in the [backlog map](../BACKLOG.md), including RD-15 multi-principal scheduling and the PR-25–27 discovery, schema and export tests. Record outstanding deployment approvals explicitly. Hand off stable contracts to [worker authoring](../AUTHORING.md) after acceptance.
- Review every example/variant/template, legacy binary/module/feature/route/launcher/config/SQL and dependency. Require ledger mapping with equivalence evidence, deprecation/support decision, storage/schema migration, in-flight signed artifact handling and rollback. Delete dead or superseded active source and Cargo/npm features/dependencies, obsolete docs and CI jobs; retain historic artifacts/evidence and explicit isolated compatibility reader where required. Scan executable references and build/runtime dependency graph; no silent wrapper around old engine.
- Produce clean candidate install and local/disposable supported deployment qualification including optional Rauthy, broker, PostgreSQL, telemetry profile and cloud deployment only with owner authorization. Verify backup/restore, atomic component deployment, rolling upgrade, secrets/key rotation, rollback and recovery with waiting digests and durable SoR/events. Test both local and representative production profile; do not claim cloud success from mock.
- Run cold/warm performance suite, all examples and CPQ four-industry challenge, shared UI, audit, authn/authz, events, Rig eval and security regression; quantify code/dependency/image/operational simplification. Update README, architecture, catalogue, release notes, example quick-start and supported versions/limits. Request only owner-approved merge/tag/publish under actual repository workflow.

## Acceptance criteria (all applicable mandatory)

### House-buying customer and operator verification

The [owner-approved transfer](../../docs/cleanup/completion.md#performance-and-external-gates)
covers the external parts of X1 and X2 for PC-17. These checks precede
real cutover. Approval to transfer work grants no access to customer data.

- [ ] Have the data owner independently review the mapping and digest for
  historical ownership, tenants and operator grants. Rehearse export,
  import and rollback on private read-only source copies. Quarantine
  ambiguous records. Verify original document hashes, pending decisions
  and signed history before retiring any final recovery path.
- [ ] Exercise approved endpoints with separately operated firm infrastructure,
  protected inference and scoped credentials. Record redacted authenticated
  traces and denial on missing or revoked permissions. Make no real transfers,
  bookings or changes to business records.

### Mandatory private deployment exercise

- [ ] Before production, the deployment operator must complete the
  [exercise transferred from PC-13](../../docs/evidence/PR-PC-13.md#local-and-installer-acceptance)
  on an approved private environment. Use the candidate installer, external
  durable storage, workload identity and an operator-owned signed policy
  selection outside the release. Record the exact artifacts and identities
  by reference only. Demonstrate an allowed request and a durable wait.
- [ ] Follow the [rollout procedure](../../docs/operations/authorization.md).
  Drain all old replicas, promote the new signed policy, verify health and
  demonstrate revocation on every serving replica. Refuse stale policy and
  conflicting writers. Interrupt rollout, recover and resume the pinned wait.
- [ ] Roll back application code without discarding intervening transactions,
  duplicating effects or restoring revoked access. Preserve the selection
  through backup recovery. Record redacted evidence and independent review.
  Missing environment, local-only simulations or a dry run keep production blocked.

### Integrated cutover checks

- [ ] Every inventory row marked migrated or justified isolated fixture, with actual command/qualification, owner-reviewed deletion or retention rationale; no unresolved legacy runtime dependency in active deploy/CI. CI scans fail on resurrected forbidden entrypoints; clean cargo/build/test/package, relevant SDK tests and signed P3 verification.
- [ ] From fresh machine, execute all applicable examples via common CLI; generic CPQ exact golden outcomes in four industries; home buying integrated multi-role, event-driven network/travel, genuine agent evals and human approval. Verify same host/frontend artifact digests across examples and compatible CPQ dataset digest.
- [ ] Unchanged host/renderer after JSON-only changes across records, flows, agent, human, RAG, event, policy and UI; old/new pinned executions, recovery and migration proven with audit. No hand-edited DB/prepared profile. Security and mandatory deterministic gates 100% pass; report actual failed/skipped/live gates and don't declare completion while required gate open.
- [ ] Local profile no mandatory external service; supported production profile actual integration (where approved), resource/perf reports vs PC-00, SBOM/license and dependency diff, backup/restore and documented rollback. Exact-head independent reviewer signoff, final owner approval; release/publication only after explicit authorization.

- [ ] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [ ] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Delete inventoried obsolete active implementations and obsolete runtime dependencies; separate temporary compatibility by explicit owner/expiry and tests; no data or historic evidence destruction, no unapproved release.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-20.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
