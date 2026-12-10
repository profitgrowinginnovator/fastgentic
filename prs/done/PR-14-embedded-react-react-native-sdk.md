# PR-14 — Embedded React and React Native SDKs

Status: open. [Executable qualification and remaining gates](../docs/evidence/PR-14.md). | Depends on PR-08, PR-09, PR-10, PR-12 and PR-13 acceptance.

## Objective
Enable existing web and mobile applications to embed Fastgentic assistants, business-process workspaces and headless capabilities with minimal integration code. Use the same signed application WASM on both platforms. Business logic, durable execution and authorisation remain server-side. This PR is a product milestone, not a new runtime.

## Instructions to Codex
Read AGENTS.md, the v4 architecture and contracts, prior PR evidence and the actual repository. Inventory existing HTTP, AG-UI, MCP Apps, identity, artefact and human-work contracts before designing SDK APIs. Reuse qualified implementations; do not create parallel execution or session engines. Record an ADR mapping existing contracts to SDK needs. Resolve compatible upstream JSON-render versions through executable web and native prototypes, pin dependencies and record licences. Do not assume API parity or mobile streaming support. Keep the qualified native host and compiler digests unchanged; if a generic ABI defect makes that impossible, stop and request a decision with a minimal reproduction. No React-specific native kernel code.

## 1. Deliverables and repository layout
Use a TypeScript workspace in the existing monorepo:

```text
sdk/
  packages/client/
  packages/react/
  packages/react-native/
  tests/
examples/embedded-headless/
examples/embedded-react/
examples/embedded-react-native/
docs/sdk/
```

Publishable packages (names proposed, verify namespace ownership): `@fastgentic/client`, `@fastgentic/react`, `@fastgentic/react-native`. The latter two depend on the shared client and declare compatible framework peer dependencies. Generate TypeScript types from authoritative versioned schemas where practical; validate incoming data at runtime. Provide ESM, declarations, exports, package README, licence, changelog and reproducible package tarballs. Do not publish externally without authorisation.

## 2. Public developer experience
The following is the target API; reconcile naming with existing contracts and document any deviations.

```tsx
import { FastgenticProvider, FastgenticAssistant, FastgenticWorkspace } from '@fastgentic/react';

<FastgenticProvider endpoint={endpoint} getAccessToken={getAccessToken}>
  <FastgenticAssistant application="customer-support" capability="support_assistant" />
  <FastgenticWorkspace application="banking-onboarding" capability="start_onboarding"
    input={{ product: 'current_account' }} onComplete={handleComplete} />
</FastgenticProvider>
```

React Native uses equivalent imports from `@fastgentic/react-native` and real native components, not a mandatory WebView. Support controlled and uncontrolled execution/session identifiers, explicit resume, cancellation, loading/error/empty states, accessibility, localisation, theme tokens and customer branding. Avoid global CSS and navigation assumptions. Mount/unmount must not implicitly cancel durable work; React Strict Mode must not duplicate invocations. Provide callbacks for completion, errors, navigation and authorised external workspaces.

Headless usage:

```ts
import { FastgenticClient } from '@fastgentic/client';
const client = new FastgenticClient({ endpoint, getAccessToken });
const execution = await client.invoke({ application: 'conveyancing',
  capability: 'analyse_contract', input: { case_id: 'CASE-123' } });
```

## 3. Shared client contract
Implement discover, invoke, getExecution, subscribe, resume, submitAction, cancel, listTasks, claimTask, submitTask, uploadArtifact and downloadArtifact. Provide typed errors, abort signals, bounded retry/backoff with jitter, token refresh single-flight, timeouts and injectable transport/storage for tests. Never automatically retry uncertain non-idempotent operations. Support async iteration or equivalent typed subscriptions. Distinguish disconnect, cancellation request, terminal completion and failure. Provide hooks useFastgentic, useAssistant, useExecution, useWorkspace, useHumanTasks, useArtifacts and useCapabilities; share subscriptions and clean them up.

