# Tutorial: compose flow, records, retrieval and an agent

The invoice-AI example is the quickest composition proof. It reuses the
invoice flow and record operations, adds a policy knowledge capability, then
adds an agent with bounded model and tool budgets. The application remains a
single declarative definition; the host and frontend do not gain invoice-
specific branches.

## Read the composition

```sh
rg -n '"intake"|"validate"|"save"|fastgentic\.knowledge@1|fastgentic\.worker@1' \
  examples/invoice/application-ai.json examples/invoice/application.json
```

The `$include` in [`application-ai.json`](../../examples/invoice/application-ai.json)
reuses the base invoice definition. The referenced registry, local model,
policy index and execution store are source/runtime inputs. They are not
embedded in application WASM.

## Build the complete source fixture

Follow the local-model prerequisites in [agentic worker](agentic-worker.md),
then prepare a new directory:

```sh
node examples/build.mjs invoice-ai
node examples/prepare.mjs invoice-ai target/composed-invoice-tutorial
```

Run the command printed by preparation in terminal 1 and invoke from terminal
2:

```sh
cd target/composed-invoice-tutorial
fastgentic invoke invoice.assess --input input.json
```

The prepared input deliberately contains a synthetic approval exception. The
result should preserve the distinction between retrieved evidence, model
assessment, deterministic validation and any required review. A model response
does not grant approval.

## Change JSON, not the host

In a disposable checkout, edit a bounded policy value in
`examples/invoice/application-ai.json`, keeping its relative include beside
`examples/invoice/application.json`. Rebuild with `node examples/build.mjs
invoice-ai` and prepare a fresh tutorial directory. The authoring build
writes its canonical definition to `target/pr-07/invoice-ai/definition.json`
when using the default example assets directory. Compare it with the earlier
build's definition. For a complete CLI export and byte-level JSON round trip,
run the [Travel flow tutorial](deterministic-flow.md#compare-canonical-exports).

Do not add React, CSS, SQL glue, a route server or a native decision branch for
the change. If the required behavior cannot be expressed by the current
capabilities, raise a platform capability gap instead.

Stop the service with Ctrl-C. Preserve the disposable directory for evidence;
use a new one for a clean run. This source fixture proves composition with
synthetic records, policy cards and a configured local model, not production
finance automation.
