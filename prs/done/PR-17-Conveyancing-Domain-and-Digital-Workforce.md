# PR-17 — Conveyancing domain and digital workforce

**Status:** Completed. [Execution evidence](../../docs/evidence/PR-17.md)
**Depends on:** existing Fastgentic runtime, signed application/compiler contracts, PR-09 human work, existing PR-12 delegation and PR-15/16 improvements where available.
**Outcome:** a real, durable, testable conveyancing transaction implemented as Fastgentic applications, before adding the polished frontend.

## 1. Mission

Build the foundation of Fastgentic's flagship showcase: a fictional English freehold property sale, from accepted offer through exchange, simulated completion and post-completion registration. Showcase independently invocable deterministic flows, agentic workers, hybrid workflows, RAG, declarative SoRLa, human tasks, human-to-AI research delegation, parallel execution, timers and authenticated approval gates. Every business state shown later in a browser must originate from this implementation.

## 2. Mandatory first step: inventory and gap closure

Read `AGENTS.md`, `ARCHITECTURE.md`, `CONTRACTS.md`, `HUMAN_WORK.md`, `examples/conveyancing/application.json`, `examples/README.md`, `docs/evidence/PR-09.md`, `docs/evidence/PR-12.md`, the active CLI/SDK PRs and any travel-showcase work. Inventory real compiler/runtime support versus architecture intent; retain the existing conveyancing reference regression. Inspect current PR numbering and branch dependencies. Do not fork duplicate runtime or schema systems.

Implement any missing primitive necessary for this PR as a versioned **generic** capability/provider/adapter or SDK feature, with positive and negative non-conveyancing tests. Examples: bounded fan-out/join, typed nested invocation, durable wait/timer, versioned record command, approval gate, event/outbox, document version and ACL filtering. Do not put domain logic into the native host or compiler; no special `conveyancing` runtime branch. Preserve host/compiler digests within the supported ABI. If a truly new privileged primitive is unavoidable, document the exact blocker and propose the smallest ADR for approval; do not silently weaken guarantees or change ABI. Do all independent work rather than stopping at the first blocker.

## 3. Reference transaction and actors

Synthetic case `FG-CONV-001`: 18 Willow Avenue, fictional Surrey property, freehold, initial price GBP 625,000; buyer Sarah Thompson, seller James Wilson; initial mortgage GBP 500,000, buyer contribution GBP 125,000 including a GBP 25,000 parental gift. Survey prompts a proposed price of GBP 615,000; revised finance and settlement must be recalculated and separately confirmed, not assumed. Use a configurable demo clock, target completion date and policy versions; no dependency on today's date.

Five role identities: buyer, buyer conveyancer, seller conveyancer, seller, estate agent. Additional synthetic service identities, legal peer reviewer and specialist may exist for separation of duties; these are not substitute customer-facing roles. Buyer and seller are distinct principals. Firm membership, case assignment, skills, scope and conflict clearance must be checked server-side. For public-demo use all names, documents, addresses, accounts and credentials are fictional/test-only.

## 4. Deployable applications and ownership

Use modular JSON authoring resolved to canonical JSON and independently compiled signed WASM applications. Proposed deployment boundaries (adapt paths to existing repository conventions):

- Estate agent / transaction coordinator: shared milestone projection, accepted offer, price and dates, key release.
- Buyer firm: onboarding, funding checks, buyer-side document store, RAG, legal review, approvals, exchange readiness and settlement preparation.
- Seller firm: onboarding, property evidence, draft contracts, seller-side RAG, enquiries, approvals, redemption and completion confirmation.
- Optional reusable simulator application for search, identity, lender, signature and registration tools, with actual protocol exposure in PR-19.

Each organisation owns its own records and private documents; no cross-firm SQL reads. A shared transaction ID correlates authorised projections and messages. For PR-17, use typed application dispatch/local test transport with the same semantic contracts later mapped onto A2A. Cross-organisation authority is not inherited merely because an execution has a parent. One signed infrastructure component per profile by default, separate stores/processes where needed. No microservice per digital worker.

## 5. Declarative system of record

Define typed entities, relations, explicit commands/queries, constraints, output mappings, migrations, policies and indexes using existing SoRLa/declarative authoring. At minimum:

