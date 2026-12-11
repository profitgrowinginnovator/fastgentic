# PR-20-add implementation evidence (in progress)

PR-20-add is **open**. The complete GitHub-backed conveyancing and travel websites are not qualified, and no new release has been published for this addendum.

On Apple Silicon macOS, Rust/Cargo 1.97.0 and Node 24.18.0 (build/browser tooling only):

- Native snapshot/parser/signature/schema/private-storage/download-recovery tests: 7 passed after enabling localhost access and initializing the workspace's rustls provider. Earlier attempts correctly failed at sandbox loopback binding, then exposed the missing provider initialization; both are recorded in local logs, not relabelled as passes.
- Full native CLI suite: `cargo test --locked -p fastgentic --bin fastgentic`: **14 passed, 0 failed**; [CLI output](cli-tests.log).
- `cargo clippy --locked -p fastgentic --all-targets -- -D warnings`: passed on the tested source slice. Formatting passed. Full final workspace/security/release checks must be rerun on the completed addendum.
- Rebuilt the network WASM fixtures using the existing source example builder, enabling execution-history in the network SQLite provider. The first invocation failed because the qualification PATH omitted Cargo; the corrected build completed. Existing vendor C warnings remain visible in its build log.
- Built the existing Network Desk React assets, topology/dispatch/onboarding WASMs, fresh seed database and native SDK HTTP service package using `scripts/demos/network.mjs`.
- Ran the native service directly through its private launch descriptor on an allocated loopback port. The normal service process needed neither Node nor Python. This is **service-level qualification**, not a completed public GitHub prepare/run test.
- `node scripts/demos/network-browser-check.mjs target/demo-network-private-session`: **passed** real browser topology read (`edge-a`, `field-tech`) through signed WASM/native host; invalid bearer **HTTP 401**. [Browser result](network-browser.log), [actual screenshot](network-desk.png). Chromium/Node were qualification tools, not manual website runtime prerequisites.
- Stopped the owned native service with SIGINT; session data retained. This has not yet established the full generic supervisor's multi-session/update/resume browser matrix.

## CodeQL warning

GitHub default setup still includes Rust. The main analysis at commit `c7a7a51767e8f04797a76bf07c522e8e8587c9905e91cf93f98b6a94fa897bd0` completed successfully for all configured language categories, including `/language:rust`, with an empty analysis error. [Successful CodeQL run](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48822457188), [successful Rust analysis](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48822457188/job/150114715611).

The missing-configuration warning occurred while faster language analyses had uploaded but the Rust result was still pending. The final PR-27 CodeQL check at its exact head also completed successfully: [check](https://github.com/profitgrowinginnovator/fastgentic/runs/150108571016). No language was removed, rule weakened, result fabricated or alert dismissed to clear it. Future release qualification must wait for the Rust result and the aggregate CodeQL check, not infer success from the faster language jobs.

## Remaining acceptance work

Implement and qualify the native conveyancing fresh-session factory, actual approved-fact carrier and operator explorer service; native Travel Operations Centre and simulated MCP suppliers; model-service lifecycle and readiness; enforced signed artifact publication; actual GitHub two-command preparation from a fresh terminal; source-change/publication/cache/rollback/concurrent multi-demo and pinned-session resume browser tests. Re-run final security and release checks, then update the root README with exact **tested** published commands. The manifests intentionally do not fall back to stale artifacts or the Node source launcher.
