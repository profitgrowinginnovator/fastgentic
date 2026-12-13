# PR-20-add — GitHub-backed, repeatable two-command demo launcher

## Goal

Extend the PR-20 conveyancing showcase and Fastgentic CLI so a visitor can prepare and start the fully functioning frontend demo in two commands after installing a compatible Fastgentic CLI:

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/showcase/demo.json
fastgentic demo run conveyancing
```

The syntax and manifest path above are the intended user experience; implement them, or document and justify an equally simple two-command equivalent that works from a fresh terminal without a source checkout. Create the actual manifest at the chosen repository path; do not merely document a hypothetical URL. Implement the launcher for both the PR-20 conveyancing showcase and the travel disruption assistant as real, independently runnable consumers. Make the same generic mechanism usable for other Fastgentic demos without requiring a new CLI implementation for each one.

The first command reads the current demo manifest from the Fastgentic GitHub repository, resolves it to one immutable commit and prepares the matching demo. The second launches the prepared version and a new private session. Running preparation or the demo again must work when nothing has changed and when the repository or demo has changed.

## Mandatory instructions

- Inspect the current checkout, PR-20 implementation, launcher, native CLI, build/release pipeline, existing signing and trust model, CI and relevant project instructions. PR-20 is being finalised: use the actual code and preserve working behaviour; do not assume all work is on main or invent test results.
- Implement missing generic platform/CLI functionality in Rust, reusing existing code. This brief authorizes the necessary platform, packaging, CI, CLI, demo, frontend and documentation changes. Do not stop after producing a plan or create a separate one-off launcher. Avoid introducing new Python or Node runtime dependencies for a normal manual demo where prepared frontend and native services make them unnecessary. Existing TypeScript/Node build tooling or optional browser automation may remain build-time or autoplay dependencies and must be documented.
- Build and qualify a real vertical slice: GitHub manifest → prepare → run → browser → actual backend and worker interactions. The demo must retain real participant authorization, human decisions, data persistence, host/worker signatures and actual model behavior. Do not replace it with mock UI, pretend inference or a short tour. Distinguish the complete manual experience, optional full autoplay and any brief tour.
- No cloud deployment or paid services are required. The first qualified platform is the actual platform on which the complete experience can be verified, currently Apple Silicon macOS according to PR-20's reported evidence. Only claim other OS/architecture support after testing the complete path. If an external blocker prevents clean-machine qualification, finish independent work and report PR-20-add as open with exact evidence and remaining steps.


### Travel disruption assistant and other demos

The travel disruption assistant must also work through the same two-command workflow after the documented CLI and platform/model prerequisites are met:

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/travel/demo.json
fastgentic demo run travel
```

Implement and commit the actual travel manifest, adapting the location to the real repository layout if necessary, and update the examples to use the exact resulting command. Package the actual existing Travel Operations Centre frontend, Fastgentic worker and real supported backend integrations, including its local MCP travel supplier and sample data where applicable. Preserve the current implemented scenario; clearly identify mocked travel services, local agent mode and any incomplete A2A/RAG/agent integration instead of claiming they work end to end. Verify the existing travel scenario in a browser: create a case, choose an alternative, handle any supported approval and observe real persisted state. Exercise its actual restart/resume behaviour where implemented.

Inventory all current Fastgentic demos and examples, including invoice, network and any conveyancing/travel variants found in the checkout. Report which have a runnable frontend, CLI-only workflow or incomplete dependencies. Where an existing demo has a runnable frontend and required artifacts can be packaged safely using the generic mechanism, add its own manifest, artifact publishing configuration and tested two-command instructions within this PR. For demos without an existing frontend, do not invent a UI or claim the same website workflow; provide a working CLI demo manifest only where the generic runner supports it, or document the concrete remaining work. If an existing frontend cannot be packaged, provide a precise evidence-based blocker and leave the relevant acceptance item open.

Provide a generic manifest authoring guide and a small reusable manifest template/fixture for a future demo, describing supported frontend, service, model and CLI-only shapes. Prove that adding another demo requires declarative metadata and ordinary demo artifacts rather than editing demo-specific CLI branches. Share runtime/model downloads safely by content digest across demos, while keeping sessions, credentials, ports, demo identity and activation/version records separate. Per-demo signed artifacts and source dependencies must be bound to the correct commit. A failed update or removal of one demo must not alter another demo or its resumable sessions.

