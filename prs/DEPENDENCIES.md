# Dependency and merge order

The explicit AND-dependencies below determine readiness; the numeric order is a safe serial path, not a request to run everything in parallel. Use the [ownership map](BACKLOG.md) to reconcile archived gates and exact source and contract ownership in PC-00. Dependency closure is required at reviewed exact heads. If a prerequisite contract changes, re-review dependent evidence. Independent review and explicit owner approval govern merges and release.

| Work item | Deliverable | Prerequisites |
|---|---|---|
| [PC-00](done/PC-00-baseline.md) | Baseline, ownership and inventory | — |
| [PC-01](done/PC-01-reuse-qualification.md) | Dependency qualification and WASI P3 boundaries | PC-00 |
| [PC-02](done/PC-02-observability-audit.md) | Tracing, logs, metrics and immutable audit evidence | PC-00, PC-01 |
| [PC-03](done/PC-03-business-events.md) | Durable business events and event-driven subscriptions | PC-01, PC-02 |
| [PC-04](done/PC-04-identity.md) | Rauthy and standard OIDC authentication | PC-01, PC-02 |
| [PC-05](done/PC-05-authorization.md) | Cedar policy and delegated capability authorization | PC-04, PC-02 |
| [PC-06](done/PC-06-flows-rules.md) | Deterministic flows and reusable rules/math | PC-01, PC-02 |
| [PC-07](done/PC-07-system-of-record.md) | Declarative SoR schema, capabilities and migrations | PC-03, PC-05, PC-06 |
| [PC-08](done/PC-08-rig-agents.md) | Generic agentic workers using Rig | PC-01, PC-02, PC-05, PC-06, PC-07 |
| [PC-09](done/PC-09-human-work.md) | First-class generic human workers | PC-03, PC-05, PC-06, PC-07 |
| [PC-10](done/PC-10-knowledge.md) | Generic knowledge, retrieval and citation contracts | PC-07, PC-08 |
| [PC-11](done/PC-11-evaluation.md) | Rig evaluations and cross-platform conformance | PC-08, PC-09, PC-10, PC-02 |
| [PC-12](done/PC-12-interfaces.md) | Shared UI, SDK, protocol adapters and scheduling | PC-03, PC-05, PC-08, PC-09, PC-10 |
| [PC-13](done/PC-13-lifecycle.md) | Clean install, compile, sign, deploy and edit | PC-12, PC-03, PC-04, PC-05, PC-08, PC-10 |
| [PC-14](done/PC-14-performance.md) | Performance, scale and resource efficiency | PC-13, PC-02 |
| [PC-15](done/PC-15-small-examples.md) | Migrate small, technical and embedded examples | PC-11, PC-12, PC-13, PC-14 |
| [PC-15.5](done/PC-15.5-self-describing-applications.md) | Self-describing WASM applications and independent demo delivery | PC-15 |
| [PC-16](done/PC-16-network-travel.md) | Migrate network and travel applications | PC-11, PC-12, PC-13, PC-14, PC-15, PC-15.5 |
| [PC-17](done/PC-17-house-buying.md) | Complete home-buying migration and integrated proof | PC-11, PC-12, PC-13, PC-14, PC-15, PC-15.5 |
| [PC-18](PRs/PC-18-generic-cpq.md) | Generic Configure Price Quote and order example | PC-11, PC-12, PC-13, PC-14, PC-15, PC-15.5 |
| [PC-19](PRs/PC-19-operations-centre.md) | Shared Operations Centre and Explorer migration | PC-02, PC-03, PC-05, PC-12, PC-13, PC-14, PC-15.5 |
| [PC-20](PRs/PC-20-cutover.md) | Final deletion, migration, deployment and release challenges | PC-15, PC-16, PC-17, PC-18, PC-19 |

## Suggested execution waves (readiness still checked individually)

