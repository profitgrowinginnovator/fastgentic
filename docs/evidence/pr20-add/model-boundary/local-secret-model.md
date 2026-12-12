# Signed model calls resolve the scoped local secret API

The native Rig process now accepts an explicit `local_secret_project` development
binding. It opens the same scoped private backend administered by `fastgentic
secret`, then reauthorizes actor/full scope/handle on every resolution. Values
are read afresh for each call. Missing or removed values fail closed; there is
no credential-file fallback. The previous explicit `credential_file` binding
remains supported, and selecting both bindings is rejected.

The actual signed integration creates its credential through the real CLI using
stdin, then runs the real P3 carrier, native Rig process, HTTP model fixture and
SQLite journal. While the adapter remains running, separate CLI processes remove
the key and restore it with exact versions. A signed call during removal fails
without reaching the model. Restoration is visible without restarting anything.
The final provider failure remains an unknown effect and is not retried. Exactly
two model HTTP calls occurred across the complete test. Credentials were absent
from command output, compiled WASM, journal/output and adapter diagnostics.

Actual validation on 2026-12-12, exit 0:

- Signed P3/CLI/backend/Rig/HTTP/SQLite test with live removal/restoration: 68.83 s.
- Genuine Rig endpoint/service/protocol regressions: passed, actual HTTP 0.59 s.
- Native Rig service Clippy with warnings denied: passed.
- The isolated lock adds five package nodes for the concrete backend; every
  existing pinned dependency version is preserved.

Run the signed-model command in [signed-model.md](signed-model.md) with
`FASTGENTIC_TEST_CLI` pointing to the freshly built Rust CLI. The fixture uses only
local synthetic credentials, signatures, actual WASM and deterministic HTTP.

Configuration administration, hidden terminal input, bounded runtime cache,
Windows ACL qualification and cloud storage remain pending. This establishes
the local secret-to-model path, not completed addendum 3 or production support.
