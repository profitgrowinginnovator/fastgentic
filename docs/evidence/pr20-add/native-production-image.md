# Rust production-image qualification

The active final-main image gate now invokes the native Rust
`fastgentic-distribution qualify-production-image` command. Historical
`scripts/pr13/image-test.py` and its helper records are preserved; the publication
workflow no longer invokes that Python chain. Other legacy Python test workflows
remain to be migrated and are not represented as removed.

The Rust replacement retains the actual disposable PostgreSQL database/role,
TLS credential binding, signed real WASM/application and infrastructure, empty
PATH package/profile/planning checks, deterministic deployment plan, private
credential exclusion, isolated Podman build with `--pull=never`, complete Rust
image inspection, container replacement, read-only dispatcher view and independent
database effect/receipt assertions. It creates no cloud resource. Linux x86-64
image execution in the isolated ARM VM is production-image qualification, not
proof of native x86-64 website support.

Credentials and private diagnostics remain in a mode-0700 workspace on the
verified encrypted macOS volume. Secret SQL travels through private stdin files,
not process arguments or shared logs. All subprocess groups are bounded and
cancellable; bounded cleanup still runs after cancellation. Each fixture owns
random database/role/container/path names. Cleanup errors block a pass. Public
packaging exports contain only allowlisted JSON/WASM and public trust material,
with canonical containment and path-component checks.

Actual local qualification on 2026-12-12 passed, exit 0:

- Real pinned infrastructure `ab611cc8…`, Linux host `31b464fc…` and ingress
  `51819626…`, matching the existing qualified assets.
- Encrypted volume and private workspace checks, disposable TLS PostgreSQL and
  signed build/profile, identical plans with empty and ordinary PATH.
- Real container built; Rust image scanner passed 81,051,369 expanded bytes.
- Authenticated readiness/echo, runnable durable checkpoint, container stop/remove
  and replacement, then successful resume of the same execution/output.
- Dispatcher view returned one ready execution then zero; its NOLOGIN reader had
  no direct SELECT on the private execution table.
- Independent PostgreSQL verification: exactly one effect and one receipt.
- Reader role, database, login role, container, image and VM workspace cleanup
  all completed before the aggregate pass.

The actual native SDK supervision regression also passed after subprocess-helper
changes. The maintainer default suite has 28 passing tests; five unit/tool and
two external integrations remain explicitly ignored by default. Formatting,
Clippy with warnings denied and workflow syntax validation pass.

Initial integration attempts correctly stopped at a non-private temporary
directory and a macOS `/var` versus `/private/var` containment mismatch. Permissions
are now explicitly private before credential creation; export paths are compared
after canonicalization. A regression checks both rejected escapes and a valid
metadata-only export. No failed attempt was recorded as a pass. Hosted execution
of the replacement remains required on the final release main.
