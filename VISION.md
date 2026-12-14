# Fastgentic product vision

Fastgentic is a programmable business backend with a beautiful universal generative frontend. Define a business application in JSON, validate and compile it into signed versioned WebAssembly, activate it locally or in the cloud, and connect it through webchat, React, React Native, MCP, A2A and APIs. Change the JSON, not the platform.

## Non-negotiable product outcomes

- **Beautiful:** responsive, accessible, polished webchat with rich, high-level composable business components. A standard application requires no bespoke frontend code or CSS. Customers may embed it in their own branded website or app.
- **Easy:** one CLI, one logical authenticated backend, one canonical JSON definition (modular authoring allowed), one reusable renderer. Start, change, test, deploy, inspect and roll back with predictable commands. No per-role process launches or token-file hunting for ordinary users.
- **Fast:** prebuilt components, deterministic composition, bounded native async dispatch, persistent runtime instances, incremental UI streaming, fast version activation without a compatible host/container rebuild. Benchmark on declared hardware; distinguish LLM latency from platform overhead.
- **Secure:** least privilege, trusted identity and role enforcement, signed content-addressed releases, isolation, scoped config/secrets, validated actions, explicit approvals, immutable evidence, durable and version-pinned executions. No executable content from an LLM.
- **Universal:** the same typed business capability and execution model works through supported protocols and SDKs; clients negotiate affordances and get safe fallbacks. One logical gateway does not mean one trust domain or one process everywhere.

## Application boundary

The five core abstractions remain Application, Capability, Execution, Provider, Adapter. Applications compose deterministic flows, agentic work, human work, systems of record and knowledge/RAG. Business semantics and policy are in the definition or reusable explicitly registered extension, never in a demo server or UI. Live records, files, indexes, checkpoints, model credentials and private keys are not embedded in application WASM. External services and provider implementations remain replaceable. Rust/WASI P3 runtime and signed infrastructure retain the reviewed minimal-kernel boundary.

Standard business applications must be JSON-only; custom WASM extensions are an explicit escape hatch for genuinely new reusable functionality, not a way to hide domain-specific code. Provider protocols, document processing, authentication and rendering may require reusable implementations. Test harnesses, mocks and customer-owned outer shells are not business logic.

## Product proof

One unchanged frontend binary, runtime binary and compatible infrastructure profile must run unrelated examples. While a running case waits, edit JSON to add a new worker, approval, record field, retrieval policy and nested visual component; publish a signed release without rebuilding frontend or host; new cases use the new version and existing cases remain correctly pinned. Roll back without corrupting state. Repeat with a real cloud deployment and independent authorised machine clients when approved. Failure of this proof is a platform gap, not a reason to write bespoke example glue.
