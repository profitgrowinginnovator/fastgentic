# PR-20-add implementation evidence (in progress)

PR-20-add is **open**. The complete GitHub-backed conveyancing and travel websites are not qualified, and no new release has been published for this addendum.

On Apple Silicon macOS 26.1 (16 GB RAM), Chromium 149.0.7827.55 / Playwright 1.61.0, Rust/Cargo 1.97.0 and Node 24.18.0 (build/browser tooling only):

- Native snapshot/parser/signature/schema/private-storage/download-recovery tests: 7 passed after enabling localhost access and initializing the workspace's rustls provider. Earlier attempts correctly failed at sandbox loopback binding, then exposed the missing provider initialization; both are recorded in local logs, not relabelled as passes.
- Full native CLI suite: `cargo test --locked -p fastgentic --bin fastgentic`: **21 passed, 0 failed**; [CLI output](cli-tests.log).
- `cargo clippy --locked -p fastgentic --all-targets -- -D warnings`: passed on the tested source slice. Formatting passed. Full final workspace/security/release checks must be rerun on the completed addendum.
- Rebuilt the network WASM fixtures using the existing source example builder, enabling execution-history in the network SQLite provider. The first invocation failed because the qualification PATH omitted Cargo; the corrected build completed. Existing vendor C warnings remain visible in its build log.
- Built the existing Network Desk React assets, topology/dispatch/onboarding WASMs, fresh seed database and native SDK HTTP service package using `scripts/demos/network.mjs`.
- Ran the native service directly through its private launch descriptor on an allocated loopback port. The normal service process needed neither Node nor Python. This is **service-level qualification**, not a completed public GitHub prepare/run test.
- `node scripts/demos/network-browser-check.mjs target/demo-network-private-session`: **passed** real browser topology read (`edge-a`, `field-tech`) through signed WASM/native host; invalid bearer **HTTP 401**. [Browser result](network-browser.log), [actual screenshot](network-desk.png). Chromium/Node were qualification tools, not manual website runtime prerequisites.
- Stopped the owned native service with SIGINT; session data retained. This has not yet established the full generic supervisor's multi-session/update/resume browser matrix.

## CodeQL warning

GitHub default setup still includes Rust. The main analysis at commit `c7a7a51767e8f04797a76bf07c522e8e8587c9905e91cf93f98b6a94fa897bd0` completed successfully for all configured language categories, including `/language:rust`, with an empty analysis error. [Successful CodeQL run](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48822457188), [successful Rust analysis](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48822457188/job/150114715611).

The missing-configuration warning occurred while faster language analyses had uploaded but the Rust result was still pending. The final PR-27 CodeQL check at its exact head also completed successfully: [check](https://github.com/profitgrowinginnovator/fastgentic/runs/150108571016). No language was removed, rule weakened, result fabricated or alert dismissed to clear it. Future release qualification must wait for the Rust result and the aggregate CodeQL check, not infer success from the faster language jobs.

## Native service browser qualification — 2026-12-11

These checks exercised packaged services with `PATH=/usr/bin:/bin`; Node and Chromium ran only as external qualification tools. They do not yet establish the real public GitHub prepare/run path.

- [Travel](travel-browser.log): real signed Fastgentic operations, local simulated MCP suppliers, manager approval and persisted booking. Native Centre restart retained its original task, case and revision. Browser identity selection remains explicitly simulated.
- [Execution Explorer](explorer-browser.log): signed invoice/network executions in durable stores, existing read-only React inspector and unauthorized request rejection.
- [Invoice](invoice-browser.log): existing React website and signed WASM validator returned failed without the supplied flag and completed with it; invalid bearer returned 401. This does not independently authorize workforce actions or payment.
- Conveyancing: [participant separation](conveyancing-browser.log), [both clients’ browser signatures and intake handoffs](conveyancing-intake-browser.log), [tracked DOCX, independent countersignature, actual Gemma research, cited embedding retrieval and retained waiting-task restart](conveyancing-deep-browser.log). The approved-enquiry carrier obtained a cross-firm receipt on its first attempt. The [full continuation](conveyancing-full-continuation.log) passed: two independent client decisions, two verified lawyer signatures, two remote acknowledgements, two estate milestones and four local completion events. Payment-safety hold, key-handover restart/recovery and title registration were exercised against the same retained native-factory case. The prepared frontend SHA-256 remained `eff20edd4f0105cb80673f3f5e65f2734de642b8f62287b2d63f2a9b65135418`.
- The first browser client signature exposed unsupported PKCS8 v1 encoding; fresh factory keys now use browser-compatible RFC 8410 v0. Cross-firm delivery exposed template object keys that retained source ports; both exporter and native factory now bind object keys and reject duplicates. Failed private cases remain retained, rather than silently migrated.
- The qualified Gemma manifest is no longer served by its mutable registry tag. Exact verified manifest/config snapshots are committed as metadata-only inputs; weights remain downloaded by their original verified blob digests. No new model is silently substituted.
- Final native CLI tests: 21 passed; formatting and CLI Clippy passed. Earlier relevant-workspace Clippy and RustSec audit passed with zero vulnerabilities and four dependency warnings (chrono unmaintained; serde/core/derive yanked). Final hosted checks remain required.

Actual service-level screenshots: [travel booking](travel-completed.png), [invoice validation](invoice-validation.png), [execution explorer](execution-explorer.png), [cited conveyancing advice](conveyancing-cited-advice.png). These are synthetic local cases, not public prepare/run proof.

The ordinary standalone website then reopened the completed case with its original buyer credential and £615,000 accepted price, with no interpreter in the service environment: [result](conveyancing-completed-resume.json), [screenshot](conveyancing-completed-resume.png).

## Remaining acceptance work

Enforce signed artifact publication and run actual GitHub two-command preparation from a fresh terminal with a new home and no checkout-dependent environment. Verify public cached preparation, concurrent fresh sessions, independent demos and pinned resume. Then update the root README with exact tested published commands and archive the addendum only when its acceptance is evidenced. Native preview publication is held until this closure; the stable self-hosted qualification gate remains intact.
