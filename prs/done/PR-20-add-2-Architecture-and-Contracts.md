# PR-20-add-2 — Align model, configuration and secrets architecture

## Objective

Build the reusable contracts and a small real integration slice for a unified Fastgentic model/configuration/secret system. Use `rig-core` only; do not use greentic-llm or other Greentic code. Read the pack README first.

## Inspect and document

Trace the current model and Vault signed WASM providers, WIT worlds, host provider transport, local provider, environment flag and existing CLI/project/deployment settings, identities, file/egress grants, SQLite/PostgreSQL providers, local model and demos, and release/packaging. Identify existing working endpoints and contracts, compatibility and capability limits. Produce a concise ADR with actual file/contract references, migration plan, risks, implemented scope and testable interfaces. Existing Ed25519 `resolve`/`sign` semantics and bindings remain supported.

Define one configuration model applicable to CLI, runtime, components, model profiles and deployment. Use explicit precedence, based on existing behaviour, and distinguish configuration resolution from secrets: e.g. explicit CLI operation flags > application+tenant overrides > application defaults > environment defaults > platform defaults, but reconcile with the actual repository and document project/process-environment overlays. Identify where flags are operator-only and cannot alter a signed worker's capability grants. No implicit cross-tenant fallback; define how missing and explicitly removed values interact. Provide traceable metadata for the source of a configuration value without secret material. Model profiles include provider, model, endpoint, supported settings and a scoped secret reference; do not hard-code credential values.

## Rig boundary: demonstrate, then choose

Perform a minimal compile-and-link probe of the chosen pinned `rig-core` and relevant HTTP/TLS/provider features for Fastgentic's actual `wasm32-wasip3` target, component-world imports and host grants. A native/browser build is not P3 proof. Record crate version/features, commands, supported modes, WIT imports, size/resource and licensing impact. Do not patch crypto or silently add preview-1 imports. If an upstream issue blocks target compatibility, document it.

Prefer a signed provider component if actually compatible. Otherwise implement the smallest working Rust Rig adapter as an external service routed through a signed infrastructure component, with authenticated local or mTLS transport, scoped per-tenant credential binding, network allowlist and explicit identity. Keep the adapter and dependencies out of the generic host. Document its process, packaging, deployment and failure modes. If even that is blocked, complete contracts and other independent work, report PR incomplete; do not replace Rig with direct ad-hoc vendor code.

## Contracts and slice

- Versioned provider-neutral APIs: model capability discovery/request/result including chat, stream semantics, tool-call identity and provider-specific opaque continuation data; named profile resolution and typed unsupported-capability errors. Never expose raw Rig types across Fastgentic ABI. Bind requirements for Fastgentic-controlled tool permissions/approval and durable execution.
- Separate namespaced admin/runtime APIs and scopes for configuration, value secrets, and existing signing-key operations. Runtime value resolution limited to named allowed handles, tenant/application/environment and authenticated caller; secret admin does not automatically give runtime or signing-key rights. Specify add/update/delete/get/list semantics, metadata-only list, version/precondition and concurrency behaviour.
- Define generic key-provider operations for envelope key wrap/unwrap separate from Ed25519 sign/resolve. Explain Vault Transit encryption vs signing keys, lifecycle and compatibility; do not invent that existing Transit implementation encrypts values.
- Provide a working generic backend interface, compatible routing and a minimal end-to-end fixture using a signed Fastgentic application, the chosen provider boundary and a deterministic test model. Check that no plaintext credentials appear in exported JSON/WASM or logs. Include a clear migration plan for existing token files and credentials with no automatic deletion.
- Identify exact bounded requirements for config version, cache TTL, authorization and revocation; durable audit, concurrency and multi-instance invalidation are implemented in later PRs, not represented as complete here.

## Acceptance

A reviewed ADR records findings, target probe results and the implemented trust boundary. The real signed component path exercises the new interfaces and preserves existing signing/model tests and APIs. Tool/credential access control, tenant mismatch and unsupported feature cases fail safely. Documentation includes exact remaining implementation per PR, no claimed live/provider/cloud test without evidence.
