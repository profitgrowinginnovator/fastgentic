# Travel Operations Centre

## Prepared native website

See the [current qualification status](../../../docs/demos/status.md) and use the compatible native preview CLI after matching signed artifacts and its public smoke test are complete. The first complete platform is Apple Silicon macOS with Ollama 0.40.21. Manual use requires neither a checkout nor Node/Python. The pinned embedding model contains 45,961,703 bytes, under Apache-2.0; consent is interactive.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/travel/demo.json
fastgentic demo run travel
```

Create a case, select the more expensive flight and make the manager decision. The centre calls real signed WASM through A2A, performs actual embedding-based policy retrieval, and retains case/booking state in SQLite. Supplier MCP services and the browser identity selector are explicitly simulated; local ranking is deterministic. This is not production participant authentication or a remote agent integration.

`fastgentic demo sessions travel` lists retained cases; `fastgentic demo run travel --resume SESSION_ID` uses the same task, original artifacts and ports. Updates never migrate that case. See the [generic operating guide](../../../docs/demos/README.md) for repeated preparation, offline use, multiple demos, storage and cleanup. Source development remains below.


Start the local development showcase from the source checkout on Apple Silicon macOS. Install the [travel demo prerequisites](../approval/README.md) and run `examples/travel/approval/demo.sh prepare` once. Then run:

```sh
examples/travel/centre/start.sh
```

Open http://127.0.0.1:49316. Startup reuses the compiled WASM and signs a private deployment for a new session. Later starts reopen the same durable session. Ctrl-C stops the console, local embedding service and two mock MCP peers. Run the same command again and press **Refresh case** to reconnect. To start with empty databases, pass a new directory to the command. The demo writes synthetic reservations locally and incurs no cloud or travel charges.

Submit the Amsterdam request and choose the train for the £145 in-policy journey. For manager approval, choose the £385 flight, switch the synthetic identity to manager, and approve. Reject it to choose a replacement. The sold-out preset makes the mock supplier decline the flight at booking. The late-departure preset requests travel after 22:00 and routes the empty result to a specialist. To exercise restart, stop the console during manager approval and reopen the same session. Use one visitor per session. The signed worker enforces task assignment, revision, choice and replay rules. The role selector is a local simulation. A production gateway has to map authenticated identities to scoped roles.

The deterministic local agent ranks a fixed catalogue and retrieves the indexed travel policy using local embeddings. The Amsterdam profile records the A2A message text as the traveller preference and its message ID as the case ID. The developer view displays the compiled definition, owner-scoped outbox history and effect metadata. An effect receipt means the called operation returned. A booking is confirmed by the business record and independent supplier ledger. Execution snapshots lack per-step timing. Inputs and raw provider payloads stay server-side. Refresh replaces the displayed snapshot and replays ordered pages, avoiding gaps after reconnect.

The HTTP browser facade and simulated identities are development fixtures. The signed worker uses A2A JSON-RPC for submission and inspection, and MCP Streamable HTTP for the local travel supplier. Ports 49312–49316 are loopback only. The local synthetic supplier and embedding model run outside WASM. Changing the fixture requires rebuilding it with `examples/travel/centre/build.sh`. Use a new session after changing a signed build.

To exercise the browser API on a running centre, use `node examples/travel/centre/check.mjs`. It submits a case, checks the traveller cannot approve it, and expects the manager’s response to complete it.

With the centre stopped, run `node examples/travel/centre/recovery-check.mjs` for an isolated crash and recovery check. It restarts the local services, kills the worker after the supplier commit, waits for lease expiry and reconciles only matching approved effects. To reconcile an actual paused synthetic session, stop the centre and run `node examples/travel/centre/reconcile.mjs SESSION_DIRECTORY`. Reconciliation uses the separate operator identity and authenticated supplier evidence.

[View the captured approval journey](../../../docs/evidence/pr-16/approval.png)

The recorded Amsterdam worker recognizes the prefilled request and “I need to leave after 17:00.” An optional “Prefer earliest arrival.” changes its ranking. Unrecognized requests and unsupported constraints go to a specialist. Opening a new case uses a fresh synthetic case ID. Retrying a response uses the same execution-scoped event key. The browser checks the current revision every 45 seconds while a waiting case is visible.

To check browser reconnection manually, stop the centre at manager approval, restart it with the same session directory, and select **Refresh case**. The task and current decision should reappear.

The development console starts a released host process for each durable step. During local qualification, individual resume commands took roughly 7–32 seconds under varying CPU load. Opening a case can therefore take several minutes before its first human task appears. Later starts reuse the compiled artifacts and supplier databases.

While an operation runs, **Live worker activity** shows revisions as the host returns them. Reconnecting loads the durable snapshot and outbox again. The in-memory activity list is capped at 64 transitions and is only a progress display.
