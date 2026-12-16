# RD-10 local qualification

## Signed protocol slice

The test fixture is a JSON-defined read-only flow compiled and signed for the
run. The same application digest returned its result through REST, AG-UI SSE,
A2A JSON-RPC and MCP Streamable HTTP. The clients called the signed capability
through the existing Fastgentic gateway and WASI P3 adapters. The fixture used
isolated loopback adapter activations under signed scopes. These activations
do not qualify a hosted multi-principal deployment.

- The A2A 1.0 request used `@a2a-js/sdk` 1.3.0. The listener rejected a 0.3
  version header. The protocol result followed the same read-only capability as
  REST and AG-UI.
- The MCP 2025-11-25 clients used `@modelcontextprotocol/sdk` 1.32.2. Both read
  the authorized output. The MCP Apps client received a resource and verified
  its embedded script and stylesheet hashes. The plain client received the
  structured and text result without a UI resource.
- Outbound MCP passed the existing peer test with the official Python MCP
  SDK 1.26.0. The signed P3 guest opened the scoped loopback peer, called its
  echo tool and closed the session.
- The generic frame used the shared JSON-render tree and stylesheet. Chromium
  rendered two synthetic nested trees and rejected a malformed tree inside a
  sandboxed iframe. These tree inputs exercised the renderer and were supplied
  by a synthetic parent. The signed live parity tool was a read-only result
  fixture. It did not supply a live presentation tree or perform an action.
- Independent local review of `d6ca010` found no blocker in the read-only
  frame, its negotiation or its fallback. The legacy federation resource
  contract is preserved. The legacy price and date browser journeys were
  not rerun in this qualification.

| Final protocol fixture artifact | Identity |
| --- | --- |
| Compiled application SHA-256 | `0ed810b0fdb410fe63f03b6a8e6a63cf1c904faea88b1d965fc9c7ca283f30d0` |
| Native host SHA-256 | `e56b1ed363f8dcdf3f4d02e76820195c25cb9f549ace6cc919fcc6acb1166657` |
| Composed infrastructure SHA-256 | `a36fe7e592cd8211ca37e0fc1022ef62d1e2dff7aeee2290565312168952488b` |
| MCP Apps script integrity | `85P00WqdbLhrFImonJ5jHyRZZt1AH04ETfngWqoEMzI=` |
| Shared stylesheet integrity | `KKBppQi1uGPuhbAtRuXiW6JKSn3craNrJZ3ITRKfr/A=` |

Run `node examples/federation/protocol-parity-check.mjs APPLICATION LOCAL SQLITE`
with the fixture built from `examples/federation/fixtures/protocol-parity.json`
and the local guest built with `protocol-adapters` and
`FASTGENTIC_CATALOGUE_SCRIPT` pointing to the SDK catalogue bundle. The test
requires the repository's compiler, host and CLI plus `WASM_TOOLS` and `WAC`.
The test generates ephemeral signing keys and bearer credentials in a temporary
directory and cleans them up. Run the browser regression with
`node examples/federation/catalogue-tree-check.mjs`. The SDK and federation
dependencies use their lockfiles and the tests above ran with Node 24.18.0.

An early A2A harness request omitted its negotiated version header. The fixed
harness supplied version 1.0 using the independent client. The MCP fixture
initially lacked the adapter's required string bounds. The passing fixture
declares them.

## React Native candidate

The connected native renderer observes authorized execution pages through the
shared client. It renders simple actions using server-issued references and
offers the host's secure workspace callback for editors, signing and actions
that require extra input or confirmation. Switching the client, execution
or host-provided session key clears the view and aborts the active observation and action requests.
The caller's authentication callback and secure workspace remain the trust
boundaries for navigation and authority.

The hosted starter now includes a test-only screen that exercises the same
native renderer with a nested tree, a direct fixture action and a workspace
fallback in the iOS and Android test scripts. This screen uses synthetic
references. The separate existing native journey still uses its signed
backend for authentication, invocation and recovery. The hosted test does
not establish a signed action from the new native renderer.

The SDK suite passed all 66 tests. Metro 0.87.3 bundled the generated hosted
starter with the pinned React Native 0.88.2 template for iOS and Android.
The hosted harness syntax check passed. At that stage the signed native
and cross-protocol lifecycle checks were still open. The follow-up sections
record the subsequent results. Prior local evidence covers the signed web
journey and its cancellation and reconnect behavior under RD-9.

The implementation reuses the signed presentation schema and renderer
contracts. No business application or kernel ABI changed. The older
federation resources remain because their existing workflows still use their
specific action contracts.

## Signed handoff follow-up

The earlier [hosted run](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49801040252)
passed both simulator jobs on `affef12`. That run covered the synthetic
catalogue controls and the separate signed starter journey.

The new fixture derives a same-owner handoff from the RD-9 service desk
definition. It runs a disposable signed application and SQLite provider on
the checkout's SDK gateway. The REST check established durable acknowledgement,
resume, cancellation and reconnect. A same-tenant observer and a foreign
principal could neither obtain the offer nor redeem its reference. The
owner's spent reference was rejected on a second submission.

