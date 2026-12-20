# PC-08 — Generic agentic workers using Rig

**Depends on:** PC-01, PC-02, PC-05, PC-06, PC-07

**Planning status:** Approved scope. Acceptance pending.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Replace invoice-specific and fixed-argument agent paths with reusable Rig-backed workers.

## Inspect and reuse first

fastgentic.agent@1, signed tool-agent runtime, native Rig 0.44 source adapter qualification, existing provider/secret model, current upstream Rig AgentRun I/O, MCP adapters.

## Implementation scope

- Use Rig's maintained provider abstraction, tool calling, structured outputs and supported agent-run interfaces where qualified; don't reproduce agent loop/provider SDK. JSON defines model/profile, instructions, tool/schema bindings, allowed data, context and execution/time/token budgets, structured outputs and human gates. Bind tools dynamically to typed SoR/flow/retrieval capabilities, validate model arguments before effects, apply Cedar decisions and record receipts.
- Keep workflow/admission/recovery/durable side effects under Fastgentic's existing runtime authority; use Rig direct P3 where supported or minimum native provider bridge only under PC-01 ADR. Package qualified adapter in generic CLI install; no manual prepared invoice profile. Model routing, retries and streaming with bounded session/context and no secrets in prompts. Support explicit provider fallback with recorded model identity; prevent duplicate effects on uncertain result.
- Expose cancellation/timeouts, structured failure and deterministic flow fallback; capture audit and model/usage metrics through PC-02.

## Acceptance criteria (all applicable mandatory)

- [ ] A single worker definition can search typed records, invoke different valid tool parameters, generate structured result and request human approval with actual model call in an approved environment; at least two approved provider configurations where available, skipped external calls clearly marked.
- [ ] Negative tests: malformed arguments, unauthorized tool/resource, prompt content asking for escalation, budget exhaustion, timeout/retry/cancellation and restart. No irreversible unapproved or duplicate effect.
- [ ] Signed worker compiles and installs through ordinary CLI, same host for invoice and unrelated use case. Verify P3 boundaries and no disguised native agent business engine; exact agent/provider identities and receipts recorded.
- [ ] Measure latency, tokens, error and tool correctness; deterministic fixtures only labelled tests, not live inference proof.

- [ ] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [ ] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Migrate and delete invoice-specific agent capability and fixed-argument application bindings when all callers migrated. Keep compatibility only for supported pinned artifacts, time-bounded migration layer.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-08.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
