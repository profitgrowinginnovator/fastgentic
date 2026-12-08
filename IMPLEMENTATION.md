# Implementation roadmap and gates
Each PR must be independently reviewable. Record evidence in docs/evidence/PR-XX.md. A blocked gate remains blocked; do not mark complete based on mocks. Dependencies are sequential unless explicitly independent.

| PR | Deliverable | Required acceptance evidence |
|---|---|---|
| 00 | Inventory and baseline | Existing code/tests inventory, gap map, migration plan, ADRs, reproducible build baseline; no destructive changes |
| 01 | P3/WAC feasibility | Pin working toolchain; compose two Rust async components; stream with backpressure/cancellation; nested host dispatch across stores; TCP/TLS and filesystem probes; measure overhead; document blockers |
| 02 | Kernel and contracts | Real WIT, signed component loading, scoped identity/grants, bounded dispatch, isolation, rejection of invalid signatures and unauthorized calls; dependency allowlist |
| 03 | Compiler and registry | Canonical JSON validation, lockfile, manifest-driven extensions, WAC build, exact export round-trip, reproducible build in pinned environment; add toy capability without kernel/compiler source edits |
| 04 | Durable execution | SQLite execution store, leases/fencing, journal/outbox, timers, retries, child calls, cancellation; crash injection before/after effect and checkpoint; no blind retries of unknown effects |
| 05 | Infrastructure composition | Local providers and HTTP adapter in one signed infrastructure component; prove host digest unchanged when replacing provider; concurrent reentrant dispatch; scoped egress and isolation |
| 06 | Flow and SoRLa | Multi-flow application, typed entities/queries/commands, transactions, migrations, explicit output mappings; reject invalid schemas; local invoice reference slice |
| 06A | Generic resource admission | Operator-defined store, workload, tenant and host budgets; actual component requirements; scale, isolation and recovery qualification; freeze corrected binaries before PR-07 |
| 07 | Agent and knowledge | Real local model integration (optional external model profile), structured outputs, tool budgets, hybrid retrieval, ACL/citations, recorded model effects, evaluation suite; invoice application combines all four kinds |
| 08 | Protocol and UI | MCP server/client, MCP Apps resource, JSON-render catalogue, text fallback, HTTP/SSE; test protocol conformance and actual compatible client where access available; no unverified named-client claims |
| 09 | Human extension | Freeze host/compiler digests, add human kind and workforce provider via registry; conveyancing scenario with real tracked-change DOCX, restart, delegation, peer review, security negatives; provider swap |
| 10 | Enterprise providers | PostgreSQL and external queue/storage/secrets/LLM profiles; TLS/pooling, same behavioral tests as local; OIDC and delegated identity; no native host rebuild for new providers |
| 11 | Deployment lifecycle | Signed OCI/offline packages, cloud and sovereign profiles, scale-to-zero wakeup, upgrades with pinned active executions, rollback, restore, offline test; measure performance and resource consumption |
| 12 | Further adapters and reference apps | A2A, AG-UI, network assistant; add adapter without host rebuild; cross-app delegation, compatibility matrix, load/security tests |

## Cross-cutting gates
- Native host digest unchanged when adding supported capability, provider or adapter; compiler digest unchanged for new registered capability.
- One signed infrastructure artifact per profile by default; one signed application artifact per app; separately instantiated security domains as needed.
- Same application digest across compatible local and enterprise providers; round-trip canonical JSON byte equality.
- Unauthorized calls, cross-tenant access, prompt injection attempts, stale events, invalid schemas and revoked identity fail closed.
- Durable recovery tests include process kill, duplicate delivery, lease expiry, network partition and uncertain external effect.
- Track cold start, memory per instance, p50/p95 latency, throughput, build time and streaming backpressure; establish targets from baseline rather than inventing numbers.
- No mandatory network in offline profile. All required artifacts and trust roots supplied locally.
- Real protocol/client tests distinguish verified, unsupported and untested. Document external access blockers.

## First reference applications
Invoice: intake, extraction, validation, fraud agent, policy RAG, invoice/supplier SoR, human exception work, dashboard. Conveyancing: HUMAN_WORK.md; real document artifacts and professional workflow. Network: topology SoR, playbook RAG, incident triage agent, deterministic diagnostics, field engineer task, external MCP integration. Use synthetic datasets; no customer confidential data.

## Definition of done
Working code, tests, reproducible commands, documentation, migration/rollback considerations, security review, evidence of architectural invariants. Report remaining risks and next milestone. Do not claim production readiness until enterprise, recovery, security and operational gates pass.
