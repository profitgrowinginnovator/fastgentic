# Follow-on programme · worker authoring

Start after PC-20 acceptance. These retained requirements have no active
PC implementation task. They do not delay PC-20. Review the PC-13 schema,
catalogue, deterministic compile and export contracts before scheduling.

| Order | Scope | Acceptance |
|---|---|---|
| [PR-28](archived/PR-28-Prompt-to-Worker-Authoring.md) | Prompt-to-worker authoring | Clarify, create and revise a project, review diffs, validate and export real JSON and signed WASM. Run isolated tests only on request. |
| [PR-29](archived/PR-29-MCP-A2A-Authoring-Interfaces.md) | MCP and A2A authoring | Independent clients use the accepted PR-28 service and retrieve matching artifacts with scoped access. |
| [PR-30](archived/PR-30-React-React-Native-Authoring.md) | React and React Native studio | Use the same PR-28 sessions and shared SDK to inspect, edit, validate, build and save outputs. Verify web, iOS and Android separately. |

The linked briefs retain their detailed acceptance tests. Reuse PC-12
interfaces and PC-13 build services. Keep human design review, independent
acceptance and the same local batching and release rules.