## 1. Manifest in the GitHub repository

- Define and implement a versioned, documented JSON manifest/schema. Store the PR-20 demo manifest alongside its demo code in the GitHub repo. Provide a generic `github:owner/repository@ref:path` source plus direct HTTPS GitHub manifest URL support if consistent with existing CLI conventions. Support a branch, tag or full commit. Clearly show the exact manifest path in the README.
- For a floating ref such as `main`, resolve it to a full commit SHA **once per prepare operation**. Read the manifest and all repository-hosted files against that same immutable commit; avoid mixed snapshots if the branch moves mid-operation. Bind all externally hosted release artifacts to exact immutable digests and trustworthy release metadata. Record source repository, requested ref, resolved commit, manifest digest, schema version, CLI/runtime version and artifact identities in a local lock/installation record.
- The manifest declaratively describes demo identity/version, platform requirements, frontends, WASM/worker artifacts, native services, local model assets, dependency pins, service dependencies/readiness, session behaviour and supported modes. Use an allowlist of supported service kinds. Do not accept arbitrary shell commands, lifecycle scripts or untrusted executable paths from the manifest. Resolve relative repository paths safely and reject traversal and unsafe archives.
- Provide a trusted publication mechanism connecting the current GitHub source commit to prepared artifacts: e.g. CI produces signed, commit-bound artifact metadata/manifest or a verified release index. Ensure the commit and all component hashes match before activation. Source code updates must not silently run stale frontend or workers: if a new commit lacks matching verified artifacts, prepare must produce a clear actionable `artifacts not yet available` error and retain the previous working install, or use a documented, supported, verified on-device build path. It must not fall back to unverified bytes or silently launch an older version as if it were current.
- Make the manifest and artifact publication/update process automatic or CI-enforced so that when the demo code changes, the next successful prepare can obtain artifacts for the corresponding commit. Include a test that changes actual demo source, not merely manifest content. Different unrelated repository commits with unchanged demo inputs may reuse content-addressed artifacts when verified provenance explicitly binds them to the resolved snapshot. Document any publication delay and how to select a pinned known-good commit.

## 2. `fastgentic demo prepare`

- Implement a native CLI subcommand that resolves and validates the manifest; determines platform compatibility; reports exact download size, storage and model licence; obtains applicable consent for large downloads/licence acceptance; downloads and verifies matching artifacts; stages them atomically; checks prerequisites; and reports success with the resolved commit and version. Do not require the user to set shell environment variables.
- Prefer prebuilt, trusted runtime, frontend and workers over end-user Rust/WASI, Node/npm or Python installation. Reuse the installed CLI when compatible. If the full demo legitimately requires Ollama or another external model service, either provide a safe, legally redistributable managed runtime where feasible or clearly detect it and state the installation/start step. Do not claim the two commands suffice on a clean machine when an undocumented prerequisite is required. Downloaded model assets must be checksum pinned and redistribution/licence requirements documented.
- If native WASM precompilation/cache is available, warm it using the security and compatibility rules actually implemented. Otherwise use the existing safe path and report that warmup is unavailable; do not claim the optimizations of PR-21–24 are complete. Preserve release trust/revocation and never deserialize untrusted native artifacts.
- Use content-addressed caching, concurrent-download coordination, partial download recovery and immutable versioned installations. Repeat `prepare` with unchanged inputs: verify or safely reuse cached material and complete without duplicate full downloads or destructive reset. Repeat with changed inputs: fetch only necessary changed items, create a separate coherent version, and atomically activate it only after all checks pass. A failed update leaves the previous version usable; no success status until verified activation.
- Support inspect/doctor and clear output: source ref, commit, installation status, cache hit/download, model details, disk use, runtime prerequisites and next command. Handle offline/unreachable/rate-limit/retry errors truthfully. Explicit pinned-commit use is reproducible; offline use must explicitly select/use an already prepared version rather than imply a fresh branch check.

## 3. `fastgentic demo run`

