# Fastgentic

Fastgentic runs signed applications that combine deterministic flows, AI, knowledge retrieval, systems of record and human decisions. A small Rust host executes WASI P3 components. Applications can suspend for work, restart from a checkpoint and keep a journal of their effects.

```mermaid
flowchart LR
    CLI[fastgentic] --> A[Signed application WASM]
    CLI --> I[Signed infrastructure WASM]
    A --> H[Wasmtime host]
    H --> I
    I --> S[(Execution store)]
    I --> P[Providers and adapters]
```

## Install and run locally

Extract the archive for your qualified platform, verify its SHA-256 and put the extracted **bin** directory on PATH. Keep the adjacent **libexec** directory. The local release requires Python 3.11 or later and OpenSSL 3. It bundles its compiler, host, composition tools and local providers. [Installation and platform evidence](docs/getting-started.md)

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

## Embed in an existing app

The [embedded release quickstart](docs/sdk/release-quickstart.md) runs the same signed network application from a Node client and a React shell. The React Native example builds for iOS and Android. Device qualification is pending.

## Package and deploy

`fastgentic package application.wasm --target oci` produces a signed offline OCI artifact. A Cloud Run image uses a separate production configuration, external execution store and authenticated scheduler. The cloud plan and image build context can be inspected offline. [Offline installation](docs/deploy/offline.md) · [Cloud Run](docs/deploy/gcp-cloud-run.md)

[Command reference](docs/cli.md) · [Authoring applications](docs/application-authoring.md) · [Infrastructure](docs/infrastructure.md) · [Extensions](docs/extensions.md) · [Examples](examples/README.md) · [Troubleshooting](docs/troubleshooting.md) · [Architecture](ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md)

The repository supplies no project-level distribution licence. Third-party notices accompany the release. The owner must select redistribution terms before a public distribution.

## Licence

Fastgentic is available under the [MIT License](LICENSE).