Use existing REST/JSON for invocation and resources, AG-UI for agent interaction and SSE or a qualified equivalent for events. Do not force workforce or artefact semantics into AG-UI. Map protocol events to a common typed client representation without inventing a competing agent protocol. Extend the composed infrastructure adapter only where needed. Document version negotiation, error codes, pagination, limits and compatibility.

## 4. Durable client lifecycle
Server state is authoritative. Use execution identifiers, monotonic event cursors scoped to the execution, snapshots with revision/cursor, replay and deduplication. Handle gaps, expired cursors, out-of-order delivery, reconnect races and terminal events. Snapshot and stream handoff must not lose events. Bind actions to execution, expected revision and idempotency key; server validates current state and authorisation. Repeated submissions return consistent outcomes; stale actions fail explicitly. Mobile backgrounding, process termination, network switches and token expiry must not lose server-side progress. Resume after reauthentication; persist only minimal identifiers in appropriate secure storage. Clear scoped caches on logout/account switch. No promise of offline execution; show offline state and require explicit reconciliation of any locally retained drafts.

## 5. JSON-render and component catalogues
Use qualified upstream `@json-render/core`, `@json-render/react` and `@json-render/react-native` rather than implementing a new renderer. Reuse existing MCP Apps presentation definitions where compatible. Define a portable semantic catalogue with platform-specific implementations: text, forms, validation, buttons, lists/tables, progress, cards, upload and approval. Support registered customer components with versioned prop and action schemas, e.g. BiometricCheck, NetworkTopology and ContractEditor. Validate specifications before rendering; bound depth, size and update frequency. No arbitrary JS, eval, downloaded executable components or unrestricted HTML. Unknown components fail safely or use an explicitly approved fallback. Keep document editing in existing professional editors; preserve artefact versions and tracked changes.

Negotiate protocol, SDK and catalogue versions, supported component versions and device features at session establishment. Treat advertised features as hints, never authorisation. Older clients must receive compatible UI or an explicit upgrade/secure external workspace path. Never downgrade required verification or approval controls. Server-side changes using already installed components must not require a mobile release.

## 6. Device capabilities
Provide a registered client-action interface with typed request/result, correlation ID, deadline, execution scope, cancellation and explicit user interaction/OS permissions where required. Demonstrate camera/document picker and one additional native action (e.g. local biometric authentication or barcode scan). Provide extension examples for NFC, GPS, microphone, push and deep links; do not claim these are production integrations unless tested. Do not silently activate sensors. Local biometrics are not proof of legal identity; sensitive verification results require trusted server-side verification. Never trust a client boolean as proof of regulated checks. Validate deep-link destinations and prevent arbitrary URL execution. Keep native dependencies optional where feasible.

## 7. Security and enterprise integration
Integrate existing OIDC/OAuth and constrained delegation. Accept short-lived access tokens via customer callback; use PKCE for public-client login where applicable. No embedded API secrets or privileged service tokens. Enforce audience, tenant, expiry, scopes and revocation server-side. Recheck permissions for each action, task and artefact. Browser CORS must use explicit allowed origins; address CSRF where cookie auth is used. Avoid tokens in URLs, logs or persistent browser storage. Use HTTPS outside explicit local development. Bound upload sizes, validate media types, use authorised short-lived download/upload grants where supported, and preserve digest/provenance. Prevent cross-tenant access, stale submissions, replay and malicious UI injection. Redact sensitive data from telemetry. Document threat model and privacy boundaries. Native device permissions do not replace business authorisation.

## 8. Reference applications
- Web: integrate into an existing React shell with its own login, navigation and theme; demonstrate assistant, non-chat onboarding workspace and custom component.
- Mobile: integrate into a React Native shell on iOS and Android; demonstrate the same onboarding application WASM, native form controls, document capture, background/foreground recovery and secure resume.
- Headless: invoke an agent or flow, stream progress, submit an action and retrieve terminal result without renderer dependencies.
- Human work: claim a conveyancing task, retrieve a versioned document, request AI assistance and submit a typed deliverable; reject stale document revisions. Reuse existing professional editing integration rather than implementing Word.

