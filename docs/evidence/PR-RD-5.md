# RD-5 declarative business capability qualification

The [accepted brief](../../prs/done/PR-RD-5.md) builds on the accepted resident
gateway. This record describes the local implementation and evidence
as it becomes available. The signed local composition passed acceptance.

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


At `3bb6c127b68ccd7c0a964b47612e3a8ef903ce1b74f0aae91f46f8695a4962e7`,
the signed SQLite provider passed completion-first and timer-first child joins,
stale child commits, and parent failure with a running sibling. The store
atomically fenced unfinished descendants and preserved pending external effect
intents as unknown. The qualified P3 release provider was tested with
`cargo test --offline --locked -p fastgentic-kernel --test execution_store actual_execution_store_contract`
in 62.64 s. The independent local reviewer accepted the lifecycle changes on
that commit. This run covers SQLite. PostgreSQL shares the lifecycle code and
retains the per-tenant transaction lock.

The targeted native and P3 Clippy runs passed with `-D warnings`, and
`P3_DEV_ROOT="$PWD/target/p3-tools" python3 scripts/check-native-boundary.py`
passed the native dependency and canonical WIT checks. The first integrated
Rig run used debug components and hit the startup timeout before invoking an
application. The older invoice CLI harness also exceeded its decision deadline
during repeated cold launches. Its same-owner denial and first wait were
observable, but that run did not qualify the concurrent decision path.

- The optimized resident CLI passed the signed invoice approval race. Exactly
  one concurrently submitted answer won, authenticated replay returned the
  same transition, and a new event using the stale revision was rejected.
- The existing `scripts/probe-durable-crash.py after-effect` probe killed
  the process between the external mutation and its receipt. The fsynced
  counter stayed at one. An unauthorized reconciliation and a duplicate
  reconciliation were denied, the approved operator recorded one receipt,
  and the execution completed.
- The first optimized composition reached the real embedding provider and
  encountered an execution-store receipt limit. `150c2ca` keeps the
  existing wire encoding with a separate receipt bound and checks the
  escaped replay envelope before storage. The signed SQLite store suite
  passed both bounds and exact replay in 47.78 s. The next composition
  successfully indexed and retrieved real 384-dimensional embeddings.
- Tool-enabled Llama 3.2 1B generated tool calls. The signed read-only
  continuation executed one valid proposal, then rejected a later malformed
  proposal. Other attempts hit the configured completion token limit or
  produced an immediate invalid response. The runtime continued to enforce
  the tool argument schema and budget. These attempts did not complete the
  composed business flow.
- Offline audits used the same cache of 1,641 advisories. The locked Rig
  dependency audit passed without advisory findings. The workspace audit
  exited successfully with the existing chrono maintenance warning
  RUSTSEC-2026-0543. Both audits reported the restricted crates.io index lock.

The optimized macOS gateway ran both signed Invoice and Maintenance fixture
applications through the same flow, knowledge, model and record capabilities.
The typed workflow rejected an integer in the case identifier before dispatch.
It retrieved and named the indexed policy citation, consumed a durable Rig
agent response, waited for an independent reviewer, and committed a record
only after approval. Both fixture domains share the same operator-installed
transaction templates. Model output never supplied the approval or decided
what to write. The only differences in the business logic and content were
in the JSON definitions and policy data.

The positive runs completed in 12.48 s and 10.47 s on an Apple M3 with
Ollama 0.40.22, pinned Rig 0.44.0, `all-minilm:22m` for retrieval, and
`llama3.2:1b` for completion. The compiled signed-definition digests for
that run were `f6d92b1d35ffc9e8e74c50f80c826f170e41463d0d24a97770dcdb278e699f5b`
and `5dba6b951dbc40b0d88570429e87743e3236bddce78a0a5d4f827b466a78dcdf`.
The gateway binary was
`c66e0bf9a2bec1ab21f5b9944562017f0e5de7e2ea9bd5c295abec884b55c1b4`.
The signed configuration selected a distinct model carrier and a zero
tool budget for business advice. The existing frontend needed no changes.
Approval, persistence and model access went through the resident gateway.

The independent review accepted the zero-tool policy at
`73ef8aef75372a4ccc524732335d9603fbad102cda2225ec3d36f96cd0a60c4c`.
The provider contract suite includes acceptance of a tool-free first request
and rejection of both a forged tool proposal and a continuation in that mode.
Existing tool-capable deployments continue to use the same Rig adapter and
require named permissions.

## Deferred capability qualification

The examples are signed qualification fixtures, with separately installed
record tables and SQL bindings. Automatically deriving and migrating an entire
record store from application JSON, generic compensation, configurable
external-effect retries, and end-to-end document signing and escalation
remain capability gaps. The normal retry default remains one attempt. Any
general retry or compensation feature must demonstrate replay-safe authorization
and unknown-effect recovery through two unrelated apps before receiving a
production parity claim. Document controls require exact-digest and
authenticated-intent qualification through the shared interaction paths.
No source retirement was required by this slice.

The provider-outage rerun also passed. Stopping the isolated completion adapter
left the child waiting on an unknown effect. Authenticated cancellation fenced
the child, retained the unknown effect in the journal and left the business
table at its previous row count.
