# Authoring and operating prepared demos

New to Fastgentic? Start with the [tutorial map](../tutorials/README.md). It
separates the offline signed Travel flow from the prepared websites and
the source-checkout workflows for models, retrieval, human work and records.
For a prepared website, follow the [demo setup](getting-started.md).

The five earlier websites were qualified on Apple Silicon macOS through public GitHub preparation, real browser actions and pinned resume. Other website platforms remain unqualified. See the [inventory](status.md) and [actual qualification evidence](../evidence/pr20-add/README.md). A committed manifest alone does not establish a published or qualified website.

For the new prepared demos, [try the webchat walkthrough](webchat.md). It shows the shared action section, scoped uploads, signatures and the invoice and onboarding desk.

## Author a consumer

Start with [manifest.template.json](manifest.template.json), the [schema](manifest.schema.json) and [README template](README.template.md). Add ordinary authenticated artifacts, a publisher recipe and a row in `scripts/demos/catalog.json`. The catalog drives building, browser qualification and signing; private sources live outside the cached public package tree. Network Desk uses the native SDK HTTP worker; House Buying and the read-only explorer use a standalone domain executable; travel uses an ordinary Rust executable. None requires a demo-specific CLI or kernel branch.

Use the `portable` platform and declare each service with kind `installed` and artifact `fastgentic`. The installed runtime reads the authenticated JSON service configuration. Order services by their dependencies. The signed data package may contain WASM, web assets, fixtures and notices. Native executables, interpreter entrypoints and executable actions are prohibited. The loader still recognizes historical signed packages for recovery.

Public artifacts must contain no private keys, bearer tokens, existing cases or human approvals. `export-factory.mjs` verifies original WASM envelopes and dependency digests, then emits data-only templates. The native factory creates new Ed25519 identities and secrets, binds ports and public keys, composes infrastructure from authenticated prebuilt guests, and rebuilds application data through the existing generic native compiler when session binding requires it. It preserves unchanged application WASM. End users need no Rust/WASI source toolchain. Every resulting envelope is signed with that session's private identities; host grants, dependency allowlists and digest checks remain enforced. Verified inspector definitions are regenerated from the resulting signed application. A different recipe on resume is refused. Existing case data is never reset.

Publish model metadata as exact Ollama manifest SHA-256, total manifest/config/layer bytes, licence and external `ollama` prerequisite. Every layer is verified against the authenticated model manifest. An optional `manifest` names an authenticated artifact with the exact OCI metadata, preserving retired tags without changing weights. The included snapshots retain the qualified Gemma/all-minilm identities. A changed registry tag is not accepted. Consent is interactive; automation must explicitly use `--yes`. Model bytes are shared by digest; cases, roots, credentials, ports and activation records are separate. Dormant per-request listener ports retain advisory leases across running demos even while no TCP socket is bound. No fake model fallback or downloaded native WASM cache is used. Warmup is explicitly unavailable.

## Publication and trust

A change to an example starts its own Ubuntu workflow. The job installs the signed CLI, builds the data package, checks the browser journey and signs a receipt before publishing. See [independent delivery](../operations/independent-delivery.md) for the exact commands. A CLI release uses separate qualification and signing.

Use `github:OWNER/REPOSITORY@published:PATH` to follow the latest signed publication of one example. The `demo-publications` branch stores a signed index at `latest/PATH` alongside the immutable commit index and content-addressed objects. The CLI authenticates the repository, manifest, commit, platform, inventory, sequence and expiry before activation. A commit ID selects a specific snapshot. Keep the original installation available when resuming a session after upgrading Fastgentic.

## Sessions and operations

