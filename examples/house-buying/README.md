# House Buying demo

The [signed House Buying workspace](portfolio/README.md#open-in-the-shared-webchat)
is the current local demo. It uses the shared webchat for case progress,
assigned matters and documents. See [RD‑14](../../prs/archived/PR-RD-14.md) for
the remaining cutover criteria.

[Signing, independent delivery and settlement qualification](signing/delivery/README.md)
describes the current synthetic test setup. The full signed workspace
still requires prepared profiles. It is not available through the legacy
installer.

## Recover an existing portal session

For an installed session, retain the original signed installation and
model objects. Use the original session ID.

```sh
fastgentic demo sessions house-buying
fastgentic demo run house-buying --resume SESSION_ID
```

For an existing source session, use the original directory and compatible
runtime. Keep its private session marker and original stores together.

```sh
node examples/house-buying/start.mjs EXISTING_DIRECTORY --resume
```

The source launcher rejects new manual sessions. The full headless
compatibility test remains available with `--autoplay --headless --exit-after-autoplay`.
The PC-17 owner retains the legacy worker and package for recovery,
Explorer and release isolation checks until equivalent migration and
release checks pass. See [the migration brief](../../prs/PRs/PC-17-house-buying.md) and
[operations guide](../../docs/demos/README.md).

Ctrl-C stops owned process groups and retains durable state. Resume requires the original qualified host and original private session marker. A stale credential is removed only when its owned listener record and token hash match and that process is absent. A live or unverifiable process is refused. Reset means start a **new** directory; the previous visitor's data remains intact. Delete a retired directory yourself only after all its services have stopped and its evidence is no longer needed.

The explorer has a separate operator credential. Ordinary role credentials cannot use its graph, artifact download or restart operations. It reads signed, read-only profiles with bounded pages. Restart controls contain only handles to processes created by this launcher, rotate gateway sessions and journal operator intent/outcome. They cannot execute arbitrary commands or select arbitrary PIDs. Unknown effects require authoritative reconciliation, never blind retries.

A new store can opt into the bounded demonstration workforce SLA profile; it never changes the OS clock or migrates an existing store. [The real SLA qualification](sla-check.mjs) records expiry, supervisor reassignment and revoked old-claim access on the original waiting execution.

See [presenter guide](presenter.md) and [deployment design](deployment.md). No external deployment or merge is authorised by these instructions.

Isolated qualification runs use a labelled two-hour synthetic profile lifetime, bounded by the example helper to at most four hours. This accommodates preparation and the exhaustive browser journey. Existing signed sessions are never silently renewed; expiry requires a fresh session. Ordinary example callers retain their one-hour default.

Automated compatibility checks cover the following scenarios.

```sh
node examples/house-buying/scenario.mjs withdrawal target/withdrawal-session
node examples/house-buying/scenario.mjs unresponsive-conveyancer target/sla-session
node examples/house-buying/scenario.mjs malicious-document target/injection-session
```

`scenarios.json` records exact checks and invariants. Each command requires a new output directory and journals synthetic intent/outcome. These are qualification branches, not prerecorded case outcomes. The full combined path uses the five-role workbench/autoplay journey. Missing certificate, covenant, gift, renegotiation and conflicting dates occur in that journey. The CLI does not alter a running visitor's business tables.

To stage a new source qualification after a release-mode build of the CLI, host and compiler, use `python3 scripts/pr20-stage-runtime.py NEW_STAGING_DIRECTORY`. It verifies the historical input cache, copies it to the new directory, overlays the three source binaries and writes `NEW_STAGING_DIRECTORY/runtime.json`. Set `FASTGENTIC_RELEASE_LIB` to that directory's `libexec/fastgentic` and `FASTGENTIC_QUALIFICATION_MANIFEST` to its `runtime.json`. Existing staging directories and manifests are refused. These are explicit local source pins, not a released or published runtime.

For a short unattended introduction, use `--tour --headless --exit-after-autoplay` instead of the full `--autoplay` journey. It executes the real accepted-offer manifest scene and opens all five authenticated perspectives, then leaves the incomplete case available for manual work. It does not claim legal clearance, fresh advisory inference or completion. Full autoplay continues through the actual model, human review, inter-firm and completion gates and takes longer than the introduction.


A checkout does **not** need a historical installed release. On the qualified Apple Silicon target, install native Rust 1.97.0 and the pinned P3 toolchain, then assemble all runtime library inputs from source:

```sh
python3 scripts/pr20-bootstrap-source.py target/my-source-runtime
export FASTGENTIC_RELEASE_LIB="$PWD/target/my-source-runtime/libexec/fastgentic"
export FASTGENTIC_QUALIFICATION_MANIFEST="$PWD/target/my-source-runtime/runtime.json"
export PATH="$PWD/target/my-source-runtime/bin:$PATH"
node examples/house-buying/start.mjs target/my-house-session --autoplay --headless --exit-after-autoplay
```

The bootstrap reuses the existing PR-13 source packaging workflow, builds the base infrastructure and registry, and checksums a separate local source pair. Initial locked Cargo downloads are allowed; use `--offline` when those dependencies are already cached. Node's locked dependencies and the pinned toolchain/model prerequisites above are still required. It does not publish or install anything globally. The historical-cache staging helper is an optional alternative, not a prerequisite.


The five primary role credentials live in the current session's private directories. For **Sale and dates**, use `sale/credentials/buyer`, `seller`, `buyer_firm`, `seller_firm` or `estate_agent`. A different workspace has a different audience: use its own `credentials` directory, for example `funding/credentials/buyer` or `seller/credentials/seller`. Never reuse a firm's credential at another firm. Contract review uses `legal/credentials/reviewer` and a separate `legal/credentials/peer`; the presenter can open the original review with the serving `legal/operator.token`. Keep those contexts separate so independent review remains independent.

Manual client instructions use each client's own `sale/credentials/ROLE.pk8` file in the signing form. Save the resulting `ROLE-instruction.json` into the session's `instructions` directory; the launcher verifies and delivers it. Financial and legal authorities similarly use the explicitly signed handoffs described in the [operation contracts](contracts.md#operation-and-event-contracts). Do not edit a database or forge an acknowledgement. Manual launch starts a bounded approved-message carrier. It delivers completed review enquiries, price proposals, estate circulations, explicit client price/date instructions, signed readiness and completed lifecycle milestones through the same independent A2A clients and signed receivers. It also collects existing reviewed evidence for human funding decisions. It never circulates, accepts, clears or signs on behalf of a person. The private `transport-audit.jsonl` records delivery intent and verified receipts; unconfirmed delivery is visible and bounded to three attempts with the same recipient idempotency key. Diagnostic details remain in the private session directory. The carrier stops after four hours or 128 delivery attempts; resume the session to continue. Full autoplay uses its separately qualified explicit clients. These are local per-request workers, not an always-on public A2A gateway.

## Run the signed version 2 package

The [descriptor](demo.json) selects a separate signed application. This example has no operator settings or model credentials. See [prepare and verify](../../docs/operations/self-describing-demos.md) for offline use and recovery. Use Fastgentic 0.5.4 for these commands.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/house-buying/demo.json
fastgentic demo run house-buying
```
