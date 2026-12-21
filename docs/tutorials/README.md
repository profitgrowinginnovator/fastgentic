# Learn Fastgentic by building

Fastgentic applications are JSON definitions compiled into signed WebAssembly
and executed by the Rust host. The same execution contract carries flows,
agents, retrieval, records and human work. The renderer and protocol clients
are separate consumers of that contract; they do not become a second place for
business rules.

## Pick a first route

[See how the JSON fits together](../application-blueprint.md) or [launch a website in two commands](../../README.md#try-a-demo). For a hands-on introduction, [build and export your own flow](../../README.md#build-your-first-application).

| If you want to… | Start here | CLI and assets |
| --- | --- | --- |
| Get your first result | [Run a deterministic flow](deterministic-flow.md) | Installed Fastgentic `0.3.0` with its bundled compiler, registry and Travel template. |
| Give a worker bounded model access | [Run an agentic worker](agentic-worker.md) | Source-built CLI and runtime from this checkout, Invoice-AI fixture built by the checkout's helper, and the local model cache listed in the tutorial. |
| Search permitted knowledge | [Add retrieval](knowledge-rag.md) | Source-built CLI and runtime from this checkout, matching Invoice-AI fixture and local models. Preparation seeds a fresh policy index. |
| Pause for a person | [Add human work](human-task.md) | Source-built CLI and runtime from this checkout, plus the House Buying browser and local model prerequisites in the source guide. |
| Keep business records | [Use a system of record](system-of-record.md) | Installed Fastgentic `0.3.0` with its bundled Travel template and local SQLite profile. |
| Combine the pieces | [Compose an application](composed-application.md) | Source-built CLI and runtime from this checkout, plus the matching Invoice-AI helper, fixture and local models. |

The two Travel tutorials were checked with the installed `0.3.0` release on Apple Silicon macOS. Once the release and its bundled assets are installed, the tutorials work offline.

For the source tutorials, the CLI package version comes from this checkout's
[`Cargo.toml`](../../Cargo.toml). Use the [source runtime
setup](../demos/source-development.md) to build the CLI and runtime from the
same checkout and put that executable on PATH. Run `fastgentic --version`
in that configured shell to confirm the source version.

For the prepared websites, follow the [website guide](../demos/getting-started.md)
for the Apple Silicon macOS `v0.3.1` snapshot and its prerequisites.

## Status and boundaries

- A local model is operator-configured. Fastgentic does not bundle external
  model weights, credentials or a database in an application definition.
- The travel supplier and browser identity in the travel website are
  explicitly simulated. The invoice boolean browser page is not human
  approval. The human-work tutorial uses synthetic documents and identities.
- Exercise the local [MCP supplier](../../examples/travel/README.md#exercise-the-synthetic-mcp-supplier) or the signed [A2A approval workflow](../../examples/travel/approval/README.md). The [SDK quickstart](../sdk/release-quickstart.md) records the macOS arm64 kit and React and React Native prerequisites. See each guide for its actual client and platform coverage.

## The recurring loop

```text
JSON definition -> validate -> build/sign -> test -> run -> invoke/resume
                                      |                  |
                                inspect/export       durable state
```

Keep `.fastgentic` private because it contains development keys, trust material and local state. For deployment, credentials and mutable records, continue with
the [configuration and secrets guide](../configuration-and-secrets.md), the
[offline package guide](../deploy/offline.md), and the [Cloud Run deployment guide](../deploy/gcp-cloud-run.md). Build your signed application locally and carry the same `application.wasm` to the configured cloud profile. That guide covers offline packaging and the dry-run plan, the zero-traffic candidate, and the separate decisions to promote or roll back.

## When something fails

Read the command's stderr and check `fastgentic doctor` before changing a
definition. A `runnable` receipt marks a durable checkpoint. Use
`fastgentic resume EXECUTION_ID` with the same project and deployment. Never
blindly repeat an uncertain external effect. Use a fresh disposable project
for a reset; `fastgentic reset --yes` removes local execution history only
after the service is stopped.

For the full command surface, see the [CLI reference](../cli.md). The checked-
in `docs/cli.md` is generated from the source CLI, so confirm it matches
the executable selected for your path.
