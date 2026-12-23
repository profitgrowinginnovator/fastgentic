# Building and qualifying changes

Read the [architecture](ARCHITECTURE.md), [contracts](CONTRACTS.md), [human work model](HUMAN_WORK.md), [implementation plan](IMPLEMENTATION.md) and [repository instructions](AGENTS.md). Implement one milestone at a time. Keep the five core abstractions and vendor-independent kernel. Record changes to trust, compatibility or a qualified boundary in an ADR.

## Choose a workflow

See [independent delivery](docs/operations/independent-delivery.md) for
development installers, per-example qualification, mobile tests and release
promotion. For a Markdown or documentation screenshot update, run these
checks from the repository root before opening your PR.

```sh
node scripts/orchestration/check-constitution.mjs --documentation
node scripts/orchestration/readme.mjs
```

GitHub checks local links, images, anchors and the installation examples.
It also scans new commits for credentials. Keep changes to executable
examples in a separate PR when you want the documentation-only checks.

## Build and test code

Use Rust 1.97 and the repository lockfile. Build the public frontend with `cargo build --release --locked -p fastgentic`. Local source installation also needs the private release assets. The macOS packager consumes the PR-11 runtime under target/pr-11/runtime, PR-06 registry under target/pr-06/registry, local-infrastructure and sqlite-provider guest artifacts under target/wasm32-wasip3/debug and the qualified tools in P3_DEV_ROOT. See the [toolchain evidence](docs/evidence/PR-01.md) and [runtime manifest](docs/evidence/pr-11/runtime.json).

From the repository root run `python3 scripts/pr13/release.py target/dist/fastgentic-macos-arm64` with a new output directory. For Linux/amd64, provide the Linux target release build, `--platform linux-amd64` and `--linux-tools DIR`. The [download helper](scripts/pr13/linux-tools.py) checks the two Linux tool digests. Build-time dependencies include the locked Cargo registry and the WAC 0.12.0 source licence.

Run `cargo fmt --all --check`, Clippy, applicable kernel and signed guest integration tests and `python3 scripts/check-native-boundary.py`. Run the [extracted archive acceptance](scripts/pr13/acceptance.py) with the release tarball and the [README test](scripts/pr13/documentation.py) with the absolute release executable. Regenerate command documentation by appending `--generate` to the latter command. The release CI runner needs the qualified private assets and tool cache. Record tool versions, failed attempts, exits, digests and limitations in the milestone evidence. Obtain owner approval before external deployment or merge.

The development machine cross-built the Linux executables with cargo-zigbuild 0.19.7, Zig 0.15.2 and the Rust x86_64-unknown-linux-gnu target. With the qualified Zig on PATH, run `cargo zigbuild --release --locked --target x86_64-unknown-linux-gnu -p fastgentic -p fastgentic-host -p fastgentic-compiler` before assembling the Linux archive. Verify the resulting executable digests against the evidence for the release being distributed.

Submit changes to `main` through a pull request from a feature branch. The required checks are Rust and CLI quality, SDK quality and Security audit. See the [repository rules](docs/private-hosting.md).
