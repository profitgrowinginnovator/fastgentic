# PR-29 — MCP and A2A interfaces for prompt-to-worker

## Goal

Expose the same PR-28 authoring worker and its JSON and WASM outputs through interoperable MCP and A2A interfaces. Clients must be able to perform a complete authoring conversation, validate, compile and retrieve artifacts without an example-specific orchestration service.

## Instructions

- Inspect existing Fastgentic MCP/A2A support, transport, negotiated protocol versions, security and evidence. Reuse it and implement generic platform additions if needed. Use actual supported protocol methods and appropriate transports; do not rename a custom REST API as MCP or A2A. Document supported clients, versions and discovery capabilities, including any genuinely unsupported features.
- MCP: expose typed, documented tools/resources to discover authorable resource types and schemas, create/resume a draft conversation, inspect assumptions/clarifications, retrieve definitions and diagnostics, revise a draft, validate, explicitly compile and retrieve JSON/WASM artifacts and hashes. Prefer a coherent small set of tools with stable structured schemas; avoid tool names guessed independently by different interfaces. Return size-aware inline text or scoped artifact references as appropriate, documenting lifetime, authentication and client compatibility. Binary WASM transfer must be tested with a real client; use a standards-compatible encoding or authorized artifact download when raw binaries are unsupported.
- A2A: expose an agent card and supported task/message lifecycle for authoring requests, clarification, status, results and artifact retrieval. A real client must discover, submit, answer clarification and fetch a completed result. Long-running compilation and failures must surface accurately. Use durable task state where the platform supports it and implement generic missing state/transport functionality when needed. Document protocol/version choices.
- Both interfaces call the same backend and return the same revision, schemas, diagnostics, canonical JSON, portable WASM SHA and provenance for equivalent pinned drafts. Generation through a stochastic model is not required to produce identical drafts; compare artifacts from the same stored revision and locked compile inputs.
- Enforce tenant/project isolation, scoped authorization, bounded sizes/quotas, safe URI and local file handling, secure time-limited artifact access as appropriate, credential redaction and transport authentication. Neither interface may silently deploy, sign for production, execute side-effecting operations, access unrestricted files, or fetch untrusted URLs. Explain protocol client/server trust boundaries.
- Provide local working examples and documented commands for at least one actual MCP client and one independent A2A client, with a deterministic offline model provider. Allow use of a real configured provider without changing the protocol APIs.

## Acceptance

- Independent protocol clients each discover and run a complete prompt → clarification (where needed) → validated JSON → compile → retrieve WASM journey. JSON validates and the WASM hash and bytes match the backend artifact; include a multi-file project case.
- Tests exercise protocol negotiation/discovery, schema accuracy, lifecycle, binary transfer, size/error handling, unauthorized access, tenant isolation and time-limited artifact behavior. Show that revisions and artifacts are consistent across clients.
- Documentation explains supported operations, exact setup and examples, limitations, live vs fixture model, security and release version compatibility. No asserted interoperability without the client tests.