| Entity | Important fields |
|---|---|
| Party / Organisation / CaseParticipant | ID, role, case, authorised scopes, assignment |
| Property | synthetic address, tenure, title reference |
| Transaction / Milestone | ID, original and current price, stage, state revision, target dates, cancellation state |
| OfferRevision | price in integer minor units, proposer, revision, acceptance evidence |
| Instruction / IdentityCheck / FundingEvidence / MortgageOffer | status, version, evidence reference, approved amount |
| Document / DocumentVersion | owner, ACL, classification, immutable digest, source, version and lineage |
| PropertySearch / Finding | type, status, document citation/version, severity, reviewer disposition |
| Enquiry / EnquiryResponse | origin/destination, referenced evidence, status, deadline, response revision |
| Approval | actor, scope, decision, reason, expiry, approved document/offer/settlement digest |
| CompletionProposal / Settlement | date, participant agreement, integer money amounts, balance, verification status |
| CaseEvent / Outbox | event ID, correlation, origin, revision, outcome, delivery status |

Reuse canonical workforce/execution/artifact stores for their authoritative lifecycle rather than implementing parallel task engines or copying hidden runtime internals. Domain projections may reference task and execution IDs. Define typed inputs and complete outputs, including failure classifications, for at least `transaction.create`, `transaction.get_status`, `transaction.get_blockers`, `document.upload`, `document.get_version`, `document.compare_versions`, `enquiry.raise`, `enquiry.respond`, `enquiry.accept_response`, `offer.propose_revision`, `offer.accept_revision`, `completion.propose_date`, `completion.check_readiness`, `settlement.calculate`, `settlement.reconcile`, `exchange.authorise`, `keys.release`. Names are illustrative; map to repository naming conventions and publish an operation catalogue. No generic SQL access to agents or browser. Atomic CAS transitions, transactionally audited effects, idempotent retries, stale version denial and typed queries. Use integer GBP pence, no floating-point money. Settlement must balance buyer funds, lender funds, revised purchase price, deposits and separately modelled fees/redemption/proceeds; use fixture amounts, not real statutory tax calculations. No real payments.

## 6. Digital workers

Each worker must have explicit typed I/O, permissions, effect classification, timeout, failure handling, tests and a declared invocation path. The orchestration must actually exercise the workers; avoid unused catalogue entries.

| Worker | Execution model | Responsibility |
|---|---|---|
| Transaction orchestrator | Hybrid durable flow | Accepted offer, fan-out, joins, blockers, waiting, cancellation, milestones |
| Client onboarding | Deterministic flow | Instructions, identity simulation, consent and evidence completeness |
| AML investigator | Hybrid | Gifted-deposit anomaly, evidence requests, specialist review |
| Contract drafting assistant | Agentic | Draft from approved templates and case data; versioned artifact |
| Legal document reviewer | Agentic + RAG | Compare title, searches, property forms, contract and survey; structured citations |
| Legal enquiry coordinator | Hybrid | Draft, human approve, route, receive, review, close/reopen and escalate enquiries |
| Property search coordinator | Flow + external tool abstraction | Order/collect synthetic searches, async waits |
| Negotiation assistant | Agentic | Recommend options and prepare proposal, never accept for a person |
| Completion coordinator | Hybrid | Date negotiation, blockers, approval dependencies and timers |
| Financial settlement | Deterministic flow | Recalculate and reconcile, validate revision, no payment authority |
| Fraud detection | Hybrid | Analyse suspicious change; deterministic freeze and out-of-band verification requirement |
| Customer assistant | Agentic + RAG/SoR | Case questions, citations, scoped next actions, no legal conclusions |
| Registration worker | Deterministic flow | Simulated post-completion submission/acknowledgement |

Show both flow -> agent -> human and human -> agent -> flow. Standalone operations (e.g. research covenant, calculate settlement, retrieve case blockers) must work outside the orchestrator. Agents choose among allowlisted operations, cannot invent tools, identity or authority; deterministic code decides transitions and legal/financial gates. Use real model calls on the qualified local/enterprise provider and capture evaluation receipts. A deterministic fixture model may be used only for offline regressions and clearly labelled; it is not evidence of actual inference.

## 7. Knowledge and documents

Create synthetic versioned title register, property information form, draft contract, survey, local authority and other search reports, gifted deposit evidence, mortgage offer, revised offer, fraudulent payment-change correspondence, completion statement and firm policy/knowledge documents. Provide enough independently authored variation for holdout evaluation. Use fictional firm procedures and illustrative legal concepts, clearly labelled; no copying restricted forms or real personal data. Public guidance may be referenced with provenance and licence review. Include citation metadata (document ID/version, page/section/paragraph) and ACLs. Ingestion, indexing, retrieval and update/delete must be tested; enforce ACL before model context. Distinguish missing evidence, unknown, contradicted and confirmed; no fabricated citations. Include stale version, contradictory text and prompt-injection fixture.

