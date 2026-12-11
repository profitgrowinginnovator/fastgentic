# PR-30 — Interactive React and React Native worker studio

## Goal

Create a polished web authoring experience and a usable React Native mobile experience for the same prompt-to-JSON-and-WASM Fastgentic worker. Both clients use the shared backend/SDK from PR-28 and the appropriate Fastgentic transport; reuse existing embedded starter work where appropriate.

## User experience

- A prompt-driven workspace with starter examples for flow, agent, RAG, human work, system of record and a combined business worker. Users can describe an idea, answer follow-up questions and see assumptions.
- Visual structured design overview plus real JSON editor/inspector. Explain what each generated resource does, how it relates to other resources, available data and dependencies. Show schemas, field descriptions, validation errors at precise paths, and a change diff before applying revisions.
- Explicit actions to generate/revise, validate and compile. Display lifecycle, result status, JSON and WASM artifact digests and provenance. Offer appropriate downloads on the web and native share/save on mobile; report real errors. Offer export to a project bundle that contains exactly the needed canonical JSON, lock/manifest and portable WASM. Do not label links or buttons working if they are placeholders.
- Provide a clearly labelled optional local test experience on synthetic data. Do not automatically publish, deploy, production-sign or execute workflows with side effects. Explicitly distinguish a configured real model from deterministic/offline fixtures.
- Responsive, accessible and polished UI with keyboard/screen-reader support, loading and error states, appropriate contrast, reduced motion, no exposed credentials, and small-screen mobile layouts. Mobile is an actual React Native implementation, not merely a responsive browser screenshot.

## Engineering

1. Build a reusable typed TypeScript client/SDK for the actual authoring contracts and reuse it across React and React Native. Avoid duplicated JSON schemas or independent business logic. Use existing SDK where possible and avoid client logic that bypasses server validation or authorization.
2. Support configured backend endpoint and authenticated sessions as the platform permits, secure handling of user identity, scoped project/session state, safe native file/share APIs and lifecycle recovery. Keep provider keys server side. Do not assume an iOS/Android device can reach `localhost` on the developer's machine; document simulator/emulator and physical-device network setup.
3. Connect actual conversation and clarification, validation and build status, resource views, diff and artifact delivery to real PR-28 backend. Display compiler errors and recoverable failures. Retain the previous successful version on failed edits or builds.
4. Provide single-command local backend + web startup and clear mobile setup. Include curated scenarios using an offline deterministic model and optional instructions for a real configured model. Show visual/architecture representations of the actual persisted definition and execution; never pre-script fake completion.
5. Provide browser and mobile test coverage. Run web end-to-end against the real local backend, verify actual JSON/WASM bytes and SHA; test successful and failed validation/build, download, revision and schema display. Run React Native UI/integration tests in available environment; build and run on an actual simulator/emulator where available, reporting iOS and Android separately. If a platform is unavailable, do not claim it was qualified; report precisely what remains.
6. Integrate the finished experiences into the docs and README. Show a genuine screenshot or short capture if available and include prerequisites, secure configuration, limitations, troubleshooting and reset steps.

## Acceptance

- A person can describe a worker, refine it, inspect/validate JSON, compile a real deterministic WASM artifact and save both outputs from the web UI. A local test can be run explicitly with synthetic data.
- A React Native user can complete the same backend-driven authoring workflow and save/share the result, with recorded platform qualification and exact device/environment. A mock-only preview does not satisfy this criterion.
- Browser/mobile tests establish that different clients access the same session/contract and that downloaded artifact digests match backend output. UI never asserts success before the backend confirms it. Security, accessibility and existing SDK regressions pass.
