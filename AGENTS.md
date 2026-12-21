# Fastgentic engineering constitution

Read the [vision](VISION.md), [architecture](ARCHITECTURE.md), [contracts](CONTRACTS.md), [human work design](HUMAN_WORK.md), [implementation roadmap](IMPLEMENTATION.md), [catalogue](CATALOGUE.md), [security policy](SECURITY.md) and current milestone briefs before changes. Inspect nested AGENTS.md, current branch, working tree, active PRs, tests and existing implementation. Follow the current owner-approved vision over historical milestone details; resolve contradictions in a reviewed ADR, not by silently weakening security or compatibility. Keep release/runner procedures in operations docs and current delivery details in active briefs; do not hard-code obsolete milestone numbers into permanent instructions.

## Product acceptance

Fastgentic must be beautiful, easy to change/deploy/operate, fast and secure. Do not satisfy the letter of a brief at the expense of the product. Every standard business app must be defined in JSON and built into a signed WASM release using the shared platform. Use a single reusable JSON-render webchat and component catalogue. Do not create application-specific React views, CSS, gateways, servers, SQL glue, launchers, polling/relay daemons, authentication flows or business logic outside the signed application just to pass a demo. A branded external shell, reusable extension/provider, synthetic fixture or test-only independent client is acceptable only with a documented boundary; a native protocol transport must not decide business outcomes.

If a JSON definition cannot express a required feature, identify the missing platform capability. Implement it once in the appropriate generic capability, provider or adapter (or raise an explicit blocker). Prove reuse by a second unrelated application. No example-specific kernel/compiler branches, no hard-coded domain IDs, roles, schemas, ports or route names in generic runtime. Keep the five core abstractions and minimal native kernel. Native Rust for backend, CLI, release/deployment, supervision and qualification orchestration. TypeScript for reusable frontend/SDK and browser tooling; no new Python production runtime or orchestration. Keep WASI P3 and reviewed ABI; no silent P2 or native bypass.

## UI and interfaces

Vercel JSON-render is the first-class presentation system. Use approved versioned catalogue, composable nested specs, bounded data binding and typed action references, not arbitrary generated HTML/JS/CSS or a parallel ad-hoc renderer. A shared style system and accessible responsive design apply across all examples. Server authorises and validates every action, current record revision, artifact, task and principal; a UI schema or hidden button is never access control. Agents may propose UI and actions, never grant permissions or bypass deterministic gates. React Native and MCP/A2A clients use the same business contract, negotiated rendering and safe fallback. Do not claim third-party client support without conformance evidence.

## Execution and delivery

Use a persistent runtime and one logical authenticated gateway; isolate trusts/stores/services where justified, not per UI role. New compatible application releases activate without a frontend/host/container rebuild. Preserve execution digest pins, durable waits/effects, old artifacts, migration compatibility, and explicit rollback. Never rerun unknown external effects blindly. Credentials, mutable business data and knowledge indexes stay outside WASM definitions. Fail closed and test tenant separation, delegated grants, signatures, replay, malicious content, revoked access, stale actions and cancellation.

## Simplify continuously

Inventory first; prefer replacing obsolete paths to adding wrappers. For owner-approved migration scopes, delete superseded example source, launchers and packages once equivalent real behaviour, security and recovery tests pass; move reusable logic into platform only if demonstrably generic. Retain relevant tests, historical evidence, signed released artifacts and supported data migration paths. Do not keep a second active demo for sentimental compatibility. Do not delete unrelated work or production data. If a path cannot be retired safely, name its owner, reason, exit criterion and issue; do not hide it in an archive or move it to another language.

## Owner approval for each PC

Before implementation, describe the outcome, scope and checks in a few lines.
For any PC that creates or changes a frontend, first build a reviewable
prototype of the affected experience, show it to the owner and wait for
explicit design approval before implementing it in the product. Include
desktop and mobile states as applicable. For every other PC, request and
receive explicit start approval after the summary. If UI work emerges later,
pause that work for prototype approval. Record the decision and scope once.

Once approved, carry that PC through implementation, testing, recovery from
failures, independent review and corrections without requesting routine
check-ins. Continue unaffected work when blocked. Return for a material
decision, missing authority, a genuine blocker or required acceptance.
Prototype approval does not replace final visual review. Report the outcome,
evidence and remaining gaps briefly. Each subsequent PC needs its own start
decision. Keep existing merge, release and deployment approvals separate.

## Evidence and workflow

Keep worker workspaces isolated and use independent exact-head review. The
trusted controller owns issue eligibility and records acceptance. See the
[orchestration policy](ORCHESTRATION.md) for the current delivery process. Only the repository owner can approve exceptions
outside the documented migration scope, protected merges and releases.

Deliver executable vertical slices, not scaffolds. Test actual signed WASM, real protocol clients and real inference when claimed; mocks are explicitly labelled, fixtures are not production claims. Report commands, versions, commit, digests, measured timings, failures and skipped tests. Run formatting, Clippy, SDK, architecture and security checks; use bounded resources, typed errors, cancellation and redacted telemetry. Review trust/ABI changes in ADRs. No fabricated results, no paid cloud changes, secrets in git or unauthorised external deployment/merge. Preserve existing release gates, trusted runner isolation, signed distribution and platform qualification. Increase the Cargo patch version for each deployment of new functionality, and keep release tags and package versions aligned. Keep exact operational procedures in the current operations documentation. Archive milestone briefs only after acceptance. Group coherent changes into reviewable bundles; don't start conflicting worktrees or reuse mismatched build artifacts.

## Mandatory questions at every PR review

1. Can a user change the business behaviour and presentation by JSON alone?
2. Is the implementation reusable across unrelated apps without code changes?
3. Does the unchanged frontend and gateway discover the new capability?
4. Is this simpler to develop, deploy, operate and recover than the prior path?
5. Have the performance, security and durable version boundaries been tested?
6. Which obsolete code was removed, and what remaining complexity is justified?

If any answer is no, describe the actual limitation and follow-up acceptance criterion. Do not label the feature done merely because tests pass in a bespoke demo.

## Visual quality is a release gate

Read the [design system](DESIGN.md) before UI work. A standard business app must look polished with no app-specific CSS or React. Use one premium shared design system, accessible responsive catalogue and chat/workspace. Every UI-affecting milestone supplies real browser screenshots at desktop/mobile sizes, light/dark, automated accessibility and visual regression results plus human design review. Verify loading, error, empty, reconnect and complex action states. Never substitute a static mockup for a working app. A demo that looks like a developer console or hard-coded website fails product acceptance even if its functional tests pass. JSON-only changes must remain visually coherent with the same frontend digest.