## 8. Required lifecycle and approval gates

1. Estate agent records accepted offer; creates correlation ID and party instructions. Buyer/seller onboarding progresses independently.
2. Search and draft preparation run concurrently. Buyer deposits and mortgage evidence are checked independently.
3. Legal review discovers missing extension evidence, a potentially relevant restrictive covenant and gifted deposit issue. Agent raises typed findings and requests qualified human review.
4. Buyer conveyancer claims task, saves draft, invokes a separate reviewer-owned research execution, receives cited evidence, genuinely redlines a DOCX (use proven editor workflow), approves enquiry. Seller-side worker asks seller for evidence, seller uploads, seller conveyancer reviews and authorises response. Buyer conveyancer accepts/reopens with reason. Repeat as needed; persist waits and deadlines.
5. Survey leads to proposed GBP 615,000 revision. Buyer and seller explicitly approve; coordination updates price only on both current decisions. Invalidate affected old approvals and reconcile revised finance. Coordinate date preferences.
6. Exchange readiness is a deterministic conjunction of required checks and independent legal approvals, all tied to current artifacts/record revision. Never exchange on model advice alone. No task can approve itself or impersonate a human.
7. Record simulated exchange after explicit authorised legal action on both sides. Wait for completion date using durable timer/event. If suspicious payment details are received, freeze settlement until authorised independent simulated verification. Never change payee from free text or an agent alone.
8. Complete only after valid funds confirmation, reconciliation, legal authorisations and no blocking issue. Release keys only after authoritative completion confirmation. Simulated registration continues as a separate flow. Withdrawal before exchange triggers cancellation/compensation and denies subsequent exchange; post-exchange exception is a separate legal escalation, never silently rolled back.

State transitions, prerequisite invariants and invalidation rules must be documented in machine-readable definitions/tests, not just prose. No mandatory live service or host held open during long waits.

## 9. Acceptance tests (mandatory)

- Clean checkout fixture setup; signed WASMs validate; canonical definition export round-trips and builds reproducibly in pinned environment. Verify signatures and capture digests; no credentials/live records embedded.
- Entire baseline and complex transactions complete through actual runtime invocations, with all required human decisions supplied by authenticated test actors; capture trace IDs and record assertions. Standalone worker and nested flow/agent calls tested separately.
- Parallel onboarding/search/contract execution; durable wait; kill/restart while enquiry/human task waits; duplicate response has exactly one business effect; restore checkpoint and finish. No live guest/LLM during wait. Timer expiry and reassignment work.
- Wrong firm, unassigned reviewer, conflicting claim, stale document, self-approval, forged identity, revoked scope, cross-case/cross-tenant document retrieval, prompt injection, malformed model output all denied or safely escalated. Confirm denied attempts do not mutate records.
- Genuine redlined DOCX with tracked insertion/deletion and immutable original/reviewed hashes; peer attestation bound to reviewer/peer and version; cancelling reviewer research does not cancel main case.
- Missing evidence blocks exchange; revised price invalidates affected approvals; unverified funds and payment-change message block completion; duplicate completion never releases keys twice; withdrawal/cancellation and compensation; unknown external effect enters reconciliation.
- RAG eval labelled fixtures plus holdout: report detection precision/recall, citation validity, false positives, malformed output and ACL denial. Require all mandatory seeded blockers found or explicitly deterministically flagged and zero unauthorised disclosures/unsafe state transitions; report measured results, no cherry-picking.
- Existing invoice, network, travel (where present), human-work and compiler regressions pass; generic additions have non-conveyancing conformance tests. Document any platform gap and resolution.

## 10. Deliverables and handoff

Domain definitions, source/fixture manifests, signed build recipe, typed operation/event contract, threat model, migration/seed/reset script, reproducible CLI integration tests, eval suite, case walkthrough and PR evidence (`docs/evidence/PR-17.md` or repository convention). Preserve prior example compatibility. Make the new domain discoverable from example catalogue. Provide PR-18 a real role-scoped API/action contract and seeded cases; PR-19 the inter-organisation message contracts. Update existing docs honestly. Do not claim this is a real conveyancing service or real regulatory compliance certification.

**Done means:** a reproducible, signed, observable transaction executes end to end, survives failure and refuses unsafe actions. An impressive static frontend is not sufficient.
