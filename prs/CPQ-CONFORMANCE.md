# Generic CPQ — functional contract and conformance fixtures

This document is normative for PC-18. All companies, catalogues, customers, tax rates, terms, documents, capacities and prices here are synthetic. Banking and healthcare examples sell nonregulated service packages; no credit decision, diagnosis, clinical recommendation or actual financial transaction. The system is not an accounting or payment service. No actual vendor catalogue, prices or customer data assumed. Do not develop a separate CPQ runtime.

## Application model

One shared application definition, one stable catalogue of generic platform capability contracts, one shared UI, four independent tenant seed sets. The CPQ component digest is identical when only seed records differ; explicit configuration/definition changes may produce a new signed digest. Each tenant has its own immutable customer and product identifiers and scoped data. Tenant profile records specify currency, effective tax rules, discount authority, date/time zone, price-book selector, validity and capacity strategy. User and agent commands target typed generic capabilities and deterministic flows.

Required entity families (names illustrative; reuse already valid generic contracts):

| Group | Records and relations |
|---|---|
| Organisation | selling organisation, customer, contacts, customer agreement, currency, tax treatment, channel and region |
| Catalogue | product family, product definition, immutable product version, variant, lifecycle, attributes, allowed values, units, question/answer and constraint rules, bundle/options, dependencies/exclusions, document reference |
| Pricing | price book and effective version, price entry keyed by product/variant/currency/charge type/unit, quantity tiers, pricing rule, discount, customer-agreement entitlement, tax rule, effective dates |
| Capacity | location/resource/available units, reservation (quantity, expiry, status, version), supporting inventory/capacity snapshot, external reference |
| Demand | solution, requirement, configured line, quoted line, line charge split, validated configuration, deterministic calculation input/output and provenance |
| Quote | draft, immutable issued quote version, quote validity, priced snapshot, totals by charge type and currency, revision chain, approval request/decision and exact digest, acceptance |
| Order | accepted quote reference, order/version, order line, confirmed reservation, simulated fulfillment state and receipt |
| Governance | policy/version, business events, human tasks, document revisions, audit trace and effects (reuse generic platform records) |

Required typed capabilities, implemented using JSON SoR projections/transactions and deterministic flows:
- Filter/list families/products/variants by lifecycle, family, text, effective date and tenant. Stable pagination envelope (items/limit/offset/total) and deterministic ordering. Get product includes active variant summaries.
- Create/publish catalogue versions; schema and attribute-value validation, applicable configuration questions, allowed value projection, constraints/dependency/exclusion check, bundle and compatible unit selection.
- Read effective price books, price entries, tiers, agreement and tax parameters; resolve uniquely or return typed ambiguity/missing-price error.
- Calculate product and solution price using validated inputs; return structured charges, totals, effective price source versions and rule trace. Never let free-text billing units silently become known units.
- Transactional reserve/release/confirm with optimistic concurrency, explicit availability and expiry; atomic order creation with confirmation and outbox. No double booking.
- Create/edit/validate draft, request approval, issue new immutable quote version, revise, expiry handling, accept/decline, order conversion and report. Before issue, recompute or verify exact snapshot still eligible under policy and price rules. After issue, snapshot is not repriced in place. Acceptance requires valid quote and capacity/approval state.
- Report net/tax/gross and recurring/one-time/committed usage by currency; uncommitted usage is estimate, not included in guaranteed contract value; no summing money across currencies without a separately supplied conversion/rate policy. No FX service required.

## Deterministic calculation contract

