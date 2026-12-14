# Fastgentic v4 — High-level architecture

Status: owner-approved v4 baseline for incremental implementation. It supersedes
the v1–v3 design direction, but does not by itself claim that every proposed
component or platform profile is implemented. Normative terms MUST and SHOULD
identify requirements and preferences. Existing qualified artifacts remain
supported until their replacement passes the applicable compatibility, security
and recovery gates.

## Adoption boundary

This document is the target architecture for new work. RD-1 changes no kernel
ABI, trust root, signed release, provider contract or live deployment. The
existing PR-20 model, configuration, value-secret and signing-key work remains
valid at its documented boundary. Reuse the [qualified SQLite and PostgreSQL
secret providers, Vault workload JWT and cache coherence](docs/evidence/pr20-add/addendum-4-acceptance.md)
and the [signed Rig streaming, tool and continuation workflows](docs/evidence/pr20-add/addendum-5-acceptance.md).
Cloud KMS, live cloud deployment, Windows private storage and full prepared
website support on additional platforms require separate qualification. The Rig
adapter is currently installed from source by operators. Qualify replacements
against existing supported behavior and prove rollback before retiring a path.

## 1. Purpose and invariants
Fastgentic is a portable runtime for orchestrating humans, AI and deterministic automation. Five core abstractions only: Application (deployable business definition), Capability (typed operation), Execution (durable invocation), Provider (infrastructure implementation), Adapter (external protocol/presentation). Artifacts, identities, events and policies are supporting contracts, not new platform subsystems.

One Cargo workspace; one minimal native Rust host executable per platform; one signed infrastructure WASM component per host profile by default; N signed application WASM components. An application may contain any number of flows, agents, RAGs, SoRLa operations and human tasks. No mandatory UI, cloud service or external control plane. Application and infrastructure definitions round-trip losslessly through their respective WASMs. Modular authoring resolves to one canonical JSON definition; preserve original source archive optionally. Never embed live records or credentials in definitions.

Golden rule: adding a capability kind, provider or adapter MUST NOT require rebuilding the native host within the supported ABI. Prove by comparing host executable digests. A genuinely new privileged OS primitive may require a reviewed ABI revision; do not disguise this as an extension.

## 2. Logical architecture
```mermaid
flowchart TD
  C[Humans / AI assistants / enterprise clients] --> A[Adapters in infrastructure.wasm]
  A --> K[Native kernel: Wasmtime / WASI P3 / policy / dispatch]
  K --> B[Application WASMs: flows / agents / RAG / SoRLa / human]
  B --> K
  K --> P[Providers in infrastructure.wasm]
  P --> S[SQL / LLM / storage / identity / queues / workforce tools]
  P --> D[Durable execution state and events]
```

Fastgentic exposes one logical authenticated gateway for a deployment. The
gateway may be backed by multiple isolated adapter/provider instances or
processes; that is an operational trust decision, not a separate business
endpoint per UI role. Every adapter translates into the same host-issued
invocation context, and only the host can authorize a capability, artifact,
execution or UI action. A client that cannot negotiate the richer rendering
profile receives the canonical structured or text fallback through that same
logical gateway.
The diagram is logical, not a direct cyclic WAC graph. Infrastructure adapters and providers use separately instantiated entrypoints or pools of the same signed artifact. Host dispatch crosses stores through explicit messages, not shared guest pointers or raw resource handles. Never hold a guest/store lock while awaiting a nested invocation. Bound recursion, queues, concurrency and cancellation. One artifact does not imply one instance, trust domain or scaling unit.

## 3. Native kernel boundary
Allowed: engine lifecycle, P3 WASI primitives, scoped resource handles, signature verification, generic component dispatch, trusted identity context, policy enforcement, resource limits, bootstrap, generic scheduling/wakeup and failure handling. Forbidden: vendor SDKs, SQL dialects, business logic, human task states, LLM prompting, MCP/A2A protocol parsing, UI rendering, bespoke provider logic. Enforce with dependency allowlist and architecture tests. Native bridges are exceptions requiring ADR, minimal interface and explicit deployment profile. Prefer external services over native SDKs.

Infrastructure WASM includes provider and adapter components composed using WAC; configuration selects implementations by pinned digest. PostgreSQL, GPU inference, external editors and other services may remain external. The provider implements the client contract, not necessarily the service itself. Use separate instances or artifacts if isolation or operational needs demand it; never weaken security to meet packaging aesthetics. The host owns authorization decisions; providers receive scoped context and cannot mint trusted identity. A signed infrastructure bundle is trusted code, not proof of safe behavior.

