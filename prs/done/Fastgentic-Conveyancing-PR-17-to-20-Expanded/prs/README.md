# Fastgentic — flagship conveyancing showcase

Implementation pack for Codex, December 2026. Proposed sequence after the travel showcase work: PR-17 through PR-20. The repository's `prs/` listing inspected on 8 December contained PR-13, PR-14 and PR-15; PR-16 was not visible there. Before implementation, reconcile numbering, branches, dependencies and any concurrent PR-16 changes without overwriting them.

| PR | Goal | Dependency |
|---|---|---|
| [PR-17](../../PR-17-Conveyancing-Domain-and-Digital-Workforce.md) | Executable domain, signed applications, SoR, RAG, hybrid and human workflows | Existing runtime and PR-09 foundations |
| [PR-18](../../PR-18-Multi-Role-Conveyancing-Workspace.md) | Five-role live frontend and generic JSON-render workspace | PR-17 |
| [PR-19](../../PR-19-Federated-Agents-MCP-A2A-and-Personal-Assistants.md) | Independent organisations, standards-based integrations and external simulators | PR-17; PR-18 for UI integration |
| [PR-20 — done](../../PR-20-Execution-Explorer-and-Flagship-Showcase.md) | Generic explorer, scenario engine, end-to-end polish and release evidence | PR-17–19 |

**North star:** Five people. Three organisations. Multiple digital workers. One property transaction, from offer accepted to keys handed over. A public visitor must be able to experience an authentic, stateful business process, not a video, mocked dashboard or scripted chatbot.

**Shared constraints:** synthetic England and Wales freehold transaction; no real legal advice, money, identity verification, property registration or signatures. Preserve the five core abstractions and signed WASM architecture. Extend missing platform functionality generically and test it independently of conveyancing. All five role experiences use actual runtime capabilities, and independent organisations exchange only authorised messages. Muse is an optional external client qualification, not a claim of support or a release blocker if the vendor does not expose suitable integration.

Read `AGENTS.md`, `ARCHITECTURE.md`, `CONTRACTS.md`, `HUMAN_WORK.md`, the relevant existing PRs and evidence before editing. Keep PRs open until their own mandatory acceptance gates are met. Record exact commands, exit codes, artifact digests, negative tests, limitations and reproduction instructions. Do not manufacture evidence or declare success from UI snapshots alone.