- Launch the latest successfully prepared version of the requested demo without re-fetching a floating branch. Tell the user which commit/version is being run and how to re-run prepare to check for updates. This makes the two commands predictable while ensuring a repeated prepare tracks repo updates.
- Create a **new unique, private session by default on each run**, even for the same manifest and version. Safely allocate ports and isolate credentials and state so multiple simultaneous runs can coexist where resources permit. Open the real website in the browser after service readiness; if browser launch is impossible print the URL. Fail clearly and clean up owned services on partial startup or port collision.
- Start and supervise all required actual components: Fastgentic host/worker applications, website and supporting services/model. Use real model inference for the full PR-20 manual scenario. If model infrastructure is shared and pre-existing, do not stop services owned by the user. Report readiness, bounded timeouts and process failures. Ctrl-C stops only processes owned by this session while retaining its durable case and evidence.
- Preserve authenticated participant separation: buyer, seller, buyer firm, seller firm and estate agent, plus operator if applicable. Display actual local credentials securely or provide role-specific secure entry without putting credentials into URLs, logs, referrers or long-lived browser storage. Role selection alone cannot authorize access. No credentials may be printed to shared logs or exposed to other sessions.
- Implement discoverable commands/options for listing sessions, resuming a specified session with its original immutable artifact/runtime pins, choosing a previously prepared version, doctor and optional autoplay. Resume must never silently migrate an existing case or switch worker versions. If original artifacts are missing, identify precisely how to restore them; never fall forward to a different version. Preserve independent participant/browser profile guidance.
- Support `--autoplay` and pause/resume/takeover only if the actual PR-20 capabilities support them, with separate prerequisite checks for Chromium/Playwright. The manual demo must not require browser automation solely because autoplay does. Do not conflate a short tour with a complete end-to-end journey. Document runtime, model and time costs honestly.

## 4. Repeatability and updates: required semantics

Exercise these cases using the real CLI and frontend, ideally via a local GitHub-protocol fixture for deterministic CI and an authorized real GitHub smoke test when available:

1. **No changes:** prepare twice; use verified cache on the second pass; run twice and obtain two independent fresh sessions without overwriting any state.
2. **Changed source and artifacts:** update a demo frontend or worker at a new commit and publish matching signed artifacts; repeat the identical prepare command; show a new resolved commit and the changed behavior on the next new run. Reuse unchanged model bytes.
3. **Code changed but artifact unavailable or inconsistent:** fail the update clearly and atomically; keep the previous install usable; do not label stale artifacts as current.
4. **Old session after update:** resume a session created before the update using its original pins and retained state; ensure a new session uses the new version. Do not mutate the old session's data or credentials.
5. **Interrupted or bad update:** interrupted download, corrupt artifact, invalid/untrusted signature, wrong commit binding or insufficient disk space leaves a usable previous install and produces actionable errors.
6. **Concurrent usage:** two run sessions have independent ports, principals and state; simultaneous prepare attempts do not race into partial or mixed installations.
7. **Multiple demos:** prepare and run travel and conveyancing, in either order; both remain usable and can run concurrently where resources permit. Re-preparing or updating one does not switch, delete, reset or expose the other. Shared verified model downloads may be reused. Test each demo’s own same/changed source update and pinned-session resume as applicable.

Automatic garbage collection must never remove artifacts referenced by resumable sessions. Provide explicit, safe cleanup instructions; do not delete existing cases on install, update or run.

## 5. Trust, security and correctness

- A GitHub repository, branch name or HTTPS connection alone does not establish that native binaries or precompiled code are safe. Authenticate demo manifest/publication metadata with a provisioned, rotated publisher trust root; verify artifact digests against that authenticated metadata and preserve existing signed WASM checks. Define bootstrap and key rotation without trust-on-first-use of arbitrary URLs. Never accept an artifact merely because an attacker-controlled metadata file contains a matching hash.
- Make pinned GitHub commit/ref handling, stale signed manifests, manifest rollback/version policy and CI publishing responsibilities explicit. Avoid implicit shell execution, archive path traversal, symlink escape, unsafe decompression, secret leakage and download substitution. Include tests for these cases and enforce configurable size/resource limits.
- The launcher must not bypass resource limits, tenant isolation, signature validation, explicit human approvals, or the PR-20 operational model. Keep interactive prompts and model-specific credentials private. Provide clear diagnostics for denied authorization and unsupported platforms.

