# The last train to London

FG101 is cancelled. A train still gets you home at 21:05 for £145. The flight arrives fifteen minutes earlier for £385. Which seat would you take if the expensive one needed your manager’s signature?

## From a source checkout

Use Apple Silicon macOS with Node 24, npm, rustup, Ollama and the candidate Fastgentic CLI on PATH. Start in the repository root. Run `fastgentic doctor` and `bash examples/toolchain.sh` once. Preparation installs the pinned local development dependencies, downloads the verified embedding model and compiles two WASI P3 components. Allow several minutes the first time. Preparation needs internet access. The journey itself runs on loopback.

```sh
examples/travel/approval/demo.sh prepare
examples/travel/approval/demo.sh run
```

Choose `train-1840` or `flight-1930` at the traveller prompt. For the flight, a second prompt accepts `approve` or `reject`. Each prompt uses a different synthetic identity. The server enforces the subscription grant and the signed flow checks the event producer. Each host process exits after its operation. The next process reads the persisted execution and case.

The driver submits the case through A2A 1.0 `SendMessage` and queries `GetTask` at each pause and after completion. The recorded worker calls the research supplier through MCP, retrieves TRAVEL-4.2 from the local policy index and cites its version. The worker recommends the cheapest offer by default. The deterministic flow records the choice and enforces the approval. A separate booking supplier accepts only the booking credential and uses the case ID as its reservation key.

The mock suppliers listen on ports 49313 and 49314. The embedding model listens on port 49312. Leave these loopback ports free. The fixture uses loopback port 49315 for A2A. Ctrl-C at either prompt stops the local services. Run the same command again to recover the bookmarked execution from `target/pr-15/session-native`. A completed session prints the saved result. To start another case with fresh synthetic credentials and databases, pass a new directory, for example `examples/travel/approval/demo.sh run target/pr-15/second-trip`. The automated tests use temporary directories.

## Qualification

```sh
examples/travel/approval/demo.sh test
```

The test submits three cases, covers both manager decisions and checks the signed itinerary after reopening the session and independently verifies the supplier database. The scripts use the installed release host and compiler. Guest builds require the development toolchain during preparation. The [released fare assessment](../README.md) has a smaller offline quickstart.

At a pending prompt, `cancel` invokes cancellation as the synthetic execution owner. The flow also records a one-hour deadline for each human decision. A response processed after expiry cannot authorize a booking. An indeterminate external effect enters the runtime’s reconciliation state.

### Record compatibility

Fresh source sessions build [journey.json](journey.json) with
[journey-profile.json](journey-profile.json). They initialize the record
store through a temporary setup identity. The seven runtime operations
cannot migrate the store. The older application.json and profile.json
remain inputs to the PR-15 compatibility probe. Existing session
directories retain their signed components and original databases.
