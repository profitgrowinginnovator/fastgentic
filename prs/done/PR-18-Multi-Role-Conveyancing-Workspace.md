# PR-18 — Multi-role conveyancing workspace and generic JSON-render UI

**Status:** Completed. [Evidence and platform limits](../../docs/evidence/PR-18.md)
**Depends on:** PR-17 domain/action contracts; PR-09 human workspace; existing React SDK and PR-14/16 work where available.
**Outcome:** polished, genuinely interactive five-role browser application with live runtime-backed state and reusable UI infrastructure.

## 1. Mission

Create a convincing business application, not a chatbot demo or a static mock-up. A visitor can play any role, perform real actions against Fastgentic, change roles and see the appropriate consequences. Build one reusable React shell using the existing SDK and a versioned JSON-render catalogue. Render dynamic task-specific interfaces from typed Fastgentic presentation specifications. All workflow, permissions and business decisions remain on the server.

## 2. Inventory and generic extension requirement

Read repo instructions, architecture, human-work design, SDK packages and PR-08/09/12/14/16 evidence, then inspect PR-17's actual action schemas. Reuse existing JSON-render, MCP Apps, UI catalogues, SDK session and document integration. Review upstream json-render licensing, API and version against the actual dependency; pin packages and lockfiles. Do not add an unrelated UI renderer or duplicate API server.

If necessary add generic presentation contracts, generated action schemas, authenticated SDK methods, event subscriptions, upload/download mechanisms, catalogue resolution and generic task/approval components. Add standalone invoice/network or toy examples and tests proving reuse. Do not introduce native host business logic. Keep the host/compiler boundary and report digest evidence; genuine ABI blockers require reviewed ADR. Do not replace missing backend functionality with local JS, static arrays, invented success responses or a second workflow store.

## 3. Product design

Use a polished professional legal-tech aesthetic: responsive layouts, restrained neutral palette with a distinctive accent, accessible status indicators, strong typography, clean tables, clear document versions, keyboard navigation and understandable errors. Use locally bundled licensed or original property imagery (no real home address association). Maintain a clear synthetic-demo banner. Desktop-first legal workspace and mobile-friendly customer and seller views. One shell, five distinct authenticated role experiences:

| Role | Required screens and actions |
|---|---|
| Buyer — My Home | Progress, action inbox, buyer contribution/mortgage, costs, upload gifted deposit documents, review price/date proposal, explicitly approve/reject, ask case assistant |
| Buyer conveyancer — Legal Workspace | Case queue, filters, risk findings with evidence, task claim, document viewer/editor, actual redlines, reviewer-owned research, enquiry composer, review responses, readiness, authorise exchange/completion |
| Seller conveyancer — Legal Workspace | Draft contract, version history, incoming enquiries, request seller information, review evidence, respond with authorised documents, approval/redemption/settlement readiness |
| Seller — My Sale | Property questionnaire, upload missing extension certificate, respond to enquiry, review renegotiation, completion availability, estimated proceeds and status |
| Estate agent — Sales Progressor | Portfolio/kanban, offer intake, permitted progress and blockers, coordination of price and dates, authorised key release |

Role selector is demo-only. Switching roles authenticates as a separate synthetic principal, clears client caches and terminates prior role subscriptions. It must not merely change a role variable on a shared privileged session. Production-like role access requires actual authentication. Do not expose internal tokens, deployment JSON, database paths, model credentials or operator endpoints. Provide deterministic seed and isolated reset; independent visitor sessions do not share data. A seeded portfolio with a few additional cases should exercise queues, filters, paging and status views.

## 4. Shared reusable JSON-render catalogue

Implement or extend typed, versioned generic components; property-specific labels/data belong to domain presentation specifications, not the runtime. Minimum catalogue:

- `ProcessTimeline`, `MilestoneSummary`, `HumanTaskInbox`, `TaskDetail`, `ApprovalPanel` (claim, submit, revision, approve/reject, reason), `DynamicForm` and `FileUpload`.
- `RecordTable` (server-side search/filter/sort/pagination), `RecordDetail`, `StatusSummary`, `NotificationList`, `AuditTimeline`.
- `DocumentViewer`, `DocumentComparison`, `DocumentVersionHistory`, `EvidencePanel`, `RiskAssessment` and secure `DocumentEditor` bridge.
- Generic `OfferComparison` / versioned proposal comparison, `DateNegotiator`, `FinancialBreakdown`, `AgentChat`, `ExecutionStatus`.
- `ExecutionGraph` presentation contract reserved for PR-20; reuse generic trace components if available.

Each component has a published JSON schema, stable IDs, typed data binding and allowlisted action IDs, empty/loading/error/wait states, accessibility tests and examples outside conveyancing. Use existing json-render primitives and compose registered widgets; no arbitrary JS, HTML injection, remote component imports or model-generated executable code. The server validates every action input, actor and version independently of rendering. Redact and reject unauthorized resources before sending data to the client. Rich presentations use secure resource references, content digests and scoped URLs. Provide text/structured fallback for clients without catalogue support.

