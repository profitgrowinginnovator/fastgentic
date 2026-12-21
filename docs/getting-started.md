# Install and run

[Install the signed CLI](../README.md#install-fastgentic), then [try a prepared website](../README.md#try-a-demo) or [build a JSON flow](../README.md#build-your-first-application).

## First project with the PC-13 candidate

The catalogue, lock flags and stop command below require the PC-13 candidate. They are under local qualification. Use the released quickstart linked above for earlier versions.

```sh
fastgentic doctor
fastgentic init hello
cd hello
fastgentic catalogue
fastgentic catalogue --schema application > application.schema.json
fastgentic validate application.json --write-lock application.lock.json
fastgentic build application.json -o application.wasm --locked application.lock.json
fastgentic inspect application.wasm
fastgentic export application.wasm -o exported.json
fastgentic test application.json
fastgentic run application.wasm
```

Leave the service running. Open a second terminal in the same project.

```sh
fastgentic invoke hello.echo --input input.json
fastgentic stop
```

Stop waits for the current request and preserves the project state. A failed connection means the client could not confirm shutdown. Check the foreground process before restarting.

### Find capabilities and reproduce a build

The offline catalogue lists the declarations in the registry selected by `FASTGENTIC_REGISTRY`, then the project’s `registry` setting, then the packaged registry, in that order of precedence. It reports each manifest digest, dependencies and requested permissions. Run validation to check the actual components and dependencies. A declaration grants no authority. Use `--schema application`, `--schema json-render` or `--schema schedule` to print the versioned schema even before initializing a project.

Keep the source files and lock together. Validation writes a new file and refuses to replace an existing lock. A locked build compares the exact compiler graph, source hashes, canonical definition digest and composed WASM digest before signing. Review changes by writing a second lock to a different path and comparing the files. Use the same filenames, source bytes and tool versions for reproduction. The lock is a build input. Keep the private signing key and mutable state in the project’s private directory.

Export recovers canonical JSON with resolved dependency pins. It cannot restore original formatting or source file boundaries. To check the round trip independently, build `exported.json` to a different output and compare the two WASM digests. The original source lock will reject a renamed or reformatted source.

## Offline archive installation

For offline installation, use the release archive and its adjacent checksum from the same qualified build. The archive includes one public entrypoint, a private library directory, an inventory of file hashes and third-party notices. The native local CLI uses the packaged compiler, host and composition tools. The Unix service requires a filesystem that supports Unix sockets. The hello workflow can run offline. See the [release evidence](evidence/PR-13.md) for tested platforms and first-run timings.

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
