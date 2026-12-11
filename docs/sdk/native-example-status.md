# Native example migration

The public CLI builds and signs local projects, runs their components and serves the SDK workspace in Rust. The packaged SDK kit now contains a declarative profile, WASM components, synthetic seed data, web assets and npm archives. Use a CLI and kit from the same build. Published v0.2.0 predates this format.

## Checks on Apple Silicon macOS

With only the candidate CLI and Node on the example processes' PATH, the native SDK server accepted an operator token, issued a 20-second access token and allowed discovery with it. An unknown token was rejected. An access token could not issue another token. The signed streaming headless client returned the down link and field-tech assignment for edge-a. A direct network lookup and a delegated lookup produced the same record. The latter resumed a child execution before its parent. SIGINT removed the operator token file.

Both web and native starter directories were generated from packed npm archives. Mobile simulator qualification of this Rust-generated starter and the six-platform release remain outstanding. The invoice validation invocation returned approved. The invoice definition has no declared tests. Onboarding passed awaiting_consent and awaiting_identity_check.

## Script inventory decisions

| Area | Disposition |
| --- | --- |
| SDK kit launcher | Removed scripts/pr14/start-demo.py. The packager, installed consumer test and quickstart use the native CLI. |
| Invoice MCP client | Replaced the Python client and its dependency on the qualification virtual environment with a Node client. The PR-08 protocol suite still uses its independent reference SDK. |
| Hosted mobile and recovery | Retained scripts/pr14/demo.py. Hosted restart, history and simulation checks still launch it directly. |
| Distribution, signing and preflight | Retained. Release assembly, publication, provider inventory and incident cleanup have separate entry points. Some are operator-invoked. |
| PR-02 through PR-12 probes and fixtures | Retained for the signed-component regression suites, reference profiles and repeatable milestone evidence. |
| PR-13, PR-15 and PR-16 reference runners | Retained where they still exercise independent clients, packaging, browser or history assertions. The active travel console and crash-recovery commands use Node. |

## Source example qualification

Built and validated the invoice AI, invoice MCP, conveyancing, network incident, toy extension, artifact store and travel fixtures with WASI P3. With only the candidate CLI, Node 24 and Ollama on PATH, the AI invoice reached review, conveyancing suspended at review-case, and the MCP invoice tool returned approved. The network incident retrieved the optical-link policy, checked the field technician assignment and replayed the delivery. The travel centre rejected the traveller's expense approval, accepted the manager's decision and recorded the selected flight in the supplier ledger. The toy extension returned Hello Ada, the invoice MCP presentation returned approved, and the signed artifact store reported two bytes with SHA-256 03346f0e7990de2423a3bca5335bf92cdc0bd14bef2206b87c63f18a1e996c52. The crash test killed the worker after the supplier commit, waited for lease expiry, reconciled its unknown effects, and confirmed exactly one supplier booking. The supplier test covers authenticated roles, replay after service restart and conflicting booking retries.

Run the source journeys with the commands in [the examples guide](../../examples/README.md). These results cover the local examples. The packaged cloud and OCI driver and the independent historical qualification suites still use Python. The native candidate requires a matching SDK kit and qualified engine assets.

## Python scripts retained by the developer toolchain

At the PR-17 head there were 125 tracked Python files under `scripts/`. Four travel entry points duplicated qualified Node commands and were removed. The interactive console lives at `examples/travel/approval/console.mjs`. The operator reconciliation and crash/restart check live at `examples/travel/centre/reconcile.mjs` and `examples/travel/centre/recovery-check.mjs`. The supplier now has one implementation in `examples/travel/mcp/peer.mjs`. For the independent Python MCP interoperability check, use Node 24 and run `npm ci --prefix examples/travel/mcp` first. The crash/restart test checks the post-commit crash, lease expiry, reconciliation and single supplier reservation.

The remaining files serve different users. The distribution builder invokes the PR-13 packager, which bundles the cloud and OCI Python driver and CLI modules. The hosted device workflows call the PR-14 backend, starter, identity and recovery scripts. Older compiler and provider probes remain independently invocable acceptance tests. The historical Playwright browser checks cover UI interactions beyond the Node API checks, and the Python MCP client tests interoperability across implementations. Deleting these as a group would discard coverage or break publication. GitHub PR #13 carries the separate Rust operational migration.

Use `git ls-files 'scripts/*.py'` for the tracked inventory and `git grep -n python3 -- .github/workflows` for direct workflow callers. Follow imports, subprocesses and packaged file copies before retiring another entry point.