1. Validate customer, currency, contract length, eligibility, catalogue version, configuration questions/allowed values and bundle composition. Select exactly one effective price book using explicit selector priority (customer agreement then configured segment/channel/region then configured base rule); equally ranked matches -> error. Dates and explicit quantity units are required.
2. Price each charge using checked decimal values and typed units. Support one-time, monthly recurring, committed monthly consumption, uncommitted indicative consumption, flat or graduated quantity tiers (declared kind), bundle and quantity rules. Contract duration is integer months in the initial fixture. Rules have explicit precedence and stacking, discount applicability and effective dates. Reject ambiguous/conflicting rules. No negative price/quantity unless explicitly supported adjustment model and policy.
3. Apply qualifying agreement and approved discount to eligible charges. Calculate tax on net per declared fixture method. Use currency scale and explicit round-half-up for synthetic fixtures, rounding currency amounts per charge period/line (the platform may support additional modes); accumulate rounded line amounts. Calculate committed contract value = one-time + duration × monthly recurring/committed amounts. Provide net/tax/gross for contractual totals. Uncommitted usage estimate tracked and displayed separately, not guaranteed value. For non-taxable charges tax rate is zero; no assumption about actual jurisdiction.
4. Return the exact input, currency/scale, versions and rules selected, arithmetic/output trace, warnings, validity duration and capacity status. Quote snapshots retain all this information. Test selected currencies with 0/2/3 decimal scales in generic evaluator; seed four industry profiles below use QAR/GBP two decimals for simplicity.
5. Quote discount authority and margin/capacity exception policies are evaluated deterministically, with independent approval bound to quote content/digest, actor and configured authority. Approval must not be inferred from an agent response. Revisions require reevaluation; changed quote invalidates stale decisions. On accept, recheck validity, current policy/revocation, status and availability, and write order/completion in one transactional/idempotent operation.

## Four reproducible synthetic happy-path golden vectors

Use the effective date 2027-01-01 and fixed explicit clock for golden calculations; fixture prices valid on that date. Values below are intentionally simple independent arithmetic, not actual tax policy. Code tests must compute expected results independently of the production price evaluator. Show order and report totals per currency.

| Tenant dataset | Configured solution and rule | Contract net | Contract tax | Contract gross |
|---|---|---:|---:|---:|
| Cloud/AI (QAR) | 2 GPU service units × QAR 1,000/month, agreement discount 10% on GPU; QAR 100 setup, 12 months, synthetic tax 5% | 21,700.00 | 1,085.00 | 22,785.00 |
| Telecom (QAR) | 12 lines, graduated monthly tier first 10 × QAR 50, next 2 × QAR 40; QAR 60 activation; 6 months; synthetic tax 5% | 3,540.00 | 177.00 | 3,717.00 |
| Bank business packages (GBP) | 3 corporate service packages × GBP 80/month; GBP 120 onboarding, 12 months; synthetic tax 0% | 3,000.00 | 0.00 | 3,000.00 |
| Private healthcare corporate services (GBP) | 5 nonclinical corporate admin subscriptions × GBP 100/month; 10% subscription discount, GBP 50 setup, 6 months; synthetic tax 20% | 2,750.00 | 550.00 | 3,300.00 |

Cloud must reserve two service units and optionally offer a separately quoted uncommitted usage estimate, e.g. 100 GPU hours × QAR 2 base = QAR 200 illustrative monthly estimate, excluded from committed totals; telecom includes permitted equipment/service option with stock and exclusion checks; bank package uses business eligibility/questionnaire only; healthcare option has allowed location/capacity, no patient data. Include realistic synthetic RAG product sheets, SLAs and onboarding guidance for each tenant and effective versions. Drive at least one independent human approval per tenant via a configured threshold or scenario, not hardcoded to a product.

Additional precision vectors:
- 3 × 0.335 with scale 2 and round-half-up applied to the line subtotal -> 1.01, not 1.02 (if individual unit rounding is declared instead, test that separate mode explicitly).
- 12 units: graduated first ten at 50 and remaining at 40 -> 580; all-units flat tier at 40 -> 480. Do not conflate tier models.
- 2 monthly committed units × 10, 3 months -> 60; separate indicative uncommitted 5 × 2 per month -> 10, excluded from 60.
- Reject mixed-currency solution unless explicit separate per-currency quote semantics approved, do not add QAR and GBP.
- Test tax exemption, zero tax, unit mismatch, decimal overflow, contradictory discounts, effective-date boundary and unsupported price rule; each produces correct typed result or denial.

## Declared business events (names illustrative)

Use CloudEvents 1.x and existing business event contract. Versioned typed schemas, authoritative source and scope, aggregate ID/revision, tenant, idempotency and cause/correlation. Commit event/outbox with state transition when possible. Subscribe by app JSON, never hard-code event routes to application ID.

