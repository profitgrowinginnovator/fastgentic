# Rust public acceptance controller

The native `public-smoke CLI --disable-checkout` command replaces the active
Python public-smoke orchestration. Its full actual GitHub acceptance remains
pending; no new public installation or release is claimed by this document.
Keep the release blocked until that actual hosted command succeeds.

The controller copies the candidate CLI into a new private home, supplies only
the native CLI, the qualified external Ollama executable and system tools on its
runtime PATH, and works from an unrelated directory. Browser drivers and their
Playwright packages are copied outside the checkout. It prepares every real
public GitHub snapshot twice, checks verified cache reuse and the exact expected
commit, exercises the real browser drivers, concurrent sessions, role credential
separation, cross-demo port/pin isolation, retained-session resumes and doctor.
Only the read-only unavailable-public-index response permits bounded propagation
retries; uncertain model or business effects are never retried by this controller.

Source denial requires an explicit flag, `GITHUB_ACTIONS=true`, a numeric run ID
and an exact match with this disposable GitHub workspace. The command verifies
that the filesystem actually denied read access. An owned guard restores original
permissions before cleanup, including unwinding. Native supervisors have bounded
readiness, graceful shutdown and descendant cleanup. Stopped PIDs are not signalled
again after later tests, avoiding PID reuse hazards. The aggregate pass is emitted
only after successful cleanup and checkout restoration. Private logs/cases remain
in their private temporary home and are never uploaded as reusable artifacts.
The compiled maintainer controller is copied out before freeing compilation files.

Actual native Apple Silicon macOS, Cargo/rustc 1.97.0:

- Formatting and maintainer clippy with `--all-targets -- -D warnings`: exit 0.
- Three focused tests pass actual filesystem read denial/restoration, stale versus
  fresh readiness files, port collisions/duplicate ports and unsafe session names.
- `FASTGENTIC_PUBLIC_CLI=/private/tmp/fastgentic-rust-source-bundle-1443b43/bin/fastgentic
  FASTGENTIC_PUBLIC_PROFILE=.../target/pr-20/explorer-source-qualification/invoice
  cargo test --locked -p fastgentic-distribution
  real_native_service_stops_cleanly_under_public_supervision -- --ignored`:
  exit 0, one real native service integration passed. The test copies an actual
  signed SDK profile, changes only the copied local file bindings, starts the
  actual native CLI service, makes authenticated loopback discovery, verifies
  `invoice.validate`, shuts down through the new supervisor, and checks token
  removal and process-group absence. Original component bytes, signatures and
  fixture state are preserved. This is not public GitHub or full transaction proof.
- The maintainer command is explicitly unsupported on other native targets until
  real public website acceptance exists there; it does not limit the separately
  qualified six-platform CLI installer.

In hosted run `48993713441` at `e0864d0`, all six native installers passed and
the Rust source runtime completed. Website packaging then reached Cited advice
and failed because the split build job lacked Ollama for actual embedding/index
preparation. The build job now installs the same checksum-pinned model executable
as qualification. Compiler outputs, excluding private factories/cases/credentials,
are saved on success or failure. A separate website-only dispatch reuses the same
build and real-journey workflows without rerunning six installer jobs. This does
not replace the full native, security or production release gates.

Before uploading packages, the native `inspect-demo-packages` command rejects
undeclared root files/directories, symbolic links, credential paths and private
material. This path streams through a sink rather than recompressing or copying
the packages. Tests include an undeclared private factory and a credential canary;
neither can reach the upload step. The final default maintainer run passes 24
unit tests with three explicit tool/fixture-dependent unit ignores and the two
separate real-integration ignores. Five publisher tests, including real disposable
signing, pass when explicitly included. The existing six-asset real Minisign
tamper/wrong-root regression also passes separately.
