# PR-16 — Fastgentic Interactive Showcase and Reusable Platform Capabilities

## Objective

Turn the PR-15 travel disruption example into a compelling, browser-based Fastgentic showcase. A visitor can interact with a real running digital worker, see its complex workflow advance, complete human tasks, inspect the system of record and understand how the platform's capabilities collaborate.

The scenario starts with: “My flight from Amsterdam to London was cancelled. I need to be home tonight, but I cannot leave before 5 p.m.”

This PR must deliver both a polished showcase and any missing **generic Fastgentic platform functionality** needed to make it work. It is not sufficient to produce a visual mockup, a hard-coded timeline, an example-specific workflow engine, or a gap analysis.

## Mandatory instructions to Codex

1. Inspect the current repository, its instructions, architecture, PR-15 implementation and existing host, compiler, worker, knowledge, system of record, human-work, MCP, A2A and frontend capabilities. Establish which code and dependencies are actually present; do not assume PR-15 is complete or that another branch has merged.
2. Implement missing or incomplete platform features required for this PR **as reusable Fastgentic capabilities**, integrated into the existing architecture, APIs and compiler/host boundaries. Extend existing abstractions instead of building travel-specific infrastructure. Make the smallest coherent general implementation that supports the scenario and other applications.
3. This is explicit authorization to change the platform, interfaces, compiler, host, components, tests and documentation where needed for the outcome. Do not stop at identifying gaps, request permission for routine design choices, or defer a necessary platform feature merely because it is outside the example directory. Preserve compatibility where practical; version or migrate changed contracts and document any unavoidable breaking changes.
4. Respect the existing architecture: worker definitions compile to the intended WASM artifacts, and the host provides external dependencies. Use existing supported interfaces; do not create an unrelated second runtime or require a platform rewrite. If an important design choice is unresolved, make and document a reasonable choice consistent with the architecture.
5. Implement and test the complete vertical slice. If a genuine external blocker cannot be resolved within authorized work, complete all independent work, document exactly what is missing and evidence gathered, and report PR-16 as incomplete. Do not claim functionality or tests passed without evidence.
6. PR-13 cloud qualification is not a prerequisite. The default experience runs locally and does not incur cloud costs or require real travel accounts. Do not provision cloud resources or deploy publicly as part of this PR.

## User experience

Build a polished, responsive web application called the **Travel Operations Centre**. The interface should be visually compelling and legible on desktop and mobile, with accessible keyboard interaction and status announcements. Use the repository's existing frontend conventions where practical. Provide a single documented local start command or script that starts all necessary local services, opens or prints the page URL, and gives useful errors when prerequisites are missing.

### Traveller conversation

- Provide a conversation where visitors can submit a travel request and receive the worker's responses. Include a prefilled example and scenario presets.
- Display realistic, synthetic alternatives with departure, arrival, price, currency and policy status. The visitor can select an option. Clearly explain when approval is needed.
- The assistant's messages and decisions must come from the actual running worker and its recorded state, not UI-only scripted responses.
- A free-form request should reach the worker. If the default local agent uses deterministic/recorded responses, state its supported input and limitations in the UI and documentation; provide an optional real-model configuration when supported, with credentials kept server-side.

### Live flow and activity

- Show the actual execution as a navigable visual flow, including branches, waiting states, retries, failures and completion. Display state such as waiting, running, completed, failed or cancelled.
- Derive nodes and their status from actual worker definitions and runtime state/events. Do not fabricate progress, timestamps or outcomes.
- Selecting a step reveals its real available inputs, outputs, timestamps, errors and associated events. Avoid exposing secrets or unrestricted raw sensitive payloads.
- Update promptly as execution changes. Support refresh and reconnection by retrieving an authoritative snapshot, then consuming or polling for subsequent events. Define ordering, deduplication and handling of missed events so the UI cannot silently present a stale state.

### Human-work inbox

- Provide an inbox on the same page and easy demo role switching between traveller, manager and travel specialist.
- A traveller can choose an option; a manager can approve or reject a request; a specialist can handle cases requiring intervention. Submitting a task response changes the actual persisted task and resumes the actual worker.
- Show task details, assignee or role, status, relevant context, available actions and outcome. Display invalid, duplicate, stale or unauthorized responses clearly.
- The local demo may use explicitly labelled synthetic identities and roles. Do not present role switching as production authentication. Keep authorization enforcement at the backend boundary, and document how a real deployment supplies authenticated identities and role mappings.

