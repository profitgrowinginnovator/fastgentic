# Tutorial: run an agentic worker

For a tool-using worker, [build the warehouse assistant](../../examples/workers/README.md). For a model decision inside a deterministic flow, see [the triage example](../application-blueprint.md#give-a-worker-one-job).

An agentic worker adds a bounded model decision to the same signed execution
contract. The checked-in invoice example asks a local model to classify a
synthetic invoice under a policy; deterministic amount and duplicate checks
remain in the application.

This is a source-checkout tutorial. It does not download a model for you and
does not use a paid provider.

## Prerequisites

Follow [the source-development setup](../demos/source-development.md) to
install Node 24, Rust 1.97 and the qualified P3 toolchain and runtime on Apple
Silicon macOS. The Invoice-AI source profile expects a local model listener on
loopback port 49271. Start Ollama with the `gemma3:latest` and
`all-minilm:22m` models already available in its local cache:

```sh
OLLAMA_HOST=127.0.0.1:49271 OLLAMA_NO_CLOUD=1 ollama serve
```

Leave that terminal running during preparation and invocation. The local
profile uses these source-fixture bindings. See the [model profile
guide](../configuration-and-secrets.md#use-a-named-model-profile) for
operator-managed settings and credentials.

Check the worker and its model grants before running it:

```sh
rg -n 'fastgentic\.worker@1|model:assess|max_tokens|invoke:policy' \
  examples/invoice/application-ai.json
```

## Prepare and run

From the repository root, choose a new disposable directory:

```sh
node examples/build.mjs invoice-ai
node examples/prepare.mjs invoice-ai target/invoice-agent-tutorial
```

The preparation creates a project, signed application and deployment fixture.
It prints the exact `fastgentic run` command, including the selected identity.
Run that printed command in terminal 1. In terminal 2, run the printed invoke
command or, for the standard fixture:

```sh
cd target/invoice-agent-tutorial
fastgentic invoke invoice.assess --input input.json
```

The input describes a synthetic 6400 invoice with an unverified bank-change
request. A completed or runnable receipt is the result of the configured
profile; it is not evidence of general model quality. A runnable receipt can
be resumed with `fastgentic resume EXECUTION_ID`.

## Try a safe change

Edit the fixture's `note` to describe a resolved, independently verified
change, then invoke it as a new execution. Keep the deterministic amount and
duplicate fields present. Compare the model receipt and the final policy
decision; do not edit execution state or the policy index directly.

Stop the Fastgentic service and the tutorial’s Ollama process with Ctrl-C. Retain the project while inspecting the run, or
remove the disposable tutorial directory after all owned processes stop. To
recover from a stopped service, restart it with the same deployment and resume
the recorded execution; do not rerun a request whose external effect is
uncertain.

## What is and is not bundled

The model adapter is a real local integration when the configured profile is
available. The model weights, endpoint, credentials, policy index and
execution store are operator/runtime inputs. The application only declares
the capability, budgets, policy and grants. See the [model boundary notes](../demos/signed-model-backend.md)
for the source-only qualification limits.