- PC-00 measures the baseline with PR #75 while the independent PR #79 release repair proceeds. PC-01 starts safe cache and warmup work after PC-00 acceptance. PC-02 adds measurement. PC-14 verifies final performance against the same budgets.
- PC-17 owns full home-buying migration independently of PC-16. The release repair does not satisfy PC-17.
- [Worker authoring](AUTHORING.md) follows accepted PC-20 and introduces no prerequisites for PC-20.
- After PC-02: business events PC-03, identity PC-04, deterministic PC-06 can be isolated if lockfiles/contracts have a single owner; PC-05 after identity.
- Core record and workforce: PC-07 after event/policy/flow; PC-08 and PC-09 after record capability; PC-10 after agent.
- Conformance/UI: PC-11 and PC-12 once eligible; PC-13 lifecycle then PC-14 performance. Coordinate shared engine ownership.
- After PC-15, PC-15.5 establishes the common preparation contract and retrofits prior examples. PC-16 through PC-19 require its independent acceptance. They may then proceed independently with their other prerequisites and owner approvals. Coordinate edits to shared contracts and Explorer.
- Final integration PC-20 only once every migration and Operations Centre has accepted evidence.

The trusted controller may dispatch eligible work using approved permissions. If not available, use sequential owner-approved worktrees; do not treat a coordinator-only completion as a worker result. Lock shared contracts, compiler, native host, lockfiles and release assets to one writer or sequence them. Never bypass protected branch rules. Stop at unresolved policy/schema/permission blockers.

Machine-readable source: [dependency-graph.json](dependency-graph.json).

[PC-02 local acceptance](../docs/evidence/PR-PC-02.md) satisfies the engineering dependency for PC-03 and PC-04. [PC-03 acceptance](../docs/evidence/PR-PC-03.md) satisfies the event prerequisite for PC-07, PC-09, PC-12, PC-13 and PC-19. Each still needs its other prerequisites. [PC-04 acceptance](../docs/evidence/PR-PC-04.md) satisfies the identity prerequisite for PC-05 and PC-13. [PC-05 acceptance](../docs/evidence/PR-PC-05.md) satisfies the policy prerequisite for PC-07, PC-08, PC-09, PC-12, PC-13 and PC-19. Each requires its remaining prerequisites. [PC-06 acceptance](../docs/evidence/PR-PC-06.md) satisfies the rules prerequisite for PC-07, PC-08 and PC-09. [PC-07 acceptance](../docs/evidence/PR-PC-07.md) satisfies the records prerequisite for PC-08 and PC-09. PC-08 passed [independent local acceptance](../docs/evidence/PR-PC-08.md#independent-acceptance) on 20 December 2026.

[PC-09 local acceptance](../docs/evidence/PR-PC-09.md#independent-acceptance)
satisfies the human-work prerequisite for PC-11 and PC-12. Each still
requires its other prerequisites. PC-17 owns migration and retirement of the home-buying human-work screens.

[PC-10 local acceptance](../docs/evidence/PR-PC-10.md#independent-acceptance)
includes the live evidence review and satisfies the knowledge prerequisite for PC-11, PC-12 and PC-13. Each requires its other prerequisites.

[PC-11 local acceptance](../docs/evidence/PR-PC-11.md#independent-acceptance) satisfies the evaluation prerequisite for PC-15 through PC-18. Their other dependencies remain in force.

[PC-12 engineering acceptance](../docs/evidence/PR-PC-12.md#independent-acceptance) satisfies the shared interface prerequisite for PC-13 and subsequent application migrations. Separate prerequisites and release checks remain in force.

[PC-13 local and installer acceptance](../docs/evidence/PR-PC-13.md#local-and-installer-acceptance) satisfies its engineering prerequisite at the independently reviewed candidate. The private deployment exercise remains a [mandatory PC-20 production gate](PRs/PC-20-cutover.md#mandatory-private-deployment-exercise).

[PC-14 local qualification](../docs/evidence/PR-PC-14.md#local-decision) satisfies the local prerequisite. [PC-17](done/PC-17-house-buying.md#mandatory-integrated-performance-qualification) records owner acceptance of current performance.

[PC-15 local acceptance](../docs/evidence/PR-PC-15.md#local-acceptance) satisfies the prerequisite for PC-15.5. [PC-15.5 local acceptance](../docs/evidence/PR-PC-15.5.md#local-acceptance) satisfies the common delivery prerequisite for PC-16 through PC-19.

[PC-16 local acceptance](../docs/evidence/PR-PC-16.md#local-acceptance) satisfies the Network and Travel prerequisite for PC-20. Real-data and operator checks remain required before cutover.

[PC-17 local recovery evidence](../docs/evidence/PR-PC-17.md#local-acceptance-of-delivery-and-retained-sales)
covers the installed signing, isolation, migration and JSON upgrade checks.
The [local milestone](../docs/evidence/PR-PC-17.md#local-acceptance) is accepted for synthetic sales. PC-20 retains the real
customer and independent operator checks.