- requirement.received -> create solution/draft and populate valid questions; handle duplicate.
- configuration.validated -> calculate quote; invalid configuration provides corrective questions.
- quotation.approval.requested -> human queue; decision recorded/rejected/escalated -> issue only if valid approvals and snapshot unchanged.
- quotation.issued -> notify user/recipient; expiry timer -> close/release according to policy.
- quotation.accepted -> validate version, approval and capacity; atomically confirm reservation/order; unavailable capacity -> review, not false fulfillment.
- order.created -> simulated fulfillment notification; status event -> update record/report. Replayed unknown external write -> reconciliation, not blind retry.
- catalogue.version.published / pricing.version.published -> affect newly priced drafts only; issued snapshots preserved.

## UI and roles

Shared JSON-render catalogue: requirements wizard, catalogue/search/filter and configurable option/question form, solution table, itemized exact charges and net/tax/gross, approval queue, immutable quote document/preview, revision/expiry and customer acceptance status, simulated order and capacity state, reporting charts separated by currency, audit inspector with policy restrictions. Agent uses ordinary chat and structured actions; table/chart values sourced from SoR/price capability. No per-domain frontend, hardcoded dashboard data, or custom backend.

Distinct authenticated sales requester, solution specialist, pricing manager/approver, customer representative, fulfilment service and auditor (map to actual generic principal roles). Least privilege: customer sees own quotes; no secret costs disclosed unless policy; agent delegates under scoped requester rights; approver cannot self-approve where configured; auditor read-only. Demo identities synthetic; use Rauthy production profile with separately authenticated actor for acceptance test.

## Independent qualification matrix (repeat across four seeds unless indicated)

| Gate | Mandatory proof |
|---|---|
| Q01 catalogue | Search/filter pagination, version and exact active variant; publish creates new version, prior snapshot preserved |
| Q02 configure | Valid options, missing question, invalid value, exclusion, dependencies, unit mismatch; zero price or inactive product rejected unless explicitly configured |
| Q03 exact pricing | Golden vectors and precision vectors; missing and ambiguous price book; effective date; agreement precedence and fixed/tiered/bundled pricing/discount/tax/usage |
| Q04 human approval | Threshold triggers, separate actor, deny/reject/escalate, stale approval after revise, restart then valid approved issue |
| Q05 immutable quote | Draft edit; issue; mutation denied; revision independent; correct validity expiry and stale acceptance denial |
| Q06 capacity and order | Race for last unit, reservation timeout/release, atomic confirmation/order/outbox, duplicate acceptance and delivery, recovery without overbooking |
| Q07 event-driven | From requirement event to order receipts; poison/wrong schema, replay/restart/DLQ authorization; local transport and selected JetStream profile |
| Q08 Rig worker | Real model gathers requirements, uses tool schemas/citations, requests human approval, quotes exactly deterministic output; missing facts and unauthorized action refusal; no model-created prices |
| Q09 RAG | Cite exact current product/SLA doc and version; revoked document no longer visible; no invented source or cross-tenant result; unanswerable explicit |
| Q10 authorization | All role matrix and tenant isolation tests, wrong tenant event/record/digest, agent overreach, self-approval and current revocation |
| Q11 reporting | Correct separate currency totals and charge classes including estimates outside committed totals; reports persisted facts only |
| Q12 portability | Same compatible app, host and UI artifact hashes for four tenant seeds; clean deploy; change catalogue/JSON rules/event/task/view without host/frontend rebuild; waiting old digest completes safely |
| Q13 operations | Correlation across event, flow, Rig trace, RAG source, decision, order and audit; metrics/cost/latency, exporter outage, secret redaction |
| Q14 regression | generic signed P3 replay, failure/recovery, deterministic correctness 100%; Rig evaluation case scores and repeats, no fake live model/signed effect results; credible performance report |

For each run store immutable dataset, fixture expected results, actual persisted data/effects, application/host/renderer/provider hashes, exact approval actor/digest, audit/event correlation, commands, screenshots and independently observed receipt. If external providers unavailable, keep live gates outstanding and do not claim completion.
