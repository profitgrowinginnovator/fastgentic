# Invoice examples

The existing small approval-check browser runs a signed boolean validator. **Check missing approval** fails; **Check with approval** completes. The input flag is supplied by the caller. This is not independent human workforce approval or a payment service.

See the [native qualification inventory](../../docs/demos/status.md) before using the prepared path. Once the compatible native preview and matching authenticated artifacts are qualified on Apple Silicon macOS:

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/invoice/demo.json
fastgentic demo run invoice
```

Enter the token displayed privately by `fastgentic demo credentials invoice SESSION_ID --role website/gateway-operator --show`. No model, Node/Python installation or checkout is required for this small manual browser. Each run has a separate private durable store. See [prepare, versions, resume and cleanup](../../docs/demos/README.md).

The separate invoice-AI examples include model assessment, RAG and durable review. They remain source CLI workflows: packaging them requires an ordinary action adapter and explicit human-review/model/index provisioning. The small boolean page does not implement those capabilities. The [read-only explorer](../explorer/README.md) can inspect invoice execution, but does not approve invoices.

The original source browser build and CLI commands are in [examples](../README.md#check-invoice-approval-in-the-browser).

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
