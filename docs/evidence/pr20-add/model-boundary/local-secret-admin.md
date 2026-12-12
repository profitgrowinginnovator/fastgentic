# Native development secret administration slice

`fastgentic secret` now has real Rust `add`, `update`, `remove` and metadata-only
`list` operations. Select the project directory, project, application and tenant
explicitly. Environment selection retains the existing CLI/`FASTGENTIC_ENV`,
project `fastgentic.json`, then `local` order. Operator selection does not alter
any signed worker grant. `--local-development` is required; `prod`, `production`
and `staging` environments are refused.

Example with an existing private input file (never put a real value in arguments):

```sh
fastgentic secret --project-root . --project example --application review \
  --tenant firm-a --local-development add model-key --stdin < PRIVATE_INPUT_FILE
fastgentic secret --project-root . --project example --application review \
  --tenant firm-a --local-development list
fastgentic secret --project-root . --project example --application review \
  --tenant firm-a --local-development update model-key --expected-version 1 \
  --stdin < PRIVATE_REPLACEMENT_FILE
fastgentic secret --project-root . --project example --application review \
  --tenant firm-a --local-development remove model-key --expected-version 2
```

Values live in a separate private scoped `secrets.env` below
`.fastgentic/local-values/PROJECT/ENVIRONMENT/APPLICATION/TENANT`. The managed
format uses encoded names and JSON-escaped record strings; it is parsed as data,
never sourced or executed. New local-value directories get an ignore file;
existing ignore files are preserved and insufficient rules produce a warning.
Ignore rules cannot protect files already tracked or deliberately force-added.
Existing project configuration, signing keys and token bindings are untouched.

In an interactive terminal, omit `--stdin` for hidden entry. The native CLI
uses a separate nonblocking terminal descriptor with echo disabled and restores
the original mode on completion or cancellation. Ctrl-C cancels without writing
a record; pending pasted input is discarded before echo is restored. Ordinary
automation still requires explicit `--stdin`. No values are accepted as command
arguments. Windows terminal/backend qualification remains pending.

The concrete `crates/local-values` backend checks current ownership and 0700/0600
modes, uses descriptor-relative no-follow operations, rejects symlinks/hard links,
bounds files/records/values, and serializes read-modify-write with a separate
two-second bounded file lock. Same-directory exclusive temporary files, file
sync, atomic rename and directory sync protect updates. A failed directory sync
after rename is explicitly `CommitUncertain`; inspect metadata before deciding
whether another update is appropriate. There is no automatic mutation retry.

Add requires absence. Update/remove require an exact current version. Removal
retains a tombstone; restoring uses update against that version, preventing
version reset. Runtime reads require an independent actor/scope/handle grant on
every access and read the current file; admin authority does not give runtime or
signing rights. Native values implement neither Debug nor Serialize. List and
mutation results expose metadata only.

Actual tests on 2026-12-12, exit 0:

- Two real private-file tests passed in 0.05 seconds: escaped multiline/Unicode
  values, preservation of another key, CAS, tombstones, reopen, denied/revoked
  runtime grants, symlinks, hard links, changed directory permissions and
  production rejection.
- The real CLI subprocess workflow passed in 2.75 seconds. Two concurrent
  same-version updates produced exactly one winner. An already-open store saw
  removal/restoration by another process; output contained no fixture credential.
- Clippy for the store and public CLI with all targets and `-D warnings` passed.
- Subsequent actual OS PTY and concurrent CLI tests both passed in 2.59 seconds.
  The PTY checks success and Ctrl-C, verifies echo after the child returns,
  excludes the fictional value from the transcript, and verifies no cancelled
  record. They use the OS `script` utility only as test tooling; the installed
  CLI has no terminal-tool dependency. Manual native PTY checks also passed.

This is plaintext Unix development storage. Windows ACL qualification,
runtime cache policy remains pending.
[Configuration administration](local-configuration.md) is now locally qualified. The [signed model integration](local-secret-model.md) now resolves this
backend and verifies changes from other CLI processes. This is not a cloud/encrypted backend or
completed addendum 3. No real credentials or paid service are used by the tests.
