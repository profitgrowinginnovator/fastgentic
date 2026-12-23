> Archived design/reference pack for completed PR-17–20. Its standalone frontend is a historical prototype, not the qualified runtime-backed showcase. Use [the live showcase](https://github.com/profitgrowinginnovator/fastgentic/blob/fd539a8c770294a0e0e0300a2f29cc4ac2c2144c7e4a32f9d90f338ec5c8ad3f/examples/showcase/README.md) and [PR-20 evidence](../../../docs/evidence/PR-20.md).

# Fastgentic property transaction — PRs and reference implementation

**Purpose:** concrete visual and domain starting point for Codex implementing PR-17–20. This is a synthetic reference pack, not a completed Fastgentic application. Original PR specs are preserved under `prs/`.

## Try the demo

Open `frontend/standalone.html` directly in a modern browser (no server required). For the modular source version, from this pack root run:

```sh
python3 -m http.server 8000 --bind 127.0.0.1
```

Open http://127.0.0.1:8000/frontend/. Select a role, complete available actions, switch roles, and observe dependencies unlock. Select Execution Explorer for autoplay or reload; choose the fraud scenario to see settlement blocked until the seller firm records independent verification. No live model, external service or payment is involved. All approvals are simulated, not actual human or legal authorisation. Local storage is not a transactional database and file-origin persistence may vary by browser. The HTML is deliberately self-contained so design review need not wait for runtime work.

## File map

| Folder | Content | Contract status |
|---|---|---|
| `prs/` | Original PR-17–20 and original README | Implementation requirements |
| `applications/` | Three organisational application designs, 13 digital worker definitions, flow graph | Design JSON, **not** validated Fastgentic compiler input |
| `frontend/` | HTML, CSS, JS modules, standalone HTML, generator | Executable fixture frontend; not yet React SDK/runtime integration |
| `json-render/` | Catalogue and six role screen specifications | Prototype renderer vocabulary; not upstream json-render wire schema |
| `system-of-record/` | Entity model, operation catalogue, seed case | Logical SoR design; not executable SoRLa config |
| `knowledge/` | Five fictional firm policies and index | RAG ingestion fixture |
| `synthetic-documents/` | 13 Markdown records and SHA-256 manifest | Fictional evidence, not real forms or DOCX redlines |
| `protocols/` | MCP/A2A semantic interface designs | Not running services or verified wire contracts |
| `scenarios/` | Five scenario definitions, 24 dependency-gated actions | Executable local fixture state |
| `tests/` | Node unit tests, pack validator, browser test script and actual results | State/manifest tests executed; browser test blocked by local managed-browser navigation policy |

## Codex handoff

1. Inventory the current repository and reconcile PR numbering and dependencies. The inspected `examples/conveyancing/application.json` uses `schema_version`, `application_id`, `version`, `capabilities`, `exports` and `ui`; capability config and permissions are registry-specific. Do not pass the design JSON in this pack to the compiler as-is. Lower it through existing registered capabilities and validate against the actual schemas; implement missing generic functionality under the existing five abstractions. Preserve the original PR-09 example regression.
2. Implement PR-17 with signed independent applications, real typed SoR operations, durable execution, real RAG/model receipts, ACLs, approvals, and versioned artifacts. The fixture task reducer is **not** backend business logic to ship. Reconcile any fixture simplification with the PR specifications (which take precedence).
3. Use the visual layout, catalogue and role screens as the design target for PR-18. Translate the JSON into the actual pinned upstream json-render component/action schema, using the Fastgentic SDK and React where appropriate. Replace local storage, mock chat, fixture task completion and document fetch with genuine authenticated runtime interactions. Implement real tracked document revisions, upload and claim/peer-review flows. The prototype's role picker and client-side filtering are not security boundaries; every bundled fixture is publicly readable.
4. Implement PR-19 against independent protocol SDKs and qualify actual Muse compatibility separately; no client support is assumed. Use per-firm stores, permissions and explicit consent. No fake A2A/MCP responses or fabricated successful inference.
5. Implement PR-20 with real execution telemetry, scenario orchestration, failure injection and actual runtime restart recovery. Autoplay is a synthetic actor driver, not a substitute for authentication or legal decisions. Keep the platform reusable for other domains. The PR acceptance gates remain mandatory.

## Tests

```sh
node --test tests/state.test.mjs
python3 tests/validate_pack.py
# Optional; requires Python Playwright and a compatible Chromium executable:
python3 tests/browser_test.py
```

The fixture handles agreement by both parties, task dependencies, a separate fraud verification, cancellation before exchange, serialization/reload, role checks and stale revisions in its reducer. It does not implement concurrent updates, live protocol services, document redlining, uploads of real documents, live LLM calls, real authentication or legal validity. The browser test was attempted but local Chromium's managed policy blocks navigation (`ERR_BLOCKED_BY_ADMINISTRATOR`); visual/browser behavior is therefore not qualified here. No screenshot has been fabricated. See `tests/browser-results.txt`.

All names, addresses, documents, account placeholders and amounts are fictional demonstration data. No real legal or financial actions should be taken using this pack.
