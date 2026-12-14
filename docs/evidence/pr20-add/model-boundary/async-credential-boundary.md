# Asynchronous native model credentials

The real Rig adapter now accepts an asynchronous native credential resolver,
alongside its compatible synchronous entrypoints. Both use the same authenticated
service, full-scope/profile authorization and deployment-owned endpoint policy.
Lookup begins only after authorization. Credential lookup and HTTP inference
share one profile deadline, so a slow key service does not add a second full
timeout window. Expiry drops the pending lookup future; no automatic model retry
or side-effect replay is introduced. Raw credentials remain outside worker DTOs.

Actual local validation on 2026-12-13, exit 0:

- Genuine Rig OpenAI-compatible and Ollama protocol/service fixtures passed in
  0.67 seconds. The service uses an actual async lookup, verifies denial before
  lookup and compares complete expected wire replies. A pending lookup is
  cancelled at the contract's 100ms minimum deadline, with its drop observed and
  no additional HTTP call. An initial 10ms test correctly failed profile
  validation; the contract minimum was preserved.
- Both real signed-worker/P3/native-Rig/HTTP/SQLite-journal regressions passed in
  209.39 seconds combined, including inline and real CLI-managed named profiles,
  CLI secret removal/restore while running, removed-profile startup denial,
  separate actor/full-scope identity and unknown-effect/no-retry behavior.
- All-target isolated SDK Clippy with warnings denied and formatting passed.
  Existing isolated dependency versions and source/kernel digests are unchanged.

[Actual signed regression](async-credential-boundary.log). To reproduce, build
the actual `rig-adapter` binary with the isolated manifest and `http-tls` feature,
then run the existing `signed_model` integration with the actual CLI, P3 carrier,
worker and SQLite journal selected through its documented fixture environment.
Run `cargo test --locked --offline --manifest-path spikes/rig-p3/Cargo.toml
--features http-tls --test native_protocol` for the protocol/deadline checks.

This supplies the async model hook needed by the separately qualified
[signed database/Vault resolver](native-runtime-values.md). Selecting that
backend in the packaged adapter, workload identity refresh, client/profile
invalidation, streaming/tools/structured output and embeddings remain open.
No paid model service, cloud deployment or completed addendum is claimed.
