# Run the examples

Install the public CLI following the [installation instructions](../README.md#install-and-run-locally). Check `fastgentic doctor` in each terminal.

## Travel disruption assistant

Run the bundled travel template to compare a train and a flight against the employer’s policy. [Install, run and test the signed flow](travel/README.md)

## Network incident demo

Prepare the [network reference components and A2A client environment](../docs/evidence/PR-12.md), the [local MCP peer environment](../docs/evidence/PR-08.md) and the [pinned model and embedding caches](../docs/evidence/PR-07.md). Use the qualified macOS reference environment with Ollama and free loopback ports 49312 and 49313. Allow about 4 GB for the temporary verified model copies. From the repository root run `python3 examples/network/demo.py edge-incident` with a new destination. The demo starts and stops its own model and calendar services. The CLI starts the incident as the operations identity. The fixture exercises delivery by a different identity, retries the event to check idempotency and resumes the original execution.

## Hello, from a clean install

In terminal 1:

```sh
fastgentic init hello
cd hello
fastgentic build application.json -o application.wasm
fastgentic run application.wasm --profile local
```

In terminal 2, run `cd hello` and `fastgentic invoke hello.echo --input input.json`. The execution returns `{"message":"hello"}`. Stop the server with Ctrl-C.

## Invoice and customer onboarding

Use the CLI and templates built from this revision. In the first terminal, run:

```sh
fastgentic init demo-invoice --example invoice
cd demo-invoice
fastgentic build application.json -o application.wasm
fastgentic run application.wasm --profile local
```

In a second terminal in `demo-invoice`, run `fastgentic invoke invoice.validate --input input.json`. To try onboarding, initialize with `fastgentic init demo-onboarding --example onboarding`, run the same build and serve commands in that directory, then invoke `onboarding.start` with its provided input.

### Use your qualified extension registry

From the checkout, the toy example uses its own registry. Start with the qualified PR-03 registry directory. The CLI copies no external runtime into the native host.

```sh
fastgentic init demo-toy
cp examples/toy/{application,base,capabilities,input}.json demo-toy/
cp examples/toy/local-config.json demo-toy/fastgentic.json
cp -R target/pr-03/extension/registry demo-toy/.fastgentic/registry
cd demo-toy
fastgentic build application.json -o application.wasm
fastgentic run application.wasm --profile local
```

In a second terminal in the project, run `fastgentic invoke toy.main --input input.json`.

For the invoice definition with MCP presentation, the same procedure uses the qualified PR-07 registry. From the checkout:

```sh
fastgentic init demo-mcp
cp examples/invoice/{application,application-ai,application-mcp,input}.json demo-mcp/
cp examples/invoice/mcp-local-config.json demo-mcp/fastgentic.json
cp -R target/pr-07/registry demo-mcp/.fastgentic/registry
cd demo-mcp
fastgentic build application-mcp.json -o application.wasm
fastgentic run application.wasm --profile local
```

Invoke `fastgentic invoke invoice.validate --input input.json` in the project. This exercises the approval flow. The protocol client and server walkthrough below has separate prerequisites.

### Sign and run an infrastructure profile

From the checkout with the qualified PR-05 component and lock:

```sh
fastgentic init demo-store
cp examples/infrastructure/artifact-project.json demo-store/fastgentic.json
cp examples/infrastructure/artifact-input.json demo-store/input.json
cd demo-store
fastgentic package-profile --component ../target/pr-05/local.wasm --lock ../target/pr-05/local.lock.json --bindings ../examples/infrastructure/artifact-binding.json --signing-key .fastgentic/development.pem --key-id development --tenant local --expiry-ms 2000000000000 --output profile
mkdir profile/data
fastgentic run profile/infrastructure.wasm --deployment profile/deployment.json --identity local-user
```

In another terminal in the project, run `fastgentic invoke local.artifacts --input input.json`. The signed provider returns a SHA-256 digest and byte count.

## Repository examples

Choose one row. From the repository root, run its **prepare** command once. The helper creates a new project with synthetic input and local signing material, then prints the exact `fastgentic run` and `fastgentic invoke` commands. Run those two commands in separate terminals **inside the new project directory**. You can edit input.json and invoke again. Choose a fresh directory to reset a demo.

| Example | Prepare | What the invocation does |
| --- | --- | --- |
| AI invoice | `python3 examples/prepare.py invoice-ai demo-assess` | Seeds the policy index and assesses a synthetic invoice for 6400 using retrieval and local inference. Start Ollama first (below). |
| MCP server | `node examples/invoice/serve-mcp.mjs demo-mcp-server` | Exposes the signed invoice tool to an MCP client on loopback port 49408. |
| Conveyancing | `python3 examples/prepare.py conveyancing demo-case` | Runs the model and suspends the case at the review-case human task. Start Ollama first. [Reviewer workspace and document workflow](../docs/evidence/PR-09.md) |

### Look up a network node and delegate across applications

From the repository root, extract the matching SDK kit so `fastgentic-sdk/profile.json` exists. Start its signed workspace:

```sh
fastgentic sdk serve fastgentic-sdk --token-file demo-token
```

From a second terminal in the same directory, run:

```sh
node examples/network/lookup.mjs network demo-token
node examples/network/lookup.mjs dispatch demo-token
```

The first command looks up edge-a directly. The second starts a parent execution, resumes its delegated child, then resumes the parent to return the lookup result.

### Call the invoice tool over MCP

Prepare the MCP server row and start its printed run and invoke commands. The invoke command listens for one MCP session. In a third terminal, starting at the repository root:

```sh
cd demo-mcp-server
node ../examples/invoice/mcp-client.mjs
```

The client initializes a session, lists the tool and calls it with an approved invoice. The server invocation finishes when the client closes the session.

## Extra prerequisites

Hello and basic invoice run with the CLI release alone. The other rows reuse built components in the checkout. Build the relevant fixtures before running them on a fresh checkout:

| Example | Fixture build or setup |
| --- | --- |
| Toy | Run `python3 scripts/verify-pr03.py` to generate the extension registry. |
| Infrastructure | Run `python3 scripts/build-infrastructure.py`. |
| AI invoice and MCP-declared invoice | Follow the [invoice AI build instructions](../docs/evidence/PR-07.md#implementation-and-reproducibility) for the registry and signed profile. The MCP CLI validation example needs the registry only. |
| MCP server | Prepare the signed adapter, application and Node 24 from [PR-08](../docs/evidence/PR-08.md). |
| Network and dispatch | Build the qualified runtime and run `python3 scripts/pr12/build.py` as described in [network qualification](../docs/evidence/PR-12.md). |
| Conveyancing | Prepare the signed human profiles, runtime and synthetic versioned documents using the [conveyancing qualification](../docs/evidence/PR-09.md). |

For **AI invoice**, start `OLLAMA_HOST=127.0.0.1:49271 ollama serve` in a third terminal with the qualified gemma3:latest and all-minilm:22m models in its model directory. For **conveyancing**, start `OLLAMA_HOST=127.0.0.1:49273 ollama serve` with the qualified Gemma model. Keep the service running during preparation and invocation. The pinned model digests are in the [model qualification](../docs/evidence/PR-07-evaluation.md).

## Embedded clients

The [SDK release quickstart](../docs/sdk/release-quickstart.md) starts a local development endpoint from the macOS arm64 companion archive. It bundles the signed-profile network and onboarding WASMs and the npm tarballs. The headless example invokes it from Node. The React example invokes it from a browser. The React Native screen currently has iOS and Android JavaScript bundle checks.
