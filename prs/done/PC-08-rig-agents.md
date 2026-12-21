# PC-08 — Generic agentic workers using Rig

**Depends on:** PC-01, PC-02, PC-05, PC-06, PC-07

**Planning status:** Owner authorized implementation on 20 December 2026. Accepted locally at [3b1b432](../../docs/evidence/PR-PC-08.md#independent-acceptance) on 20 December 2026. Ollama ran locally. Jev used contract fixtures only. Native release review remains separate.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Replace invoice-specific and fixed-argument agent paths with reusable Rig-backed workers. Let a worker use an LLM and a separate decision model in the same run. Let signed deterministic flows invoke the same decision capability directly without an agent loop.

## Inspect and reuse first

fastgentic.agent@1, signed tool-agent runtime, native Rig 0.44 source adapter qualification, existing provider/secret model, current upstream Rig AgentRun I/O, MCP adapters.

## Implementation scope

- Use Rig's maintained provider abstraction, tool calling, structured outputs and supported agent-run interfaces where qualified; don't reproduce agent loop/provider SDK. JSON defines model/profile, instructions, tool/schema bindings, allowed data, context and execution/time/token budgets, structured outputs and human gates. Bind tools dynamically to typed SoR/flow/retrieval capabilities, validate model arguments before effects, apply Cedar decisions and record receipts.
- Keep workflow/admission/recovery/durable side effects under Fastgentic's existing runtime authority; use Rig direct P3 where supported or minimum native provider bridge only under PC-01 ADR. Package qualified adapter in generic CLI install; no manual prepared invoice profile. Model routing, retries and streaming with bounded session/context and no secrets in prompts. Support explicit provider fallback with recorded model identity; prevent duplicate effects on uncertain result.
- Expose cancellation/timeouts, structured failure and deterministic flow fallback; capture audit and model/usage metrics through PC-02.

### Decision models for agents and flows

- Define one versioned, provider-neutral decision capability in signed JSON. Bind approved state fields and typed questions to a model profile independent of the chat model. Support fixed choices, rubric scores and statement judgments. Validate question IDs, answer cardinality, allowed values, finite ranges and optional probability semantics. Represent missing confidence explicitly. Never treat an LLM's self-reported score as a calibrated probability.
- Use Rig’s [typesafeai module](https://docs.rs/rig/0.47.2/rig/typesafeai/index.html) for Jev, including its typed judgments and runtime-defined questions. Use Rig’s Ollama integration for a local [structured-output model](https://docs.ollama.com/capabilities/structured-outputs). Keep both behind the same decision contract. Avoid a separate Jev HTTP client.
- Qualify a coherent Rig release with `rig::typesafeai` (verified in 0.47.2) against the existing 0.44 baseline, pinned toolchain, WASI P3 and approved native adapter boundary. Record feature flags and run existing provider, streaming, tool and continuation regressions before upgrading. Report any compatibility blocker before substituting another implementation.
- Declare supported question types and confidence semantics per profile. Reject incompatible substitutions. Keep local-only data local, including on failure.
- Expose the capability as a scoped Rig tool and a typed external operation in the existing PC-06 flow engine. The worker can combine the validated answer with LLM reasoning. A flow can use the answer directly in deterministic rules. Keep inference outside pure expressions. Signed rules define thresholds, abstention, error and human review paths. Model answers cannot authorize actions or change grants.
- Apply tenant policy, field minimization, budgets and cancellation to both entry points. Durably record the validated result before routing, bound to the execution, step instance, input digest, question version and model identity. Reuse it on resume and replay even after a model upgrade. Reconcile an uncertain dispatch or pause for review. Never silently repeat it. Keep sensitive state out of telemetry.

## Acceptance criteria (all applicable mandatory)

- [x] Demonstrate a signed worker calling both an LLM and a decision model, and an unrelated signed flow invoking a decision model without a chat call. Change a compatible profile and routing threshold through JSON alone on the same host. Verify allowed, abstained and human-review outcomes.
- [x] Run real local Ollama inference and exercise Rig’s Jev client against [System One](https://api.typesafe.ai/docs) contract fixtures. Run live Jev only with approved access and spend. Record fixture and live evidence separately, leaving live qualification open if unavailable. Compare correctness, latency, usage and abstention by profile.
- [x] Reject malformed, missing, out-of-range and incompatible answers. Test low or absent confidence, cross-tenant denial, blocked external fallback, timeout, cancellation and crashes before and after receipt persistence. Verify replay takes the recorded branch with zero new inference calls and no duplicate effects.

- [x] A single worker definition can search typed records, invoke different valid tool parameters, generate structured result and request human approval with actual model call in an approved environment; at least two approved provider configurations where available, skipped external calls clearly marked.
- [x] Negative tests: malformed arguments, unauthorized tool/resource, prompt content asking for escalation, budget exhaustion, timeout/retry/cancellation and restart. No irreversible unapproved or duplicate effect.
- [x] Signed worker compiles and installs through ordinary CLI, same host for invoice and unrelated use case. Verify P3 boundaries and no disguised native agent business engine; exact agent/provider identities and receipts recorded.
- [x] Measure latency, tokens, error and tool correctness; deterministic fixtures only labelled tests, not live inference proof.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Migrate and delete invoice-specific agent capability and fixed-argument application bindings when all callers migrated. Keep compatibility only for supported pinned artifacts, time-bounded migration layer.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-08.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
