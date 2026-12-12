# Native demo publication

`fastgentic-distribution publish-demos PACKAGES` replaces the active Python
publication wrapper and Node metadata/signing orchestration. It streams ordinary
and gzip objects through bounded buffers, hashes actual written bytes, checks
private-key content across chunk boundaries, rejects unsafe paths and symlinks,
and verifies content-addressed collisions. Limits remain 1 GiB per input, 4096
files per demo, 1 MiB metadata, 100 MiB compressed Git objects and 8 GiB decoded
or encoded bytes per snapshot.

Source stamps must match the clean committed full Git source identity. Existing
version-1 metadata, native platform identifiers, raw `Ed` Minisign signatures,
14-day expiry and immutable object addressing remain compatible. Production
signatures are verified against the unchanged release public key before staging.
The key reaches Minisign only through stdin; Git children do not inherit
`MINISIGN_SECRET_KEY`. No production signing key is used by local tests.

An ordinary authenticated Git fetch/commit/fast-forward push appends the public
branch. Fetch failures cannot be mistaken for absent branches. Restored branch
trees reject symlinks before copying objects. A concurrent writer makes the push
fail safely; there is no force push or silent retry. The hosted publication step
still waits for actual native and website jobs and the exact main Rust CodeQL
analysis. Cross-commit signed qualification receipts remain unfinished.

Validation on native Apple Silicon macOS, Cargo/rustc 1.97.0:

- `cargo fmt --all`: exit 0.
- `cargo clippy --locked -p fastgentic-distribution --all-targets -- -D warnings`:
  exit 0.
- `cargo test --locked -p fastgentic-distribution`: exit 0, 20 unit tests passed;
  two native-signing tests and the two fixture-dependent integration tests are
  ignored by default.
- `cargo test --locked -p fastgentic-distribution demo_publication -- --include-ignored`:
  exit 0, all four publisher tests passed. A disposable SHA-256 Git repository
  and real throwaway Minisign key produced and verified an actual signed
  snapshot with an `Ed` packet. Tests cover the complete source-bound snapshot,
  executable detection, compression round trip/digests, private-material denial,
  chunk boundaries, unsafe paths and symlink rejection without modifying their
  external target. The first fixture used macOS's uncanonicalized `/var` alias;
  it was corrected to use the canonical repository path, as production does.
- actionlint 1.7.7 with the repository's proven runner labels: exit 0 for the
  parent and both reusable demo workflows. `bash -n` passed the image plumbing.

This does not claim a live public branch append or new release. The actual
GitHub publication/public smoke acceptance remains a release gate. The old
helpers remain historical references; public smoke, production image tests and
isolated runner orchestration still have active Python paths to replace.

The first hosted credential-history scan at `6cf52c6` flagged the adjacent PEM
detection-header constants as one `private-key` finding at lines 25–27. These
are scanner marker strings, without a key body. The same constants now use
compile-time concatenation. `.gitleaksignore` names only that exact historical
commit/path/rule/line fingerprint; it does not exclude a path, rule or future
commit. Gitleaks 8.30.1 then scanned all 230 commits with no findings. A separately
generated new private-key detection canary was still reported by the same tool
with the exact history exception present. No Git history was rewritten and no
production credential was used in these checks.
