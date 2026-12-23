# Authoring and operating prepared demos

New to Fastgentic? Start with the [tutorial map](../tutorials/README.md). It
separates the offline signed Travel flow from the prepared websites and
the source-checkout workflows for models, retrieval, human work and records.
For a prepared website, follow the [demo setup](getting-started.md).

The five earlier websites were qualified on Apple Silicon macOS through public GitHub preparation, real browser actions and pinned resume. Other website platforms remain unqualified. See the [inventory](status.md) and [actual qualification evidence](../evidence/pr20-add/README.md). A committed manifest alone does not establish a published or qualified website.

For the new prepared demos, [try the webchat walkthrough](webchat.md). It shows the shared action section, scoped uploads, signatures and the invoice and onboarding desk.

## Author a consumer

Start with [manifest.template.json](manifest.template.json), the [schema](manifest.schema.json) and [README template](README.template.md). Add ordinary authenticated artifacts, a publisher recipe and a row in `scripts/demos/catalog.json`. The catalog drives building, browser qualification and signing; private sources live outside the cached public package tree. Network Desk uses the native SDK HTTP worker; House Buying and the read-only explorer use a standalone domain executable; travel uses an ordinary Rust executable. None requires a demo-specific CLI or kernel branch.

Version 1 supports `native-worker` services in dependency order. Each declares an executable artifact, JSON config, dependencies, a readiness timeout of 1–600 seconds and a `frontend` flag. The fixed protocol is `EXECUTABLE demo-service PRIVATE_DESCRIPTOR`. No shell, arbitrary argv or lifecycle scripts are accepted. The descriptor supplies private session/assets/runtime paths, all allocated ports, model pins and a readiness-file path. Write `{"ready":true,"port":ALLOCATED_PORT}` only after the actual backend is ready. Declare internal endpoints in `private_ports`; failing to declare a factory binding fails publisher qualification. An SDK service config is `{"kind":"sdk-http","profile":"network","web":"network","libexec":"libexec/fastgentic"}`.

An ordinary worker may support declarative `actions`: unique ID, native artifact and description. The fixed invocation is `EXECUTABLE demo-action PRIVATE_DESCRIPTOR`; input and output JSON are bounded to 1 MiB and execution to four minutes. The launcher never supplies shell arguments from that input. Actions use the session's original installation, and cancellation stops only their owned process group. A CLI-only consumer can use background services (`frontend:false`) and fixed JSON actions; this is not an interactive terminal UI. Existing source CLI examples still need ordinary action adapters before they can use that shape.

Public artifacts must contain no private keys, bearer tokens, existing cases or human approvals. `export-factory.mjs` verifies original WASM envelopes and dependency digests, then emits data-only templates. The native factory creates new Ed25519 identities and secrets, binds ports and public keys, composes infrastructure from authenticated prebuilt guests, and rebuilds application data through the existing generic native compiler when session binding requires it. It preserves unchanged application WASM. End users need no Rust/WASI source toolchain. Every resulting envelope is signed with that session's private identities; host grants, dependency allowlists and digest checks remain enforced. Verified inspector definitions are regenerated from the resulting signed application. A different recipe on resume is refused. Existing case data is never reset.

Publish model metadata as exact Ollama manifest SHA-256, total manifest/config/layer bytes, licence and external `ollama` prerequisite. Every layer is verified against the authenticated model manifest. An optional `manifest` names an authenticated artifact with the exact OCI metadata, preserving retired tags without changing weights. The included snapshots retain the qualified Gemma/all-minilm identities. A changed registry tag is not accepted. Consent is interactive; automation must explicitly use `--yes`. Model bytes are shared by digest; cases, roots, credentials, ports and activation records are separate. Dormant per-request listener ports retain advisory leases across running demos even while no TCP socket is bound. No fake model fallback or downloaded native WASM cache is used. Warmup is explicitly unavailable.

## Publication and trust

The public CLI release version comes from the root `Cargo.toml` package version and its matching `Cargo.lock` entry. For every deployment of new functionality, increment the patch number: `0.3.0` → `0.3.1` → `0.3.2`, and so on. Update the lockfile and versioned Binstall preview manifest (`scripts/binstall/preview.toml`) together. The executable, GitHub release and crates.io package must use that same version; publish through the required qualification gates so `cargo binstall fastgentic` discovers each new functionality release. A GitHub-only preview does not satisfy crates.io publication. Report any blocked Cargo publication explicitly without weakening its gates. Commits do not automatically increment the version. Packaging refuses a requested version that differs from the checked-in CLI, and existing published versions/tags cannot be reused for different functionality. Demo publication sequences remain independent of CLI semantic versions.

Sources are `github:OWNER/REPOSITORY@REF:PATH` or `https://github.com/OWNER/REPOSITORY/blob/REF/PATH`. Use `github:` for slash-containing refs. A branch/tag resolves once through GitHub's bounded commits API. All subsequent source reads use that immutable 40- or 64-digit SHA. Run, doctor, versions and sessions do not fetch GitHub. Offline operation means selecting an already prepared installation, not claiming that an offline prepare checked a branch.

The separate `demo-publications` transport branch contains `COMMIT/DEMO/PLATFORM.json` and `objects/SHA256`. It is not a trust root. Legacy Ed25519 Minisign metadata (`minisign -Sl`) binds repository, commit, manifest path/hash, tracked source/build/dependency input digest, platform, monotonic sequence, expiry and every artifact size/hash. The CLI provisions `scripts/binstall/release.pub`; arbitrary manifest keys, HTTPS alone and unauthenticated hashes cannot authorize execution. Key replacement/revocation requires an authenticated CLI update. This version has one provisioned root and no independent online revocation feed.

The main release workflow builds fresh public packages and runs the actual browser/native/model checks before signing. It also requires this exact main commit's successful `/language:rust` CodeQL upload. Preview publication depends on the demo publication job and is held until this addendum is archived with the verified README; the stable PostgreSQL/image gate is unchanged. The private preparation directories and browser cases are never uploaded or cached as public packages. An exact tracked source-input digest permits reuse of public packages for documentation-only commits; the publisher independently checks that digest before attesting a new snapshot. Changed code, manifests, dependencies or build tooling requires a different cache identity and refreshed artifacts. The signed publication explicitly binds reused bytes to the newly resolved commit. A concurrent publication uses an ordinary fast-forward push and fails safely if another writer wins.

Publication can take substantially longer than the CLI build because it includes real local models and browser review. Until it completes, prepare reports `artifacts not yet available` and retains the previous working install. Select a fully published pinned commit for reproducibility. Publications expire after 14 days for new preparations; maintainers can dispatch Publish Fastgentic on main to refresh matching attestations without a new preview. Existing installations remain usable offline. Floating refs reject signed sequence rollback. Explicit pinned commits can select older snapshots without lowering or raising the floating-ref high-water mark.

Files are individually authenticated, never extracted from archives. Large native files use gzip with independently signed encoded and decoded lengths/hashes. Decode is bounded, verified and atomically persisted. Symlinks, traversal, shell entrypoints and unsupported platforms are refused. GitHub regular-file transport objects must remain below 100 MiB; decoded files and complete publications also have explicit budgets. Model layers use pinned OCI objects instead. Partial downloads resume only with a valid range/length and final hash.

## Sessions and operations

Once a matching publication exists:

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@COMMIT:examples/network/demo.json
fastgentic demo run network
fastgentic demo doctor network
fastgentic demo versions network
fastgentic demo sessions network
fastgentic demo run network --version INSTALLATION_DIGEST
fastgentic demo run network --resume SESSION_ID
fastgentic demo credentials network SESSION_ID --show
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
