# Install and run

[Install the signed CLI](../README.md#install-fastgentic), then [try a prepared website](../README.md#try-a-demo) or [build a JSON flow](../README.md#build-your-first-application).

## Offline archive installation

For offline installation, use the release archive and its adjacent checksum from the same qualified build. The archive includes one public entrypoint, a private library directory, an inventory of file hashes and third-party notices. Developer machines need Python 3.11+ on PATH as python3, OpenSSL 3 and a filesystem that supports Unix sockets. Installation and execution are offline. See the [release evidence](evidence/PR-13.md) for tested platforms and first-run timings.

From the directory containing the macOS arm64 archive:

```sh
shasum -a 256 -c fastgentic-macos-arm64.tar.sha256
tar -xzf fastgentic-macos-arm64.tar.gz
export PATH="$PWD/fastgentic-macos-arm64/bin:$PATH"
fastgentic doctor
```

The Linux archive uses the same layout. Source builds from the Rust workspace must assemble the private release files as described in [Contributing](../CONTRIBUTING.md).

Follow the [README quickstart](../README.md#build-your-first-application). Init creates a new directory, generates a private Ed25519 development key and writes the local trust root, application, infrastructure and input. Keep the generated key private. Do not share the project state directory between operating-system users. A clean installation needs no cloud account, Docker, database service or model weights for hello.

Validate uses the actual compiler. Build returns a component digest. Inspect checks signature, digest and expiry, instantiates the component and reads its exported definition. Export creates a new file containing the exact bytes returned by the signed component. A rebuilt exported definition retains its dependency pins. Test invokes declared cases against isolated state.

Run stays in the foreground. Invoke uses the project-owned socket and the service's fixed identity. Processes with access to this socket have that identity's authority. A runnable result includes an execution ID; restart the service with the same deployment and use `fastgentic resume EXECUTION`. Waiting executions require the event indicated by the subscription. Stop the service before explicitly resetting local history with `fastgentic reset --yes`.

### Installation, build and startup measurements

On the qualification Mac, checksum verification and extraction of the local macOS arm64 archive took **2.286 seconds**. This excludes download time and installation of system prerequisites. The developer then initialized a project in 2.566 seconds. Building its application WASM took 22.018 seconds and building its infrastructure WASM took 1.020 seconds. The release supplies the native binaries and composition tools.

Starting that already-built project took 27.618 seconds until its service socket appeared. After stopping it, restarting the same project took 34.086 seconds. A verified invocation following each start took another 28.706 and 33.657 seconds, respectively. The previously measured 120.819 seconds covered the complete README sequence, including validation, builds, tests, invocation, inspection and export. These are individual observations on a shared development Mac. [Separate phase measurements](evidence/pr-13/dec08-startup.log) · [README run](evidence/pr-13/clean-release-readme.log)