### System-of-record and audit panels

- Show live case state, original itinerary, traveller constraints, alternatives, policy assessments, selected choice, human tasks, approval decisions, booking status and audit history.
- Read and update the real Fastgentic system of record; no separate front-end-only copy as the source of truth. Provide case refresh and clear statuses for unavailable or stale data.
- Link relevant case records, human tasks, workflow events and tool calls by stable identifiers. Show policy source citations and allow the visitor to inspect actual retrieved excerpts.

### Developer inspection view

Provide a business view and an expandable developer view of the same running case. Expose actual available data for:

- Flow definition, execution and events.
- Agent requests, decisions and tool calls, with concise explanations or recorded decision outputs; do not expose private chain-of-thought or claim to reconstruct it.
- RAG queries, retrieved excerpts and source identifiers.
- Human tasks and response history.
- System-of-record records and revisions.
- MCP tool names, sanitized requests, results and errors.
- A2A requests, task identifiers and observed status transitions.
- Worker definition JSON, compiled WASM artifact identity and relevant host information where the existing architecture supports them.

Mark illustrative data as illustrative. Redact secrets and ensure no credentials are sent to the browser.

## End-to-end scenarios

Provide repeatable presets with synthetic data. They must trigger real backend paths; values may vary by fixture but the flow outcomes must be unambiguous.

1. **In-policy:** traveller selects an eligible train; no manager approval is needed; the worker books it and resolves the case.
2. **Approval:** traveller selects an out-of-policy flight; the case waits for manager approval, then books and resolves after approval.
3. **Rejection:** manager rejects the request; no booking occurs and the traveller can choose another option.
4. **Human escalation:** no available option meets the traveller's constraints; a travel specialist receives a task and can supply a valid next action, allowing the workflow to continue or close with a recorded outcome.
5. **Restart and resume:** stop and restart the relevant host/runtime while approval is pending; reconnect the UI, complete approval and resume the same case with its prior history intact.
6. **Booking failure:** the chosen option becomes unavailable at booking time; record the failure and offer a meaningful recovery path without falsely confirming the booking.

Supply actual mock MCP travel services and deterministic fixtures. They should simulate flight status, alternative search and booking, including the booking-failure scenario. Their simulated nature must be visible to visitors. Do not use a real airline, payment or external booking API.

## Generic platform capabilities

Investigate and implement or complete whatever is needed, including as applicable:

### Durable execution and observability

Provide reusable APIs or interfaces to list and inspect executions, read their definitions and current state, and obtain ordered events and step results. Define correlation IDs, event types, ordering and recovery after reconnection. Persist or reconstruct the state required for restart and resume. Avoid leaking secrets in inspection output.

### Human work

Support generic durable task creation, assignment or role targeting, listing, inspection, completion, rejection, timeout and cancellation as required by the examples. Define input/output schemas and task state transitions. Validate and authorize responses server-side. Make responses idempotent or reject conflicts deterministically; preserve task and workflow state on restart. A human task is a platform capability, not a travel-specific approval flag.

### System of record

Expose reusable, schema-aware access to records and change history using the existing Fastgentic system-of-record architecture. Support the case data and relationships required by the demo. Keep the system of record authoritative; preserve durability and concurrency semantics.

### Knowledge and agent integration

Connect actual knowledge retrieval to policy documents and report source identifiers and excerpts. Use the existing agent execution path, with a clearly labelled local deterministic provider or an actual configured LLM. Maintain the distinction between decision assistance and deterministic authority: the agent cannot bypass required approvals or invoke booking outside the flow's preconditions.

### MCP and A2A

Use real protocol implementations supported by the platform, adding generic client/server or adapter capabilities where missing. The user-facing entry point must invoke the worker via A2A; the worker must use MCP for the travel operations. Preserve request/task correlation and expose real progress across human pauses. Implement the appropriate supported protocol behavior and document versions and limitations. A plain custom HTTP endpoint is not by itself A2A; a direct in-process function call is not by itself MCP.