## 6. Documentation and qualification

- Rewrite the root `README.md` with a prominent **Try the demos** section containing the exact, tested two-command GitHub-backed prepare/run commands for both conveyancing and travel, each with a one-sentence description, frontend link/expected result, supported platform, model/download and first-run prerequisites, and link to its detailed README. Include any additional fully supported demos discovered during inventory, each with its actual two-command sequence. Label incomplete or unsupported demos and link to their status without presenting untested commands as working.
- Update `examples/showcase` and travel docs with exact tested commands, screenshots or real evidence, session/run/update/resume guidance and demo-specific prerequisites. Add a future-demo manifest authoring and README template so each new demo can be documented consistently. Include compatible Fastgentic CLI installation and whether large-download or licence consent is interactive. Do not invent CLI versions or platform claims. Retain the source-development path for contributors, linked separately.
- Explain repeat preparation, fresh runs, versions, updates, pinned commits, resume, multiple sessions, storage use, optional autoplay and cleanup. Explicitly document the gap, if any, between prepared presenter walkthrough and complete 50-minute qualification journey.
- Run the commands from a fresh terminal without repository checkout or exported environment variables. On a clean supported machine, demonstrate the website, real inference, independent role authentication, approval and persisted resume. Record commit, artifact hashes, platform, downloads, commands, duration, screenshots, logs and exact test results. Validate the full website, not just a CLI help command. For unsupported platforms, report not qualified.
- Include automated tests for manifest schema and invalid fields, snapshot pinning, trusted publication, artifact/cache verification, repeated prepares, upgrades, concurrency, session isolation, resume and error recovery. Add a browser test exercising real authenticated actions with the real local backend. Use reproducible synthetic data; CI can use a clearly labelled deterministic model substitute for most tests, but full inference qualification must actually use the stated model.

## Acceptance criteria

- [x] After installing the compatible CLI and meeting explicitly stated platform/model prerequisites, the real PR-20 frontend can be prepared and launched using the two documented commands, without a checkout or manual exports.
- [x] The travel assistant has its own committed GitHub manifest and passes its documented two-command prepare/run browser journey using actual Fastgentic components; simulation and incomplete integrations are disclosed.
- [x] Other existing demos have been inventoried; their runnable frontends are packaged through the same generic mechanism or have precise blockers documented. Adding future demos does not require demo-specific CLI branches.
- [x] The root README contains copy-and-paste, tested two-command instructions for conveyancing and travel and for each additional supported demo, with links to detailed instructions and honest prerequisites.
- [x] Travel and conveyancing can be prepared, run, updated and resumed independently; reuse of verified common artifacts does not mix sessions, credentials or versions.
- [x] The manifest is in the Fastgentic GitHub repository and a branch resolves to one recorded immutable commit. Verified demo artifacts correspond to the source snapshot; publication and absence of artifacts are handled honestly.
- [x] Repeating the same prepare is safe with unchanged or changed contents; repeated runs create independent sessions; old sessions resume using original pins after an update.
- [x] CI or an equivalent enforced release workflow binds changed demo source to refreshed signed artifacts, with no silent stale-code fallback. Failed updates preserve the prior usable install.
- [x] The real manual website and actual backend are qualified with independent role credentials, human approval, durable restart/resume and real local inference. Optional autoplay dependencies and qualification are reported separately.
- [x] Trust, downloads, model licensing, security, compatibility, offline behavior and resource cleanup are documented and tested. No unverified native code is executed or deserialized.
- [x] The README and demo docs match what was actually tested; relevant CLI, release, signature, durability, frontend and browser tests pass. If full clean-machine qualification is unavailable, PR-20-add stays open with concrete evidence and remaining work.

## Handover

Summarize implementation, actual two commands, source and commit-resolution scheme, trust and publication model, supported platforms, prerequisites and downloads, repeated-run/update behavior, test commands and results, and any remaining blockers. Do not claim an actual merged PR unless independently verified.

## Completion record — 2026-12-13

Completed for the documented Apple Silicon macOS platform. See [actual public and hosted qualification](../../docs/evidence/pr20-add/README.md). Other website platforms remain unqualified. Release/crates.io publication still requires its independent production gate; the four configuration/model/secrets addenda remain open.
