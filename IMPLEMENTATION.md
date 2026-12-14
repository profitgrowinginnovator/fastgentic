# Implementation roadmap and gates

The [redesign dependency graph](ORCHESTRATION.md#backlog-and-dependency-graph) and
[registered brief index](docs/orchestration/backlog.seed.json) drive current
work. Each PR must be independently reviewable. Record evidence in
`docs/evidence/PR-RD-N.md`. Keep any gate requiring real integration open until
that integration passes. The target is one declarative
application definition compiled to a signed WASM artifact and served through
the shared runtime, catalogue and logical gateway; existing qualified paths are
not removed merely because the target architecture is now adopted.

## Compatibility and migration boundary

Reuse the PR-20 provider-neutral contracts, scoped secret references, signed
model carrier, envelope-key boundary and versioned policy index. [Addendum
4](docs/evidence/pr20-add/addendum-4-acceptance.md) qualified workload JWT,
revocation and multiprocess coherence with real SQLite, PostgreSQL and Vault.
[Addendum 5](docs/evidence/pr20-add/addendum-5-acceptance.md) qualified signed Rig
streaming, tool workflows and private continuations for the source adapter.
Cloud KMS, live cloud deployment, Windows private storage and further prepared
website platforms have separate qualification limits. New work uses the five
abstractions in [the architecture](ARCHITECTURE.md). Keep domain logic in the
application definition or its explicitly registered reusable extensions.

The approved redesign scope covers retirement of the following paths once their
replacements pass the listed gates. The repository owner approves changes beyond
that scope. RD-1 leaves the current implementations in place.

| Existing path | Why it remains | Retirement owner and exit criterion |
|---|---|---|
| `examples/*` application-specific JSX, HTML and relay/supervision scripts | Preserves the accepted PR-20 demos and their historical evidence while the shared JSON-render path is built | RD-8/RD-9/RD-12–16; remove each duplicate only after the same scenario runs from JSON through the unchanged renderer/gateway with authorization, recovery and visual evidence |
| `scripts/**/*.py` release, qualification and historical example tooling | Some release and qualification gates still depend on it; deleting it now would weaken evidence or leave an unqualified replacement | RD-11/RD-16; replace by scoped Rust tooling and rerun the affected release/security/recovery gates before removal |
| `prs/done/**`, `docs/evidence/**` and signed released artifacts | Immutable historical evidence, rollback inputs and provenance | Repository owner/release operator; retain indefinitely or under an explicit retention policy, never as part of source simplification |

The reusable provider and contract paths under `components/providers/`,
`crates/provider-contracts/` and `crates/value-secrets/` are not deletion
candidates; they are platform work and must be retired only through a reviewed
compatibility decision. No RD-1 change migrates data, rotates keys, changes an
ABI, or deletes an active application path.

## Historical implementation sequence

These milestones record the original build order and acceptance criteria. Use
the redesign dependency graph above for current scheduling.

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
Invoice: intake, extraction, validation, fraud agent, policy RAG, invoice/supplier SoR, human exception work, dashboard. House Buying: see the [human work design](HUMAN_WORK.md) for real document artifacts and the professional workflow. Network: topology SoR, playbook RAG, incident triage agent, deterministic diagnostics, field engineer task, external MCP integration. Use synthetic datasets; no customer confidential data.

## Definition of done
Working code, tests, reproducible commands, documentation, migration/rollback considerations, security review, evidence of architectural invariants. Report remaining risks and next milestone. Do not claim production readiness until enterprise, recovery, security and operational gates pass.