## 5. Actual live state and interactions

Use existing SDK APIs for invocation, query, execution lifecycle and notifications. Implement missing generic mechanisms in SDK/adapters. Provide event sequence/cursor, reconnection, deduplication, missed-event recovery by authoritative query, bounded buffers and permission rechecks. AG-UI may stream agent activity; use canonical event contracts for business notifications. Distinguish state persisted by runtime from ephemeral chat stream. Provide clear pending, failed, retryable, stale and completed states. Never rely on browser timing for completion of workflow.

Demonstrate this exact interaction across simultaneously open authenticated browser contexts:

1. Estate agent creates the transaction; buyer and seller see instructions.
2. Buyer uploads gift evidence; buyer conveyancer receives a task. Seller cannot see the document or its sensitive contents.
3. Legal AI generates cited findings; buyer conveyancer claims review, asks AI to investigate covenant, and opens secure document workspace.
4. Buyer conveyancer saves actual redlined DOCX, reviews the draft, approves enquiry; seller conveyancer sees permitted request. Seller receives missing evidence task, uploads synthetic certificate; seller conveyancer reviews and sends response. Buyer conveyancer accepts or reopens it.
5. Estate agent coordinates a GBP 615,000 offer revision; both parties independently accept; updated price appears only after both accept. Affected previous approvals are invalidated and readiness reflects it.
6. Buyer/seller propose dates; both legal teams see agreed date and their own remaining tasks. Exchange control remains disabled until authoritative readiness is true, and direct forged invocation is denied.
7. Restart host during pending task; reconnect; no lost evidence or duplicate effect. Complete through authorised simulated settlement and keys release; all permitted dashboards update.

For document editing, reuse PR-09 integration or qualify a real editor. An external secure workspace is acceptable if editor embedding/licensing makes it necessary. Track actual DOCX insertion/deletion, pin hashes and show version lineage. Do not present fake CSS redlines as actual tracked changes. Provide safe upload size/type checks, malware-handling contract, document metadata and scoped download; reject path traversal and cross-case attachment reuse. Use synthetic documents only.

## 6. Frontend routes, packaging and developer experience

Proposed routes: `/conveyancing`, `/conveyancing/buyer`, `/conveyancing/seller`, `/conveyancing/buyer-firm`, `/conveyancing/seller-firm`, `/conveyancing/estate-agent`; route structure may adapt to existing shell. Public entry provides start/resume demo, clear role navigation, guided task hints and reset for own session. Technical explorer entry reserved for PR-20. Preserve state on reload. Provide responsive screens at representative mobile, tablet and desktop viewports. No fake progress percentages: derive progress from actual defined milestone weights or show completed milestone counts.

Deliver a documented clean-room startup command using existing CLI/demo launcher conventions, serving actual built frontend assets and signed applications. Provide npm build/lint/typecheck and pinned browser test runner. Support offline local synthetic profile without mandatory cloud services (actual model profile separate from explicitly labelled fixture profile). No actual deployment to a public domain without owner approval; package deployable assets and configuration.

## 7. Acceptance gates

- All five roles successfully complete their required browser actions with actual backend state changes; use independent browser contexts and correlate execution IDs, event revisions and authoritative records. Test direct unauthorized actions independent of UI disabling.
- Two concurrent conveyancers race for task; only one claims. Stale view after revision produces safe error and refreshed state. Reload/reconnect and host restart restore correct state; duplicate event does not duplicate notifications or effects.
- RAG findings have clickable authorised source references, version and page/section. Redacted or inaccessible evidence is never delivered to unauthorized browser/network logs. Customer and estate agent see only approved summaries, never private legal advice or AML details.
- Real upload, download and redline lineage; human submits draft, peer approves where policy requires; review cancellation and reopening work. No automatic impersonation of human approval.
- Catalogue genericity: at least an invoice approval and network incident task/record use the same catalogue/action protocol with no conveyancing component dependencies. Validate invalid JSON specs, unsupported versions/actions, XSS inputs and malicious resource references.
- Browser test screenshots and trace artifacts at mobile/desktop sizes; test keyboard use, labelled controls, contrast and responsive layout, empty/error/loading states. No misleading simulated live data. Check console/network errors and accessibility regressions.
- Run PR-17, existing human workspace, SDK, browser MCP and travel UI regressions where applicable. Capture exact evidence, not merely screenshots or mocked test assertions.

## 8. Deliverables

Generic catalogue and schemas, reusable SDK integration, role-specific presentation specs, app shell/assets, local launch/reset, authentication model, browser tests, visual evidence, real document editor path, action/event mapping, operator README and `docs/evidence/PR-18.md`. Document limits for multi-user concurrency and client compatibility. Supply PR-19 with the actual UI/SDK session and event contracts; PR-20 with trace integration points.

**Done means:** a visitor can actually conduct a property transaction across five different role experiences; switching roles does not bypass authorization, and every meaningful business action is a real Fastgentic invocation.
