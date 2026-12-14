# Signed envelope-key route: integration in progress

The addenda bundle targets release 0.3.1 after all remaining acceptance gates.
Addendum 4 is now qualified and archived; addendum 5 remains in `prs/`.

The optional `signed-key-route` feature now exposes a native loader for the
separately signed `fastgentic.envelope-key@1` provider. Its isolated kernel has
no application worker or durable journal. Credentials are delivered through a
private, serialized, per-operation file; cancellation removes that file. The
route checks the signed artifact, tenant, actor, full record scope, operation,
key and record grants. Failure never falls back to native Transit HTTP.

Secret administration now has distinct identity permissions for add, update,
remove and metadata enumeration. Runtime read permission cannot grant them.
Administration authenticates before preparing a mutation, checks expiry before
SQL and return, and reports uncertain write outcomes without retry. Enumeration
projects metadata only and is bounded to explicitly authorized names.

`ProjectedAssertion` reads a fresh private workload assertion on every request,
supports symlink rotation inside a bound operator-owned root, and rejects escape,
unsafe file modes, malformed or missing replacements. It keeps no old assertion
fallback. This filesystem implementation is Unix-only; Windows explicitly
returns `UnsupportedPlatform`.

On 2026-12-13, native Rust 1.97.0 checks passed: value-secrets Clippy with the
feature enabled, provider-contracts/envelope-key Clippy, all 22 value-secrets
unit tests, formatting and whitespace checks. Logs are currently task-local:
`/private/tmp/fastgentic-add4-key-loader-clippy.log`,
`/private/tmp/fastgentic-add4-key-provider-clippy.log`, and
`/private/tmp/fastgentic-add4-key-loader-unit.log`.

An expanded real SQLite/Vault/identity test failed after 154.55 seconds at
`tests/support/sql.rs:1287`: the later named-model configuration lookup returned
`Denied`. Its signed-key loader and real P3 Transit roundtrip passed within that
run; that does not establish a pass for the whole database scenario. The failure
was retained in [the prior transcript](signed-key-sqlite-prior-failure.log).
A subsequent run with permission-count diagnostics passed in 175.03 seconds
([transcript](signed-key-sqlite.log)); the diagnostics changed no authorization
decision. The earlier failure has not been explained, so one successful rerun
is not presented as a root-cause fix. The same PostgreSQL matrix passed in
142.53 seconds ([transcript](signed-key-postgresql.log)), including an actual
table/WAL scan. The unchanged Ed25519 signing regression passed in 15.97 seconds
([transcript](signed-key-signing-regression.log)). Distribution tests passed
31 with six explicitly ignored external qualification tests
([transcript](signed-key-distribution-unit.log)).

Source scanning passed. Two inventory SHA-256 strings matched the generic-key
heuristic; the rule-specific exception matches only those exact digests in that
inventory. Separate synthetic GitHub and generic API-key canaries in the same
file still triggered detection. A global path exception was tested and rejected
because it hid those canaries. All 110 original guest digests and every original
registry version/checksum are retained.

The owning-checkout native `build-envelope-key` command passed in 28.32 seconds
plus explicit validation/import inspection. Its WASM SHA-256 is
`6cedf0c9f1541190287f281e6ea4ef3ab4609030fe341345710cbcaaae638f0a`,
identical to the independently built artifact used by the passing matrix. All
19 WASI imports are P3. [Build transcript](signed-key-native-build.log).
The complete SQLite case then passed again in 158.34 seconds using that final
path ([transcript](signed-key-sqlite-final.log)).

The identity fixture now additionally verifies the issuer's actual JWT grant set
and TTL after every role update. The final SQLite/PostgreSQL matrix with those
assertions passed both complete integrations in 298.35 seconds
([transcript](signed-key-final-matrix.log)). See the
[addendum-4 acceptance review](../addendum-4-acceptance.md). Packaged production
descriptor/CLI integration and the remaining addendum-5 workflows are still open.