Once the signed Review desk package is available, try the participant
tabs, then resume a saved session. Replace `SESSION_ID` and
`INSTALLATION_DIGEST` with values from the local lists.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/review-desk/demo.json
fastgentic demo run review-desk
fastgentic demo doctor review-desk
fastgentic demo versions review-desk
fastgentic demo sessions review-desk
fastgentic demo run review-desk --version INSTALLATION_DIGEST
fastgentic demo run review-desk --resume SESSION_ID
fastgentic demo credentials review-desk SESSION_ID --show
```

Each run creates a new private random session under `~/.fastgentic/demos/DEMO/sessions`. Resume pins the original installation/runtime and ports, refuses a conflicting `--version`, and fails on occupied ports without stopping another service. Ctrl-C stops only owned groups and retains the case. The model helper owns a separate loopback Ollama server and private home, not the user's server on port 11434. Factory certificates retain the existing four-hour lifetime; resume never silently renews them. Start a new session after expiry.

Repeat prepare rehashes cached artifacts/models and repairs corrupt model objects. A changed snapshot stages a separate installation and atomically changes that demo's active pointer only after verification. Failed/offline/rate-limited updates retain the previous pointer; simultaneous preparation reports an active lock and can be retried. The conservative disk check budgets cache, decoded staging, model bytes and 256 MiB overhead. Multiple sessions can require additional disk/RAM; no automatic garbage collection deletes retained versions or cases.

Use `--no-open` to print the URL without launching a browser. Manual use requires no Playwright/Chromium. Native prepared autoplay is not implemented; the separately qualified source autoplay uses Node/Playwright and remains linked from each source README. A brief tour is not the complete approximately 50-minute conveyancing journey.

The shared webchat opens a signed-in tab for every verified participant in a private interactive terminal. Each tab consumes its own one-use ticket. Use the **Invite code** printed for that person if a tab fails to open. Redirected streams, `--json` and `--quiet` suppress both the codes and automatic sign-in. Keep scrollback private. See [how to find the practice documents](webchat.md#one-property-five-people).

### Retained portal sessions

The following instructions apply only to the earlier portal, now packaged as `house-buying-legacy`. For a session created before the rename, keep its original demo name and installation when resuming it. The new five-role webchats put decisions under **Your actions**.

For retained conveyancing sessions, use independent browser profiles. Read credentials only in a private terminal, for example `fastgentic demo credentials house-buying-legacy SESSION_ID --role sale/buyer --show`. Other audiences include `sale/seller`, `sale/buyer_firm`, `sale/seller_firm`, `sale/estate_agent`, `legal/reviewer`, `legal/peer`, and `explorer/operator`. `--show` refuses redirected output. Never put credentials in URLs, shared logs or long-lived browser storage. Travel's existing browser identity selector is explicitly simulated, not participant authentication. Operator/gateway bearer tokens are ephemeral and are reissued after restart; retrieve the current operator credential again while the session is running. Durable participant signing identities, role grants, case state and artifact pins are retained.

`doctor` reports the verified installation path. Synthetic upload documents are under `files/samples/contract` and `files/samples/case` in the conveyancing installation. Client signing keys remain in the private session's `workspace/sale/credentials/ROLE.pk8`, never in published artifacts. Use the original signing form, then import its downloaded JSON through the declared action:

```sh
fastgentic demo actions house-buying-legacy
fastgentic demo action house-buying-legacy SESSION_ID import-instruction --input buyer-instruction.json
fastgentic demo action house-buying-legacy SESSION_ID lawyer-request --input request.json --output pinned-request.json
fastgentic demo action house-buying-legacy SESSION_ID import-legal-authority --input buyer-exchange-authority.json
```

`request.json` names a role and accepted revision, for example `{"role":"buyer","revision":1}`. A pinned request is unsigned: the client must inspect and sign it in the original portal with their own key. Importing a file never creates approval. The existing carrier delivers only verified completed human operations and records receipts in the private session.

### Recovery

A corrupt or incomplete existing version is refused rather than overwritten. Restore that original version directory from a known-good backup; `doctor` reports its location. Repeating `prepare` does not repair an existing corrupt immutable tree. If the entire directory is missing, preparing its pinned source commit restores the same installation only while the original signed publication is still available. A refreshed publication can have a different installation ID even when its artifact bytes are unchanged; retain the original installation/metadata with resumable cases instead of substituting that newer ID.

There is no automatic removal/GC command. Stop a session, back up its private directory, and retain the original referenced installation and shared model objects if it must remain resumable. Explicitly deleting a demo directory destroys that demo's cases. Do not delete shared objects while any retained demo/version/session may reference them.
