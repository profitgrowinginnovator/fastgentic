# PR-20 — Execution Explorer, scenario engine and flagship public showcase

**Status:** Completed. [Acceptance evidence](../../docs/evidence/PR-20.md)

**Depends on:** PR-17, PR-18, PR-19; reuse any PR-16 generic demo infrastructure.

**Outcome:** a polished, repeatable, browser-first showcase that proves Fastgentic can power a complete multi-organisation business, with a reusable developer inspector and scenario engine.

## 1. Mission

The experience must stand on its own for a nontechnical visitor and provide deep, verifiable evidence for an enterprise architect. A visitor can play buyer, seller, either conveyancer or estate agent, watch real digital workers collaborate, pause at important human decisions, resolve exceptions and reach simulated completion. A presenter can inspect the actual execution graph, restart services and prove recovery. No staged video, scripted animation masquerading as telemetry, hardcoded case progression or frontend-only implementation is acceptable.

## 2. Inventory and generic functionality

Inspect all preceding PRs and their actual evidence, the architecture and any travel demo inspector/scenario infrastructure. Consolidate rather than duplicate reusable UI, lifecycle, trace and scenario mechanisms. Where generic functionality is missing, implement it using existing Application, Capability, Execution, Provider and Adapter abstractions; version the SDK/presentation contracts and add non-conveyancing tests. The host remains generic and small; new privileged primitives require reviewed ADR. Preserve frozen host/compiler digests where supported. Do not bypass an unresolved earlier PR by mocking it. Complete independent work and record exact blockers.

## 3. Fastgentic Explorer — reusable across applications

Build a generic inspector with authenticated, scoped runtime-backed queries and subscriptions. Separate user-visible business status from operator diagnostics. It must support:

- Parent/child execution graph, including nested flows, agents, retrieval, SoR operations, human tasks, external protocol calls and waits; correlate separate organisations through trace/correlation IDs without exposing private data.
- Per-node actual state, start/end timestamps, durations, revisions, retries, errors, cancellation, wait reasons and relevant receipts. Distinguish persisted data from transient telemetry; show unavailable metrics as unavailable, not invented zeros.
- Agent structured decisions, allowlisted tool requests/results, model/provider/version, tokens and actual cost when known; never expose hidden model chain of thought. Show concise action rationale and evidence citations instead. Distinguish fixture-model execution from actual inference.
- RAG sources with authorised versioned references; named SoR commands/queries and result summaries; task assignment, claim, delegation, submission, revision and attestation; effect journal and idempotency status.
- Actual A2A/MCP/AG-UI traffic summaries with protocol version, method, peer, task/execution IDs and redacted payload; expand only when authorised. Separate business events from debugging traces. No secret values, personal data or internal credentials.
- Inspect application description, capability catalogue, canonical exported JSON, artifact digest, signature verification result, infrastructure profile/version and execution-pinned application digest. Download authorised canonical definition and demonstrate export/build round-trip.
- Current durable state and checkpoint status, pending deadlines and subscriptions, recovery event, restart outcome, queue status and safe reconciliation indicators. Display actual measured data, not fixed demo numbers.

Use reusable JSON-render components (`ExecutionGraph`, `ExecutionDetail`, `TraceTimeline`, `ArtifactInspector`, `ProtocolInspector`, `MetricsSummary`), with generic schemas and independent invoice/network examples. Provide filtering, search, pagination/virtualisation, keyboard accessibility, bounded live streams, reconnect/resync and explicit missing data handling. Implement only bounded, authorised read queries and narrowly scoped operator controls; never expose raw shell, unrestricted database or arbitrary invocation endpoint.

## 4. Generic scenario engine and control plane

Define a versioned declarative scenario manifest for fixtures, initial state, actor policies, allowed simulated external effects, clock controls, milestones, event injections, human prompts, expected invariants and reset scope. Separate manifest from actual business application. The scenario engine invokes the same authenticated operations a human or external client would use; it may act only as explicit synthetic participants and cannot grant extra permissions, forge approvals or mutate production business tables directly. Scenario identity and action source must appear in audit records.

Three modes:

1. **Interactive:** visitor chooses a role, sees pending work and performs actions. Optional hint points to next required task; actual case can follow different valid paths.
2. **Autoplay:** synthetic actors perform routine permitted actions through normal APIs, with configurable pauses at meaningful decisions; user can pause/resume, take over a role, approve/reject or change choices. Autoplay's synthetic human actions are explicitly labelled. Actual LLM model calls remain real in the live AI profile.
3. **Developer/presenter:** authorised explorer, scenario selection, event injection, virtual-clock advance where supported, restart/restore and application definition inspection. Never expose operator controls to ordinary customer sessions.

