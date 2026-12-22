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

### Try a live edit and rollback

After stopping the first service, keep the original WASM, release and route files unchanged. Start the development watcher from that signed baseline.

```sh
fastgentic run application.wasm --watch application.json
```

In the other terminal run `fastgentic status --target local` and save the approved digest. In the flow’s `outputs` change `{"message":"message"}` to `{"reply":"message"}`. Save the file and wait for the next approved revision. Run the same invoke command. The reply now contains `reply`. Update the declared test expectation before running the test suite again.

To restore the original flow, replace `DIGEST` below with its 64-character digest.

```sh
fastgentic rollback --target local --revision DIGEST --dry-run
fastgentic rollback --target local --revision DIGEST --yes
fastgentic invoke hello.echo --input input.json
fastgentic stop
```

Watch uses the development key. Only enable it for trusted sources. It monitors the entry file and its local JSON includes while running. It stages edits separately and checks the registry revision and source before approval. A syntax error leaves the current revision available. The resident host checks for new approvals on dispatch. Status reports the latest approval. Confirm the business result by invoking the flow.

Rollback creates a new approval for a retained digest. It preserves the database, later versions and source files. Restart with the same baseline and watch command to use the last approval. Changes made while stopped need a fresh save with a content change after startup. An ordinary run without watch uses the explicitly named artifact. Changing routes, expanding permissions or migrating stored data needs a reviewed deployment. The host retains up to 16 versions per route and bounds the approval history. Keep the project state private and back it up before replacing a baseline.

The watcher stages new objects under the activation lock. Rejection and
cancellation discard files created by that attempt. A hard stop may leave
an incomplete object directory. The watcher refuses to exceed 16 object
directories or to repair an existing object in place. Stop the service,
preserve the entire project and check the approval history before recovering
from a backup. Never remove a digest referenced by a retained approval.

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

### Try the record-backed Invoice project

From a new directory run the PC-13 candidate with the bundled Invoice template.

```sh
fastgentic init billing --example invoice
cd billing
fastgentic build application.json -o application.wasm
fastgentic run application.wasm --watch application.json
```

In another terminal in `billing`, create `purchase.json` with this example input.

```json
{"id":"first","supplier":"Acme","lines":[450,210],"approved":true}
```

Run `fastgentic invoke invoice.intake --input purchase.json`. While the returned
status is `runnable`, use `fastgentic resume EXECUTION` with that same execution
ID. The completed output contains a total of 660. Use a new invoice ID for
another purchase. Stop the service with `fastgentic stop`.

The installed template's `example.json` names the record capability and initial
rows under `local_records`. Initialization derives the keys, foreign keys,
required text and integer fields and schema version from that capability. Only
its named statements are installed. The template declares which entry points
are public. The project database and signing key remain private. Changing the
starter rows does not overwrite an existing project or migrate existing data.

### Resume a timer after editing a flow

In a local watched project, `fastgentic resume EXECUTION` checks the
execution's current revision. If it is waiting, the local store checks for
due timers using the host clock. This can mark other due timers in the same
project runnable. Only the selected execution advances. A pending human
decision still requires the authorized decision. Do not submit a second
invocation to recover an existing execution.

After a restart, use the same project directory, original signed artifact
and watch command. Keep the retained versions under `.fastgentic` so older
executions can continue on their original definition. An externally managed
deployment remains responsible for its own wake policy.

### Move a local records project to a signed site

Run these commands in the initialized billing project after building
`application.wasm`. Choose a new, private site directory. Use an independently
trusted public key on a different machine. The key below is for local development.

```sh
fastgentic package application.wasm --target oci
mkdir -m 700 ../billing-site
fastgentic install release.oci ../billing-site/releases --trust .fastgentic/development.pub.pem
fastgentic site ../billing-site activate MANIFEST_DIGEST
fastgentic site ../billing-site run active caller intake invoice.intake@1 purchase.json
fastgentic site ../billing-site wake caller
```

Replace `MANIFEST_DIGEST` with the install receipt's manifest value. Repeat
`wake` while the execution is runnable. Use a unique invoice ID for a new
purchase. To include a qualified executable for a matching host, add
`--rig-adapter /path/to/rig-adapter` to the package command. The application
still needs configured routes and grants to use that adapter.

The package signs the declared initial rows and named statements. Never put
private data in the starter rows. It excludes the working SQLite database.
Activation initializes a new site once. Reactivating a compatible release
retains business records. A change to the application ID, record capability,
entity definitions or schema version requires a migration. Keep the previous
release installed for rollback and pending executions.

Before switching either direction, the site checks the entry route and
sibling capabilities needed by unfinished executions. Removing one or
replacing it with infrastructure blocks activation. Drain pending work
before making an incompatible change. On wake, the signed application
routes from the pinned release travel together. Infrastructure stays
under the active deployment's controls.

```sh
fastgentic site ../billing-site backup ../billing-snapshot
fastgentic site ../billing-snapshot restore ../billing-restored TRUSTED_DIGEST
fastgentic site ../billing-restored status
```

Keep the backup digest separately. Restore into a new directory. Protect the
backup like the live database. It includes business data, execution history,
retained releases and versioned statements.

### Verify an optional Rig installation

For a local Unix candidate, choose a qualified adapter for the host OS and
architecture. Check its digest against the approved build before packaging.
Only the explicit `--rig-adapter` option marks the executable in the signed
OCI manifest. Do not add credential files, private deployment configuration
or continuation state to the package.

After `install`, compare the executable in the returned release directory
with the approved adapter before activation. For example, on macOS run
`shasum -a 256 "$RELEASE/rig-adapter"` with `RELEASE` set to that directory.
The supervisor still needs private configuration, constrained model routes,
a scoped secret reference and a separate continuation directory. A ready
records site alone cannot prove model connectivity. See the
[installed adapter qualification](evidence/PR-PC-13.md#installed-adapter-and-secret-changes)
for the signed worker test and its limits.
