# Fastgentic

When a network link goes down, who should act? A Fastgentic application can look up the on-call engineer, check the maintenance calendar, retrieve the right playbook and ask a model for a recommendation. The business flow pauses for the engineer. When they confirm the repair, the same execution resumes and records who closed it.

The application is a signed WASI P3 component. Its infrastructure profile connects it to records, knowledge, models and protocols. You can run the application locally and deploy the same application WASM to a private Cloud Run revision.

## Install and run locally

The package targets Apple Silicon macOS and x86-64 GNU/Linux. Have Python 3.11+ and OpenSSL 3 on PATH. If you have Cargo but haven’t installed cargo-binstall yet, run:

```sh
cargo install cargo-binstall --locked
```

Once the first release is published, install Fastgentic and check the bundled tools:

```sh
cargo binstall fastgentic
fastgentic doctor
```

Until publication, use a qualified release archive. The CLI carries its compiler, kernel and composition tools. The first invocation unpacks them into a private cache. A measured clean-room hello quickstart took 120.8 seconds including compilation and tests. Starting a previously built application skips compilation. [Offline installation and prerequisites](docs/getting-started.md)

## Try the network incident demo

From a checkout with the network reference components, model weights and local MCP client dependencies prepared, run:

```sh
python3 examples/network/demo.py edge-incident
```

Watch one synthetic outage move through the topology database, deterministic diagnosis, access-controlled playbook retrieval and an authenticated MCP maintenance-calendar tool. A local Gemma worker recommends the next action. The CLI returns a waiting execution ID. The demo then delivers a field engineer’s confirmation and prints a receipt containing the engineer, playbook, calendar result and model token count. The signed application and local state stay in `edge-incident`. [One-time demo setup](examples/README.md#network-incident-demo)

An A2A client can also ask the same application for the engineer assigned to `edge-a`. Run the local A2A SendMessage example from the prepared checkout:

```sh
target/pr-12/client-env/bin/python scripts/pr12/protocols.py send
```

### Take the application to Cloud Run

Configure the demo project's `fastgentic.json` with your operator-provided GCP profile, signed production bindings for the incident services, external PostgreSQL execution store and authenticated scheduler. From a machine with access to that private environment, run:

```sh
cd edge-incident
fastgentic deploy application.wasm --target gcp --dry-run
fastgentic deploy application.wasm --target gcp --yes
fastgentic status --target gcp
```

The first command after `cd` prints the plan offline. The approved deployment stages a candidate at zero traffic and calls its configured smoke capability. Promotion is a separate operator action. Live GCP qualification is still open. [GCP configuration and rollback](docs/deploy/gcp-cloud-run.md)

### Start with hello

For a first run with just the release and no model or cloud account:

<!-- hello-start -->
```sh
fastgentic init hello
cd hello
fastgentic validate application.json
fastgentic build application.json -o application.wasm
fastgentic build infrastructure.json -o infrastructure.wasm
fastgentic test application.json
fastgentic run application.wasm --profile local
```

In a second terminal in the same project directory:

```sh
fastgentic invoke hello.echo --input input.json
fastgentic inspect application.wasm
fastgentic export application.wasm -o exported.json
```

The completed execution contains the output `{"message":"hello"}` in its `output_json` field. Stop the service with Ctrl-C. The project retains its execution history under `.fastgentic/state`.
<!-- hello-end -->

## Embed in an existing app

The [embedded release quickstart](docs/sdk/release-quickstart.md) runs the same signed network application from a Node client and a React shell. The React Native example builds for iOS and Android. Device qualification is pending.

## Package and deploy

`fastgentic package application.wasm --target oci` produces a signed offline OCI artifact. A Cloud Run image uses a separate production configuration, external execution store and authenticated scheduler. The cloud plan and image build context can be inspected offline. [Offline installation](docs/deploy/offline.md) · [Cloud Run](docs/deploy/gcp-cloud-run.md)

[Command reference](docs/cli.md) · [Authoring applications](docs/application-authoring.md) · [Infrastructure](docs/infrastructure.md) · [Extensions](docs/extensions.md) · [Examples](examples/README.md) · [Troubleshooting](docs/troubleshooting.md) · [Architecture](ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md)

Third-party notices accompany each release.

## Licence

Fastgentic is available under the [MIT License](LICENSE).
