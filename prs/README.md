# Fastgentic platform completion

Follow the [per-PC approval rule](../AGENTS.md#owner-approval-for-each-pc).
Show a prototype and obtain design approval before frontend implementation.
For other PCs, give a short scope and verification summary and wait for start
approval. Then finish the approved PC end to end, including independent review
and fixes. Ask again only at a required gate or a genuine blocker. Backlog
approval alone cannot start the next PC.

**Approved backlog · 20 December 2026** · [main after PR #80](https://github.com/profitgrowinginnovator/fastgentic/commit/f6a8b2544b6c4115924e12a903306bfb0161dd1a461eec2c8b56d2cec780b714)

PC-00 through PC-20 govern delivery. Read the [ownership map](BACKLOG.md),
[dependencies](DEPENDENCIES.md) and [delivery contract](DELIVERY-CONTRACT.md).
[PC-00](done/PC-00-baseline.md) and [PC-01](done/PC-01-reuse-qualification.md)
were accepted on 20 December 2026. [PC-02](done/PC-02-observability-audit.md)
passed local acceptance on 20 December 2026. [PC-03](done/PC-03-business-events.md) passed local acceptance on 20 December 2026. [PC-04](done/PC-04-identity.md) passed local acceptance on 20 December 2026. [PC-05](done/PC-05-authorization.md) passed local acceptance on 20 December 2026. [PC-06](done/PC-06-flows-rules.md) passed local acceptance on 20 December 2026. [PC-07](done/PC-07-system-of-record.md) passed local acceptance on 20 December 2026. [PC-08](done/PC-08-rig-agents.md) passed [independent local acceptance](../docs/evidence/PR-PC-08.md#independent-acceptance) on 20 December 2026. [PC-09](done/PC-09-human-work.md) and [PC-10](done/PC-10-knowledge.md) passed independent local acceptance on 20 December 2026. [PC-11](done/PC-11-evaluation.md) passed independent local acceptance on 21 December 2026. Keep the house-buying release repair
independent. Keep the [worker authoring programme](AUTHORING.md)
for after PC-20. Approval of the plan grants no release or deployment permission.

[PC-13](done/PC-13-lifecycle.md) passed local and installer acceptance on 22 December 2026. Production remains subject to the PC-20 operator exercise.

[PC-14](done/PC-14-performance.md) passed local qualification on 22 December 2026. PC-17 must still qualify the integrated browser and container workload.

[PC-15](done/PC-15-small-examples.md) passed [local acceptance](../docs/evidence/PR-PC-15.md#local-acceptance) on 24 December 2026.

[PC-15.5](done/PC-15.5-self-describing-applications.md) owns WASM discovery, JSON settings, scoped secrets, signed startup migrations and independent delivery for existing examples. [Local acceptance](../docs/evidence/PR-PC-15.5.md#local-acceptance) satisfies the common prerequisite. PC-16 through PC-19 retain their domain migration and retirement responsibilities.

## Objective

Complete the existing v4 redesign, not restart it. Fastgentic must be the small Rust/WASI P3 platform on which powerful business applications are defined by JSON: deterministic flows, agentic workers, human workers, system of record (SoR), knowledge/RAG, business event subscriptions, policy and presentation. A logical application definition compiles into one signed, versioned application component; a deployment may compose multiple applications for independent organisations and trust boundaries. Infrastructure providers and adapters compose separately. Prebuilt capability components and the native host are reused.

A normal application must not require its own Rust, JavaScript, React, CSS, backend, protocol handler, SQL glue or process supervisor. Genuine domain data, approved declarative policies, extensions with proven independent reuse, complex reviewed SQL exceptions, and isolated synthetic test fixtures may remain. Legacy source is retired after equivalence and recovery evidence; historical evidence, old signed artifacts, execution pins and customer data are preserved.

## Mandatory reading and run order

1. Read [START-CODEX.md](START-CODEX.md), the delivery contract, technology decisions, migration matrix, dependency graph and CPQ conformance fixtures in this directory.
2. Inspect the live checkout, repository instructions, design, orchestration, open work and release state. Compare the implementation with the archived requirements and existing evidence.
3. Use the [accepted baseline](../docs/evidence/PR-PC-00.md) and check the current graph before each PC. Reuse the benchmark harness and collect cold and warm measurements before tuning.
4. Work locally in coherent batches. Review each exact commit independently, record acceptance and give a brief outcome. Push grouped changes for hosted checks. Keep protected merge and release approvals separate.

## Baseline and evidence

At the 20 December review, PR #80 had merged. Its main run reused the matching
Rust result and passed security. PRs #75 and #79 were drafts. The latest public
release was v0.3.1 and v0.4.0-rc.1 was a draft. Recheck before relying on these
observations. The following historical findings come from PR #76.

At the reviewed commit, signed P3 records/flows, human decisions, shared webchat, signed document review/dual signatures, A2A receiver supervision and settlement have strong local qualification. A 19 December integrated home-sale rehearsal reported five roles, 208 completed gateway executions and 275 recorded effects; this is recorded evidence, not an independent rerun. Separate funding and exact-document research slices passed some gates, but full clean installation and uninterrupted integrated parity were not demonstrated. The new home-buying path still requires prepared profiles. A prior JSON-only change completed waiting old and new executions on their own digests, using preinstalled SQL statements. Cold browser admission was very slow (about 235 seconds in one development run).

Critically, `fastgentic.agent@1` is invoice-specific, the old human capability assumes conveyancing review, and the signed tool-agent runtime uses fixed arguments and scoped preapproval. The Rig 0.44 source adapter is qualified in a restricted native/operator profile but not packaged for the normal CLI. The code has a bounded bespoke JetStream client, separate identity provider for Vault, and domain-specific legacy example launchers. Reuse, generalise, package and retire; do not add parallel engines.

## Programme

The 21 briefs in PRs/ and done/ cover baseline, dependency qualification, instrumentation, business events, Rauthy/OIDC, Cedar, flows/CEL/decimal, declarative SoR, Rig agents, workforce, retrieval, evaluations, protocols and UI, product lifecycle, performance, small examples, network/travel, home buying, generic CPQ, Operations Centre and final cutover. The approved graph defines readiness and each brief includes concrete deliverables and exit criteria. Follow the local sequencing rules in [ORCHESTRATION.md](../ORCHESTRATION.md). Keep shared host, contracts, compiler, lockfiles and release assets under one writer.

## Final outcome

From a clean supported install, each flagship runs using one generic CLI/manifest path and the same host, SDK/webchat build and application execution contracts. New data, model/policy, event trigger, flow, record, human task, component UI and pricing rules are editable in JSON, then compiled/signed/activated without rebuilding the native host/frontend. The same CPQ definition runs with four independently seeded industries. All examples have meaningful evaluations, realistic end-to-end evidence, a measured performance report, and a deletion/compatibility ledger. No new legacy routes, nor permanently duplicated active implementations.
