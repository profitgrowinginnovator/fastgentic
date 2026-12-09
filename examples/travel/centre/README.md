# Travel Operations Centre

Start the local development showcase from the source checkout on Apple Silicon macOS. Install the [travel demo prerequisites](../approval/README.md), then run:

```sh
examples/travel/centre/start.sh
```

Open http://127.0.0.1:49316. The first run prepares the toolchain and compiles the signed guest components. Later starts reuse the build and the session directory. Ctrl-C stops the console, local embedding service and two mock MCP peers. Run the same command again and press **Refresh case** to reconnect. To start with empty databases, pass a new directory to the command. The demo writes synthetic reservations locally and incurs no cloud or travel charges.

Submit the Amsterdam request and choose the train for the £145 in-policy journey. For manager approval, choose the £385 flight, switch the synthetic identity to manager, and approve. Reject it to choose a replacement. The sold-out preset makes the mock supplier decline the flight at booking. The late-departure preset requests travel after 22:00 and routes the empty result to a specialist. To exercise restart, stop the console during manager approval and reopen the same session. Use one visitor per session. The signed worker enforces task assignment, revision, choice and replay rules. The role selector is a local simulation. A production gateway has to map authenticated identities to scoped roles.

The deterministic local agent ranks a fixed catalogue and retrieves the indexed travel policy using local embeddings. The Amsterdam profile records the A2A message text as the traveller preference and its message ID as the case ID. The developer view displays the compiled definition, owner-scoped outbox history and effect metadata. An effect receipt means the called operation returned. A booking is confirmed by the business record and independent supplier ledger. Execution snapshots lack per-step timing. Inputs and raw provider payloads stay server-side. Refresh replaces the displayed snapshot and replays ordered pages, avoiding gaps after reconnect.

The HTTP browser facade and simulated identities are development fixtures. The signed worker uses A2A JSON-RPC for submission and inspection, and MCP Streamable HTTP for the local travel supplier. Ports 49312–49316 are loopback only. The local synthetic supplier and embedding model run outside WASM. Changing the fixture requires rebuilding it with `examples/travel/centre/build.sh`. Use a new session after changing a signed build.

For browser qualification, open a fresh session with `examples/travel/centre/start.sh /tmp/travel-centre-check`, then run:

```sh
target/pr-15/venv/bin/playwright install chromium
target/pr-15/venv/bin/python examples/travel/centre/check.py /tmp/travel-centre-check
```

Alternatively set `PLAYWRIGHT_CHANNEL=chrome` to use installed Google Chrome. The test checks the independent booking database, A2A status, RAG evidence and human decisions. Its screenshot is saved to the session directory.

An operator can run `target/pr-15/venv/bin/python examples/travel/centre/recovery_check.py` with the local centre stopped. This qualification driver uses fresh synthetic stores, actually kills the host between a supplier commit and its receipt, and waits for the real lease. Reconciliation is limited to two known effects with matching input digests, the approved case and a matching existing reservation returned by authenticated MCP. It requires the separate local operator identity. The booking provider must enforce one reservation per case and preserve its receipt. These guarantees do not extend to arbitrary external booking systems.

[View the captured approval journey](../../../docs/evidence/pr-16/approval.png)

The recorded Amsterdam worker recognizes the prefilled request and “I need to leave after 17:00.” An optional “Prefer earliest arrival.” changes its ranking. Unrecognized requests and unsupported constraints go to a specialist. Opening a new case uses a fresh synthetic case ID. Retrying a response uses the same execution-scoped event key. The browser checks the current revision every 45 seconds while a waiting case is visible.

To verify browser reconnection across a real backend restart, stop the centre and run the following against a new empty session directory. The test owns the local server, stops it during manager approval, starts it again, checks the case and task history, and saves a screenshot after booking.

```sh
target/pr-15/venv/bin/python examples/travel/centre/restart_check.py /tmp/fastgentic-centre-restart
```

The development console starts a released host process for each durable step. During local qualification, individual resume commands took roughly 7–32 seconds under varying CPU load. Opening a case can therefore take several minutes before its first human task appears. Later starts reuse the compiled artifacts and supplier databases.

While an operation runs, **Live worker activity** shows revisions as the host returns them. Reconnecting loads the durable snapshot and outbox again. The in-memory activity list is capped at 64 transitions and is only a progress display.
