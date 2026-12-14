# Structured signed model boundary qualification

Executed on Apple Silicon macOS, 2026-12-13, from the addendum feature checkout.
Rust 1.97.0 native, pinned nightly-2026-12-05 P3 and WASI SDK 34.0. Native tests
used two build jobs, incremental compilation disabled and dev/test debug info 0.
No live model vendor, production credentials or paid service was used.

- Actual P3 carrier build, locked/offline: exit 0, 13.75s including the native
  build-directory lock wait. `wasm-tools` 1.264.0 component async validation: exit 0.
- Actual native adapter build, signed-database feature, locked/offline: exit 0,
  11.52s. Native binary SHA-256:
  `c01f45d98c3772376ec3a8d3319f39271b36484fb36df7875eee28b638cbc84f`.
- P3 carrier SHA-256:
  `05263580eb3e955a2c397964658911184e8f15dc40dacf3ef6dd02cf677f5f07`.
- Actual signed worker, carrier, native Rig process, controlled HTTP model and
  signed SQLite journal: exit 0, 69.81s. Structured-only permission, denied schema
  grants/unknown schema, actor/tenant/profile/endpoint/token denial, valid JSON,
  reported usage, removed credential and uncertain outage without replay.
- SDK default suite: 19 passed, 0 failed; all required protocol/process suites
  selected explicitly. Structured wire includes valid JSON and two invalid
  outputs with retained usage and no raw output. Denied identity/schema checks
  make zero profile lookups and no model request.
- Neutral contracts: 18 passed, 0 failed, including independent structured/chat
  capabilities, invalid schema IDs and version rejection.
- Root carrier/contracts and native SDK all-target Clippy, `-D warnings`: exit 0.
- Both workspace format checks: exit 0. SDK Cargo audit: exit 0, 370 dependencies,
  no new exceptions. Focused changed-source Gitleaks scan: exit 0, no leaks.

See the [operator guide](../../../demos/structured-model-output.md). This slice
qualifies local descriptor schemas 1/2; database schema 3 remains explicitly
chat-only. The full addendum remains incomplete and its brief stays in `prs/`.

The preceding database-adapter commit `a690986` passed all six hosted native SDK
jobs (Ubuntu, macOS and Windows, Intel/ARM) in run 49143108876, together with its
quality/security, embedded SDK and publisher PR checks. These are SDK checks;
Windows private-file ACLs and full prepared website support remain unqualified.

Final actual signed workflow regression: all 3 tests passed in 192.64s, exit 0,
including existing chat and CLI-managed profile/credential rotation. Recorded in
`structured-signed-regressions.log`. The 110 original guest digests are unchanged;
the source inventory now has 125 entries with this qualified contract/carrier
addition. Neither Cargo lockfile changed in this slice.

Follow-up: descriptor schema 3 now qualifies structured operations through the
signed database/workload/key path. See the separate
[structured database regression](structured-database.md); the local-only limit
above describes the original slice, not the later backend extension.
