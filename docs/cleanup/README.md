# Cleanup before PC-16 and PC-17

Baseline b83c57a2, 28 December 2026. Local source cleanup only. No release,
environment, session, signature, database or historical baseline was changed.
Reproduce the full path inventory with
`cargo run --locked --manifest-path scripts/inventory/Cargo.toml --bin fastgentic-inventory -- --revision b83c57a2`.
Use the implementation commit for the second run. The baseline enumerated 4,261 paths
including 439 binary files. Its classifications are historical suggestions. The
following ordered dispositions take priority for this cleanup. Use the
[caller ledger](../evidence/pc15/callers.tsv) for individual ownership and
[historical ledger](../evidence/pc07/legacy.tsv) for original fingerprints.

| Decision | Scope | Caller evidence, replacement or exit |
|---|---|---|
| DELETE | src/bin/fastgentic-travel-demo.rs | [Travel review](travel-server.md). CI runs both guards from tests/travel_policy.rs. Keep released service artifacts. |
| DELETE | scripts/distribution/{bootstrap.rs,build.py,check_signing.py,fetch.py,install.py,publish.py,sign.py} | Inactive source bootstrap and installer chain. Rust distribution build, signing, installation_check, source_build and publish own release. Keep scripts/distribution/source.rs and payload checks. |
| DELETE | scripts/demos/{publication.mjs,provenance.mjs,publish.py,wait-codeql.py} | No active publisher consumers. Rust demo_publication, build_provenance, codeql and receipt verification own the path. Preserve historical fingerprint exclusion strings. |
| DELETE | crates/local-values direct hex edge | No use in crate, tests or included source. Preserve other users and locked versions. |
| CONSOLIDATE | .github/workflows/installed-journeys.yml and quality-security.yml | Use existing verified diff and restart input catalogue. One eligible domain selects one browser instead of two. Shared inputs, unknown history and both domains select both. Keep aggregate build policy and independent workflow. Migration gate runs recovery once. Engine acquisition and pinned engine qualification remain separate. |
| KEEP | scripts/demos/webchat.mjs, catalogue, shared SDK, gateway, runtime, P3 providers, Rust distribution and CLI | All six current demos use this path. Keep gateway, service, compiler, provider and isolated inspection binaries with distinct contracts. Shared HTTPS module consumes rustls and httparse. Protocol adapters use the a2a library name. |
| COMPATIBILITY-ONLY | examples/network, travel and house-buying legacy SQL, centre, portal, coordinator, prepared workers and old probes | PC-16 and PC-17 own retirement. Grants, dynamic probes, old exports, scope assignment and signed session recovery block deletion. House legacy/demo.json is still read by distribution qualification. Preserve settlement readers and three detail probes. [SQL review](settlement-review.md). |
| COMPATIBILITY-ONLY | examples/federation historical broker, relay, polling, portal and authority tools, scripts/demos/explorer.mjs and export-factory.mjs | Retain independent handoff, routing and authority-import coverage. PC-17 must prove equivalent transport, duplicate rejection and replay before removal. No catalogue launch route. |
| COMPATIBILITY-ONLY | scripts/reference-examples, scripts/pr13/example-runs.py, scripts/demos/qualify.py, public-smoke.py and native browser probes | Preserve reference preparation, inspection, restart, enquiry receipt and simultaneous House/Travel pin independence until distribution qualification owns those exact cases. |
| KEEP | remaining example descriptors, signed inputs, shared build helpers, embedded clients, fixtures, SDK tests, spikes and historical qualification scripts | Entry points include test globs, relative imports, dynamic profile selection and direct operator invocation. No deletion on absence of a literal basename alone. Preserve distinct failure and recovery checks. |
| KEEP | all remaining inventory rows including evidence, generated schemas, images, locks, vendored contracts, ADRs and workflows | No tracked WASM binaries. Preserve provenance, reference captures, recovery fixtures and pinned package boundaries. No demonstrated equivalent for other removals. |

Compatibility-only describes the intended support boundary. Some source tools can
still be run manually. Their presence remains a migration cost. Current signed
demonstrations are not evidence of a completed historical cutover.

SQL review binds the original ledger entry, replacement bytes, runner, compatibility
decision and independent report. The scanner rejects direct references and grants.
Dynamic callers still require reviewed traces and real recovery tests. Review
identity is enforced by independent review of changes, not by a hash. New recovery
suites require reviewed code. No command is taken from a disposition file.
