# Authoring and operating prepared demos

PR-20-add is still open. See the [qualification inventory](status.md) before presenting any demo as a working two-command download. The existing source conveyancing and travel launchers remain available.

A demo is declarative metadata plus ordinary signed artifacts. Add a manifest based on [manifest.template.json](manifest.template.json); no demo-specific CLI branch is needed. Version 1 supports authenticated native workers with a fixed launch protocol. An SDK HTTP worker is implemented by the native CLI itself; its service config contains `{"kind":"sdk-http","profile":"network","web":"network","libexec":"libexec/fastgentic"}`. Prepared WASM components, seed SQL/database files and built browser assets are ordinary authenticated artifacts. Node/npm and Rust/WASI may be used by the publisher to build them; the SDK worker needs neither interpreter nor a compiler at runtime.

The supported service kind is `native-worker`. Services appear in dependency order; `depends_on` can name only preceding services. Each service has a unique ID, signed executable artifact, signed JSON config, bounded readiness timeout (1–600 seconds) and `frontend` flag. The CLI passes exactly `demo-service PRIVATE_DESCRIPTOR`, with no arbitrary argv, lifecycle scripts or shell. A worker receives its private session directory, immutable artifact root, allocated service ports, pinned CLI runtime, service config and readiness-file path. It writes `{"ready":true,"port":ALLOCATED_PORT}` only after the real backend is ready. Foreground Ctrl-C stops owned process groups and retains session data. Windows complete-demo supervision is not qualified.

Do not package private keys, bearer tokens, existing case state or approvals. Bootstrap fresh session secrets inside the native worker. Authenticated WASM profiles still require the original host signatures, permissions, resource limits and tenant isolation. An SDK profile creates session-specific release signatures from authenticated source WASM; it does not deserialize downloaded native WASM caches. Manual service stdin is disabled. Interactive CLI-only demo flows are not implemented in this schema yet; `frontend:false` describes a background service, not an invented terminal UI.

`models` declares the exact Ollama model-manifest SHA-256, complete byte count (manifest plus config and layers), licence and external `ollama` prerequisite. The manifest is authenticated by publication metadata; every layer is then checksum verified. The CLI obtains explicit download/licence consent unless `--yes` is supplied. It checks Ollama is installed rather than silently substituting a fake model. Model bytes are content-addressed and shareable; credentials, ports, cases and active pointers are per demo/session. Native model-service supervision and complete-model website qualification remain open.

Sources use `github:OWNER/REPOSITORY@REF:PATH` or a GitHub `https://github.com/OWNER/REPOSITORY/blob/REF/PATH` URL. Branch/tag resolution occurs once per prepare; all source reads use that exact 40- or 64-digit SHA. Use the `github:` syntax for slash-containing refs. A prepare failure never silently uses an older version as current. Run, doctor, versions and sessions do not fetch GitHub. To operate offline, explicitly run a previously prepared installation; an offline floating-ref prepare cannot claim to have checked for an update.

Publisher metadata binds repository, source commit, manifest path/hash, target platform, monotonic publication sequence, expiry and every artifact size/hash. The provisioned release public key in `scripts/binstall/release.pub` verifies legacy Ed25519 Minisign signatures (`minisign -Sl`). Arbitrary manifest keys, HTTPS alone and matching unauthenticated hashes are insufficient. The existing public key is provisioned with the CLI; changing or revoking it requires an authenticated CLI update. Version 1 has no independent online revocation feed. Signed publication expiry gates new preparations; already prepared session pins remain resumable without a new branch lookup. Floating refs reject a publication sequence below that demo's recorded high-water mark; explicit old commit selection is intentional rollback.

The transport layout is a separate `demo-publications` GitHub branch: `COMMIT/DEMO/PLATFORM.json` contains the signed envelope and `objects/SHA256` contains individual artifact bytes. This avoids archive traversal, symlinks and decompression bombs. Missing artifacts produce `artifacts not yet available`, preserving the active installation. The publisher must build from a clean exact source checkout. `scripts/demos/publication.mjs` creates and verifies this layout with the existing Minisign identity; it does not push, merge or release by itself. Automated publication is not yet enabled. GitHub's regular-file size limit currently bounds individual artifacts to 100 MiB in this transport. Model layers use their checksum-pinned OCI registry instead.

Preparation uses private storage under `~/.fastgentic/demos`, immutable versions, atomic active pointers, per-demo preparation locks, shared object locks and resumable partial downloads. Failed updates retain existing installations; concurrent preparations report the active lock and can be retried. The current storage check conservatively budgets cache plus staged artifacts, models and 256 MiB overhead; it can reject an update even when more aggressive deduplication might fit. No automatic garbage collection removes old versions or case data.

Available commands once a matching publication exists:

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@COMMIT:examples/network/demo.json
fastgentic demo run network
fastgentic demo doctor network
fastgentic demo versions network
fastgentic demo sessions network
fastgentic demo run network --version INSTALLATION_DIGEST
fastgentic demo run network --resume SESSION_ID
fastgentic demo credentials network SESSION_ID
```

Each ordinary run creates a new private session. Resume checks the session's original installation rather than the active pointer and refuses a different `--version`. Browser launch failure leaves the printed loopback URL usable; `--no-open` is available for tests and remote terminals. Read a credential only in a private terminal; `credentials ... --show` refuses redirected output. Never put it in a URL, issue, screenshot, referrer or long-lived browser storage. Separate browser profiles remain necessary for independent conveyancing participants when that native service is qualified. Native SDK session tokens rotate with the listener lifecycle; they are not durable participant credentials.

There is no `remove` or automatic cleanup command in this first slice. Stop a session before backing up its private directory. Retain the referenced version and model objects alongside any resumable session. Deleting one demo's directory is an explicit user action that destroys that demo's cases; do not delete shared objects while retained installations or sessions may reference them. Versioned cleanup and CLI-only interactive modes remain acceptance work, not implied features.
