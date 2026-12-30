# Read-only local execution explorer

## Prepared read-only inspector

Check the [publication/qualification inventory](../../docs/demos/status.md). The compatible native preview on Apple Silicon macOS uses:

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/explorer/demo.json
fastgentic demo run explorer
```

Use `fastgentic demo credentials explorer SESSION_ID --show` privately. The existing UI inspects real signed synthetic invoice-validation and delegated network executions through fresh read-only observer profiles. It is not an invoice approval UI. The packaged worker embeds its JavaScript engine, so users install neither Node, Python nor Bun. It requires no model. Updates, fresh cases and original-pin resume use the [generic commands](../../docs/demos/README.md).


This source adapter reads a separately signed observer profile through the frozen
host. It never opens the business SQLite file itself. `prepareObserver` creates a
new profile with an explicit `execution:inspect-tenant` grant for the local
operator and read-only filesystem mounts. Ordinary actors retain owner-scoped
observation. Do not expose this loopback adapter as a public hosted service.

Build the SDK, then `node examples/build.mjs explorer` using the qualified P3
prerequisites. Import `prepareObserver` from `prepare.mjs` for a disposable signed
workspace, `buildExplorer` from `build.mjs` for its static frontend, and
`serveExplorer` from `adapter.mjs` for the operator listener. Its sources are a
fixed operator-owned list, never caller-selected file paths. Stop by awaiting the
returned `close()`; it removes only the listener token it created.

The graph exposes persisted route, capability, parent, trace, digest, revision,
attempt, checkpoint-presence, deadline and wait metadata. Parent IDs are returned
only when authorised in the same tenant. A page has at most 16 executions; effects
have 32 rows and events 16. Full effect reads have bounded pagination. The UI
polls for at most 120 reads and resynchronises from the first page on refresh.
Selecting a node pauses polling. Changing source or signing out clears its cache.
Input/output payloads, raw checkpoints and model chain of thought are omitted.
The signed provider checks authority on every call. Journal receipts do not prove
business success. Missing timing/token/cost values remain unavailable.

Local controls: Bearer authentication, strict loopback Host/Origin checks, no
cookies/CORS, fixed read endpoints, CSP, no-store responses, bounded body,
concurrency, subprocess time and response size. Public deployment additionally
requires the authenticated isolation/TLS/rate/retention design in PR-20; local
qualification does not establish public deployment readiness.

The qualified source runtime is explicitly pinned separately from historical
release binaries; see `docs/evidence/PR-20.md` and the staging instructions in the
showcase README. Source-profile reads are admitted one at a time (429 for an
already-active source), with at most two requests overall and a 120-second read
budget. Short-lived disconnects are visible; refresh resynchronises from the
authoritative signed projection without repeating a business operation.

Model identity/status/token counts and versioned retrieval reference metadata
require explicit scalar `observe-field` grants. The operator adapter further
allowlists their JSON pointers and excludes generated text, citation text,
prompts and reasoning. Actual input/output token receipts appear as persisted
metrics when present; unavailable monetary cost and provider versions remain
unavailable. Protocol telemetry contains methods, versions, peers, opaque IDs,
status and measured duration only, never headers or bodies. Actual independent
MCP/A2A clients supply the evidence; transient telemetry is labelled separately
from persisted business/runtime events.

The signed artifact view verifies the exact canonical download digest and the
execution-pinned application digest. Restart buttons appear only for injected
owned disposable handles and require a durable operator audit callback. No
caller-supplied command, PID, principal or arbitrary invocation is accepted.

### Operations

With a newly prepared signed read-only profile, open the inspector and choose **Open operations**. Use **Refresh** to take another snapshot. Range filters apply to the latest 32 starts in the journal. Elapsed time includes suspension and uses the latest recorded update. The P95 and success rate use terminal executions. The Logs tab shows durable event summaries. Diagnostic samples are separately available through the host. Use the trace ID to find related runs. The audit download rechecks the explicit export grant and the snapshot head. Refresh if the run changed. A busy writer or observer may hold the exclusive directory lock. Wait for it to finish and retry. See the [operator contract](../../CONTRACTS.md#operator-history-and-metrics) for retention and signing.

### Delegated device fixture

New source builds combine the [dispatch template](dispatch.template.json)
with the installed devices example. The build checks its projection against
the shared [Network records plan](../network/records.json). A disposable
signed setup profile provisions the synthetic worker's device. The worker
receives only the get plan and never mounts the old statements directory.
The separate observer still sees execution metadata through the history route.

With the qualified source build environment and pinned CLI on PATH, run
the following commands from the repository root. Supply a new directory.

```sh
node examples/build.mjs explorer
node examples/explorer/records-check.mjs target/explorer-records
```

Build the paired provider and reader together. For factory exports rebuild
`node examples/build.mjs demo-runtime` from the same sources. Keep existing
signed observer sessions on their original artifacts.
