# Complete example and legacy migration matrix

Use the [backlog map](BACKLOG.md) for ownership. Keep the immediate release repair separate from full PC-17 acceptance. Initial inventory from PR #76; PC-00 must expand it to **every tracked entrypoint**, template, manifest, shell/JS/Python launcher, worker, test, dependency, compiled asset and historical source referenced by build/CI/docs. Distinguish test-only fixture from deployed runtime. This list is not authority to delete paths blindly.

| Example / scope | Target | Owning brief | Required parity / retirement gate |
|---|---|---|---|
| Hello (init template, examples referenced in docs) | minimal JSON echo | PC-15 | Build/invoke/export, CLI launch, invalid JSON stays last good; no duplicate starter |
| examples/invoice (+ AI, MCP, approval workspace) | signed invoice app with record, deterministic validation, generic agent, RAG, independent human approval | PC-15 | Real approval vs caller flag, fraud/duplicate, invoice policy RAG, denial/replay/restart, shared UI and MCP; retire bespoke approval workspaces and preparation scripts |
| examples/onboarding | one shared JSON app | PC-15 | Multi-step tasks, attachments, eligibility, peer review, assignment/timeout/resume; generic catalogue |
| examples/toy, parallel, infrastructure, demo-models | minimal extension, child execution, provider/profile and model-fixture teaching/test samples | PC-15 | Existing extension conformance, signed profile, resource and parallel tests preserved; no unnecessary app frontend, consolidate model/fixture setup |
| examples/embedded-headless, embedded-react, embedded-react-native | thin generic SDK samples | PC-12 / PC-15 | Same signed application, headless/React/RN contract, actual qualified native target or documented pending; no embedded credential or independent domain business code |
| examples/network | one network app + realistic test MCP provider | [PC-16 evidence](../docs/evidence/PR-PC-16.md) | Topology, case/alert event, permissioned playbooks, evidence, agent triage, deterministic check, engineer assignment, external tool, escalation and signed resume. Retire active protocol/website variants after parity. |
| examples/travel (centre, approval, MCP, suppliers) | one travel app + test supplier | [PC-16 evidence](../docs/evidence/PR-PC-16.md#independent-local-fare-review) | Flight cancellation, alternatives, policy retrieval, pricing, manager decisions, idempotent booking and outage recovery. Retire the centre server, custom frontend, native domain worker and per-step subprocess and SQL polling after parity. |
| Home-buying workspace evidence review | assigned matter and revision determine immutable sources in the shared collection | PC-10 | [Signed browser and access checks](../docs/evidence/PR-PC-10.md#live-workspace-qualification). Retain old data for pinned executions and the separate buyerfirmadvice client until PC-17 parity. |
| examples/house-buying (all coordinator, portfolio, signing, clearance, research, funding, sellerfirm, portal, transport and legacy worker) | one shared webchat with [human and digital-worker policies](done/PC-17-house-buying.md), signed application set for independent firms | PC-17 | Full fresh sale, new offer, renegotiation, funding/gift, private legal RAG, tracked DOCX/PMD, independent signatures, A2A, open enquiries, conflicting dates, legal authority, fraud hold, simulated completion/registration, recovery and migration; retire legacy portal and relays only after all gates |
| examples/federation | generic A2A/delivery tests and reusable independent organisational onboarding/authority | PC-12 / PC-17 | Distinct identities and scoped events/resources, duplicate/revoked/unknown recovery; no app-specific production relay |
| examples/scenarios | [Shared Rig evaluation plans and signed driver](../scripts/evaluation/README.md) for sale and discount. Retain protocol drivers for real service behavior | PC-11 / PC-17 | Preserve meaningful negative/branch tests (including withdrawal, SLA and untrusted documents), no recording mistaken for live |
| examples/explorer | Operations Centre, generic signed observer queries | PC-19 | Same host/renderer, role-separated live graphs/metrics/audit, operator denial and approved controls; remove bespoke explorer adapter / dependence on prepared house worker |
| new examples/cpq | one configurable CPQ, four synthetic datasets | PC-18 | Same definition/component hash across datasets in compatible environments; complete quote → order and all cross-capability gates |
| scripts, CI gates, docs, demo publication manifests, historical package links | generic Rust CLI build/prepare/run/watch/export/activate; test-only scripts allowed | PC-13 / PC-20 | Installed, compatible fresh demos; all active references removed before deleting old production code; keep CI evidence and historical release assets |

## Legacy ledger

The [accepted PC-00 path ledger](../docs/evidence/pc00/ledger.tsv) and [reference candidates](../docs/evidence/pc00/references.tsv) freeze the baseline. Each owner must resolve dynamic callers and document the decision before removing anything.

For every entry: path(s), owner, current caller(s), purpose, baseline LOC/language/runtime dependency, replacement app/extension/provider, test IDs and evidence, supported old install/session scope, migration or recovery plan, deletion condition, exact deletion commit or retained-exception issue and owner/deadline. Use statuses keep/reuse, migrate, test-only, retire-after-parity, explicitly-retain-supported, blocked. Audit all transitive references, release packages and workflow artifacts before removal.

**Do not delete:** prior signed releases and provenance, historic PR/evidence docs, retained execution/checkpoint data, private keys, old session dirs, legitimate independent regression tests, third-party licence data, or supported rollback inputs. Archive briefs only after acceptance; never archive active duplicate implementation. Retain minimum compatibility readers/adapters only when supported old execution or rollback requires them; prove compatibility and state sunset/owner. No wholesale deletion of existing examples until equivalent real coverage lands.

## PC-01 dependency and runtime scope

[Qualification](../docs/evidence/PR-PC-01.md) documents the removal of
per-invocation relinking and the prior unbounded component lookup map.
Keep original releases and execution pins. Process rollback discards
prepared state. No app, provider or session is retired. The unqualified
PostgreSQL direct build stays excluded. PC-07 owns the isolated provider,
PC-08 the native Rig boundary, PC-12 the protocol SDKs and PC-14 the
remaining performance and persistence checks.

PC-02 extends the existing signed Explorer observer and the shared execution journal. Preserve outbox, old histories and the separate protocol audit until PC-19 demonstrates parity for the remaining operator surfaces. [Local evidence](../docs/evidence/PR-PC-02.md) records the limits.

PC-03 adds the first business event adapter in crates/events. There is no previous business subscription store to migrate or delete. Retain components/providers/jetstream for its P3 job and blob responsibilities until a P3 replacement passes the same component, resource and consumer tests. PC-07 owns direct general record mutation outboxes. PC-12 owns network-facing integrations. [Recovery and coexistence](../docs/adr/0053-business-events.md).

## PC-04 identity boundary

Native ingress, the resident host and the client SDK share the [external identity profile](../docs/operations/oidc.md).
Production federation excludes static fallback. Keep the existing isolated local identity and
Vault grant paths for their own deployments. The optional provider owns accounts and sign-in.
No existing application login was deleted in this slice. PC-12 and PC-17 own retirement of
onboarding and portal invitation paths after equivalent principal, recovery and tenant checks.
PC-05 consumes verified attributes for policy. PC-13 owns distribution qualification.

## PC-05 policy boundary

The resident gateway, event operator and kernel dispatch share the
[signed authorization profile](../docs/operations/authorization.md).
Keep existing signed application checks for monetary, ownership, assignment
and revision semantics. No business-specific approval parser was removed.
PC-07 owns declarative row filters, PC-08 scoped model tools and PC-09
durable assignment and approval UX. Each must demonstrate its provider
enforces the declared resource before retiring the existing behavior.
PC-13 owns installation and persistence of operator revision floors.

### PC-06 · flow calculations

The shared records guests now validate and execute versioned pure bindings.
[Pricing](../crates/compiler/tests/rules/pricing.json) and
[scheduling](../crates/compiler/tests/rules/schedule.json) use the same
engine. Retain the checked integer add action and literal branch for
existing signed definitions. No bespoke pricing parser was found in the
shared flow path. PC-15 owns example migration after output, permission
and restart parity. PC-17 owns release registry promotion. Keep historical
guest binaries pinned for outstanding waits. [Qualification](../docs/evidence/PR-PC-06.md)
records the candidate pins.

### PC-07 · portable record plans

[Legacy inventory](../docs/evidence/pc07/legacy.tsv) lists standalone SQL,
embedded SQL and potential schema drivers at the PC-06 baseline. Retain
current signed bundles, operator bindings, migration history and user data.
The [invoice plan](../examples/invoice/records.json) demonstrates a new
signed write. It does not change existing invoice installations.
[Stock](../crates/compiler/tests/records/stock.json) demonstrates unrelated
reuse. See [qualification](../docs/evidence/PR-PC-07.md).

The owner transferred all legacy SQL migration, parity checks and retirement
from [PC-07](done/PC-07-system-of-record.md) to [PC-15](done/PC-15-small-examples.md)
on 20 December 2026. On 22 December the owner reassigned the 140 home-buying
statements and callers to [PC-17](done/PC-17-house-buying.md#mandatory-legacy-conversion)
and the 20 travel statements, one network statement and their callers to
[PC-16](done/PC-16-network-travel.md#mandatory-legacy-conversion). The six other
files and shared caller inventory remain in PC-15. Each domain retains
all conversion, parity, recovery and retirement requirements, including
paths in shared packaging and federation. PC-17 coordinates sales cutover.
Before removing each file, trace dynamic installation, verify old-session
resume, rehearse a read-only export and scoped import, compare reference
and event history, and verify recovery. Shared sales need authorized
cross-principal access, conditional uniqueness and atomic status audit.
Travel needs guarded state transitions. No implicit reassignment of old
rows to the importing actor is allowed. Keep test fixtures for separate
protocol, deployment and rollback coverage.

### PC-08 · Model workers

Local review passed at `3b1b432` on `pc/08-completion`. Frozen source
`7db5a19` requires separate distribution qualification.

The [signed worker](../examples/workers/README.md) accepts typed tool
parameters or a cited assessment. Invoice now uses the assessment mode.
The former agent guest and its example extension were removed. Compiled
applications retain their original artifacts. The config-backed tool guest
shares the tool evaluator and preserves constant proposals only for prior
consumers. Remove that entry point once existing consumers migrate and
their executions drain. The invoice model protocol remains available for
signed assessments. The 0.44 adapter and continuation data stay isolated
for pinned releases. See [qualification](../docs/evidence/PR-PC-08.md).

### PC-09 · Work queues and approvals

The [shared implementation](../docs/evidence/PR-PC-09.md) adds a flow
step and reuses the workforce database, timers and webchat catalogue.
Retain components/providers/sqlite/src/workforce.rs, the existing review
and signature paths and sdk/embed/workspace-documents.tsx for signed
legacy consumers. The two new workflows use text evidence. They cannot
stand in for the five-role sale or independently signed DOCX and PMD.
On 20 December 2026 the owner assigned this live integration and retirement to PC-17.
Before retirement, verify original bytes, counter-signatures, peer authority,
revocation and unchanged historic approvals through installation, restart
and rollback. Keep supported old releases pinned. No deletion yet.

PC-15 retains `scripts/invoice_eval.py` for the model probe in `scripts/probe-invoice-model.py`. Retire it when generic plans reproduce invoice extraction and embedding comparisons with the same labels and negative fixtures. PC-11 covers shared business outcomes and does not replace these measurements.

### PC-12 interfaces and recovery

Keep the embedded examples as independent packaging clients and the federation clients as interoperability fixtures. The [receiver rehearsal](../docs/evidence/PR-PC-12.md#independent-acceptance) recovered both original acknowledgements after a restart. Keep generic receiver supervision for durable delivery. PC-17 owns replacing sale-specific wiring after the five-role sale passes with the shared contracts. The shared SDK and renderer own schedule controls and signed tasks.

### PC-13 installation status

The invoice starter now derives its initial SQLite schema from the project
record definition and declared starter rows. The installer catalogue uses
the same source registration as the source builder. The older signed
tool seed still supplies local infrastructure and native tools. Its
registry is no longer an installer input. Keep travel and buyer funding
on their existing prepared schemas until PC-16 and PC-17 respectively prove
data and behavior parity. The remaining installed-profile and policy
qualification belongs to PC-13. See [the evidence](../docs/evidence/PR-PC-13.md).

The six-target installer rehearsal at `42b5647` and the Apple Silicon
timer recovery test passed. Retain the prepared paths above. Verify
production secret rotation, operator policy rollout and the packaged
Rig adapter before retiring their existing installation paths.

[Local provider qualification](../docs/evidence/PR-PC-13.md#installed-adapter-and-secret-changes)
now covers signed OCI delivery of the optional Apple Silicon Rig adapter,
running adapter rotation with synthetic HTTP, disposable Vault with signed
SQLite and ingress startup across operator selections. Keep optional
provider configuration external. The deployment operator still needs to
demonstrate the supported private profile with persistent external state.

### PC-14 preparation reuse

Watch validation can share the resident engine and its bounded index of
verified code. The independent registry, signature checks and standalone
activation remain necessary. No released artifact or migration path is
removed. [PC-14 local timings](../docs/evidence/PR-PC-14.md#local-decision) were repeated after PC-13 acceptance. PC-17 retains integrated performance qualification.

## Installer lifecycle handoff

[PC-13](done/PC-13-lifecycle.md) owns the verified local and installer lifecycle. [PC-20](PRs/PC-20-cutover.md#mandatory-private-deployment-exercise) owns live operator verification before production. Retain previous releases and operator policy state through recovery.

[PC-15.5](done/PC-15.5-self-describing-applications.md) owns WASM discovery, JSON settings, scoped secrets, signed startup migrations and independent delivery for existing examples. [Local acceptance](../docs/evidence/PR-PC-15.5.md#local-acceptance) satisfies the common prerequisite. PC-16 through PC-19 retain their domain migration and retirement responsibilities.

### PC-15 local qualification, 24 December 2026

The [local evidence](../docs/evidence/PR-PC-15.md#interrupted-worker-exercise)
covers webchat, the headless work client and two signed workflow parents
using one resident gateway. The shared inbox fixture uses synthetic
records. The [invoice starter](../docs/evidence/PR-PC-15.md#invoice-compatibility)
derives its v1 statements from JSON. The SDK and network packages share a
typed JSON seed. The original six SQL inputs are compatibility fixtures
at their frozen source paths. Existing installed recipes stay pinned. PC-16 owns
the network reader. [PC-15 local acceptance](../docs/evidence/PR-PC-15.md#local-acceptance) covers the six retained compatibility inputs. PC-16 and PC-17 retain their domain migrations.

## PC-15.5 portable delivery

The [publication catalogue](../scripts/demos/catalog.json) has six webchat demos.
Fastgentic 0.5.4 prepared Review Desk, Shared Inbox, Network, Travel and
both house-buying modes. See the [operator guide](../docs/operations/self-describing-demos.md)
and [qualification results](../docs/evidence/PR-PC-15.5.md#three-source-comparison-on-26-december-2026).
Explorer is outside this catalogue. Keep legacy releases and compatibility
fixtures available. Delivery checks do not retire the 21 Network and Travel
SQL files or the 140 house-buying SQL files. PC-16 and PC-17 own those
migrations and the corresponding recovery checks.

### House-buying recovery decision, 2 January 2027

The [installed sale checks](../docs/evidence/PR-PC-17.md#local-acceptance-of-delivery-and-retained-sales)
supersede the prepared buyer funding requirement for local synthetic sales.
Both packages use the shared provider and record plans. All 140 transferred
SQL sources are retired. Keep released artifacts and recovery readers
for the owner-assigned PC-20 customer and operator checks. The synthetic
ownership mapping has no authority over live data.