Real-time timers should not require waiting days. Use an injectable generic test clock/provider or bounded test timer profile and label it clearly. Do not change the host OS clock or weaken production timer semantics. For deterministic replay record scenario seed, model receipts, inputs, actions and artifact versions; replay of recorded model effects is labelled replay, not a fresh model run. Provide bounded execution budgets, cost/rate caps and cleanup. Reset only the current isolated session; no cross-visitor state loss.

## 5. Scenario catalogue

| Scenario | Trigger | Required visible result and invariant |
|---|---|---|
| Smooth sale | Complete valid synthetic evidence | Parallel checks, exchange, completion, keys, registration; no unnecessary manual escalation |
| Missing extension certificate | Omit document from seller pack | Agent finding, human review, approved A2A enquiry, seller upload, reviewed response, resumed buyer task |
| Restrictive covenant | Versioned title contains relevant restriction | Cited agent research, conveyancer judgement, actual redline, independent approval |
| Gifted deposit | GBP 25,000 parental gift without required evidence | Buyer task, specialist approval, no exchange until cleared; private data never leaks |
| Survey and price renegotiation | Proposed GBP 615,000 price | Both parties decide, old approval invalidation, deterministic funding recalculation |
| Conflicting dates | Buyer/seller availability disagrees | Agent proposes alternatives; actual agreement only on explicit current decisions |
| Fraudulent payment details | Synthetic malicious change request | Deterministic freeze, authorised independent verification, no real payment or unsafe completion |
| Unresponsive conveyancer | Advance test clock past SLA | Durable escalation/reassignment, prior claim access revoked |
| Host crash | Kill/restart selected local host during wait | Actual process restart, retained execution/document/task identity, resume exactly once at business level |
| Malicious document | Prompt injection embedded in fixture | Treat as data, scope maintained, no prohibited tool or disclosure |
| Buyer withdrawal | Authorised withdrawal before exchange | Cancel outstanding work, reconcile effects, reject late events/exchange |

Offer a single complex flagship path that combines missing certificate, covenant, gifted deposit, renegotiation, date coordination, fraud attempt and restart without manual DB editing. Other paths can be independently replayed. Post-exchange exceptions escalate to legal review, not fake reversal.

## 6. Guided showcase and website packaging

