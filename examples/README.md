# Run the examples

See [version 2 demo setup](../docs/operations/self-describing-demos.md) for local mirrors, GitHub descriptors and scoped settings. The practice desk, shared inbox and both house-buying modes have separate build definitions. See the [migration matrix](../docs/evidence/PR-PC-15.5.md#example-migration-matrix) for the status of other entries.

To check a descriptor from the repository root with the [0.5.3 native preview](https://github.com/profitgrowinginnovator/fastgentic/releases/tag/v0.5.3), run `fastgentic demo check-manifest examples/review-desk/demo.json`. If the result includes `requires_inspection`, use the signed publication for the next step. A checkout alone lacks the signed envelope and artifacts.

**Want to try a website?** [Launch a demo in two commands](../README.md#try-a-demo). The instructions below are for modifying examples or running them from source.

Install the public CLI following the [installation instructions](../README.md#install-fastgentic). Check `fastgentic doctor` in each terminal.

## Invoice and onboarding in webchat

- [Review desk](review-desk/README.md) gives each person eight practice cases and saves their progress.
- [Shared inbox](shared-inbox/README.md) lets five people claim and decide the same two tasks. Until the team package is published, use its source instructions.

## Travel disruption assistant

Run the bundled travel template to compare a train and a flight against the employer’s policy. [Install, run and test the signed flow](travel/README.md)

## House Buying demo

Buy a house through a full website with buyer, seller, both firms and estate agent perspectives. Review documents, negotiate a price, research cited advice and make independent signed decisions. [Open the House Buying demo](house-buying/README.md).

## Network incident demo

Use Node 24, Ollama and the native CLI from this revision. Prepare the source-build toolchain once with `bash examples/toolchain.sh` on Apple Silicon macOS. The CLI supplies the released compiler and WAC. From the repository root run:

```sh
npm ci --prefix examples/travel/mcp --ignore-scripts
node examples/build.mjs network
node examples/network/incident.mjs edge-incident
```

Choose a new project directory. The driver verifies the pinned model and embedding, starts its own loopback model and maintenance calendar, invokes the signed incident, then delivers the field engineer’s confirmation twice and checks the result. Allow about 4 GB for the model cache.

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

In a second terminal in `demo-invoice`, run `fastgentic invoke invoice.validate --input input.json`. For the [consent starter](onboarding/README.md), initialize with `fastgentic init demo-onboarding --example onboarding`, run the same build and serve commands in that directory, then invoke `onboarding.start` with its provided input.

### Check invoice approval in the browser

Use the [review desk](review-desk/README.md) to practise decisions or
the [shared inbox](shared-inbox/README.md) to claim a task. Both use the
shared JSON-render webchat.

For SDK compatibility testing, keep the CLI project above and stop its
server. From the checkout root, run the following with Node 24 and a new
private workspace directory. The test uses a local gateway and stops it
after verifying both outcomes and rejection of an invalid credential.

```sh
npm ci --prefix sdk
npm run build --prefix sdk
(cd demo-invoice && fastgentic build infrastructure.json -o infrastructure.wasm)
node sdk/tests/signed-validator.mjs demo-invoice invoice-workspace
```

### Use your qualified extension registry

From the checkout, the toy example uses its own registry. Build the registry with the qualified P3 toolchain. The separate roundtrip test deliberately replaces its text component to test digest drift. Use the extension registry below for the original greeting. The CLI copies no external runtime into the native host.

```sh
python3 scripts/build-compiler-fixtures.py
cargo build --locked -p fastgentic-host
cargo test --locked -p fastgentic-compiler --test compiler new_extension_without_host_or_compiler_rebuild -- --exact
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

| Example      | Prepare                                               | What the invocation does                                                                                                                                      |
| ------------ | ----------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| AI invoice   | `node examples/prepare.mjs invoice-ai demo-assess`    | Seeds the policy index and assesses a synthetic invoice for 6400 using retrieval and local inference. Start Ollama first (below).                             |
| MCP server   | `node examples/invoice/serve-mcp.mjs demo-mcp-server` | Exposes the signed invoice tool to an MCP client on loopback port 49408.                                                                                      |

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

Use a matching CLI with `fastgentic sdk serve --help` and `fastgentic package-profile --help`. The release templates and SDK archive include their compiled resources. For source examples on Apple Silicon macOS, install Node 24 and rustup, run `fastgentic doctor` once to unpack the CLI tools, and run `bash examples/toolchain.sh` from the checkout.

| Source example                              | Build command                              |
| ------------------------------------------- | ------------------------------------------ |
| Toy extension                               | `node examples/build.mjs toy`              |
| Infrastructure                              | `node examples/build.mjs infrastructure`   |
| AI invoice or invoice with MCP presentation | `node examples/build.mjs invoice-ai`       |
| Invoice MCP protocol server                 | `node examples/build.mjs mcp-server`       |
| Network incident                            | `node examples/build.mjs network`          |
| Conveyancing                                | `node examples/build.mjs conveyancing`     |
| Travel approval and browser centre          | `examples/travel/approval/demo.sh prepare` |

For the AI invoice and conveyancing, run `node examples/models.mjs both` to verify the local model cache. Start Ollama in another terminal from the checkout before preparing the project:

```sh
OLLAMA_MODELS="$PWD/target/pr-07/embedding-models" OLLAMA_HOST=127.0.0.1:49271 OLLAMA_NO_CLOUD=1 ollama serve
```

Use port 49273 for conveyancing. Keep the service running during preparation and invocation. If an invocation returns `runnable`, run `fastgentic resume EXECUTION_ID` until the invoice returns its review decision or the conveyancing case waits for `review-case`. The CLI prints the execution ID in each receipt.

The setup script installs the development toolchain under `~/.cache/fastgentic/p3-dev`. The default build output is `target/`. Set `FASTGENTIC_EXAMPLE_ASSETS` to an absolute directory to use a separate cache and substitute that directory for `target` in the shell commands. `P3_DEV_ROOT` selects the isolated Rust and WASI SDK installation. `FASTGENTIC_RELEASE_LIB` can select a matching extracted `libexec/fastgentic` directory.

## Embedded clients

The [SDK release quickstart](../docs/sdk/release-quickstart.md) starts a local development endpoint from the macOS arm64 companion archive. It bundles the signed-profile network and onboarding WASMs and the npm tarballs. The headless example invokes it from Node. The React example invokes it from a browser. The React Native screen currently has iOS and Android JavaScript bundle checks.

## House Buying and execution inspection

See [launch, resume and reset instructions](house-buying/README.md), [presenter scenes](house-buying/presenter.md), and [local/public deployment boundaries](house-buying/deployment.md). The [generic explorer](explorer/README.md) and [scenario manifests](scenarios) also run against signed invoice and network applications. Exact qualification and measured limits are recorded in [PR-20](../docs/evidence/PR-20.md).
