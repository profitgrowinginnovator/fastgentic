# Invoice examples

Use the [review desk](../review-desk/README.md) for individual practice or
the [shared inbox](../shared-inbox/README.md) to claim work with a team.
Both include [customer onboarding](../onboarding/README.md) and invoice review in Fastgentic webchat.

The [team package](../shared-inbox/webchat.json) embeds the [independent review flow](review.json). Choose the package descriptor for [WASM discovery and preparation](../../docs/operations/self-describing-demos.md). Keep amounts, invoices and review decisions in case inputs and records. The settings template covers deployment choices and scoped credentials only.

The [CLI and SDK compatibility check](../README.md#check-invoice-approval-in-the-browser)
exercises the original signed validator with a caller-supplied flag.
It cannot authorize a payment. Previously signed installations retain their
own manifests and artifacts. The [execution explorer](../explorer/README.md)
provides read-only inspection.

### Local intake qualification

A development distribution containing [the record templates](../record-templates.json)
can initialize two isolated projects. Run each service from its project directory
and invoke it from a second terminal in that same directory.

```sh
fastgentic init intake --example invoicev2
cd intake
fastgentic build application.json -o application.wasm
fastgentic run application.wasm
# Second terminal, in intake/
fastgentic invoke invoice.intake --input input.json
```

Intake stops at a ten-minute independent review. The local developer has no
review grant. The [signed intake test](../../tests/signed_intake.rs) exercises
approval, rejection and stale delivery with separate synthetic principals.
Do not give the submitting account the reviewer's permission.

For the unrelated lookup, initialize with `fastgentic init lookup --example devices`,
build and run from `lookup/` as above, then invoke
`fastgentic invoke devices.lookup --input input.json`.

Keep `.fastgentic/state` and `.fastgentic/state-records` together when backing up
a stopped project. The first holds execution history and the contract marker.
The second holds business records. Restore both from the same snapshot.
These local templates do not provision an operator site or replace the
published browser demo.

### Signed invoice advice

[Advised intake](intake-advised.json) adds an evidence field to the
record-plan intake. The signed flow totals the lines, sends only the evidence
to the [decision plan](judgment.json), then waits for an independent
reviewer. A risk flag cannot approve an invoice. The reviewer must approve
before the signed save capability can run. Rejection stops the flow.

The [qualification client](../../crates/provider-contracts/tests/support/advice.rs)
binds the selected model and provider to the plan in Fastgentic config,
pins its digest before signing, and uses a disposable copy of the imported
record fixture. The webchat demos do not enable inference automatically.

Use the [Rig test environment](../demo-models/README.md#signed-rig-evaluation)
with the compiler, registry, signed store and synthetic import from the
[qualification record](../../docs/evidence/PR-PC-15.md). For local Ollama run

```sh
FASTGENTIC_LOCAL_OLLAMA=1 cargo test --locked -j2 -p fastgentic-provider-contracts \
  --test signed_model signed_tools::advice::signed_advised_intake -- --ignored --nocapture
```

For a configured Jev test endpoint omit the local flag, set
`FASTGENTIC_RIG_PROVIDER=jev` and supply the approved endpoint, model and
scoped Fastgentic secret project. The signed decision capability accepts
Ollama and Jev. The separate structured-provider test also supports
OpenAI-compatible services. Ollama has no calibrated Jev confidence score.
A policy requiring a minimum confidence must abstain on local results.

### Version 1 compatibility

Fresh CLI projects use `statement_source` set to `bindings-v1` in
`example.json`. The installer derives parameterized full-row inserts and
primary-key lookups from the signed application's record declarations.
It validates the generated statements against the fresh database.
Previously installed projects and site snapshots keep their own pinned
statements. The five original SQL files under `examples/invoice/statements`
serve only as compatibility and migration inputs.
