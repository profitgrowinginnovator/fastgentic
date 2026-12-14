# Start a Fastgentic demo

This page is for prepared websites. For a small JSON application that builds
and runs without a model or website download, use the [offline application
tutorial](../tutorials/deterministic-flow.md) first.

The prepared websites use Fastgentic 0.3.0 on Apple Silicon macOS. Use a Chromium-based browser for document signing. The CLI itself has native installers for macOS, Windows and GNU/Linux on x86-64 and ARM64.

## Install the CLI

With [Cargo Binstall](https://github.com/cargo-bins/cargo-binstall#installation) installed:

```sh
cargo binstall fastgentic
fastgentic --version
```

These demos need version 0.3.0. The plain command selects the latest crates.io release; use the GitHub preview instructions below if it selects an older version. See the [release status](status.md) for availability.

## Install the GitHub native preview

Save the small [0.3.0 installation manifest](https://raw.githubusercontent.com/profitgrowinginnovator/fastgentic/v0.3.0/docs/demos/native-cli.Cargo.toml) as `fastgentic.Cargo.toml`, then run:

```sh
cargo binstall --manifest-path fastgentic.Cargo.toml --only-signed --strategies crate-meta-data fastgentic@0.3.0
fastgentic --version
```

Binstall downloads the native executable for your machine and verifies its signature. It does not compile source or require a checkout, Homebrew or a separate Minisign installation. This is Binstall's [standalone manifest workflow](https://github.com/cargo-bins/cargo-binstall/blob/main/SUPPORT.md#installing-a-project-that-is-not-on-cratesio). Source compilation and third-party binary fallbacks are disabled. To choose a target explicitly, add `--targets` and one of:

| Platform | x86-64 | ARM64 |
|---|---|---|
| macOS | `x86_64-apple-darwin` | `aarch64-apple-darwin` |
| Windows | `x86_64-pc-windows-msvc` | `aarch64-pc-windows-msvc` |
| Ubuntu / GNU/Linux | `x86_64-unknown-linux-gnu` | `aarch64-unknown-linux-gnu` |

## Open your first website

Network Desk needs no model download:

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.3.0:examples/network/demo.json
fastgentic demo run network
```

Keep that terminal running. The launcher opens the browser when the backend is ready and prints the local URL. In another private terminal, find the session and retrieve its access token:

```sh
fastgentic demo sessions network
fastgentic demo credentials network SESSION_ID --show
```

Replace `SESSION_ID` with the listed session, then enter the token in the website. Try looking up a network device and following its connections. [Network walkthrough](../../examples/network/README.md).

## Add local AI

For [Travel](../../examples/travel/centre/README.md) and [House Buying](../../examples/house-buying/README.md), install [Ollama 0.40.21](https://github.com/ollama/ollama/releases/tag/v0.40.21) on PATH. The launcher starts its own local model server; you do not need to start one yourself.

Preparation shows the download sizes and model licences before asking for consent. House Buying needs about 3.4 GB of model content, 16 GB RAM and at least 8 GB free disk. Travel needs about 46 MB of embeddings, reused when already present. Runtime and website downloads are additional. Models are pinned to exact content; changing an upstream tag does not silently change your demo.

The [README](../../README.md#try-a-demo) has the exact prepare/run pair for all five websites. House Buying uses separate browser profiles and role credentials; start with `fastgentic demo credentials house-buying SESSION_ID --role sale/buyer --show` for the buyer.

## Stop, resume and update

Press Ctrl-C to stop the session's services and keep its case. Resume the same case with:

```sh
fastgentic demo sessions DEMO
fastgentic demo run DEMO --resume SESSION_ID
```

Resume uses the original application/runtime pins and ports. Retrieve current access credentials after a restart. Synthetic signing certificates last four hours and are not silently renewed.

To try a newer published release, update the tag in your `prepare` command; the next ordinary `run` creates a fresh case. Existing sessions keep their original versions. [Versions, offline use, signing and cleanup](README.md).

## Published snapshots

The quickstarts select `v0.3.0`, which has signed demo publications. A moving
branch such as `main` can point to a newer maintenance commit before its demo
artifacts have been published. If preparation reports `artifacts not yet
available`, select the published release tag used above. Your previous prepared
installation is retained. After preparation succeeds, use `fastgentic demo run`
with the demo name as usual.

## Build from source

Contributors and users of the optional full browser autoplay can follow the [House Buying source-development guide](source-development.md). Its Node/Playwright build and automation dependencies are separate from normal prepared-demo use.