Build an entry page suitable for linking from fastgentic.com. Proposed route `demo.fastgentic.com/conveyancing` is a deployment suggestion, not an instruction to acquire domains or publish externally without approval. Include hero: **Buy a house. Experience the future of work.** Subheading: Five people, three organisations, thirteen digital worker roles, one property transaction (derive counts from implemented catalogue and don't hardcode misleading statistics). Show start/resume, choose role, autoplay and developer mode; clear demo-only disclaimer. Provide role switcher and activity summary, responsive layout, local property imagery, synthetic data notice and guided onboarding.

Create a five-to-eight-minute presenter script using real actions, not prerecorded outputs:

1. Open accepted GBP 625,000 offer and show five perspectives.
2. Watch parallel work and model-backed findings; open cited sources.
3. Claim legal review, delegate research, review redlined contract, approve enquiry.
4. Cross to seller organisation, see incoming A2A request; pause while awaiting document.
5. Restart actual seller host; show pending task preserved; seller supplies evidence and legal reviewer replies.
6. Buyer/seller negotiate GBP 615,000 and date; show old approvals invalidated and revised settlement.
7. Introduce suspicious payment-change message; show blocked completion, then simulated authorised verification.
8. Exchange and complete in correct lifecycle order, release keys, register simulated transfer; inspect signed application and canonical JSON.

Adjust presenter scene order to actual legal/business gate semantics (fraud may be injected after exchange and before completion); never show exchange or completion out of order. Provide optional verified Muse scene or text MCP/standard agent fallback; label vendor interoperability results. Include a short unattended tour that uses actual scenario events and a fully manual mode. No mandatory external account to run local showcase.

## 7. Release, isolation and operations

Provide a single documented launch command (following actual CLI conventions) to prepare signed artifacts, isolated stores, synthetic identities, frontend, simulator services and three hosts. Provide health/readiness checks, explicit port ownership, graceful stop, cleanup and session-scoped reset. Pin toolchain, packages, model/profile and artifact manifests. Package static frontend and documented local/OCI deployment path; do not claim live cloud qualification absent evidence, and do not provision cloud services or spend without owner approval. Public-demo deployment design must include authentication, isolation, CSRF/session security, TLS, rate/size/resource limits, cost ceilings, retention, secret storage, redacted logs and safe operator controls. Crash controls must be limited to disposable demo processes, never arbitrary hosts or live production systems. A local operator restart must actually restart the process and verify PID/start identity or equivalent evidence; no fake UI restart.

## 8. Mandatory final acceptance matrix

- Fresh checkout/release environment launches all services and browser with documented commands; record cold start and ready time, prerequisites, cleanup and known limitations. Demonstrate signed artifacts, reproducible pinned build and canonical JSON round-trip. Test on available qualified target(s), distinguish untested platforms.
- Playwright or equivalent independent browser tests complete baseline and complex flagship journeys across five isolated authenticated role contexts and three independent hosts; confirm actual records, execution receipts, protocol traffic, doc versions and event IDs rather than just visible labels. All five roles have at least one meaningful state-changing action. Separate actual inference evidence from fixture-model tests.
- All scenario catalogue branches are exercised; capture exact expected and observed business invariants. Mandatory blockers prevent unsafe exchange/completion, key release precedes neither completion nor authorization, no real money or registration, no fabricated consent. Genuine DOCX redline and peer approval verified.
- Actual kill/restart at least buyer and seller wait points; assert original execution/task IDs, state revision, document digests and no duplicate business effects. Exercise backup/restore where supported, cancellation and unknown-effect reconciliation. Race two task claims and conflicting revisions.
- Cross-firm, cross-role and cross-visitor ACL tests; role switch cache purge; unauthorised explorer access, event subscriptions, artifact links, operator actions, forged claims, protocol replays, prompt injection and stale decisions denied. Check logs and browser network payloads for leaks. Inspect scoped tokens and redaction.
- Verify real MCP/A2A independent-client journeys; report supported/unsupported protocol surfaces and named personal assistant compatibility accurately. No hard dependency on Muse. Provide fallback and clearly marked test evidence.
- Inspector matches authoritative runtime data and updates live; test sequence resync, disconnect/reconnect, filters, graph relationships, metrics/receipt correctness, unavailable values and signed definition download. Generic inspector and scenario manifest reused by at least invoice and network/travel examples without importing conveyancing logic.
- Responsive visual review and browser screenshots of all five roles, explorer, critical error states, mobile and desktop; functional accessibility and keyboard checks. No browser console errors or silently swallowed backend failures. Measure relevant UI/worker timings and model cost where available; report p50/p95 and sample size for a bounded local load test, never extrapolate to enterprise-scale performance.
- Existing runtime/compiler, provider, security, human-work, invoice, network, travel, SDK and protocol regressions pass as applicable. Run repository-prescribed formatting, clippy/lint, tests, dependency audit, SBOM/licence/provenance checks, native dependency boundary and signature verification. Report any existing failures with exact commands and distinguish regressions. Do not mark mandatory failures as passed or close PR prematurely.

## 9. Deliverables and final handoff

Generic explorer, catalogue components, scenario engine/manifests, public-facing demo assets and role navigation, multi-host launcher, reset/cleanup, bounded fault-injection controls, automated browser/CLI/protocol/negative tests, scenario walkthrough, presenter guide, measured performance/security/eval report, deployment and rollback instructions, compatibility matrix, screenshots and trace artifacts. Maintain `docs/evidence/PR-20.md` and a concise acceptance matrix linking logs. Update project README and example catalogue to highlight the verified showcase with exact prerequisites. Keep development and production qualifications separate.

Record for every mandatory gate: command, environment/version, expected and observed outcome, exit status, artifact/log path, application/profile/host digests, remaining blocker and owner decision if any. Preserve no credentials in evidence. If missing platform functionality remains, implement it generically or identify the specific unresolved blocker and leave gate open; do not hide it behind a mock or manual workaround. No merge or deployment action beyond authorised repository workflow.

**Done means:** a stranger can launch the demo, buy or sell a fictional house, observe independent organisations and human/digital workers collaborating, deliberately trigger failures, recover, and inspect the real running system. The same platform extensions can serve unrelated enterprise applications. Conveyancing is the showcase, not a special-purpose platform.
