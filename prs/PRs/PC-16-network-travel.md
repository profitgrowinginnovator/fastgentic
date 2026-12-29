# PC-16 — Migrate network and travel applications

**Depends on:** PC-11, PC-12, PC-13, PC-14, PC-15, PC-15.5

**Local synthetic journeys passed** — The owner approved both prototypes and implementation.
The [local evidence](../../docs/evidence/PR-PC-16.md) and
[21-file ledger](../../docs/evidence/pc16/legacy.tsv) track remaining gates.
The owner accepted the Network and Travel gallery. The 33-device replay passed with explicit test ownership. The owner selected synthetic assignments for local qualification and
retained historical paths for real data. The synthetic supplier recovery
test verifies a lost response after commit. The [local acceptance record](../../docs/evidence/PR-PC-16.md#local-authorization-and-recovery-qualification--29-december-2026)
covers signed ingress, actual local inference, protected synthetic adapters
and caller disposition. X1 and X2 cover real data and operator environments.
Performance remains deferred.

The independent manager handoff is qualified for the local synthetic
[Travel preview](../../docs/demos/network-travel.md#travel-approvals).
The [review and test results](../../docs/evidence/PR-PC-16.md#independent-local-fare-review)
cover both outcomes and a rejected stale decision. The [source package](../../docs/evidence/PR-PC-16.md#scoped-discovery-and-simultaneous-delivery--29-december-2026)
now discovers live waits under the manager grant. Only the fictional
labels and fares remain public. Supplier integration and historical
cutover are separate.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Mandatory legacy conversion

On 22 December 2026 the owner transferred all 20 travel and one network SQL files
from PC-15 with their embedded, dynamic, installer, federation and
packaging callers, wherever located. Use the [baseline ledger](../../docs/evidence/pc07/legacy.tsv)
and [migration matrix](../MIGRATION-MATRIX.md). These checks block acceptance.

- [x] Trace every caller and newly discovered path. Replace bespoke queries
  and schemas with shared record plans or reusable capabilities. Record
  evidence and disposition by file. Prove guarded travel transitions in a single transaction and network projection parity.
- [ ] Verify tenant isolation, explicit historical ownership and grants.
  Denied or conflicting writes must leave records and events unchanged.
- [ ] Rehearse backup, read-only export, scoped import, replay and rollback.
  Compare rows, references and event history, verify pinned sessions resume
  and retain signed releases and operator bindings. Retire old paths only
  after independently reviewed behavior, data and recovery parity.

## PC-15.5 compatibility

Recheck [shared capability tests](../PC-15.5-CAPABILITIES.md) A, B, C, E, F, G, H and I against the installed runtime and the domain journeys below. Include operator diagnostics from J for the workflows under test.

Apply [PC-15.5](../done/PC-15.5-self-describing-applications.md) to every supported variant. Test local and GitHub sources, generated templates, interactive and unattended settings, validation without mutation and recovery from invalid upgrades. Record exact digests and results in this milestone’s evidence.

- [x] Network declares the alert source, inventory and playbook references, scoped connector, diagnostic limits, Rig route and three operator sessions through its signed components. Verify a simulated alert needs no device key. A protected connector must declare its own credential and fail closed without a grant. Test missing knowledge, duplicate alerts and restart without modifying devices.
- [x] Travel declares the itinerary seed, policy, supplier adapter, optional inference and passenger and manager workspaces. Prepare four isolated passenger sessions and a manager queue. Verify simulation needs no supplier credential, protected adapters require scoped references and a missing or invalid credential cannot trigger a booking. Preserve pending approvals and idempotency through migration and rollback.
- [x] Publish Network and Travel independently. Verify signed startup migrations on the installed CLI, unchanged renderer and separate delivery selection. Keep the SQL and domain parity checks below.

## Objective

Convert realistic network operations and travel disruption to declarative event-driven applications.

## Inspect and reuse first

examples/network and examples/travel, all subprofiles, real/simulated adapters, travel isolation evidence; existing RD-13.

## Implementation scope

- Network: declare typed inventory, incident, health/diagnostics, procedures and actions; business event from approved synthetic alert, correlate/query knowledge, agent recommends, deterministic rules assign severity/escalate, human approval for privileged action, track incident and notifications. Use generic connector capability and no real device modification in demos.
- Travel: declare booking/itinerary, disruption, alternatives and passenger preference records; event updates triggers deterministic eligibility and agent explanation/search, human or user choice and approved rebooking effect, notification/escalation; preserve session isolation. Explicit synthetic travel provider and no actual booking/payment in default demo.
- Configure each domain through JSON, seeded records/documents, generic shared renderer, capability catalogue and policy. Preserve relevant legacy variants from inventory; new domain events use PC-03.

## Acceptance criteria (all applicable mandatory)

- [x] Clean network demo: alert creates incident, joins inventory/playbook, produces grounded evidence and approval before action, emits resolution or escalation, audit and negative tenant/duplicate event/restart checks.
- [x] Clean travel demo: disruption creates case, retrieves alternatives, explains grounded constraints, waits for decision, executes simulated idempotent change, displays new itinerary; deny invalid/stale approval and isolate concurrent passengers.
- [ ] Both use same unchanged runtime/SDK and policy framework; document simulated versus external real endpoints. Re-run prior isolation and full happy/negative scenarios, plus eval scores, latency and traces.
- [ ] Each inventoried profile/variant has explicit equivalence or agreed bounded retirement, no hidden prepared worker path.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [ ] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Retire application-specific handlers/launchers/legacy travel worker and duplicated UI after isolation/parity. Preserve fixtures and published compatible artifacts.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-16.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
