# PR-15 — Travel Disruption Assistant

## Goal

Create a compelling, runnable Fastgentic example that demonstrates how a digital worker can help a traveller whose flight has been cancelled:

> “My flight to London was cancelled. I need to be home tonight. Please find me another way.”

The example must bring together:

- A **deterministic flow**.
- An **agentic worker**.
- **Human work**, including a traveller decision and manager approval.
- **RAG knowledge** containing a travel policy.
- A **custom system of record** for the case and its history.
- **MCP tools** for travel status, search and booking.
- An **A2A interface** through which another agent can invoke the assistant.

Update the root `README.md` so this example introduces Fastgentic to new visitors. Provide a separate example README with complete run instructions.

## Instructions for Codex

### 1. Inspect and plan

First inspect the current repository, architecture, example applications, PR-14 quickstart and relevant tests. Reuse existing Fastgentic abstractions, compiler, host and interfaces.

Produce a short implementation plan identifying:

- Which required capabilities already exist and can be reused.
- Any missing or incomplete capability, especially human tasks, RAG, MCP and A2A.
- Dependencies on other open PRs.
- Whether the example can run with the current checked-out code.

Do not present a mock implementation as proof that a Fastgentic capability is implemented. If a required integration is missing, implement it using the existing architecture where practical. If it is too large or blocked, identify the gap, document what remains and keep PR-15 open.

### 2. Implement the traveller journey

The primary scenario should follow this sequence:

1. Receive the traveller’s request through the Fastgentic worker’s A2A interface.
2. Create a disruption case in the custom system of record.
3. Use an MCP tool to check the original flight’s status.
4. Use MCP tools to search for alternative flights and trains.
5. Retrieve relevant travel-policy passages using the Fastgentic RAG capability.
6. Have the agentic worker interpret the request, consider the options and prepare a clear recommendation with policy references.
7. Use deterministic rules to determine which options require approval.
8. Create a human task asking the traveller to choose an option.
9. If the selected option exceeds the policy limit, create a manager approval task.
10. After approval, use an MCP tool to book the chosen option.
11. Update the case and return a final itinerary through A2A.

The deterministic flow must own the sequence, branching, task state and booking preconditions. The agent may recommend options and explain trade-offs; it must not bypass required approvals or make a booking independently.

### 3. Make the example practical to run

Provide local, reproducible sample data and mock MCP services by default:

- A cancelled original flight.
- At least two plausible alternatives, including a train where appropriate.
- One option within policy and one requiring approval.
- A travel policy with enough detail to explain the approval decision.
- Traveller preferences and example manager details.
- Predictable booking responses and booking references.

The default demo must not require paid travel APIs, cloud accounts or airline credentials.

Provide a deterministic or recorded agent mode for automated tests and demonstrations. If an actual LLM is required to demonstrate the agentic worker, provide an optional configured-provider mode and document its requirements. Explain clearly which mode is in use.

Use the existing Fastgentic compiler and deployment model. Demonstrate JSON export/import and the compiled WASM artifact where supported by the current platform; document any limitations rather than creating a separate example-only runtime.

### 4. Human tasks and durability

The traveller and manager must be able to respond through an accessible local interface, such as the existing CLI or UI. Choose whichever best fits the repository; document the exact commands or interactions.

Show that the flow can:

- Pause while awaiting the traveller’s choice.
- Resume from the persisted state after a process restart.
- Pause for manager approval when required.
- Resume after approval without repeating a completed booking.

Handle rejection, invalid responses and task timeout or cancellation explicitly. A rejected or expired approval must not trigger a booking.

### 5. Custom system of record

Define and use a Fastgentic system of record containing at least:

- Disruption case and original itinerary.
- Traveller preferences.
- Available alternatives and their policy assessments.
- Traveller choice.
- Human tasks and approval decisions.
- Booking status and reference.
- Case status and relevant audit events.

Record enough information to explain why a booking was made or why the case stopped. Use synthetic sample data.

### 6. MCP and A2A

**MCP:** expose the mock travel operations through an actual MCP interface, using the protocol and transport supported by Fastgentic. At minimum provide flight-status lookup, alternative search and booking.

**A2A:** expose the assistant through the project’s supported Agent-to-Agent interface. Include a small client or documented request that invokes the assistant and retrieves its status and final result. Demonstrate the interaction across the human-task pauses.

If the project does not yet support the required protocol features, document the exact gap and implement the smallest reusable support needed where feasible. Do not label a plain HTTP endpoint as A2A or an ordinary function call as MCP.

### 7. README and example documentation

Add a concise section near the top of the root `README.md`:

> **Your flight was cancelled. Get home.**  
> A Fastgentic digital worker checks the disruption, finds alternatives, reads your travel policy and asks the right people for a decision. Once approved, it continues the booking and shares the new itinerary.
>
> The example combines a deterministic flow, an agentic worker, human tasks, RAG knowledge, a custom system of record and MCP tools, and exposes the worker through A2A.

Link to the full example and its run instructions.

The example README should include:

- Prerequisites and exact commands for a clean local run.
- A short description of each Fastgentic capability and where it is used.
- The traveller and manager interaction steps.
- How to restart and resume the paused case.
- How to invoke and inspect the assistant through A2A.
- How the MCP services and booking simulation work.
- How to reset the demo and run its tests.
- A clear distinction between mocked external travel services, deterministic agent mode and optional real-model mode.
- Known limitations and any unfinished dependencies.

### 8. Acceptance criteria

PR-15 is complete only when:

- [x] A new user can run the documented local example using the stated prerequisites.
- [x] An A2A client can submit a disruption request and observe progress through to the final result.
- [x] The actual Fastgentic deterministic flow coordinates the scenario.
- [x] The agentic worker considers alternatives and uses retrieved policy information.
- [x] The custom system of record persists the case, decisions and booking outcome.
- [x] Travel operations are invoked through MCP.
- [x] The traveller can choose an option and a manager can approve an out-of-policy option.
- [x] The example survives a restart while awaiting a human response.
- [x] No booking occurs before required approval, after rejection, or more than once on resume or retry.
- [x] Automated checks cover the happy path, approval rejection, restart/resume and duplicate booking prevention.
- [x] The root README presents the example and links to working instructions.
- [x] Existing relevant tests pass, and the PR records commands run and results.

**Deliverable:** Implement the example and documentation, run the relevant tests, and provide a PR summary with evidence. If a dependency prevents completion, identify the exact blocker and remaining work; do not mark the PR complete.

[Qualification evidence](../../docs/evidence/PR-15.md)