### Safety of side effects and recovery

Ensure approvals and booking conditions are enforced in the backend, including across races, retries and restart. Use stable idempotency keys with the mock booking provider and durable operation state. Test the ambiguous case where booking succeeds externally but the worker crashes before recording the response: recovery must reconcile or retry safely without a second booking. Clearly explain any limits of exactly-once guarantees and dependencies on provider support. Never book after a rejected or expired approval or for an unapproved changed itinerary.

### Prove reusability

In addition to the travel scenario, build a small second, non-travel fixture using the same generic APIs and components—for example an invoice exception requiring human approval. It need not have a separate polished UI, but an automated integration test must demonstrate a persisted human task, state inspection and resume. Avoid hard-coded travel entities, role names and branches in generic platform modules.

## Definition, deployment and documentation

- Reuse and extend the PR-15 worker, existing compiler, host and supported deployment model. Demonstrate JSON export/import and compilation to the correct WASM artifact, where these are part of the existing architecture; implement generic missing support needed for the demo.
- Keep external services such as the database, model and MCP servers clearly identified as host dependencies rather than implying they are inside the WASM artifact.
- Provide clean local prerequisites, exact startup and shutdown commands, available ports, scenario and role instructions, restart/resume steps, reset instructions and test commands.
- Explain what is real, mocked or optional, including protocol boundaries and agent mode. Label any production limitations, authentication assumptions and observable data redaction.
- Update the root README with a concise, accurate description, a screenshot or other actual captured visual if practical, and a link to the runnable example. Do not claim a publicly hosted demo unless one exists.
- Add documentation for every new general platform API, capability and contract, including versioning, error behavior and example usage outside the travel demo.

## Verification

Run existing relevant checks and add meaningful automated tests for the new behavior:

- Browser-level test of the approval journey, showing live flow updates, role switching, case updates and final outcome using the real backend and mock MCP provider.
- Browser or integration checks for rejection, unavailable booking and specialist escalation.
- Real restart/resume with pending human work, including UI reconnection and authoritative state reconstruction.
- Wrong role, invalid response, stale response, duplicate response and concurrent responses to a task.
- Booking preconditions and failure recovery, including the crash window after provider success, idempotent replay and no duplicate booking.
- Protocol-level integration checks for actual A2A and MCP interactions and RAG source reporting.
- A second non-travel use of generic task and inspection APIs.
- Existing relevant compiler, host, runtime and example regressions.

Tests must exercise observable behavior and avoid merely mirroring implementation. Record commands, results and meaningful evidence. Test a clean local start from the README. Fix failures caused by the changes; report unrelated pre-existing failures separately with evidence.

## Acceptance criteria

PR-16 is complete when:

- [x] A visitor can start the complete local demo, open a polished browser page and run the six scenarios.
- [x] The browser communicates with a real Fastgentic worker via the supported A2A path and visualizes actual execution state.
- [x] Decisions, approvals, escalation and system-of-record changes use durable generic Fastgentic capabilities, including any added in this PR.
- [x] The flow uses actual knowledge retrieval and MCP calls to the clearly identified mock travel service.
- [x] A human-task pause survives a real process restart and the same case resumes correctly after a response.
- [x] Booking requires the correct approval, handles failure, and avoids duplicate external booking across retry and crash recovery under documented provider assumptions.
- [x] Business and developer views show actual, appropriately redacted runtime data, and accurately identify simulated services and agent mode.
- [x] At least one non-travel integration test proves the new generic capabilities can be reused.
- [x] Documentation and root README explain how to run, inspect, reset and test the demo, including prerequisites and known limitations.
- [x] Relevant tests and a clean-start walkthrough pass, or any genuine blocking failure is clearly reported and the PR remains incomplete.

## Deliverable and handover

Implement the code, generic platform changes, tests and documentation. Summarize the user-visible result, platform features added, architecture and compatibility decisions, commands run and results, and known limitations. Include instructions to review the running UI. Do not claim this is a completed or merged PR without the corresponding evidence.

[Qualification evidence and browser captures](../../docs/evidence/PR-16.md)