## 4. P3 and composition
Target native async WASI P3, Component Model, WIT, Wasmtime and WAC. Pin a mutually compatible Rust toolchain, engine, WIT packages and composition tools only after a runnable spike. Validate async calls, streams, cancellation, resource lifetimes, nested dispatch, TCP/TLS, filesystem durability and memory overhead. P2 compatibility only by explicit adapter; never silently substitute P2. If tooling blocks P3, report the exact failing command and smallest viable alternative for owner approval. WAC composes static component graphs; runtime registry resolves dynamic application calls through kernel dispatch. Avoid direct cyclic linking.

## 5. Contracts and ownership
Version WIT packages independently; use typed envelopes with bounded JSON payloads validated against pinned JSON Schema for extensible business data. Stable kernel ABI contains generic dispatch, event delivery, resource grants and lifecycle. New provider-specific WIT interfaces may be composed inside infrastructure; application-facing generic dispatch avoids adding native imports for every provider. Use typed generated SDK wrappers over that dispatch. Explicitly document the tradeoff between dynamic schema validation and static WIT typing.

Application exports describe, invoke/step, export-definition, and optional artifact/UI resource retrieval. Invocation context is host-issued: tenant, actor, delegation, execution ID, capability ID, deadline, trace, idempotency key and granted scopes. Guest cannot override identity. Step result: completed(output), failed(error), waiting(checkpoint, subscription, deadline), or runnable(checkpoint). Effects are requested through a journaled dispatch contract. Infrastructure exposes generic provider dispatch and adapter lifecycle/event interfaces. See CONTRACTS.md for draft wire shapes.

The application is declarative: JSON selects versioned capabilities, policies,
schemas, triggers, dependencies and optional catalogue resources. The compiler
resolves and locks that definition into a signed application artifact; it does
not embed live records, credentials, indexes or private keys. Presentation is a
resource selected by the application definition and rendered by the shared
catalogue, not a second application implementation in React, CSS or a gateway.

The boundary is intentionally split as follows:

| Boundary | Owns | Must not own |
|---|---|---|
| Application definition and WASM | Declarative business composition, capability configuration, policy references and catalogue resources | Live data, credentials, private keys, provider SDKs or UI authorization decisions |
| Native host/kernel | WASI/P3 lifecycle, signature and digest checks, identity context, generic dispatch, policy/resource enforcement and durable scheduling | Business rules, SQL dialects, prompts, protocol parsing or rendering |
| Infrastructure WASM and providers | Versioned provider/adapter contracts, external service access and scoped durable-store operations | Caller authority, unbounded egress, hidden business outcomes or unsanctioned retries |
| Shared renderer and clients | Approved JSON-render composition, responsive presentation, negotiated fallbacks and accessible interaction | Permissions, business state transitions, arbitrary code or secrets |
| External stores and services | Records, files, indexes, checkpoints, model credentials and provider state | Unauthenticated cross-tenant access or execution authority not granted by the host |

## 6. Durable execution
One execution model for all capability kinds. P3 futures/streams are transient; never persist a guest stack or resource handle. Persist explicit checkpoints, application digest, schema version, input/output references, event cursor, effect journal and deadlines. Store leases with fencing tokens; use compare-and-swap transitions. Atomic state/event/outbox transaction where supported. Event delivery at least once, deduplicate by event ID, reject stale versions and tenant mismatch. Durable timers wake execution through provider-backed scheduling. Cancellation propagates to children; external work may require compensation. Unknown external side-effect outcomes go to reconciliation, not blind retry. Do not promise universal exactly-once. LLM responses and tool results are recorded or referenced for replay; do not rerun them implicitly. Distinguish replay from a new attempt. Pin active executions to application digest and compatible provider contract; retain old artifacts until drained or explicitly migrated.

Kernel owns generic execution transitions and policy; application runtime owns business orchestration and capability-specific substates; infrastructure execution-store provider owns persistence mechanics. No second human workflow engine. Local SQLite and production PostgreSQL must pass identical behavioral tests, not merely share method names. Durable task dispatch must work on scale-to-zero platforms via external triggers.

## 7. Extension SDK
Capability kinds are namespaced and versioned, e.g. fastgentic.flow@1 and example.human@1. Registration declares definition schema, optional deterministic sandboxed compiler/lowering component, runtime component digest, required provider contracts, input/output schemas, effect classification, execution semantics and optional presentation metadata. Generic compiler validates, resolves, locks and composes; it must not switch on kind names. Runtime dispatch is registry-based. Built-ins use the same SDK as third parties. No arbitrary build scripts or native plugin loading. Unknown kind or unresolved dependency fails compilation. Compiler extensions run without network, secrets or unrestricted filesystem; deterministic inputs and outputs. Provider and adapter registrations use equivalent manifest conventions. Keep SDK minimal; do not invent a package marketplace.