The connected native SDK browser regression exercised the actual native
component's subscription and action handler with DOM-backed platform
controls. The button redeemed a gateway-issued action and the component
displayed the committed decision after resume. Switching the credential
behind a stable token callback cleared the previous principal's view.
Changing the session key again restored access for the owner. This test
exercises the signed backend and SDK integration. Hosted iOS and Android now include a
separate signed handoff screen for the actual native runtime check.
The hosted screen takes an ephemeral credential from the test runner and
uses the same incremental transport as the native starter.
[Signed simulator qualification](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49812685636) runs commit `9cb7fa7`.

Run the local checks with the current compiler and qualified WASI P3 tools.
Use a released base registry with the checkout's `flow-runtime` and
`validate-records` guests. The fixture builder updates those two pins
before compiling the application.

```sh
node scripts/pr14/hosted/signed-catalogue.mjs --build FIXTURE COMPILER BASE_REGISTRY RECORDS_GUEST_DIR
node scripts/pr14/hosted/signed-catalogue.mjs WORKSPACE FIXTURE/application.wasm SQLITE_PROVIDER
fastgentic sdk serve WORKSPACE --port 49415 --token-file WORKSPACE/token --principal-digests WORKSPACE/principals.json
# Run the checks in a second terminal while the gateway is running.
node scripts/pr14/hosted/signed-catalogue-check.mjs WORKSPACE http://127.0.0.1:49415
node scripts/pr14/hosted/signed-native-browser-check.mjs WORKSPACE http://127.0.0.1:49415
```

The local application built by the hosted recipe had SHA-256
`7a19afc7ed761763bb5b2e5d234365e497078b681603401317a1408b5381bf2d`.
Both signed checks passed against that artifact. The SDK passed 67 tests,
including a UTF-8 bounds regression for runtimes
without a global encoder. The generated starter bundled locally for iOS
and Android. The hosted preflight passed. RD-10 remains open pending the
new signed simulator cases.

## Protocol follow-up

The independent A2A client submitted the signed service desk handoff as a
delegated task. A fresh listener reopened the waiting task by its opaque ID.
The read-only role could not cancel it. The control role cancelled it, and
another fresh read returned the same ID and terminal cancellation state.
A second task used the same signed application. The authorized SDK gateway
redeemed its signed acknowledgement and resumed it. A new A2A connection
read the completed task and its committed decision under the original task
and context references. Run this check with
`node examples/federation/signed-handoff-task-check.mjs APPLICATION LOCAL SQLITE`
and the history-enabled SQLite guest.
The adapter used the released host
`96841c9d297e748fec1af5afc7dc53c9ab0ab72e4cfccf4f21d9ad5029a57627`.
The checkout's debug host attempt exceeded a 180-second cold-start budget.

The retained MCP browser regression passed with the rebuilt P3 adapter.
It confirmed the legacy UI resource, rejected stale session actions,
interrupted an in-flight RPC through the authenticated cancellation
notification, and reused the session after a disconnected response.
The four-protocol read-only parity test also passed against the updated
adapter. MCP now rejects task-augmented calls before invoking a tool when
the server has not advertised task support. Both UI-capable and plain MCP
clients verified the rejection and then successfully made an ordinary
call. Follow-up composed infrastructure SHA-256
`5fb2159b36d99171d20d2d50b55eb1aee6187f6c135cde7f5c56ffc43f1e1f5c`.

MCP request cancellation protects an in-flight RPC. The durable task
projection now exposes standard MCP read and cancel tools for signed
profiles. Those tools share the A2A adapter's provider operations. Fresh
MCP sessions recovered a waiting handoff, enforced actor and tenant
isolation and rejected the wrong submission route and a missing control
grant. An authorized MCP cancellation was visible from both protocols.
The independent A2A and MCP clients then read the committed decision from
a separate signed handoff completed by the authorized SDK gateway.

The experimental MCP 2025-11-25 task-augmentation capability remains
unadvertised. A deployer can publish bounded task tools without enabling
that extension or exposing a general execution-store operation.
[Protocol task specification](https://modelcontextprotocol.io/specification/2025-11-25/basic/utilities/tasks)

| Shared durable task artifact | SHA-256 |
| --- | --- |
| Signed handoff application | `7a19afc7ed761763bb5b2e5d234365e497078b681603401317a1408b5381bf2d` |
| Local P3 adapter | `e18966aaea3e771c253dc4b372e5529f1e7ee8b17e581e20e99ee21510d6756f` |
| History-enabled SQLite guest | `ac2b3147a54737c292a7cb87c1cd3f682ae69df8dcdaa963911dd7884f8b5ffc` |

Rust formatting, offline Clippy for `protocol-adapters` and a separate
`mcp` feature build passed. This slice reuses the existing provider
operations, grants and WIT. The provider enforces the scope in one place.


## Hosted Android failure and follow-up

The retry of run 49812685636 passed the fixture build and the signed gateway
API check. Android built and launched the installed starter. The signed
topology, onboarding and synthetic catalogue journeys passed. The signed
handoff test then timed out waiting for an exact incident heading in the
Android accessibility dump. That log did not establish whether the invoke
request failed or whether the heading was absent from the dump. The iOS job
was cancelled before yielding a signed simulator result.

The native check now waits for an explicit successful invocation receipt,
scrolls to the actual acknowledgement action and verifies the committed
decision. The fixture enables invocation after a complete credential has
been entered. Android records a masked-screen screenshot on failure and
reports the visible SDK stage. The signed gateway checks and required
action and completion assertions remain in the qualification.
