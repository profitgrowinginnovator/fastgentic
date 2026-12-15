# RD-5 declarative business capability qualification

The [active brief](../../prs/PR-RD-5.md) builds on the accepted resident
gateway. This record describes the local implementation and evidence
as it becomes available. The milestone remains active.

## Reuse and gaps

| Capability | Existing implementation and RD-5 change |
| --- | --- |
| Completion, embeddings, provider streaming, tool proposals and structured output | The pinned [Rig 0.44.0 adapter](../../spikes/rig-p3/README.md) already handles these provider operations. RD-5 reuses it through the existing signed carrier. A tool policy can select a different installed carrier for completion and keep the existing carrier for embeddings. The caller still needs the carrier, model capability and profile grants. |
| Retrieval and citations | Reuse the signed knowledge capability and versioned policy index from [ADR 0032](../adr/0032-versioned-rig-policy-index.md). Index authorization, document scope, version and citation identity stay at that boundary. A typed flow output can select citation fields with a bounded JSON Pointer. |
| Durable composition | The existing flow already supports typed fields, bounded branches and loops, synchronous calls and human waits. A top-level call can now declare an attenuated durable child and wait for its result through the same delegation and signed execution-store contracts used by parallel branches. |
| System of record | Reuse the signed record validator, operator-installed SQL statements, typed parameters and provider transactions. Business mutations remain separate from model output. |
| Independent decisions | Opt-in human choices reject an assignee who owns the execution. The store still checks the delivery grant and revision, and the signed flow checks the authenticated producer. The travel manager choice and the existing invoice-decision fixture exercise the same capability. |
| Retry and reconciliation | The kernel retains durable effect fencing and stops pending or uncertain effects for reconciliation. The current default execution policy permits one attempt. Automatic retries across external effects and generic compensation qualification remain open. |
| Documents and handoffs | Reuse the signed human-work and assignment contracts. This slice has not yet requalified the document lineage and handoff paths. |

Rig remains in the native provider adapter described in [ADR 0027](../adr/0027-unified-model-config-secrets.md).
The [pinned Rig API](https://docs.rs/rig-core/0.44.0/rig_core/) provides
completion, embedding and tool contracts. Deterministic grants, independent
approvals, durable effect decisions and unknown-effect recovery remain
in the signed execution path. No new Rust model dependency was added.

## Local evidence

- The existing Rig adapter built with its pinned lockfile. Against locally
  cached Ollama 0.40.22 models, real `llama3.2:1b` chat returned the requested
  answer with 37 input tokens and two output tokens in 6.51 s.
  `all-minilm:22m` returned two distinct finite 384-dimensional vectors
  in 0.31 s. This test covers the real provider path. The signed application
  composition is qualified separately.
- Signed invoice and travel proof flows passed through the resident SDK
  with the same flow capability. Both waited for a durable child, resumed
  after a full local process restart and accepted a separate authenticated
  decision. Their component digests were
  `bf16852f837a58af8a0cac95845c808c30de013423314573b3416eb208babff9` and
  `d9fbdcb165f32daa35becbc56695d96a8196cd94514acdba0886e9af8b30e7b1`.
  This run preceded the output-selector change and exercises the same
  durable delegation and approval code.
- The older signed invoice-decision harness demonstrated that a reviewer
  with invocation and delivery grants cannot approve an execution they own.
  An independently owned execution entered its expected waiting state.
- The existing record validation tests passed. The flow guest and its
  lowerer built for the qualified WASI P3 toolchain. The native dependency
  and vendored WIT boundary checks passed with the existing execution WIT
  copied into the flow guest's import set.
