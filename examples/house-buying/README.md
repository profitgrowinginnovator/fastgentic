# House Buying demo

## Prepared native website

Check the [current native qualification status](../../docs/demos/status.md) before using the download path. Matching authenticated artifacts and the public prepare/run browser test must pass before this is presented as a supported native preview. Use its compatible CLI installer on Apple Silicon macOS, with Ollama 0.40.21, 16 GB RAM and at least 8 GB free disk. Normal manual use needs no Node, Python, Bun installation, Rust/WASI toolchain or checkout. The standalone domain worker embeds its JavaScript engine; the generic CLI/factory/gateways are Rust.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/house-buying/demo.json
fastgentic demo run house-buying
```

The website opens with six independent workspaces and an operator inspector link. Read each participant's private credential with `fastgentic demo credentials house-buying SESSION_ID --role sale/buyer --show` (replace the audience/role as needed), using independent browser profiles. Gemma plus embeddings contain 3,384,764,363 bytes before shared-cache reuse; licence/download consent is interactive. The exact qualified metadata is shipped because the upstream Gemma `latest` tag changed; weights remain pinned, real manufacturer downloads.

See the [session, credentials, signing, upload samples, update and resume guide](../../docs/demos/README.md). New runs create new cases; `demo run house-buying --resume SESSION_ID` retains original pins and ports. Certificates expire after four hours and are never silently renewed. Native autoplay is not implemented. The separately qualified source autoplay below uses Node/Playwright; a short tour is not the complete approximately 50-minute scenario.


This is an isolated synthetic transaction. It sends no money, registers no property and needs no paid service. Human approvals are real authenticated actions on fictional evidence. Autoplay labels its synthetic participants. Local Gemma inference is actual inference; recorded replay is a separate read-only facility.

Qualified development target: Apple Silicon macOS, Node 24.18.0, Rust 1.97, the checksum-pinned WASI P3 toolchain installed by `python3 scripts/install-p3-toolchain.py`, Ollama and the pinned local model cache. See [qualification evidence](../../docs/evidence/PR-20.md) for exact host/compiler pins and measured limits. Other platforms and public cloud deployment are unqualified.

Install locked JavaScript dependencies in `sdk`, `examples/federation`, and `examples/travel/mcp` with `npm ci`, then run `npm run build --prefix sdk` from the repository root to produce the SDK workspace exports. Put the qualified `fastgentic` executable on PATH. For source qualification set `FASTGENTIC_RELEASE_LIB` and `FASTGENTIC_QUALIFICATION_MANIFEST` together to the explicitly staged pair described in the evidence. Do not edit an installed release cache or substitute an unverified executable.

From the repository root:

```sh
node examples/house-buying/start.mjs target/my-house-session
```

Choose a new directory for each visitor. The command builds signed applications and infrastructure, verifies model assets, prepares independent stores and identities, starts the workspaces and read-only operator explorer, and prints their local URLs and private credential-file locations. First preparation is substantially longer than a resumed start. Keep credentials local; never copy the session directory into a public static server. In the portal choose a perspective, then use that role's credential. Perspective selection itself grants no authority.

```sh
node examples/house-buying/start.mjs target/my-house-session --resume
node examples/house-buying/start.mjs target/another-house-session --autoplay
```

Autoplay opens Chromium and uses the actual browser qualification journey. Its actions are synthetic human decisions using normal role credentials; it does not edit business tables. Use the visible pause/resume controls to stop before the next operation. “Take over” pauses the synthetic actors so you can open that workspace with your own issued role credential. Divergent choices can stop the deterministic tour; inspect the error and use `--resume` on that retained directory to continue manually. Use `--headless` for automated qualification. A resumed session cannot rerun autoplay. `--without-models` is for inspecting existing data only; model-backed actions require the local model services.

Ctrl-C stops owned process groups and retains durable state. Resume requires the original qualified host and original private session marker. A stale credential is removed only when its owned listener record and token hash match and that process is absent. A live or unverifiable process is refused. Reset means start a **new** directory; the previous visitor's data remains intact. Delete a retired directory yourself only after all its services have stopped and its evidence is no longer needed.

The explorer has a separate operator credential. Ordinary role credentials cannot use its graph, artifact download or restart operations. It reads signed, read-only profiles with bounded pages. Restart controls contain only handles to processes created by this launcher, rotate gateway sessions and journal operator intent/outcome. They cannot execute arbitrary commands or select arbitrary PIDs. Unknown effects require authoritative reconciliation, never blind retries.

A new store can opt into the bounded demonstration workforce SLA profile; it never changes the OS clock or migrates an existing store. [The real SLA qualification](sla-check.mjs) records expiry, supervisor reassignment and revoked old-claim access on the original waiting execution.

See [presenter guide](presenter.md) and [deployment design](deployment.md). No external deployment or merge is authorised by these instructions.

New launcher sessions use a labelled two-hour synthetic profile lifetime, bounded by the example helper to at most four hours. This accommodates preparation and the exhaustive browser journey. Existing signed sessions are never silently renewed; expiry requires a fresh session. Ordinary example callers retain their one-hour default.

Trusted local presenters can select independently replayable branches with the bounded catalogue runner:

```sh
node examples/house-buying/scenario.mjs withdrawal target/withdrawal-session
node examples/house-buying/scenario.mjs unresponsive-conveyancer target/sla-session
node examples/house-buying/scenario.mjs malicious-document target/injection-session
```

`scenarios.json` records exact checks and invariants. Each command requires a new output directory and journals synthetic intent/outcome. These are qualification branches, not prerecorded case outcomes. The full combined path uses the five-role workbench/autoplay journey. Missing certificate, covenant, gift, renegotiation and conflicting dates occur in that journey. The CLI does not alter a running visitor's business tables.

To stage a new source qualification after a release-mode build of the CLI, host and compiler, use `python3 scripts/pr20-stage-runtime.py NEW_STAGING_DIRECTORY`. It verifies the historical input cache, copies it to the new directory, overlays the three source binaries and writes `NEW_STAGING_DIRECTORY/runtime.json`. Set `FASTGENTIC_RELEASE_LIB` to that directory's `libexec/fastgentic` and `FASTGENTIC_QUALIFICATION_MANIFEST` to its `runtime.json`. Existing staging directories and manifests are refused. These are explicit local source pins, not a released or published runtime.

For a short unattended introduction, use `--tour --headless` instead of the full `--autoplay` journey. It executes the real accepted-offer manifest scene and opens all five authenticated perspectives, then leaves the incomplete case available for manual work. It does not claim legal clearance, fresh advisory inference or completion. Full autoplay continues through the actual model, human review, inter-firm and completion gates and takes longer than the introduction.

For a configured human pause, use headful `--autoplay --pause-at-review`. The synthetic participant stops before the first authenticated workforce review operation; the header shows the paused state. Resume when ready, or take over in a separate browser with the issued role credential. The pause occurs before the request is sent and holds no guest/store lock. All controls and the tour still have bounded deadlines.

A checkout does **not** need a historical installed release. On the qualified Apple Silicon target, install native Rust 1.97.0 and the pinned P3 toolchain, then assemble all runtime library inputs from source:

```sh
python3 scripts/pr20-bootstrap-source.py target/my-source-runtime
export FASTGENTIC_RELEASE_LIB="$PWD/target/my-source-runtime/libexec/fastgentic"
export FASTGENTIC_QUALIFICATION_MANIFEST="$PWD/target/my-source-runtime/runtime.json"
export PATH="$PWD/target/my-source-runtime/bin:$PATH"
node examples/house-buying/start.mjs target/my-house-session
```

The bootstrap reuses the existing PR-13 source packaging workflow, builds the base infrastructure and registry, and checksums a separate local source pair. Initial locked Cargo downloads are allowed; use `--offline` when those dependencies are already cached. Node's locked dependencies and the pinned toolchain/model prerequisites above are still required. It does not publish or install anything globally. The historical-cache staging helper is an optional alternative, not a prerequisite.

For CI, `--exit-after-autoplay` exits after the selected tour with success only when its actual checks pass. Without it the launcher keeps the completed or paused session available for manual inspection. `scenario.mjs complex-flagship NEW_DIRECTORY` selects the full bounded combined path; its catalogue entry lists the individual branches it covers.

The five primary role credentials live in the current session's private directories. For **Sale and dates**, use `sale/credentials/buyer`, `seller`, `buyer_firm`, `seller_firm` or `estate_agent`. A different workspace has a different audience: use its own `credentials` directory, for example `funding/credentials/buyer` or `seller/credentials/seller`. Never reuse a firm's credential at another firm. Contract review uses `legal/credentials/reviewer` and a separate `legal/credentials/peer`; the presenter can open the original review with the serving `legal/operator.token`. Keep those contexts separate so independent review remains independent.

Manual client instructions use each client's own `sale/credentials/ROLE.pk8` file in the signing form. Save the resulting `ROLE-instruction.json` into the session's `instructions` directory; the launcher verifies and delivers it. Financial and legal authorities similarly use the explicitly signed handoffs described in the [operation contracts](../house-buying/README.md#operation-and-event-contracts). Do not edit a database or forge an acknowledgement. Manual launch starts a bounded approved-message carrier. It delivers completed review enquiries, price proposals, estate circulations, explicit client price/date instructions, signed readiness and completed lifecycle milestones through the same independent A2A clients and signed receivers. It also collects existing reviewed evidence for human funding decisions. It never circulates, accepts, clears or signs on behalf of a person. The private `transport-audit.jsonl` records delivery intent and verified receipts; unconfirmed delivery is visible and bounded to three attempts with the same recipient idempotency key. Diagnostic details remain in the private session directory. The carrier stops after four hours or 128 delivery attempts; resume the session to continue. Full autoplay uses its separately qualified explicit clients. These are local per-request workers, not an always-on public A2A gateway.
