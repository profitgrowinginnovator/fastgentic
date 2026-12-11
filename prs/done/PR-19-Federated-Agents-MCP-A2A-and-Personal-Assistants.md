# PR-19 — Federated agents, MCP, A2A and personal assistants

**Status:** Qualified. [Acceptance evidence](../../docs/evidence/PR-19.md)
**Depends on:** PR-17 domain applications and message contracts; PR-18 for frontend integration; PR-08 and PR-12 protocol adapters.  
**Outcome:** independently deployed firms communicate over real authenticated A2A and consume/expose actual MCP tools; optional personal-assistant interoperability with verified client capabilities.

## 1. Mission and existing limits

The buyer's conveyancer, seller's conveyancer and estate agent should be independent trust domains. Demonstrate agents collaborating across organisational boundaries, using external tools and accepting human decisions through standard interfaces. Prove the same application can be reached by human web UI, MCP client and A2A peer with appropriate scoped identity.

Inventory `ARCHITECTURE.md`, protocol ADRs, PR-08 and `docs/evidence/PR-12.md`. PR-12 recorded A2A 1.0 JSON-RPC SendMessage with a limited message/task subset; discovery, wire GetTask/CancelTask, push and streaming were outside that qualified profile. AG-UI lifecycle/text events were tested, not full reconnection/interactive tools. Confirm current implementation rather than assuming either missing or complete. Pin actual protocol versions and client SDKs in test manifests. Follow current official specifications for chosen bindings, not invented wire shapes.

## 2. Generic platform requirements

Extend the existing adapter/provider SDK generically for missing functionality: A2A discovery, inbound/outbound delegated tasks, authenticated task status/cancellation, durable correlation and resumption, artifact exchange, polling and reconnectable streaming or push where supported; MCP tool discovery, scoped resources, structured results, safe tool calls, app presentation, authenticated session and file/resource handling. Implement reusable tests with invoice/network/toy applications as well as conveyancing. Do not special-case legal tasks in the adapters. Reuse generic execution and event contracts and existing durable journal. No raw model-to-network access. No native protocol parser or vendor-specific SDK inside the native host; maintain frozen boundary unless reviewed ADR authorises minimal new primitive. Unsupported optional features must be advertised as unsupported, not emulated with fabricated success.

## 3. Federation topology and identity

Run three independently configured signed Fastgentic application deployments (local processes/containers for demo; cloud/on-prem topology optional). Each owns separate DB, artifact storage, knowledge indexes and signing/authentication scope. No shared DB credentials, SQL queries or global mutable transaction state. The estate agent maintains an authorised shared milestone projection, not authoritative private legal/funding facts. Each firm is authoritative for its legal actions/evidence; transaction agreement uses explicit messages/acknowledgments. A shared case correlation ID is not an access credential.

Configure distinct service principals, peer allowlists, destination and operation grants, TLS for non-loopback transport, short-lived scoped credentials, trusted metadata and explicit delegation. Actor authority comes from authenticated context and grants, never message text or caller-supplied role. Verify recipient, case membership, sender, purpose, content schema, version, expiry and replay protection. No automatic forwarding of broad upstream grants. Use explicit sharing consent and minimum data disclosure. Separate local dev test credentials from release/public deployment. Rate and size limits, SSRF protection and secure endpoint discovery; do not execute instructions embedded in peer documents.

## 4. A2A journeys

Publish Agent Cards/discovery metadata for permitted skills, supported bindings, capabilities and auth. Keep private skills undiscoverable to unauthorized peers. Expose typed tasks for raise/respond/accept enquiry, propose revised price, coordinate dates, exchange readiness and completion acknowledgement. Include schema-versioned payloads, case ID, request/task ID, correlation, causation, record/evidence version, origin and intended recipient. Use opaque resource references or approved immutable shared artifacts; not all raw documents accompany a request. Transport mapping must preserve canonical typed data, not parse untrusted prose to authorize actions.

Required independent end-to-end exchanges:

1. Buyer firm raises a human-approved extension enquiry via authenticated A2A. Seller firm persists task, responds pending/input-required as supported, creates seller evidence request, waits. Buyer can query status without opening seller private records.
2. Seller uploads certificate in browser. Seller conveyancer reviews and authorises response. Seller agent returns approved evidence and response via A2A. Buyer agent resumes and buyer conveyancer accepts/reopens. Show real wire messages and cross-host trace correlation.
3. Offer renegotiation and completion date coordination use structured proposals and separate authenticated buyer/seller decisions. Conflicting/stale proposals are rejected or reconciled; no last-write-wins acceptance. Transport errors cannot be mistaken for consent.
4. Kill seller host during pending request, restore, and complete task. Cancel an eligible pending enquiry with caller authorization; reject unauthorized cancellation; preserve downstream reconciliation for already committed effects. A late/replayed response must not silently reopen or complete canceled work.
5. Buyer and seller firms exchange only scoped readiness/authorisation acknowledgements. Deterministic exchange and completion invariants require valid current local and remote evidence. No pretend atomic transaction across independent databases: use durable coordination, outbox, idempotency and reconciliation.

At minimum qualify discovery, actual SendMessage, durable task status, cancellation, final result and restart across separate hosts with an independent SDK client. Implement and test streaming/push only if required by selected demo clients or chosen protocol binding; if not implemented, use qualified polling/resume and document unsupported optional features. Capture protocol messages with secret/PII redaction.

## 5. MCP: external services and exposed tools

Implement independent simulated services using pinned official/compatible MCP SDKs over real transport (Streamable HTTP where applicable), with typed schemas, actual state transitions, deliberate failure modes and reproducible setup. At least:

| Service | Example tools |
|---|---|
| Property search | `order_search`, `search_status`, `get_search_report` |
| Identity / AML simulation | `request_check`, `get_check_result` (fictional evidence only) |
| Mortgage / bank simulation | `get_mortgage_status`, `get_funds_confirmation`, `verify_payment_details` (no transfer) |
| Calendar | `get_availability`, `reserve_completion_slot`, `cancel_reservation` |
| E-signature / registry simulation | `request_signature`, `get_signature_status`, `submit_registration`, `get_registration_status` (no legal effect) |

Use one reusable simulator fixture service with independently authenticated endpoints or separate service processes where needed. Tools that mutate simulated state require authorization, idempotency keys and result receipts. Distinguish read-only, reversible and irreversible effects; no blind retry of unknown effects. Inject rate limits, malformed output, timeout, cancellation and duplicate response. Provider calls go through scoped Fastgentic capability bindings and journal.

Expose inbound MCP tools for buyer/seller authorised case status, blockers, questions, upload intent, submit evidence references, proposal/date review and consent-gated decision actions. The estate agent and legal firm may expose different tools based on scope. Tool discovery and execution are role-scoped; no generic SQL, raw filesystem or arbitrary operation invocation. Return typed structured output with optional safe text. Complex UI or final approvals use secure authenticated external action link when the client cannot display/verify consent. No assistant may approve legal exchange, accept changed payment instructions or attest as human on its own.

## 6. MCP Apps and UI integration

Reuse PR-18 generic JSON-render catalogue for interactive status view, action form, document request, proposal comparison and date negotiation where an MCP Apps client supports it. Serve versioned approved app resources with correct MIME/metadata per pinned spec. Sandbox, CSP, allowed resource origins, scoped host bridge and typed action validation. No secrets or long-lived credentials embedded in app HTML. Test with an independent compatible MCP Apps host or SDK harness; record actual support and any fallback. A text-only MCP client must still complete its allowed interactions or receive a secure browser action link. Reuse the same canonical action contracts across React, MCP Apps and protocol clients.

## 7. Personal assistant (Muse) compatibility

Target the user-named personal assistant Muse as an optional buyer/seller interface; establish exact product, version, availability and supported integration surface from vendor docs and actual testing before claiming interoperability. Do not assume arbitrary MCP servers, A2A, app embedding or automated browser actions are supported. No account creation, paid service, personal data upload or real email access without explicit approval. Use isolated demo identities, synthetic evidence and test accounts only.

- Preferred: if the actual client supports custom MCP server or A2A peer, connect least-privileged scoped demo endpoint and demonstrate discovery, status, document request and proposed date using real protocol traffic.
- Fallback: if browser interaction is available, expose accessible semantic UI, stable links, explicit consent/approval gates and plain-language task status. Demonstrate actual browser navigation and synthetic form submission only when permitted by client and user.
- If Muse cannot be tested or connected, provide a documented interoperability report and reproduce the identical journey with an independent MCP client and a standards-compliant test agent, plus browser tests. Do not label the simulator as Muse or fabricate screenshots/transcripts. Optional vendor compatibility is not a blocker for the standards-based demo, but must be visibly marked unverified/unsupported.

Required user story: buyer asks what holds up purchase; assistant retrieves scoped status and pending gifted deposit request; obtains synthetic document from approved demo fixture (not personal email), proposes sharing it, obtains explicit authenticated user approval, and submits it. Seller asks about date and proposes a date; human confirms as required. Show which actor authorised each effect. The website remains fully functional without any personal assistant. Other named personal assistants are optional separately qualified clients, not assumed integrations.

## 8. Acceptance gates

- Independent Fastgentic hosts plus independent A2A SDK peers and MCP SDK services run in a single reproducible local setup. Actual inter-process traffic; not function calls disguised as protocols. Capture client versions, discovery, request/result shapes, task IDs, trace IDs and authoritative state.
- Buyer and seller workflow exchanges survive restart, timeout, duplicate and out-of-order events; retry only safe effects, reconcile unknown effects. Unauthorized task queries/cancel/response, wrong recipient, forged identity, stale revision and revoked grants rejected. No cross-firm private data returned or logged.
- Outbound MCP tools return typed real simulated records and cause expected simulated effects; malformed output, unexpected schema, unavailable service and unauthorized endpoint fail closed. Test least privilege and resource ACL. Inbound independent MCP client lists/calls allowed tools, denied calls fail, text fallback works; compatible app rendering tested with actual bridge and consent action validation.
- Integration with five-role browser UI reflects all authorised A2A/MCP effects through actual events. No placeholder data or pretend remote activity. End-to-end legal and financial negative tests from PR-17 still hold.
- Publish Muse capability matrix distinguishing vendor documented, independently verified, failed and untested capabilities. No fabricated vendor support; standard protocol and web interoperability are mandatory regardless.
- Generic protocol regressions for network/invoice, existing PR-08/12 evidence and SDK tests pass. Security, lint, dependency provenance, signed artifact round-trip and frozen boundary checks pass; document qualified platform/transport limits.

## 9. Deliverables

Protocol adapter/provider extensions, typed message mapping, service simulators, local multi-host launcher, scoped credentials and trust policy fixtures, independent SDK test clients, MCP Apps resources and fallback, frontend integration, redacted trace evidence, compatibility matrix and `docs/evidence/PR-19.md`. Document optional client prerequisites and no-real-world-effects scope.

**Done means:** the two firms and estate agent really collaborate across independent Fastgentic deployments using open interfaces, with durable human intervention, safe failures and verifiable permissions. A named assistant is not a dependency for the showcase to work.