## 8. Application capabilities
Flows: typed graph, bounded loops, branches, parallel joins, child invocation, retries, compensation, waits. Agents: same execution primitives plus model decisions, token/cost/time/tool budgets, deterministic policy gates, structured output, evaluation. RAG: ingestion and retrieval definitions, hybrid retrieval, metadata/ACL filtering before disclosure, citations, document versioning/deletion, embedding model version; data and indexes external. SoRLa: entities, relations, explicit typed queries/commands, policies, output mappings, migrations and portable SQL subset. Reject incomplete mappings and unsupported expressions; never fabricate success. Transactions explicit; cross-system work uses compensation. Human: see HUMAN_WORK.md. Custom WASM and external MCP/A2A/HTTP capabilities use same invocation contract.

## 9. UI and protocols
The shared [JSON-render catalogue](CATALOGUE.md) is the required presentation path for standard business web apps. Headless applications and protocol clients can use the same execution and authorization contracts through structured or text responses. Use approved versioned catalogues, typed actions and immutable resource references. Reject arbitrary LLM-generated JavaScript. The server validates every action against identity, task state and version. MCP tools and resources plus MCP Apps HTML for compatible clients; A2A for delegated tasks; AG-UI for streaming frontend events; HTTP/SSE for universal integration. Adapters translate canonical events and negotiate client support. Text/structured JSON fallback and secure external workspace for complex work. No assumption that Dots, Muse, GrokBot or any named client supports interactive HTML; verify actual client versions. UI browser sandbox and CSP; never send secrets to frontend. Inbound/outbound MCP supported independently. Protocol specs and client conformance pinned during implementation.

## 10. Security and operations
Deny by default; effective grants intersect organization, tenant, application, capability, actor and execution policies. Reauthorize on resume and artifact access. Scoped egress, filesystem, SQL operations, secrets and LLM endpoints; use opaque handles where feasible. Isolate untrusted tenants and providers with separate stores/processes when required. Prevent prompt injection from elevating authority; treat retrieved content as data. Deterministic approval gates for sensitive effects. OIDC delegated identity, service identities, short-lived tokens; use existing IdP. Sign final artifacts and detached release manifest, verify before instantiation, trust roots and revocation policy available offline. Pin dependency digests, SBOM and provenance; do not embed self-referential final artifact digest inside artifact. Audit events separate from telemetry; redact sensitive data, retention and access policies. OpenTelemetry trace propagation. Resource limits include memory, CPU, concurrency, payload size, network, wall-clock and model spend. Fail closed on policy failure.

## 11. Build and deployment
Canonical JSON -> schema validation -> resolution/lock -> typed IR -> WAC composition -> embed canonical definition -> verify -> sign. Prebuilt runtime components for fast edits; no full Cargo rebuild for prompt changes. Exact canonical JSON bytes round-trip; optional source archive preserves original files. Build determinism measured in pinned environment. Host and infrastructure independently versioned. Local profile SQLite/filesystem/local model; enterprise PostgreSQL/object storage/queue/enterprise LLM; sovereign equivalent local services with no mandatory internet. Distroless static host preferred, not at expense of supported dependencies. Offline bundle includes signed artifacts, dependencies, trust metadata and installation instructions; no cloud login. Canary, rollback, migration compatibility, backup and restore. Infrastructure upgrade drains transient streams and preserves durable state; rollback cannot undo arbitrary database migrations.

The release lifecycle is therefore explicit: validate the canonical JSON;
resolve and lock component/provider digests; compose and export the artifact;
verify the round-trip definition; sign the artifact and detached manifest;
admit only trusted, compatible artifacts; activate a new version for new
executions; retain old artifacts for pinned executions; and roll back the
selector without replaying uncertain effects or deleting durable state. Release
publication, deployment and production key use are operational gates, not
application behavior.

## 12. Repository
```
Cargo.toml
crates/{kernel,host,cli,contracts,compiler,extension-sdk,runtime}/
components/capabilities/{flow,agent,knowledge,sor,human}/
components/providers/{sqlite,postgres,storage,llm,queue,secrets,workforce}/
components/adapters/{http,mcp,mcp-apps,a2a,ag-ui}/
wit/ schemas/ ui/{renderer,catalog,webchat}/
examples/{invoice,conveyancing,network}/
tests/{conformance,security,interop,recovery,evals,benchmarks}/
deployment/ docs/adr/
```
Paths are proposed, adapt to existing repo after inventory without creating duplicate implementations. No microservice per capability. No custom database, identity platform, editor or observability stack.
