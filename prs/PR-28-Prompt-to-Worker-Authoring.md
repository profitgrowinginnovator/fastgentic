# PR-28 — Prompt-to-JSON and WASM digital worker

## Goal

Build a reusable Fastgentic digital worker and platform authoring service that transforms a human request into reviewable Fastgentic JSON definitions and reproducibly compiled portable WASM artifacts. Support creating and editing flows, agentic workers, RAG knowledge, human work, systems of record, compositions and all other applicable authorable resources identified by PR-26.

## Experience

A person can say: “Create an invoice worker that reads our policy, checks totals and asks a manager to approve invoices above £1,000.” The authoring worker determines necessary supported resources, asks concise questions when necessary, presents assumptions and a design, generates the real JSON project, validates it and compiles it into WASM. The user can inspect changes, request revisions, download the JSON and WASM, and run a local test when they explicitly choose.

## Instructions

1. Use PR-26's versioned resource catalogue and schemas as structured grounding and PR-27's actual build/export APIs. The shared backend is authoritative for all client interfaces. Represent generated resources as they exist in Fastgentic, whether a single composite JSON, multiple definitions or a project bundle. Provide explicit relationships and dependency references.
2. Implement a reusable conversational authoring capability and APIs for create session; send request; answer clarification; inspect draft, assumptions and missing requirements; retrieve diagnostics; request focused edits; view a structural diff; validate; compile; export/download JSON, WASM and manifests; and run isolated local tests when requested. Define versioned API contracts, project/session state and error/status semantics. Preserve concurrent-edit safety and previous revisions; never silently drop existing capabilities or overwrite unrelated user work.
3. Integrate a real configurable LLM via existing model providers or a generic adapter using schema grounding and supported structured output. Supply an offline deterministic test provider and curated fixtures, explicitly labelled and scoped. Test a configured real provider only when available, and report whether it was actually exercised. Keep secrets server-side. Provide a model-agnostic path and account for token/size limits with resource-specific schema slices.
4. Ask clarifying questions for decisions that materially affect the definition; make safe visible assumptions otherwise. Detect unavailable tools, unsupported entities, missing credentials and incomplete policy rather than hallucinating an implementation. Preserve the requested design as a draft when it cannot compile. Distinguish structural validity, semantic/compiler validation, dependency readiness and actual successful execution.
5. Iteratively validate candidate output with actual schemas and compiler diagnostics. Bound automatic repairs; show diagnostics and remaining failures. Defend against prompt injection in imported documents and malicious model output. Enforce resource limits and avoid executing arbitrary generated code during validation. For genuine prompt-to-WASM flow, compile once a complete validated draft is explicitly requested, show artifact hash and pin metadata, and offer downloads. Keep production signing, deployment and side-effecting execution separate and explicit.
6. Supply concrete starting prompts and resulting real fixtures for flow, agent, knowledge, human approval, system of record and a multi-capability digital worker. For the system of record cover entities, fields, commands, queries, policy and typed outputs supported by the actual platform. Use synthetic test data. Do not require all categories to be separate projects if they are capabilities within one application.
7. Demonstrate reuse by invoking the authoring service directly and through a locally runnable sample; allow structured diagnostics and JSON Schema retrieval. User preferences, auth and tenancy are enforced by the backend, not delegated to prompts. Prevent cross-session/tenant disclosure and leaking model credentials.

## Acceptance

- Real generated JSON is accepted by the production validators and compiler, and downloads include correct definition(s), manifest and runnable portable WASM. Exact reproducibility follows PR-27 with pinned inputs; stochastic model output is not claimed deterministic.
- With deterministic offline provider, the six example categories and a composition run through the end-to-end pipeline; editing preserves unrelated parts and failure paths show useful diagnostics. A configured real model can be used without changing APIs.
- Tests cover unsupported capability, invalid model output, clarification, bounded repair, competing edits, multi-resource references, security/redaction, compiler failure and JSON ↔ WASM round trip. No implicit deployment or unsafe side effects.
