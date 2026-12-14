# PR-RD-13: Network and travel example migration

**Status:** Proposed implementation brief. **Dependencies:** RD-5, RD-9, RD-10, RD-11.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

examples/network, embedded-react references, travel/{centre,approval,mcp}, native travel workers.

## Implementation

Merge Network Desk topology and network incident/MCP scenarios into declarative network app: query equipment, render topology and incident table, RAG playbook, propose action, delegate/approve, calendar or simulated external tool, durable follow-up. Use generic graph, incident summary and evidence components; no hard-coded domain UI. Travel: converge basic, approval console and Operations Centre into one JSON app with supplier capability, policy RAG, bounded ranking/agent, alternative offer table, price breakdown, approval/escalation, durable booking and failure/recovery. Keep independent simulated supplier as explicitly test/demo-only MCP service with realistic state; not a custom production facade. Replace `centre/server.mjs`, app.js/css/html, domain native website workers and per-step host process with gateway, generic catalogue and durable events. Preserve unknown supplier effect reconciliation and actual booking receipt checks.

## Mandatory acceptance

Network topology and incident flow work through same webchat and MCP/REST; independent engineer role denied unauthorised action. Travel choose in-policy train or out-of-policy flight, approval/reject/alternative/sold-out/late case, restart before and after supplier effect with no duplicate bookings. Actual model/embedding paths labelled and tested. Same frontend hash as invoice; screenshot approval, topology and mobile chart/table. Compare startup, resume and latency to RD-2 (historical 7–32s step evidence is not target). Delete old active variants after parity.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
