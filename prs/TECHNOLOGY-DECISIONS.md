# Technology decisions and compatibility rules

These are the agreed choices and qualification candidates, not blanket approval to upgrade everything at once. For each dependency, confirm upstream source/license, maintained status, vulnerability advisories, compatible Rust/WASI P3 features, signed imports/exports, lockfile isolation, SBOM, cold/warm benchmarks, memory and fallback. Use smallest supported subset, avoid forks; propose an upstream fix or isolated native adapter when necessary. Never compromise trust model to use a crate. No new mandatory external infrastructure for local use.

| Area | Decision | Placement / qualification |
|---|---|---|
| Multi-provider LLM, embeddings, typed output, tool conversion, agent loop | Adopt Rig; examine newer I/O-independent AgentRun | Reuse existing provider-neutral contracts. The pinned 0.44 native adapter is a prior qualified fallback; original direct P3 probe failed. Evaluate coherent newer Rig family (AgentRun, related rig-agent/core as applicable) against pinned toolchain. Keep Fastgentic in control of authorisation, durable checkpoints, tool effects and policy. Native adapter if necessary, not host dependency or duplicate agent loop. |
| Evaluations | Adopt rig-evals | CI/developer tooling and optional isolated evaluation runner only, not production dependency. Custom target invokes actual signed Fastgentic; score against durable outcomes. |
| AI observability | Adopt rig-otel | Integrate with tracing/OTel once per process; prefer existing spans, no duplicate subscriber/exporter. |
| Business event envelope | CloudEvents 1.x + cloudevents-sdk | Internal typed records + interoperable projection; producer identity and tenant trusted from host, not caller-provided fields. |
| Distributed business event delivery | NATS JetStream + official async-nats where viable | Reuse current provider contract and server capabilities; prefer official client over custom wire protocol, P3 test or narrow native adapter. Local SQLite outbox/inbox/timer path; no broker dependency by default. |
| Standalone identity | **Rauthy** (owner selection) | Rust, Apache-2.0, optional separate IdP service, default embedded Hiqlite or dedicated PostgreSQL. Reuse upstream binary/container; no fork, no custom login backend or new password store. OIDC discovery integration with existing corporate providers; local synthetic dev profile only. Qualify supported Rauthy OIDC flows, actual supported platform and hardening; no unverified federation or platform claim. |
| Identity protocol library | openidconnect / established OAuth library | Review exact issuer/audience, expiry, key rotation, token lifecycle, PKCE and session handling; no hand-coded crypto protocol. Preserve Vault-backed workload/grant provider compatibility. Optional customer workload identity (SPIFFE/SPIRE) only if needed/qualified. |
| Application authorisation | Cedar (cedar-policy) preferred | Typed principal/action/resource/context and schema validation. Use embedded reusable provider if viable; native boundary only after P3 test. Fastgentic enforces intersection of technical and business grants, current data membership and revocation. OpenFGA optional later on demonstrated demand (not mandatory, no competing default PDP). |
| Expressions | CEL (cel-rust) | Evaluate bounded deterministic expression subset with no external I/O, fixed time context, checked typed results, compile/validate before deployment. Do not create scripting VM. |
| Money | rust_decimal | Checked precise decimal/string/minor-unit representation; explicit currencies, units, rounding and overflow; deterministic calculations, not LLM. |
| Durable records | SQLite and PostgreSQL | Generate standard parameterized statements and additive migrations; no custom DB; complex reviewed SQL allowed as extension when genuinely required. |
| Retrieval | Rig embeddings + existing policy-index; PostgreSQL/pgvector enterprise provider | Local simple bounded index; vector dimension/revision pins and ACLs. Qdrant optional only if justified, not two default systems. |
| Document extraction | Evaluate Docling.rs / mature existing parser; retain PMD/document tools | External isolated provider only when needed; no mandatory Python stack; use existing validated render/compare/sign tools, do not build Office/OCR from scratch. Preserve exact document bytes/revisions and citations. |
| Protocols | official rmcp and official A2A Rust SDK; existing compatible contracts | Test P3 boundary and use reusable native adapter if needed; no per-domain transport implementation, no runtime duplication. |
| Presentation | Vercel JSON-render and existing generic SDK/cart catalogue | Actual pinned library, shared component catalogue and actions; no custom renderer or role-specific app. |
| Diagnostics | tracing, tracing-subscriber; optional tracing-appender | Structured JSON stdout/stderr, bounded file rotation where applicable, no sensitivity-dependent debug printing; not audit source. |
| Telemetry | tracing-opentelemetry, opentelemetry_sdk, opentelemetry-otlp | Optional OTLP export, standard semantic conventions, correlated W3C traces; local metrics/health without collector; optional Prometheus exporter (avoid duplicate instruments). |
| Audit | existing durable journal + evaluate audit-trail | Record immutable facts and policy/revisions; independent anchored signed chain checkpoints, scoped audit export; don't promise tamper-proof or make diagnostic logs canonical. |
| Performance | existing Wasmtime APIs, cache, precompilation and InstancePre, pooling when supported | Preserve signed portable WASM; locally generated/verified native cache per digest/engine/target/profile. Measure and cap resource use; never weaken isolation or signature verification. |

## Source starting points

- Repository: https://github.com/profitgrowinginnovator/fastgentic/tree/2f7a2447d83b0ce95579b1eedee78831b4238ba8e41689fce36dbe22e1950515
- Rig upstream: https://rig.rs/docs/concepts/runs ; https://docs.rs/rig-evals/ ; https://docs.rs/rig-otel/ ; https://github.com/0xPlaygrounds/rig
- Rauthy: https://github.com/sebadob/rauthy ; https://sebadob.github.io/rauthy/getting_started/main.html ; OIDC Rust https://docs.rs/openidconnect/
- CloudEvents: https://github.com/cloudevents/spec ; https://docs.rs/cloudevents-sdk/ ; NATS https://docs.nats.io/concepts/jetstream ; https://github.com/nats-io/nats.rs
- Cedar https://github.com/cedar-policy/cedar ; https://docs.cedarpolicy.com/auth/authorization.html ; OpenFGA https://openfga.dev/
- CEL https://github.com/cel-rust/cel-rust ; decimals https://docs.rs/rust_decimal/
- pgvector https://github.com/pgvector/pgvector ; Qdrant https://qdrant.tech/ ; Docling.rs https://github.com/docling-project/docling.rs
- MCP https://github.com/modelcontextprotocol/rust-sdk ; A2A https://a2a-protocol.org/latest/sdk/rust/ ; JSON-render https://github.com/vercel-labs/json-render
- Tracing https://docs.rs/tracing/ ; OTel https://opentelemetry.io/docs/languages/rust/ ; Prometheus exporter https://docs.rs/metrics-exporter-prometheus/ ; audit candidate https://docs.rs/audit-trail/
- Wasmtime https://docs.wasmtime.dev/examples-fast-instantiation.html

Reverify actual released package versions and upstream APIs at implementation; the pack does not claim build or security qualification of untested dependencies.

### PC-12 adapter qualification

The local WASI P3 guest uses rmcp 3.16.0 for tool call parameters and a2a-lf 0.4.4 for message, task lookup and cancellation parameters. The existing transport retains version negotiation and all application, grant and session checks. These libraries stay outside the native kernel. The offline audit flags chrono 0.4.45 via a2a-lf as unmaintained. Track a maintained upstream path before promoting this adapter. The scheduler uses Jiff and time independently.