Use synthetic data. Any simulated identity or device integration must be clearly labelled. Demonstrate web and mobile against the same application digest and actual Fastgentic server, not mocked backend alone.

## 9. CLI and documentation
Extend the public CLI from PR-13 with `fastgentic sdk init --target react` and `fastgentic sdk init --target react-native` (or equivalent documented syntax). Generate runnable templates without overwriting existing projects; no CLI dependency required for normal npm consumers. Update root README with embedded integration quickstart and links. Provide docs/sdk/getting-started.md, react.md, react-native.md, custom-components.md, authentication.md, api-reference.md, lifecycle.md and troubleshooting.md. Include install, local server setup, production endpoint, Expo/bare compatibility matrix, supported framework versions, security, catalogue fallback, migration and example commands. Test documented commands in CI. Provide a five-minute web quickstart after prerequisites are installed; distinguish mobile toolchain setup time.

## 10. Implementation sequence
1. Inventory and ADR; qualify upstream renderers and transport on web, iOS and Android.
2. Shared client and contract/conformance tests against real server.
3. React components/hooks and example.
4. React Native components/hooks, lifecycle and device actions.
5. Custom catalogues, human work, artefacts and security hardening.
6. CLI templates, documentation, package/release checks and regression evidence.

## 11. Mandatory acceptance gates
- [x] Clean consumer projects install built package tarballs and compile without monorepo-relative imports.
- [x] Headless SDK has no React dependency; invokes and streams real capabilities.
- [x] Web assistant and non-chat workspace operate against a real server.
- [x] iOS and Android builds execute the native workspace; record actual simulator/device evidence separately for each platform.
- [x] Same signed application WASM digest serves web and mobile; no platform-specific business logic required.
- [x] Custom components register, validate and dispatch typed actions; unknown/invalid components safely rejected.
- [x] Older catalogue negotiation and secure fallback tested; required controls cannot be bypassed.
- [x] Disconnect, backgrounding, process termination, token refresh and server restart preserve execution progress; replay/gap tests pass.
- [x] Duplicate actions, concurrent submissions and stale revisions cannot duplicate effects or overwrite newer state.
- [x] Artefact upload/download and human task claim/submission work end-to-end with permissions and version checks.
- [x] Device permission denial, cancellation and successful authorised action tested; no silent sensor access.
- [x] Cross-tenant access, expired tokens, privilege escalation, malicious UI and unauthorised actions rejected.
- [x] Accessibility checks, theming and integration into existing navigation demonstrated.
- [x] CLI templates and documented quickstarts execute in CI; package contents and licences checked.
- [x] Existing acceptance/regression suites pass; qualified native host and compiler digests unchanged.

Use unit, contract, integration, browser E2E and native E2E tests. Record actual commands, versions, environment, logs, measurements and failures. Mock tests complement but do not replace live integration. If iOS/Android infrastructure or credentials are unavailable, record the gate as blocked, not passed. Measure bundle sizes, initial render, event latency and reconnect behaviour; report baselines rather than inventing performance targets.

## 12. Out of scope
On-device WASI P3 runtime, full offline business execution, new identity provider, new document editor, arbitrary remote code execution, custom rendering engine, public npm publication without approval, and exhaustive device integrations. Do not rebuild the native host to accommodate frontend frameworks.

## Definition of done
Deliver code, tests, runnable examples, documentation, package artefacts, ADR and `docs/evidence/PR-14.md` with traceability to every acceptance gate. Preserve the five core abstractions and signed WAC infrastructure/application model. Report unresolved blockers and compatibility deviations. Move PR-14 to `prs/done` only when mandatory gates pass and review requirements are satisfied.

**Product principle: Build once. Deploy anywhere. Embed everywhere.**


## Qualification evidence

The final device receipts cover Android API 36 and iOS 26.5, including consent, secure restoration and system photo selection. The evidence report maps the remaining gates to the clean-room, browser, signed runtime and SDK tests and identifies hardware limitations. [Acceptance report](../../docs/evidence/PR-14.md)
